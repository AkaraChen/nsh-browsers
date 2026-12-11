//! macOS browser bundle helpers, default HTTPS handler lookup, and launching.

use std::path::{Path, PathBuf};

/// Extracts the enclosing `.app` bundle path from an executable path inside a macOS bundle.
///
/// For example, `/Applications/Google Chrome.app/Contents/MacOS/Google Chrome`
/// yields `Some("/Applications/Google Chrome.app")`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn extract_app_bundle(path: &Path) -> Option<PathBuf> {
    let mut current = PathBuf::new();
    for component in path.components() {
        current.push(component.as_os_str());
        let name = component.as_os_str().to_string_lossy();
        if name.len() > 4 && name.to_ascii_lowercase().ends_with(".app") {
            return Some(current);
        }
    }
    None
}

#[cfg(target_os = "macos")]
mod imp {
    use std::io::ErrorKind;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    use browser_locations_core::{BrowserLocation, ProbeSource, ReleaseChannel};
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSString, NSURL};

    use crate::BrowserError;
    use crate::catalog::BrowserKind;

    use super::extract_app_bundle;

    const SAFARI_BUNDLE_ID: &str = "com.apple.Safari";

    pub(crate) fn safari_installed() -> bool {
        webbrowser::Browser::Safari.exists()
    }

    pub(crate) fn open_safari(id: &str, url: &str) -> Result<(), BrowserError> {
        if !safari_installed() {
            return Err(BrowserError::NotInstalled { id: id.to_owned() });
        }
        open_via_webbrowser(id, webbrowser::Browser::Safari, url)
    }

    pub(crate) fn default_https_bundle() -> Option<PathBuf> {
        let workspace = NSWorkspace::sharedWorkspace();
        let probe = NSString::from_str("https://example.com");
        let probe_url = NSURL::URLWithString(&probe)?;
        let app_url = workspace.URLForApplicationToOpenURL(&probe_url)?;
        let path = app_url.path()?;
        Some(PathBuf::from(path.to_string()))
    }

    pub(crate) fn safari_app_bundle() -> Option<PathBuf> {
        if !safari_installed() {
            return None;
        }
        let workspace = NSWorkspace::sharedWorkspace();
        let bundle_id = NSString::from_str(SAFARI_BUNDLE_ID);
        let app_url = workspace.URLForApplicationWithBundleIdentifier(&bundle_id)?;
        let path = app_url.path()?;
        Some(PathBuf::from(path.to_string()))
    }

    pub(crate) fn bundle_matches(default_bundle: &Path, candidate_path: &Path) -> bool {
        let candidate_bundle = extract_app_bundle(candidate_path).unwrap_or_else(|| candidate_path.to_path_buf());
        match (
            std::fs::canonicalize(default_bundle),
            std::fs::canonicalize(&candidate_bundle),
        ) {
            (Ok(a), Ok(b)) => a == b,
            _ => default_bundle
                .to_string_lossy()
                .eq_ignore_ascii_case(&candidate_bundle.to_string_lossy()),
        }
    }

    pub(crate) fn open_location(
        id: &str,
        browser: BrowserKind,
        location: &BrowserLocation,
        url: &str,
    ) -> Result<(), BrowserError> {
        if let Some(wb_browser) = webbrowser_variant(browser, location) {
            return open_via_webbrowser(id, wb_browser, url);
        }

        if let Some(bundle) = extract_app_bundle(&location.path) {
            let output = Command::new("/usr/bin/open")
                .arg("-a")
                .arg(&bundle)
                .arg(url)
                .stdin(Stdio::null())
                .output()
                .map_err(|err| map_io_error(id, err))?;

            if output.status.success() {
                return Ok(());
            }

            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            let message = if stderr.is_empty() {
                format!("`open -a {}` exited with status {}", bundle.display(), output.status)
            } else {
                stderr
            };
            return Err(BrowserError::SpawnFailed {
                id: id.to_owned(),
                message,
            });
        }

        Command::new(&location.path)
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|err| map_io_error(id, err))
    }

    fn webbrowser_variant(browser: BrowserKind, location: &BrowserLocation) -> Option<webbrowser::Browser> {
        if location.source == ProbeSource::Override || location.channel != ReleaseChannel::Stable {
            return None;
        }
        match browser {
            BrowserKind::Chrome => Some(webbrowser::Browser::Chrome),
            BrowserKind::Firefox => Some(webbrowser::Browser::Firefox),
            BrowserKind::Opera => Some(webbrowser::Browser::Opera),
            _ => None,
        }
    }

    fn open_via_webbrowser(id: &str, browser: webbrowser::Browser, url: &str) -> Result<(), BrowserError> {
        webbrowser::open_browser(browser, url).map_err(|err| map_io_error(id, err))
    }

    fn map_io_error(id: &str, err: std::io::Error) -> BrowserError {
        if err.kind() == ErrorKind::NotFound {
            BrowserError::NotInstalled { id: id.to_owned() }
        } else {
            BrowserError::SpawnFailed {
                id: id.to_owned(),
                message: err.to_string(),
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) use imp::*;

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn extracts_macos_app_bundle_from_inner_executable() {
        assert_eq!(
            extract_app_bundle(Path::new(
                "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
            )),
            Some(PathBuf::from("/Applications/Google Chrome.app"))
        );
        assert_eq!(
            extract_app_bundle(Path::new("/Applications/Arc.app/Contents/MacOS/Arc")),
            Some(PathBuf::from("/Applications/Arc.app"))
        );
        assert_eq!(
            extract_app_bundle(Path::new("/Applications/Safari.app")),
            Some(PathBuf::from("/Applications/Safari.app"))
        );
        assert_eq!(extract_app_bundle(Path::new("/usr/bin/firefox")), None);
        assert_eq!(extract_app_bundle(Path::new("/Applications/.app")), None);
    }
}
