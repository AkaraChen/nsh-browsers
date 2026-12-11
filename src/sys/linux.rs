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

/// Extracts the `[Desktop Entry]` `Exec=` command string if the entry is active.
#[cfg_attr(not(all(target_os = "linux", not(target_env = "ohos"))), allow(dead_code))]
pub(crate) fn parse_desktop_exec(contents: &str) -> Option<String> {
    let mut in_desktop_entry = false;
    let mut hidden = false;
    let mut exec: Option<String> = None;

    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            match key.trim() {
                "Hidden" => hidden = value.trim().eq_ignore_ascii_case("true"),
                "Exec" if exec.is_none() => {
                    let trimmed = value.trim();
                    if !trimmed.is_empty() {
                        exec = Some(trimmed.to_owned());
                    }
                }
                _ => {}
            }
        }
    }

    if hidden { None } else { exec }
}

/// Splits a `.desktop` `Exec=` string into unquoted arguments.
#[cfg_attr(not(all(target_os = "linux", not(target_env = "ohos"))), allow(dead_code))]
pub(crate) fn split_desktop_exec_tokens(exec: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    let mut chars = exec.chars().peekable();

    while let Some(ch) = chars.next() {
        match quote {
            Some(q) => {
                if ch == '\\' && q == '"' {
                    if let Some(escaped) = chars.next() {
                        current.push(escaped);
                    }
                } else if ch == q {
                    quote = None;
                } else {
                    current.push(ch);
                }
            }
            None => {
                if ch.is_ascii_whitespace() {
                    if in_token {
                        tokens.push(std::mem::take(&mut current));
                        in_token = false;
                    }
                } else if ch == '"' || ch == '\'' {
                    quote = Some(ch);
                    in_token = true;
                } else if ch == '\\' {
                    in_token = true;
                    if let Some(escaped) = chars.next() {
                        current.push(escaped);
                    }
                } else {
                    in_token = true;
                    current.push(ch);
                }
            }
        }
    }
    if in_token {
        tokens.push(current);
    }
    tokens
}

