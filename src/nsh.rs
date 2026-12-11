//! Native Shell bindings (feature `nsh`).
//!
//! Exposes `import { listBrowsers, openUrlWith } from "nsh-browsers"` to TSX apps.
//!
//! # Capability model
//!
//! - `listBrowsers()` requires no capability because it never exposes executable
//!   filesystem paths, only `{ id, name, channel, isDefault }`.
//! - `openUrlWith(url, id)` validates `url` with [`nsh_core::open_url::check_url`]
//!   and checks `capabilities.openUrl` (`ERR_ACCESS_DENIED` with
//!   `permission: "openUrl"` when omitted or not granting the URL's scheme).

use nsh_core::prelude::*;

use crate::OpenError;

/// JS error code returned when `openUrlWith` receives an unrecognized browser ID.
pub const ERR_UNKNOWN_ID: &str = "ERR_NSH_BROWSERS_UNKNOWN_ID";
/// JS error code returned when the target browser (and any fallback channel) is not installed.
pub const ERR_NOT_INSTALLED: &str = "ERR_NSH_BROWSERS_NOT_INSTALLED";
/// JS error code returned when `openUrlWith` receives a malformed or disallowed URL.
pub const ERR_INVALID_URL: &str = "ERR_NSH_BROWSERS_INVALID_URL";
/// JS error code returned when launching the resolved browser executable fails.
pub const ERR_SPAWN_FAILED: &str = "ERR_NSH_BROWSERS_SPAWN_FAILED";

/// Metadata for one installed browser returned by [`listBrowsers`].
///
/// Executable paths are intentionally omitted so callers persist only `id` and
/// re-resolve the installation path on every [`openUrlWith`] call.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct BrowserInfo {
    /// Stable browser identifier (for example, `"chrome-stable"`, `"firefox-stable"`, `"zen-stable"`).
    pub id: String,
    /// Human-readable display name for UI pickers.
    pub name: String,
    /// Release channel identifier (`"stable"`, `"beta"`, `"dev"`, `"canary"`, `"nightly"`, `"esr"`, `"developer-edition"`, `"snapshot"`, `"twilight"`, or `"default"`).
    pub channel: String,
    /// Whether this browser is the OS default HTTPS handler, or `null` if the OS cannot report it reliably.
    pub is_default: Option<bool>,
}

impl From<crate::BrowserInfo> for BrowserInfo {
    fn from(info: crate::BrowserInfo) -> Self {
        Self {
            id: info.id,
            name: info.name,
            channel: info.channel,
            is_default: info.is_default,
        }
    }
}

impl From<OpenError> for JsError {
    fn from(err: OpenError) -> Self {
        let message = err.to_string();
        match err {
            OpenError::UnknownId { id } => JsError::Error(message).with_code(ERR_UNKNOWN_ID).with("browserId", id),
            OpenError::NotInstalled { id } => JsError::Error(message)
                .with_code(ERR_NOT_INSTALLED)
                .with("browserId", id),
            OpenError::Unsupported { platform } => JsError::Error(message)
                .with_code(nsh_core::element::codes::UNAVAILABLE)
                .with("platform", platform),
            OpenError::InvalidUrl { .. } => JsError::Type(message).with_code(ERR_INVALID_URL),
            OpenError::SpawnFailed { id, .. } => JsError::Error(message)
                .with_code(ERR_SPAWN_FAILED)
                .with("browserId", id),
        }
    }
}

/// Installed browser discovery and targeted URL launching for Native Shell apps.
#[module]
pub struct Browsers;

#[module(flat)]
impl Browsers {
    /// Lists the installed web browsers on this machine, or `[]` on non-desktop platforms.
    pub fn list_browsers() -> Vec<BrowserInfo> {
        crate::list_browsers().into_iter().map(BrowserInfo::from).collect()
    }

    /// Opens `url` in the installed browser identified by `id` (requires `capabilities.openUrl`).
    pub fn open_url_with(url: String, id: String, sys: System) -> Result<(), JsError> {
        nsh_core::open_url::check_url(&url).map_err(|msg| JsError::Type(msg).with_code(ERR_INVALID_URL))?;
        if !sys.access.allows_open_url(&url) {
            return Err(nsh_core::open_url::not_granted(&url));
        }
        crate::open_url_with(&url, &id).map_err(JsError::from)
    }
}
