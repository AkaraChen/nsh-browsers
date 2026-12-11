//! Windows path normalization, default HTTPS association lookup, and launching.

use std::path::Path;

/// Normalizes a Windows filesystem path for case-insensitive comparison.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn normalize_windows_path(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"').trim();
    let without_prefix = if let Some(unc) = trimmed.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else if let Some(rest) = trimmed.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        trimmed.to_owned()
    };
    without_prefix.replace('/', r"\").to_lowercase()
}

/// Checks whether a Windows default HTTPS handler executable matches a discovered browser path.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn windows_paths_match(default_exe: &Path, candidate: &Path, is_opera: bool) -> bool {
    let norm_default = normalize_windows_path(&default_exe.to_string_lossy());
    let norm_candidate = normalize_windows_path(&candidate.to_string_lossy());
    if !norm_default.is_empty() && norm_default == norm_candidate {
        return true;
    }

    if is_opera
        && let Some((candidate_dir, _)) = norm_candidate.rsplit_once('\\')
        && let Some((_, default_file)) = norm_default.rsplit_once('\\')
        && default_file == "opera.exe"
        && !candidate_dir.is_empty()
        && norm_default.starts_with(&format!(r"{candidate_dir}\"))
    {
        return true;
    }

    false
}

#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::OsString;
    use std::io::ErrorKind;
    use std::os::windows::ffi::OsStringExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    use browser_locations_core::BrowserLocation;

    use crate::BrowserError;
    use crate::catalog::BrowserKind;

    use super::windows_paths_match;

    const ASSOCF_IS_PROTOCOL: u32 = 0x0000_1000;
    const ASSOCSTR_EXECUTABLE: i32 = 2;

    #[cfg_attr(
        target_arch = "x86",
        link(name = "shlwapi", kind = "raw-dylib", import_name_type = "undecorated")
    )]
    #[cfg_attr(not(target_arch = "x86"), link(name = "shlwapi", kind = "raw-dylib"))]
    unsafe extern "system" {
        fn AssocQueryStringW(
            flags: u32,
            string: i32,
            association: *const u16,
            extra: *const u16,
            out: *mut u16,
            out_len: *mut u32,
        ) -> i32;
    }

    pub(crate) fn default_https_exe() -> Option<PathBuf> {
        const BUF_SIZE: usize = 1024;
        // "https\0" in UTF-16.
        const HTTPS_PROTO: [u16; 6] = [0x68, 0x74, 0x74, 0x70, 0x73, 0x0];
        let mut buf = [0_u16; BUF_SIZE];
        let mut out_len = BUF_SIZE as u32;

        let hr = unsafe {
            AssocQueryStringW(
                ASSOCF_IS_PROTOCOL,
                ASSOCSTR_EXECUTABLE,
                HTTPS_PROTO.as_ptr(),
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
        let resolved_default = std::fs::canonicalize(default_exe).unwrap_or_else(|_| default_exe.to_path_buf());
        let resolved_candidate = std::fs::canonicalize(candidate).unwrap_or_else(|_| candidate.to_path_buf());
        windows_paths_match(&resolved_default, &resolved_candidate, browser == BrowserKind::Opera)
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
}

#[cfg(target_os = "windows")]
pub(crate) use imp::*;

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn normalizes_and_matches_windows_paths() {
        assert_eq!(
            normalize_windows_path(r#"  "\\?\C:\Program Files\Google\Chrome\Application\chrome.exe" "#),
            r"c:\program files\google\chrome\application\chrome.exe"
        );
        assert!(windows_paths_match(
            Path::new(r"\\?\C:\Program Files\Mozilla Firefox\firefox.exe"),
            Path::new(r"C:/Program Files/Mozilla Firefox/FIREFOX.EXE"),
            false
        ));
        assert!(windows_paths_match(
            Path::new(r"C:\Users\alice\AppData\Local\Programs\Opera\114.0.0.0\opera.exe"),
            Path::new(r"C:\Users\alice\AppData\Local\Programs\Opera\launcher.exe"),
            true
        ));
        assert!(!windows_paths_match(
            Path::new(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
            Path::new(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"),
            false
        ));
    }
}
