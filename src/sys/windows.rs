//! Windows default HTTPS association lookup, file identity matching, and launching.

use std::ffi::OsString;
use std::io::ErrorKind;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use browser_locations_core::BrowserLocation;
use windows_sys::Win32::UI::Shell::{ASSOCF_IS_PROTOCOL, ASSOCSTR_EXECUTABLE, AssocQueryStringW};

use crate::BrowserError;
use crate::catalog::BrowserKind;

pub(crate) fn default_https_exe() -> Option<PathBuf> {
    let proto = windows_sys::w!("https");
    let mut out_len: u32 = 0;

    // First call with NULL buffer queries the required UTF-16 length (including NUL).
    // Returns S_FALSE (>= 0) on success when querying buffer size.
    let hr = unsafe {
        AssocQueryStringW(
            ASSOCF_IS_PROTOCOL,
            ASSOCSTR_EXECUTABLE,
            proto,
            std::ptr::null(),
            std::ptr::null_mut(),
            &mut out_len,
        )
    };
    if hr < 0 || out_len == 0 {
        return None;
    }

    let mut buf = vec![0_u16; out_len as usize];
    let hr = unsafe {
        AssocQueryStringW(
            ASSOCF_IS_PROTOCOL,
            ASSOCSTR_EXECUTABLE,
            proto,
            std::ptr::null(),
            buf.as_mut_ptr(),
            &mut out_len,
        )
    };
    if hr != 0 || out_len == 0 {
        return None;
    }

    let nul_pos = buf.iter().position(|&ch| ch == 0).unwrap_or(buf.len());
    let len = (out_len as usize).saturating_sub(1).min(nul_pos);
    if len == 0 {
        return None;
    }
    let exe = OsString::from_wide(&buf[..len]).into_string().ok()?;
    let trimmed = exe.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    Some(PathBuf::from(trimmed))
}

pub(crate) fn exe_matches(default_exe: &Path, candidate: &Path, browser: BrowserKind) -> bool {
    if same_file::is_same_file(default_exe, candidate).unwrap_or(false) {
        return true;
    }
    browser == BrowserKind::Opera && opera_launcher_matches(default_exe, candidate)
}

fn normalize_for_fallback(path: &Path) -> PathBuf {
    dunce::canonicalize(path).unwrap_or_else(|_| dunce::simplified(path).to_path_buf())
}

fn paths_eq_ignore_ascii_case(a: &Path, b: &Path) -> bool {
    let mut a_components = a.components();
    let mut b_components = b.components();
    loop {
        match (a_components.next(), b_components.next()) {
            (Some(ac), Some(bc)) => {
                if !ac
                    .as_os_str()
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&bc.as_os_str().to_string_lossy())
                {
                    return false;
                }
            }
            (None, None) => return true,
            _ => return false,
        }
    }
}

/// Matches Opera's versioned `<dir>\<ver>\opera.exe` handler against `<dir>\launcher.exe`.
fn opera_launcher_matches(default_exe: &Path, candidate: &Path) -> bool {
    let default_path = normalize_for_fallback(default_exe);
    let candidate_path = normalize_for_fallback(candidate);

    let is_opera_exe = default_path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("opera.exe"));
    if !is_opera_exe {
        return false;
    }

    let Some(candidate_dir) = candidate_path.parent().filter(|p| !p.as_os_str().is_empty()) else {
        return false;
    };

    default_path.ancestors().skip(1).any(|ancestor| {
        same_file::is_same_file(ancestor, candidate_dir).unwrap_or(false)
            || paths_eq_ignore_ascii_case(ancestor, candidate_dir)
    })
}

pub(crate) fn open_location(id: &str, location: &BrowserLocation, url: &str) -> Result<(), BrowserError> {
    Command::new(&location.path)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| {
            if err.kind() == ErrorKind::NotFound {
                BrowserError::NotInstalled { id: id.to_owned() }
            } else {
                BrowserError::SpawnFailed {
                    id: id.to_owned(),
                    message: err.to_string(),
                }
            }
        })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn matches_windows_executables_and_opera_launcher() {
        let unique = format!("nsh-browsers-win-test-{}", std::process::id());
        let dir = std::env::temp_dir().join(unique);
        let _ = std::fs::remove_dir_all(&dir);
        let opera_ver_dir = dir.join("Opera").join("114.0.0.0");
        std::fs::create_dir_all(&opera_ver_dir).unwrap();

        let firefox = dir.join("firefox.exe");
        std::fs::write(&firefox, b"").unwrap();
        let unc_firefox = PathBuf::from(format!(r"\\?\{}", firefox.display()));
        let slash_firefox = PathBuf::from(firefox.display().to_string().replace('\\', "/").to_uppercase());
        assert!(exe_matches(&unc_firefox, &slash_firefox, BrowserKind::Firefox));

        let opera_exe = opera_ver_dir.join("opera.exe");
        let opera_launcher = dir.join("Opera").join("launcher.exe");
        std::fs::write(&opera_exe, b"").unwrap();
        std::fs::write(&opera_launcher, b"").unwrap();
        assert!(exe_matches(&opera_exe, &opera_launcher, BrowserKind::Opera));
        assert!(!exe_matches(&opera_exe, &opera_launcher, BrowserKind::Chrome));
        assert!(!exe_matches(&firefox, &opera_launcher, BrowserKind::Firefox));

        // Synthetic (non-existent) Opera paths still match via dunce::simplified + Path ancestors.
        assert!(exe_matches(
            Path::new(r"\\?\C:\Users\alice\AppData\Local\Programs\Opera\114.0.0.0\opera.exe"),
            Path::new(r"C:/Users/alice/AppData/Local/Programs/Opera/launcher.exe"),
            BrowserKind::Opera,
        ));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
