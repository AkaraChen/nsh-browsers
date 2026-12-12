//! Platform dispatch and cross-platform parsing/normalization helpers.

#[cfg(any(
    target_os = "macos",
    target_os = "windows",
    all(target_os = "linux", not(target_env = "ohos"))
))]
pub(crate) mod desktop;

#[cfg(any(test, all(target_os = "linux", not(target_env = "ohos"))))]
pub(crate) mod linux;
#[cfg(any(test, target_os = "macos"))]
pub(crate) mod macos;
pub(crate) mod unsupported;
#[cfg(target_os = "windows")]
pub(crate) mod windows;

#[cfg(any(
    target_os = "macos",
    target_os = "windows",
    all(target_os = "linux", not(target_env = "ohos"))
))]
use desktop as active;
#[cfg(not(any(
    target_os = "macos",
    target_os = "windows",
    all(target_os = "linux", not(target_env = "ohos"))
)))]
use unsupported as active;

use crate::{BrowserError, BrowserInfo};

pub(crate) fn list_browsers() -> Result<Vec<BrowserInfo>, BrowserError> {
    active::list_browsers()
}

pub(crate) fn open_url_with(url: &str, id: &str) -> Result<(), BrowserError> {
    active::open_url_with(url, id)
}
