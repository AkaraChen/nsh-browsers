//! Non-desktop fallback backend (`wasm32`, iOS, Android, HarmonyOS, other targets).

use crate::{BrowserError, BrowserInfo};

/// Returns the standardized platform name reported in [`BrowserError::Unsupported`].
#[cfg_attr(
    any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    ),
    allow(dead_code)
)]
pub(crate) const fn current_platform_name() -> &'static str {
    if cfg!(target_arch = "wasm32") {
        "web"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_env = "ohos") {
        "harmonyos"
    } else {
        std::env::consts::OS
    }
}

/// Always fails with [`BrowserError::Unsupported`] on non-desktop platforms.
#[cfg_attr(
    any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    ),
    allow(dead_code)
)]
pub(crate) fn list_browsers() -> Result<Vec<BrowserInfo>, BrowserError> {
    Err(BrowserError::Unsupported {
        platform: current_platform_name(),
    })
}

/// Always fails with [`BrowserError::Unsupported`] on non-desktop platforms.
#[cfg_attr(
    any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    ),
    allow(dead_code)
)]
pub(crate) fn open_url_with(url: &str, id: &str) -> Result<(), BrowserError> {
    crate::url_check::validate_url(url)?;
    let _ = id;
    Err(BrowserError::Unsupported {
        platform: current_platform_name(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_backend_returns_typed_errors() {
        assert_eq!(
            list_browsers(),
            Err(BrowserError::Unsupported {
                platform: current_platform_name(),
            })
        );
        assert_eq!(
            open_url_with("https://example.com", "chrome-stable"),
            Err(BrowserError::Unsupported {
                platform: current_platform_name(),
            })
        );
        assert!(matches!(
            open_url_with("javascript:alert(1)", "chrome-stable"),
            Err(BrowserError::InvalidUrl { .. })
        ));
    }
}
