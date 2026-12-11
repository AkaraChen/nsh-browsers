//! Linux `.desktop` parsing, `xdg-mime` default HTTPS handler lookup, and launching.

use std::path::Path;

/// Parsed launch target extracted from a FreeDesktop `.desktop` `Exec=` line.
#[cfg_attr(not(all(target_os = "linux", not(target_env = "ohos"))), allow(dead_code))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum LinuxExecTarget {
    /// A direct executable command or absolute path.
    Binary(String),
    /// A Flatpak application invoked via `flatpak run <app-id>`.
    FlatpakApp(String),
    /// A Snap application invoked via `snap run <snap-name>`.
    SnapApp(String),
}

/// Extracts the launched browser target from tokenized `.desktop` `Exec=` arguments.
#[cfg_attr(not(all(target_os = "linux", not(target_env = "ohos"))), allow(dead_code))]
pub(crate) fn extract_exec_target(tokens: &[String]) -> Option<LinuxExecTarget> {
    let mut idx = 0;

    // Unwrap leading `env` and inline environment assignments (`KEY=VALUE`).
    while idx < tokens.len() {
        let token = &tokens[idx];
        let name = Path::new(token).file_name().and_then(|s| s.to_str()).unwrap_or(token);
        if name == "env" {
            idx += 1;
            while idx < tokens.len() {
                let arg = &tokens[idx];
                if arg == "--" {
                    idx += 1;
                    break;
                }
                if arg == "-u" || arg == "--unset" {
                    idx += 2;
                    continue;
                }
                if arg.starts_with('-') || is_env_assignment(arg) {
                    idx += 1;
                    continue;
                }
                break;
            }
            continue;
        }
        if is_env_assignment(token) {
            idx += 1;
            continue;
        }
        break;
    }

    let cmd = tokens.get(idx)?;
    let cmd_name = Path::new(cmd).file_name().and_then(|s| s.to_str()).unwrap_or(cmd);
    let rest = &tokens[idx + 1..];

    if cmd_name == "flatpak"
        && let Some(run_pos) = rest.iter().position(|t| t == "run")
    {
        for arg in &rest[run_pos + 1..] {
            if arg.starts_with('-') || arg.starts_with('@') {
                continue;
            }
            return Some(LinuxExecTarget::FlatpakApp(arg.clone()));
        }
    }

    if cmd_name == "snap"
        && let Some(run_pos) = rest.iter().position(|t| t == "run")
    {
        for arg in &rest[run_pos + 1..] {
            if arg.starts_with('-') {
                continue;
            }
            return Some(LinuxExecTarget::SnapApp(arg.clone()));
        }
    }

    Some(LinuxExecTarget::Binary(cmd.clone()))
}

#[cfg_attr(not(all(target_os = "linux", not(target_env = "ohos"))), allow(dead_code))]
fn is_env_assignment(token: &str) -> bool {
    let Some((key, _)) = token.split_once('=') else {
        return false;
    };
    !key.is_empty() && !key.contains('/') && !key.starts_with('-')
}

#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
mod imp {
    use std::io::ErrorKind;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    use browser_locations_core::BrowserLocation;
    use freedesktop_desktop_entry::DesktopEntry;

    use crate::BrowserError;

    use super::{LinuxExecTarget, extract_exec_target};

    #[derive(Clone, Debug)]
    pub(crate) enum DefaultLinuxTarget {
        Executable(PathBuf),
        SnapName(String),
    }

    pub(crate) fn extract_entry_target(entry: &DesktopEntry) -> Option<LinuxExecTarget> {
        if entry.hidden() {
            return None;
        }
        let tokens = entry.parse_exec().ok()?;
        extract_exec_target(&tokens)
    }