/// Extracts the launched browser target from a `.desktop` `Exec=` command.
#[cfg_attr(not(all(target_os = "linux", not(target_env = "ohos"))), allow(dead_code))]
pub(crate) fn extract_exec_target(exec: &str) -> Option<LinuxExecTarget> {
    let tokens = split_desktop_exec_tokens(exec);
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
            if is_desktop_field_code(arg) || arg.starts_with('-') || arg.starts_with('@') {
                continue;
            }
            return Some(LinuxExecTarget::FlatpakApp(arg.clone()));
        }
    }

    if cmd_name == "snap"
        && let Some(run_pos) = rest.iter().position(|t| t == "run")
    {
        for arg in &rest[run_pos + 1..] {
            if is_desktop_field_code(arg) || arg.starts_with('-') {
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

#[cfg_attr(not(all(target_os = "linux", not(target_env = "ohos"))), allow(dead_code))]
fn is_desktop_field_code(arg: &str) -> bool {
    matches!(arg, "%u" | "%U" | "%f" | "%F" | "%i" | "%c" | "%k" | "%%")
}

#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
mod imp {
    use std::io::ErrorKind;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    use browser_locations_core::BrowserLocation;

    use crate::BrowserError;

    use super::{LinuxExecTarget, extract_exec_target, parse_desktop_exec};

    #[derive(Clone, Debug)]
    pub(crate) enum DefaultLinuxTarget {
        Executable { raw: PathBuf, canonical: PathBuf },
        SnapName(String),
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
        let contents = std::fs::read_to_string(desktop_path).ok()?;
        let exec = parse_desktop_exec(&contents)?;
        resolve_exec_target(&exec)
    }

    pub(crate) fn target_matches(default: &DefaultLinuxTarget, candidate: &Path) -> bool {
        if let Some(snap_name) = snap_app_name(candidate) {
            return match default {
                DefaultLinuxTarget::SnapName(default_snap) => default_snap == &snap_name,
                DefaultLinuxTarget::Executable { raw, .. } => snap_app_name(raw).is_some_and(|n| n == snap_name),
            };
        }

        match default {
            DefaultLinuxTarget::SnapName(_) => false,
            DefaultLinuxTarget::Executable { raw, canonical } => {
                if candidate == raw {
                    return true;
                }
                match std::fs::canonicalize(candidate) {
                    Ok(candidate_canonical) => &candidate_canonical == canonical,
                    Err(_) => false,
                }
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

    fn resolve_exec_target(exec: &str) -> Option<DefaultLinuxTarget> {
        match extract_exec_target(exec)? {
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
                        let canonical = std::fs::canonicalize(&candidate).unwrap_or_else(|_| candidate.clone());
                        return Some(DefaultLinuxTarget::Executable {
                            raw: candidate,
                            canonical,
                        });
                    }
                }
                None
            }
            LinuxExecTarget::Binary(bin) => {
                let raw = resolve_binary_path(&bin)?;
                if let Some(snap_name) = snap_app_name(&raw) {
                    return Some(DefaultLinuxTarget::SnapName(snap_name));
                }
                let canonical = std::fs::canonicalize(&raw).ok()?;
                Some(DefaultLinuxTarget::Executable { raw, canonical })
            }
        }
    }

    fn snap_app_name(path: &Path) -> Option<String> {
        if path.starts_with("/snap/bin") {
            return path.file_name().map(|n| n.to_string_lossy().into_owned());
        }
        // `/snap/bin/<app>` symlinks to `/usr/bin/snap`; never collapse those by canonicalize.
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
        let mut dirs = Vec::new();
        let data_home = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
        if let Some(home_data) = data_home {
            dirs.push(home_data.join("applications"));
            dirs.push(home_data.join("flatpak/exports/share/applications"));
        }

        if let Some(data_dirs) = std::env::var_os("XDG_DATA_DIRS") {
            for entry in std::env::split_paths(&data_dirs) {
                dirs.push(entry.join("applications"));
            }
        } else {
            dirs.push(PathBuf::from("/usr/local/share/applications"));
            dirs.push(PathBuf::from("/usr/share/applications"));
        }
        dirs.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
        dirs.push(PathBuf::from("/var/lib/snapd/desktop/applications"));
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

    fn resolve_binary_path(bin: &str) -> Option<PathBuf> {
        let path = Path::new(bin);
        if bin.contains('/') {
            return path.is_file().then(|| path.to_path_buf());
        }
        let path_env = std::env::var_os("PATH")?;
        for dir in std::env::split_paths(&path_env) {
            let candidate = dir.join(bin);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }
}

#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
pub(crate) use imp::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_desktop_exec_from_desktop_entry_section_only() {
        let desktop = r#"
[Desktop Entry]
Name=Google Chrome
Exec="/opt/google/chrome/google-chrome" %U
Type=Application

[Desktop Action new-window]
Exec=/opt/google/chrome/google-chrome --new-window
"#;
        let exec = parse_desktop_exec(desktop).expect("Exec should be found");
        assert_eq!(exec, r#""/opt/google/chrome/google-chrome" %U"#);
        assert_eq!(
            extract_exec_target(&exec),
            Some(LinuxExecTarget::Binary("/opt/google/chrome/google-chrome".to_owned()))
        );
    }

    #[test]
    fn ignores_hidden_desktop_entry() {
        let desktop = "[Desktop Entry]\nHidden=true\nExec=/usr/bin/firefox %u\n";
        assert_eq!(parse_desktop_exec(desktop), None);
    }

    #[test]
    fn unwraps_env_flatpak_and_snap_exec_lines() {
        assert_eq!(
            extract_exec_target("env MOZ_ENABLE_WAYLAND=1 /usr/bin/firefox %u"),
            Some(LinuxExecTarget::Binary("/usr/bin/firefox".to_owned()))
        );
        assert_eq!(
            extract_exec_target(
                "/usr/bin/flatpak run --branch=stable --arch=x86_64 --command=firefox org.mozilla.firefox %u"
            ),
            Some(LinuxExecTarget::FlatpakApp("org.mozilla.firefox".to_owned()))
        );
        assert_eq!(
            extract_exec_target(
                "env BAMF_DESKTOP_FILE_HINT=/var/lib/snapd/desktop/applications/firefox_firefox.desktop /usr/bin/snap run firefox %u"
            ),
            Some(LinuxExecTarget::SnapApp("firefox".to_owned()))
        );
    }
}
