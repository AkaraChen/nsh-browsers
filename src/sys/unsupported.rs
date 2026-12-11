//! Non-desktop fallback backend (`wasm32`, iOS, Android, OpenHarmony, other targets).

use crate::{BrowserInfo, OpenError};

/// Returns the standardized platform name reported in [`OpenError::Unsupported`].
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
        "ohos"
    } else {
        std::env::consts::OS
    }
}

/// Returns an empty list on non-desktop platforms.
#[cfg_attr(
    any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    ),
    allow(dead_code)
)]
pub(crate) fn list_browsers() -> Vec<BrowserInfo> {
    Vec::new()
}

/// Always fails with [`OpenError::Unsupported`] on non-desktop platforms.
#[cfg_attr(
    any(
        target_os = "macos",
        target_os = "windows",
        all(target_os = "linux", not(target_env = "ohos"))
    ),
    allow(dead_code)
)]
pub(crate) fn open_url_with(url: &str, id: &str) -> Result<(), OpenError> {
    crate::url_check::validate_url(url)?;
    let _ = id;
    Err(OpenError::Unsupported {
        platform: current_platform_name(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_backend_returns_empty_and_typed_error() {
        assert!(list_browsers().is_empty());
        assert_eq!(
            open_url_with("https://example.com", "chrome-stable"),
            Err(OpenError::Unsupported {
                platform: current_platform_name(),
            })
        );
        assert!(matches!(
            open_url_with("javascript:alert(1)", "chrome-stable"),
            Err(OpenError::InvalidUrl { .. })
        ));
    }
}
