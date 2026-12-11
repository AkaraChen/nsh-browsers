//! Desktop browser discovery and launching shared across macOS, Windows, and Linux.

use browser_locations_core::{
    Browser as CoreBrowser, BrowserLocation, LocateError, ReleaseChannel, discover_installed, locate_any_stable,
    locate_browser,
};

use crate::catalog::{BrowserKind, BrowserSpec, ChannelKind, find_spec, parse_browser_id};
use crate::{BrowserError, BrowserInfo};

#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
use super::linux as os;
#[cfg(target_os = "macos")]
use super::macos as os;
#[cfg(target_os = "windows")]
use super::windows as os;

pub(crate) fn list_browsers() -> Result<Vec<BrowserInfo>, BrowserError> {
    #[cfg(target_os = "macos")]
    let default_target = os::default_https_bundle();
    #[cfg(target_os = "windows")]
    let default_target = os::default_https_exe();
    #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
    let default_target = os::default_https_target();

    let mut browsers = Vec::new();
    for location in discover_installed() {
        let Some(spec) = spec_from_location(&location) else {
            continue;
        };
        let is_default = default_target.as_ref().map(|default| {
            #[cfg(target_os = "macos")]
            {
                os::bundle_matches(default, &location.path)
            }
            #[cfg(target_os = "windows")]
            {
                os::exe_matches(default, &location.path, spec.browser)
            }
            #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
            {
                os::target_matches(default, &location.path)
            }
        });
        browsers.push(BrowserInfo {
            id: spec.id.to_owned(),
            name: spec.display_name.to_owned(),
            channel: spec.channel.as_str().to_owned(),
            is_default,
        });
    }

    #[cfg(target_os = "macos")]
    if let Some(safari_bundle) = os::safari_app_bundle() {
        let is_default = default_target
            .as_ref()
            .map(|default| os::bundle_matches(default, &safari_bundle));
        browsers.push(BrowserInfo {
            id: "safari-stable".to_owned(),
            name: "Safari".to_owned(),
            channel: "stable".to_owned(),
            is_default,
        });
    }

    browsers.sort_by(|a, b| a.id.cmp(&b.id));
    browsers.dedup_by(|a, b| a.id == b.id);
    Ok(browsers)
}

pub(crate) fn open_url_with(url: &str, id: &str) -> Result<(), BrowserError> {
    crate::url_check::validate_url(url)?;

    let spec = parse_browser_id(id).ok_or_else(|| BrowserError::UnknownId { id: id.to_owned() })?;

    if spec.browser == BrowserKind::Safari {
        #[cfg(target_os = "macos")]
        {
            return os::open_safari(spec.id, url);
        }
        #[cfg(not(target_os = "macos"))]
        {
            return Err(BrowserError::NotInstalled { id: spec.id.to_owned() });
        }
    }

    let (core_browser, core_channel) = to_core_browser_and_channel(spec)?;
    let location = resolve_browser_location(spec.id, core_browser, core_channel, locate_browser, locate_any_stable)?;

    #[cfg(target_os = "macos")]
    {
        os::open_location(spec.id, spec.browser, &location, url)
    }
    #[cfg(not(target_os = "macos"))]
    {
        os::open_location(spec.id, &location, url)
    }
}

/// Resolves a browser executable on demand, falling back within the same browser family
/// via `locate_any_stable` when the saved channel is no longer installed.
pub(crate) fn resolve_browser_location<FExact, FStable>(
    id: &str,
    browser: CoreBrowser,
    channel: ReleaseChannel,
    locate_exact: FExact,
    locate_stable: FStable,
) -> Result<BrowserLocation, BrowserError>
where
    FExact: FnOnce(CoreBrowser, ReleaseChannel) -> Result<BrowserLocation, LocateError>,
    FStable: FnOnce(CoreBrowser) -> Result<BrowserLocation, LocateError>,
{
    if let Ok(location) = locate_exact(browser, channel) {
        return Ok(location);
    }
    if let Ok(location) = locate_stable(browser) {
        return Ok(location);
    }
    Err(BrowserError::NotInstalled { id: id.to_owned() })
}

fn spec_from_location(location: &BrowserLocation) -> Option<&'static BrowserSpec> {
    let browser = match location.browser {
        CoreBrowser::Arc => BrowserKind::Arc,
        CoreBrowser::Brave => BrowserKind::Brave,
        CoreBrowser::Chrome => BrowserKind::Chrome,
        CoreBrowser::Chromium => BrowserKind::Chromium,
        CoreBrowser::Edge => BrowserKind::Edge,
        CoreBrowser::Firefox => BrowserKind::Firefox,
        CoreBrowser::Floorp => BrowserKind::Floorp,
        CoreBrowser::Helium => BrowserKind::Helium,
        CoreBrowser::LibreWolf => BrowserKind::LibreWolf,
        CoreBrowser::Opera => BrowserKind::Opera,
        CoreBrowser::Vivaldi => BrowserKind::Vivaldi,
        CoreBrowser::Zen => BrowserKind::Zen,
    };
    let channel = match location.channel {
        ReleaseChannel::Default => ChannelKind::Default,
        ReleaseChannel::Stable => ChannelKind::Stable,
        ReleaseChannel::Beta => ChannelKind::Beta,
        ReleaseChannel::Dev => ChannelKind::Dev,
        ReleaseChannel::Canary => ChannelKind::Canary,
        ReleaseChannel::Nightly => ChannelKind::Nightly,
        ReleaseChannel::Esr => ChannelKind::Esr,
        ReleaseChannel::DeveloperEdition => ChannelKind::DeveloperEdition,
        ReleaseChannel::Snapshot => ChannelKind::Snapshot,
        ReleaseChannel::Twilight => ChannelKind::Twilight,
    };
    find_spec(browser, channel)
}

