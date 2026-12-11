//! Canonical browser identifiers, release channels, and display names.

/// Known browser families recognized across desktop platforms.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub(crate) enum BrowserKind {
    Arc,
    Brave,
    Chrome,
    Chromium,
    Edge,
    Firefox,
    Floorp,
    Helium,
    LibreWolf,
    Opera,
    Safari,
    Vivaldi,
    Zen,
}

/// Known release channels exposed by `nsh-browsers`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub(crate) enum ChannelKind {
    Default,
    Stable,
    Beta,
    Dev,
    Canary,
    Nightly,
    Esr,
    DeveloperEdition,
    Snapshot,
    Twilight,
}

impl ChannelKind {
    /// Returns the lowercase wire name for this release channel.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Stable => "stable",
            Self::Beta => "beta",
            Self::Dev => "dev",
            Self::Canary => "canary",
            Self::Nightly => "nightly",
            Self::Esr => "esr",
            Self::DeveloperEdition => "developer-edition",
            Self::Snapshot => "snapshot",
            Self::Twilight => "twilight",
        }
    }
}

/// Static specification for one `(browser, channel)` identifier.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BrowserSpec {
    pub(crate) id: &'static str,
    pub(crate) browser: BrowserKind,
    pub(crate) channel: ChannelKind,
    pub(crate) display_name: &'static str,
}

/// All 29 canonical browser identifiers supported by `nsh-browsers`, sorted by `id`.
pub(crate) const CATALOG: &[BrowserSpec] = &[
    BrowserSpec {
        id: "arc-default",
        browser: BrowserKind::Arc,
        channel: ChannelKind::Default,
        display_name: "Arc",
    },
    BrowserSpec {
        id: "brave-beta",
        browser: BrowserKind::Brave,
        channel: ChannelKind::Beta,
        display_name: "Brave Beta",
    },
    BrowserSpec {
        id: "brave-nightly",
        browser: BrowserKind::Brave,
        channel: ChannelKind::Nightly,
        display_name: "Brave Nightly",
    },
    BrowserSpec {
        id: "brave-stable",
        browser: BrowserKind::Brave,
        channel: ChannelKind::Stable,
        display_name: "Brave",
    },
    BrowserSpec {
        id: "chrome-beta",
        browser: BrowserKind::Chrome,
        channel: ChannelKind::Beta,
        display_name: "Chrome Beta",
    },
    BrowserSpec {
        id: "chrome-canary",
        browser: BrowserKind::Chrome,
        channel: ChannelKind::Canary,
        display_name: "Chrome Canary",
    },
    BrowserSpec {
        id: "chrome-dev",
        browser: BrowserKind::Chrome,
        channel: ChannelKind::Dev,
        display_name: "Chrome Dev",
    },
    BrowserSpec {
        id: "chrome-stable",
        browser: BrowserKind::Chrome,
        channel: ChannelKind::Stable,
        display_name: "Chrome",
    },
    BrowserSpec {
        id: "chromium-default",
        browser: BrowserKind::Chromium,
        channel: ChannelKind::Default,
        display_name: "Chromium",
    },
    BrowserSpec {
        id: "edge-beta",
        browser: BrowserKind::Edge,
        channel: ChannelKind::Beta,
        display_name: "Edge Beta",
    },
    BrowserSpec {
        id: "edge-canary",
        browser: BrowserKind::Edge,
        channel: ChannelKind::Canary,
        display_name: "Edge Canary",
    },
    BrowserSpec {
        id: "edge-dev",
        browser: BrowserKind::Edge,
        channel: ChannelKind::Dev,
        display_name: "Edge Dev",
    },
    BrowserSpec {
        id: "edge-stable",
        browser: BrowserKind::Edge,
        channel: ChannelKind::Stable,
        display_name: "Edge",
    },
    BrowserSpec {
        id: "firefox-beta",
        browser: BrowserKind::Firefox,
        channel: ChannelKind::Beta,
        display_name: "Firefox Beta",
    },
    BrowserSpec {
        id: "firefox-developer-edition",
        browser: BrowserKind::Firefox,
        channel: ChannelKind::DeveloperEdition,
        display_name: "Firefox Developer Edition",
    },
    BrowserSpec {
        id: "firefox-esr",
        browser: BrowserKind::Firefox,
        channel: ChannelKind::Esr,
        display_name: "Firefox ESR",
    },
    BrowserSpec {
        id: "firefox-nightly",
        browser: BrowserKind::Firefox,
        channel: ChannelKind::Nightly,
        display_name: "Firefox Nightly",
    },
    BrowserSpec {
        id: "firefox-stable",
        browser: BrowserKind::Firefox,
        channel: ChannelKind::Stable,
        display_name: "Firefox",
    },
    BrowserSpec {
        id: "floorp-default",
        browser: BrowserKind::Floorp,
        channel: ChannelKind::Default,
        display_name: "Floorp",
    },
    BrowserSpec {
        id: "helium-default",
        browser: BrowserKind::Helium,
        channel: ChannelKind::Default,
        display_name: "Helium",
    },
    BrowserSpec {
        id: "librewolf-default",
        browser: BrowserKind::LibreWolf,
        channel: ChannelKind::Default,
        display_name: "LibreWolf",
    },
    BrowserSpec {
        id: "opera-beta",
        browser: BrowserKind::Opera,
        channel: ChannelKind::Beta,
        display_name: "Opera Beta",
    },
    BrowserSpec {
        id: "opera-dev",
        browser: BrowserKind::Opera,
        channel: ChannelKind::Dev,
        display_name: "Opera Dev",
    },
    BrowserSpec {
        id: "opera-stable",
        browser: BrowserKind::Opera,
        channel: ChannelKind::Stable,
        display_name: "Opera",
    },
    BrowserSpec {
        id: "safari-stable",
        browser: BrowserKind::Safari,
        channel: ChannelKind::Stable,
        display_name: "Safari",
    },
    BrowserSpec {
        id: "vivaldi-snapshot",
        browser: BrowserKind::Vivaldi,
        channel: ChannelKind::Snapshot,
        display_name: "Vivaldi Snapshot",
    },
    BrowserSpec {
        id: "vivaldi-stable",
        browser: BrowserKind::Vivaldi,
        channel: ChannelKind::Stable,
        display_name: "Vivaldi",
    },
    BrowserSpec {
        id: "zen-stable",
        browser: BrowserKind::Zen,
        channel: ChannelKind::Stable,
        display_name: "Zen",
    },
    BrowserSpec {
        id: "zen-twilight",
        browser: BrowserKind::Zen,
        channel: ChannelKind::Twilight,
        display_name: "Zen Twilight",
    },
];

