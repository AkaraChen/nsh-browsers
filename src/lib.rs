//! # nsh-browsers
//!
//! Cross-platform installed browser enumeration and URL launching for
//! [Native Shell](https://nsh.dev) apps in Rust and TSX.
//!
//! Exposes exactly two entry points:
//!
//! - [`list_browsers`] (`listBrowsers()` in TSX): enumerates installed browsers
//!   as `{ id, name, channel, isDefault }` without leaking absolute executable paths.
//! - [`open_url_with`] (`openUrlWith(url, id)` in TSX): re-resolves `id` on every
//!   call and opens `url` in that browser (never silently falling back to the OS
//!   default browser).
//!
//! On non-desktop platforms (`wasm32`, iOS, Android, HarmonyOS), both
//! [`list_browsers`] and [`open_url_with`] return [`BrowserError::Unsupported`]
//! (`ERR_FEATURE_UNAVAILABLE_ON_PLATFORM` in JS) so apps can fall back to `openUrl`.

#![deny(missing_docs)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

use thiserror::Error;

#[cfg(any(
    test,
    target_os = "macos",
    target_os = "windows",
    all(target_os = "linux", not(target_env = "ohos"))
))]
mod catalog;
mod sys;
mod url_check;

#[cfg(feature = "nsh")]
pub mod nsh;

/// Registers the `nsh-browsers` module for Native Shell apps.
#[cfg(feature = "nsh")]
#[nsh_core::prelude::native_module("nsh-browsers")]
fn native(registry: &mut nsh_core::prelude::Registry) {
    registry.module::<nsh::Browsers>();
}

/// Metadata describing an installed desktop browser.
///
/// The executable path is intentionally omitted: callers persist only `id` and
/// let [`open_url_with`] resolve the current installation path on each call.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BrowserInfo {
    /// Stable browser identifier (e.g. `"chrome-stable"`, `"firefox-stable"`, `"zen-stable"`).
    pub id: String,
    /// Human-readable display name.
    pub name: String,
    /// Release channel name (e.g. `"stable"`, `"beta"`, `"default"`).
    pub channel: String,
    /// Whether this browser is the OS default HTTPS handler, or `None` if unknown/unreliable.
    pub is_default: Option<bool>,
}

/// Errors returned by [`list_browsers`] and [`open_url_with`].
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum BrowserError {
    /// The supplied browser `id` is not one of the known canonical browser identifiers.
    #[error("unknown browser id `{id}`")]
    UnknownId {
        /// The unrecognized browser identifier passed by the caller.
        id: String,
    },
    /// The browser (and any stable fallback channel of the same browser) is not installed.
    #[error("browser `{id}` is not installed on this machine")]
    NotInstalled {
        /// The requested browser identifier.
        id: String,
    },
    /// Enumerating or launching named browsers is unsupported on this platform.
    #[error("named browser enumeration and launching are unsupported on platform `{platform}`")]
    Unsupported {
        /// Standardized platform identifier (`"web"`, `"ios"`, `"android"`, `"harmonyos"`, etc.).
        platform: &'static str,
    },
    /// The supplied URL failed validation or uses a refused scheme.
    #[error("invalid URL: {reason}")]
    InvalidUrl {
        /// Human-readable reason the URL was rejected.
        reason: String,
    },
    /// The browser executable was found, but spawning or launching it failed.
    #[error("failed to launch browser `{id}`: {message}")]
    SpawnFailed {
        /// The browser identifier being launched.
        id: String,
        /// Underlying OS or launcher failure detail.
        message: String,
    },
}

/// Lists the web browsers currently installed on this machine.
///
/// Returns `Ok(vec![])` on desktop platforms when no supported browsers are installed,
/// and [`BrowserError::Unsupported`] on non-desktop platforms (`wasm32`, iOS, Android, HarmonyOS).
pub fn list_browsers() -> Result<Vec<BrowserInfo>, BrowserError> {
    sys::list_browsers()
}

/// Opens `url` in the browser identified by `id`.
///
/// Resolves the browser executable path freshly on every call (`locate_browser` for the
/// exact channel, falling back via `locate_any_stable` within the same browser family if
/// that channel was replaced). Never silently falls back to the system default browser.
pub fn open_url_with(url: &str, id: &str) -> Result<(), BrowserError> {
    sys::open_url_with(url, id)
}