    pub(crate) fn default_https_target() -> Option<DefaultLinuxTarget> {
        let output = Command::new("xdg-mime")
            .args(["query", "default", "x-scheme-handler/https"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let desktop_id = String::from_utf8(output.stdout).ok()?.trim().to_owned();
        if desktop_id.is_empty() || !desktop_id.ends_with(".desktop") {
            return None;
        }

        let desktop_path = find_desktop_file(&desktop_id)?;
        let entry = DesktopEntry::from_path(&desktop_path, None::<&[&str]>).ok()?;
        let target = extract_entry_target(&entry)?;
        resolve_exec_target(target)
    }

    pub(crate) fn target_matches(default: &DefaultLinuxTarget, candidate: &Path) -> bool {
        if let Some(snap_name) = snap_app_name(candidate) {
            return match default {
                DefaultLinuxTarget::SnapName(default_snap) => default_snap == &snap_name,
                DefaultLinuxTarget::Executable(default_path) => {
                    snap_app_name(default_path).is_some_and(|n| n == snap_name)
                }
            };
        }

        match default {
            DefaultLinuxTarget::SnapName(_) => false,
            DefaultLinuxTarget::Executable(default_path) => {
                default_path == candidate || same_file::is_same_file(default_path, candidate).unwrap_or(false)
            }
        }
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

    fn resolve_exec_target(target: LinuxExecTarget) -> Option<DefaultLinuxTarget> {
        match target {
            LinuxExecTarget::SnapApp(name) => {
                let snap_bin = PathBuf::from("/snap/bin").join(&name);
                if snap_bin.exists() {
                    Some(DefaultLinuxTarget::SnapName(name))
                } else {
                    None
                }
            }
            LinuxExecTarget::FlatpakApp(app_id) => {
                for dir in flatpak_export_bin_dirs() {
                    let candidate = dir.join(&app_id);
                    if candidate.exists() {
                        return Some(DefaultLinuxTarget::Executable(candidate));
                    }
                }
                None
            }
            LinuxExecTarget::Binary(bin) => {
                let resolved = which::which(&bin).ok()?;
                if let Some(snap_name) = snap_app_name(&resolved) {
                    return Some(DefaultLinuxTarget::SnapName(snap_name));
                }
                Some(DefaultLinuxTarget::Executable(resolved))
            }
        }
    }

    fn snap_app_name(path: &Path) -> Option<String> {
        if path.starts_with("/snap/bin") {
            return path.file_name().map(|n| n.to_string_lossy().into_owned());
        }
        // `/snap/bin/<app>` symlinks to `/usr/bin/snap`; never collapse those via `same_file`.
        if let Ok(canon) = std::fs::canonicalize(path)
            && canon.file_name().and_then(|n| n.to_str()) == Some("snap")
            && path.file_name().and_then(|n| n.to_str()) != Some("snap")
        {
            return path.file_name().map(|n| n.to_string_lossy().into_owned());
        }
        None
    }

    fn find_desktop_file(desktop_id: &str) -> Option<PathBuf> {
        for dir in desktop_app_dirs() {
            let direct = dir.join(desktop_id);
            if direct.is_file() {
                return Some(direct);
            }
            if desktop_id.contains('-') {
                let nested = dir.join(desktop_id.replace('-', "/"));
                if nested.is_file() {
                    return Some(nested);
                }
            }
        }
        None
    }

    fn desktop_app_dirs() -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = freedesktop_desktop_entry::default_paths().collect();
        let mut extra = Vec::new();
        if let Some(data_home) = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        {
            extra.push(data_home.join("flatpak/exports/share/applications"));
        }
        extra.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
        extra.push(PathBuf::from("/var/lib/snapd/desktop/applications"));
        for dir in extra {
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
        dirs
    }

    fn flatpak_export_bin_dirs() -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Some(home) = std::env::var_os("HOME") {
            dirs.push(PathBuf::from(home).join(".local/share/flatpak/exports/bin"));
        }
        dirs.push(PathBuf::from("/var/lib/flatpak/exports/bin"));
        dirs
    }
}

#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
pub(crate) use imp::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn to_tokens(slice: &[&str]) -> Vec<String> {
        slice.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn unwraps_env_flatpak_and_snap_exec_tokens() {
        assert_eq!(
            extract_exec_target(&to_tokens(&["env", "MOZ_ENABLE_WAYLAND=1", "/usr/bin/firefox"])),
            Some(LinuxExecTarget::Binary("/usr/bin/firefox".to_owned()))
        );
        assert_eq!(
            extract_exec_target(&to_tokens(&[
                "/usr/bin/flatpak",
                "run",
                "--branch=stable",
                "--arch=x86_64",
                "--command=firefox",
                "org.mozilla.firefox",
            ])),
            Some(LinuxExecTarget::FlatpakApp("org.mozilla.firefox".to_owned()))
        );
        assert_eq!(
            extract_exec_target(&to_tokens(&[
                "env",
                "BAMF_DESKTOP_FILE_HINT=/var/lib/snapd/desktop/applications/firefox_firefox.desktop",
                "/usr/bin/snap",
                "run",
                "firefox",
            ])),
            Some(LinuxExecTarget::SnapApp("firefox".to_owned()))
        );
    }

    #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
    #[test]
    fn parses_desktop_entry_and_respects_hidden() {
        use freedesktop_desktop_entry::DesktopEntry;

        let desktop = r#"
[Desktop Entry]
Name=Google Chrome
Exec="/opt/google/chrome/google-chrome" %U
Type=Application

[Desktop Action new-window]
Exec=/opt/google/chrome/google-chrome --new-window
"#;
        let entry = DesktopEntry::from_str("google-chrome.desktop", desktop, None::<&[&str]>)
            .expect("desktop entry should parse");
        assert_eq!(
            extract_entry_target(&entry),
            Some(LinuxExecTarget::Binary("/opt/google/chrome/google-chrome".to_owned()))
        );

        let hidden_desktop = "[Desktop Entry]\nHidden=true\nExec=/usr/bin/firefox %u\n";
        let hidden_entry = DesktopEntry::from_str("firefox.desktop", hidden_desktop, None::<&[&str]>)
            .expect("hidden desktop entry should parse");
        assert_eq!(extract_entry_target(&hidden_entry), None);

        let snap_desktop = "[Desktop Entry]\nName=Firefox\nExec=env BAMF_DESKTOP_FILE_HINT=/var/lib/snapd/desktop/applications/firefox_firefox.desktop /usr/bin/snap run firefox %u\n";
        let snap_entry = DesktopEntry::from_str("firefox_firefox.desktop", snap_desktop, None::<&[&str]>)
            .expect("snap desktop entry should parse");
        assert_eq!(
            extract_entry_target(&snap_entry),
            Some(LinuxExecTarget::SnapApp("firefox".to_owned()))
        );
    }

    #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
    #[test]
    fn matches_executables_via_same_file_and_preserves_snap_isolation() {
        use std::os::unix::fs::symlink;

        let unique = format!("nsh-browsers-linux-test-{}", std::process::id());
        let dir = std::env::temp_dir().join(unique);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let real_bin = dir.join("browser-bin");
        std::fs::write(&real_bin, b"#!/bin/sh\n").unwrap();
        let link_bin = dir.join("browser-link");
        symlink(&real_bin, &link_bin).unwrap();

        let default_target = DefaultLinuxTarget::Executable(real_bin.clone());
        assert!(target_matches(&default_target, &link_bin));
        assert!(!target_matches(&default_target, Path::new("/snap/bin/firefox")));

        let snap_default = DefaultLinuxTarget::SnapName("firefox".to_owned());
        assert!(target_matches(&snap_default, Path::new("/snap/bin/firefox")));
        assert!(!target_matches(&snap_default, Path::new("/snap/bin/chromium")));
        assert!(!target_matches(&snap_default, &real_bin));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