fn to_core_browser_and_channel(spec: &BrowserSpec) -> Result<(CoreBrowser, ReleaseChannel), BrowserError> {
    let browser = match spec.browser {
        BrowserKind::Arc => CoreBrowser::Arc,
        BrowserKind::Brave => CoreBrowser::Brave,
        BrowserKind::Chrome => CoreBrowser::Chrome,
        BrowserKind::Chromium => CoreBrowser::Chromium,
        BrowserKind::Edge => CoreBrowser::Edge,
        BrowserKind::Firefox => CoreBrowser::Firefox,
        BrowserKind::Floorp => CoreBrowser::Floorp,
        BrowserKind::Helium => CoreBrowser::Helium,
        BrowserKind::LibreWolf => CoreBrowser::LibreWolf,
        BrowserKind::Opera => CoreBrowser::Opera,
        BrowserKind::Vivaldi => CoreBrowser::Vivaldi,
        BrowserKind::Zen => CoreBrowser::Zen,
        BrowserKind::Safari => {
            return Err(BrowserError::NotInstalled { id: spec.id.to_owned() });
        }
    };
    let channel = match spec.channel {
        ChannelKind::Default => ReleaseChannel::Default,
        ChannelKind::Stable => ReleaseChannel::Stable,
        ChannelKind::Beta => ReleaseChannel::Beta,
        ChannelKind::Dev => ReleaseChannel::Dev,
        ChannelKind::Canary => ReleaseChannel::Canary,
        ChannelKind::Nightly => ReleaseChannel::Nightly,
        ChannelKind::Esr => ReleaseChannel::Esr,
        ChannelKind::DeveloperEdition => ReleaseChannel::DeveloperEdition,
        ChannelKind::Snapshot => ReleaseChannel::Snapshot,
        ChannelKind::Twilight => ReleaseChannel::Twilight,
    };
    Ok((browser, channel))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use browser_locations_core::{Platform, ProbeSource};

    use super::*;
    use crate::catalog::CATALOG;

    #[test]
    fn every_non_safari_catalog_entry_maps_roundtrip() {
        for spec in CATALOG {
            if spec.browser == BrowserKind::Safari {
                continue;
            }
            let (core_browser, core_channel) = to_core_browser_and_channel(spec).unwrap();
            let loc = BrowserLocation {
                browser: core_browser,
                channel: core_channel,
                path: PathBuf::from("/tmp/dummy"),
                platform: Platform::current(),
                source: ProbeSource::Override,
            };
            assert_eq!(spec_from_location(&loc), Some(spec));
        }
    }

    #[test]
    fn resolve_falls_back_to_same_browser_stable_on_channel_change() {
        let stable_loc = BrowserLocation {
            browser: CoreBrowser::Chrome,
            channel: ReleaseChannel::Stable,
            path: PathBuf::from("/usr/bin/google-chrome"),
            platform: Platform::Linux,
            source: ProbeSource::KnownLocation,
        };
        let resolved = resolve_browser_location(
            "chrome-beta",
            CoreBrowser::Chrome,
            ReleaseChannel::Beta,
            |browser, channel| {
                Err(LocateError::NotFound {
                    browser,
                    channel,
                    platform: Platform::Linux,
                })
            },
            |_| Ok(stable_loc.clone()),
        )
        .expect("saved beta id should resolve to stable when beta is removed");
        assert_eq!(resolved, stable_loc);
    }

    #[test]
    fn resolve_returns_not_installed_when_no_variant_exists() {
        let err = resolve_browser_location(
            "chrome-beta",
            CoreBrowser::Chrome,
            ReleaseChannel::Beta,
            |browser, channel| {
                Err(LocateError::NotFound {
                    browser,
                    channel,
                    platform: Platform::Linux,
                })
            },
            |browser| {
                Err(LocateError::NoInstalledVariant {
                    browser,
                    strategy: "stable",
                    platform: Platform::Linux,
                })
            },
        )
        .expect_err("must not fall back across browsers or to OS default");
        assert_eq!(
            err,
            BrowserError::NotInstalled {
                id: "chrome-beta".to_owned()
            }
        );
    }
}
