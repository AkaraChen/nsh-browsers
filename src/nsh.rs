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

use std::ops::Deref;

use nsh_core::element::{JsHost, JsIn, JsOwned, JsValue, PropError, TsTypes};
use nsh_core::prelude::*;

use crate::BrowserError;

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

/// Transparent list wrapper returned by [`Browsers::list_browsers`] so generated
/// `nsh-browsers.d.ts` declarations also export [`BrowserErrorCode`] and [`BrowserError`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserList(pub Vec<BrowserInfo>);

impl Deref for BrowserList {
    type Target = [BrowserInfo];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl JsValue for BrowserList {
    fn ts_type(types: &mut TsTypes) -> String {
        types.declare("BrowserErrorCode", |_| {
            concat!(
                "/** Machine-readable error codes thrown by `listBrowsers` and `openUrlWith`. */\n",
                "export type BrowserErrorCode =\n",
                "  | \"ERR_NSH_BROWSERS_UNKNOWN_ID\"\n",
                "  | \"ERR_NSH_BROWSERS_NOT_INSTALLED\"\n",
                "  | \"ERR_NSH_BROWSERS_INVALID_URL\"\n",
                "  | \"ERR_NSH_BROWSERS_SPAWN_FAILED\"\n",
                "  | \"ERR_FEATURE_UNAVAILABLE_ON_PLATFORM\"\n",
                "  | \"ERR_ACCESS_DENIED\";",
            )
            .to_owned()
        });
        types.declare("BrowserError", |_| {
            concat!(
                "/** Structured error thrown by `listBrowsers` and `openUrlWith`. */\n",
                "export type BrowserError = Error & (\n",
                "  | { code: \"ERR_NSH_BROWSERS_UNKNOWN_ID\"; browserId: string }\n",
                "  | { code: \"ERR_NSH_BROWSERS_NOT_INSTALLED\"; browserId: string }\n",
                "  | { code: \"ERR_NSH_BROWSERS_INVALID_URL\" }\n",
                "  | { code: \"ERR_NSH_BROWSERS_SPAWN_FAILED\"; browserId: string }\n",
                "  | { code: \"ERR_FEATURE_UNAVAILABLE_ON_PLATFORM\"; platform: string }\n",
                "  | { code: \"ERR_ACCESS_DENIED\"; permission: string; resource: string }\n",
                ");",
            )
            .to_owned()
        });
        Vec::<BrowserInfo>::ts_type(types)
    }

    fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
        Vec::<BrowserInfo>::from_js(value).map(Self)
    }

    fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
        self.0.to_js(host)
    }
}

impl From<BrowserError> for JsError {
    fn from(err: BrowserError) -> Self {
        let message = err.to_string();
        match err {
            BrowserError::UnknownId { id } => JsError::Error(message).with_code(ERR_UNKNOWN_ID).with("browserId", id),
            BrowserError::NotInstalled { id } => JsError::Error(message)
                .with_code(ERR_NOT_INSTALLED)
                .with("browserId", id),
            BrowserError::Unsupported { platform } => JsError::Error(message)
                .with_code(nsh_core::element::codes::UNAVAILABLE)
                .with("platform", platform),
            BrowserError::InvalidUrl { .. } => JsError::Type(message).with_code(ERR_INVALID_URL),
            BrowserError::SpawnFailed { id, .. } => JsError::Error(message)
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
    /// Lists the installed web browsers on desktop platforms; throws `ERR_FEATURE_UNAVAILABLE_ON_PLATFORM` on non-desktop platforms.
    pub fn list_browsers() -> Result<BrowserList, JsError> {
        crate::list_browsers()
            .map(|browsers| BrowserList(browsers.into_iter().map(BrowserInfo::from).collect()))
            .map_err(JsError::from)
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