/// Looks up a canonical browser specification by exact `id`.
pub(crate) fn parse_browser_id(id: &str) -> Option<&'static BrowserSpec> {
    CATALOG.iter().find(|spec| spec.id == id)
}

/// Looks up a canonical browser specification by `(browser, channel)`.
#[cfg(any(
    target_os = "macos",
    target_os = "windows",
    all(target_os = "linux", not(target_env = "ohos"))
))]
pub(crate) fn find_spec(browser: BrowserKind, channel: ChannelKind) -> Option<&'static BrowserSpec> {
    CATALOG
        .iter()
        .find(|spec| spec.browser == browser && spec.channel == channel)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn catalog_is_sorted_unique_and_complete() {
        assert_eq!(CATALOG.len(), 29);
        let mut ids = BTreeSet::new();
        for pair in CATALOG.windows(2) {
            assert!(
                pair[0].id < pair[1].id,
                "catalog out of order: {} >= {}",
                pair[0].id,
                pair[1].id
            );
        }
        for spec in CATALOG {
            assert!(ids.insert(spec.id), "duplicate id: {}", spec.id);
            assert!(
                spec.id.ends_with(spec.channel.as_str()),
                "id {} should end with channel {}",
                spec.id,
                spec.channel.as_str()
            );
            assert_eq!(parse_browser_id(spec.id), Some(spec));
        }
        assert_eq!(parse_browser_id("unknown-browser"), None);
        assert_eq!(parse_browser_id("CHROME-STABLE"), None);
    }
}
