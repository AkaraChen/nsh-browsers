# nsh-browsers

Cross-platform installed browser enumeration and targeted URL launching for [Native Shell](https://nsh.dev) apps and Rust applications.

## Features

- **Installed browser discovery**: Enumerates 29 canonical browser/channel entries across macOS, Windows, and Linux (including Snap, Flatpak, and AppImage installations) using [`browser-locations-core`](https://crates.io/crates/browser-locations-core) and [`webbrowser`](https://crates.io/crates/webbrowser).
- **Privacy-preserving identifiers**: Returns only `{ id, name, channel, isDefault }` without exposing local executable filesystem paths.
- **Targeted URL launching**: Re-resolves the requested browser on every launch, falls back within the same browser family on channel changes, and never silently falls back to the OS default browser.
- **Truthful `isDefault` detection**: Queries the OS HTTPS default handler natively on macOS, Windows, and Linux and reports `null` (`None` in Rust) rather than guessing when unavailable.
- **Capability-gated & validated**: Validates URLs and enforces Native Shell's `capabilities.openUrl` permission before launching.
- **Dual Rust + TSX support**: Use as a Native Shell module (`nsh-core` `0.11`, `"nsh": "^0.11"`) or as a standalone pure Rust crate (`default-features = false`).

## Installation

### Native Shell (TSX)

Add `nsh-browsers` to your `nsh.json`:

```json
{
  "dependencies": {
    "nsh-browsers": {
      "github": "AkaraChen/nsh-browsers",
      "tag": "v0.4.0"
    }
  }
}
```

Or add it via the Native Shell CLI:

```sh
nsh add github:AkaraChen/nsh-browsers
```

If your app declares `"capabilities"` in `nsh.json`, grant the URL schemes `openUrlWith` is allowed to launch:

```json
{
  "capabilities": {
    "openUrl": { "schemes": ["http", "https", "mailto"] }
  }
}
```

`nsh-browsers` `0.4.x` targets only Native Shell `0.11.0` (`0.11.x`, `"nsh": "^0.11"` in [`nsh.json`](nsh.json)); earlier Native Shell versions are no longer supported.

### Rust (`crates.io`)

To use `nsh-browsers` as a pure Rust library without Native Shell bindings, disable default features:

```toml
[dependencies]
nsh-browsers = { version = "0.4", default-features = false }
```

```rust
use nsh_browsers::{list_browsers, open_url_with};

fn main() -> Result<(), nsh_browsers::BrowserError> {
    for browser in list_browsers()? {
        println!("{} ({}) default={:?}", browser.name, browser.id, browser.is_default);
    }
    open_url_with("https://example.com", "firefox-stable")?;
    Ok(())
}
```

Keep default features enabled (`features = ["nsh"]`) to register `#[native_module("nsh-browsers")]` in Native Shell apps.

## JS / TSX API

`nsh-browsers` exposes **exactly two entry points**:

```ts
export interface BrowserInfo {
  /** Stable canonical identifier (e.g. "chrome-stable", "firefox-stable", "zen-stable"). */
  id: string;
  /** Human-readable display name. */
  name: string;
  /** Release channel name. */
  channel: string;
  /** Whether this browser is the OS default HTTPS handler, or null if unknown/unreliable. */
  isDefault?: boolean | null;
}

export type BrowserErrorCode =
  | "ERR_NSH_BROWSERS_UNKNOWN_ID"
  | "ERR_NSH_BROWSERS_NOT_INSTALLED"
  | "ERR_NSH_BROWSERS_INVALID_URL"
  | "ERR_NSH_BROWSERS_SPAWN_FAILED"
  | "ERR_FEATURE_UNAVAILABLE_ON_PLATFORM"
  | "ERR_ACCESS_DENIED";

export type BrowserError = Error & (
  | { code: "ERR_NSH_BROWSERS_UNKNOWN_ID"; browserId: string }
  | { code: "ERR_NSH_BROWSERS_NOT_INSTALLED"; browserId: string }
  | { code: "ERR_NSH_BROWSERS_INVALID_URL" }
  | { code: "ERR_NSH_BROWSERS_SPAWN_FAILED"; browserId: string }
  | { code: "ERR_FEATURE_UNAVAILABLE_ON_PLATFORM"; platform: string }
  | { code: "ERR_ACCESS_DENIED"; permission: string; resource: string }
);

export declare function listBrowsers(): BrowserInfo[];
export declare function openUrlWith(url: string, id: string): void;
```

Example usage:

```tsx
import { openUrl } from "nsh/device";
import { listBrowsers, openUrlWith, type BrowserError } from "nsh-browsers";

try {
  const browsers = listBrowsers();
  for (const browser of browsers) {
    console.log(browser.id, browser.name, browser.channel, browser.isDefault);
  }
  openUrlWith("https://example.com", "zen-stable");
} catch (error) {
  const err = error as BrowserError;
  if (err.code === "ERR_FEATURE_UNAVAILABLE_ON_PLATFORM") {
    await openUrl("https://example.com");
  }
}
```

## Capability Model

- `listBrowsers()` requires **no capability** because it never includes executable filesystem paths in `BrowserInfo`. On desktop platforms it returns `[]` only when 0 supported browsers are installed; on non-desktop platforms it throws `ERR_FEATURE_UNAVAILABLE_ON_PLATFORM` with `platform`.
- `openUrlWith(url, id)` validates `url` first (`ERR_NSH_BROWSERS_INVALID_URL` on malformed or disallowed schemes such as `javascript:`, `data:`, `blob:`, `file:`, `about:`, `asset:`, `vbscript:`, or single-letter Windows drive paths like `C:\...`), then enforces `capabilities.openUrl` (`ERR_ACCESS_DENIED` with `permission: "openUrl"` and `resource: url` when ungranted).

## Typed Error Codes

| Rust `BrowserError` | JS `err.code` | Extra JS fields | When thrown |
|---|---|---|---|
| `BrowserError::UnknownId` | `ERR_NSH_BROWSERS_UNKNOWN_ID` | `browserId` | `id` is not one of the 29 canonical browser IDs. |
| `BrowserError::NotInstalled` | `ERR_NSH_BROWSERS_NOT_INSTALLED` | `browserId` | Neither the requested channel nor any stable fallback of that browser family is installed. |
| `BrowserError::Unsupported` | `ERR_FEATURE_UNAVAILABLE_ON_PLATFORM` | `platform` | `listBrowsers()` or `openUrlWith()` called on Web (`"web"`), iOS (`"ios"`), Android (`"android"`), HarmonyOS (`"harmonyos"`), or another non-desktop target. |
| `BrowserError::InvalidUrl` | `ERR_NSH_BROWSERS_INVALID_URL` (`TypeError`) | — | Empty, oversized (`> 16 KiB`), contains whitespace/control chars, invalid scheme, missing host for `http`/`https`, or refused scheme. |
| `BrowserError::SpawnFailed` | `ERR_NSH_BROWSERS_SPAWN_FAILED` | `browserId` | Browser executable was located, but launching/spawning it failed. |
| — (`sys.access`) | `ERR_ACCESS_DENIED` | `permission: "openUrl"`, `resource` | App declares `capabilities` in `nsh.json` without granting `openUrl` for the URL's scheme. |

## ID Resolution & Channel Fallback

- `BrowserInfo` intentionally omits the executable path. Callers persist only `id` (e.g. `"chrome-beta"` or `"zen-twilight"`).
- Every `openUrlWith(url, id)` call resolves the executable path **freshly from the system** (never from a cached path):
  1. Look up the exact `(browser, channel)` via `browser_locations_core::locate_browser(browser, channel)` (except `safari-stable`, which probes Safari via `webbrowser::Browser::Safari.exists()` on macOS).
  2. If that specific channel is not found (e.g. the user switched channels or replaced Beta with Stable), fall back within the **same browser family** using `browser_locations_core::locate_any_stable(browser)` (for example, `"chrome-beta"` -> Chrome Stable/Dev/Canary; `"zen-twilight"` -> Zen Stable).
  3. If no channel of that browser family is installed, return `NotInstalled` (`ERR_NSH_BROWSERS_NOT_INSTALLED`). `nsh-browsers` **never falls back silently** to a different browser or the OS default browser.
- `BROWSER_LOCATIONS_<BROWSER>_<CHANNEL>_PATH` overrides from `browser-locations-core` are honored on every lookup.

## Opening Mechanisms & Supported Browsers

Because `webbrowser` (`1.2.x`) only supports named browsers (`Default`, `Firefox`, `InternetExplorer`, `Chrome`, `Opera`, `Safari`, `WebPositive`) on **macOS** and returns `ErrorKind::NotFound` for every variant other than `Browser::Default` on **Windows** and **Linux**, `nsh-browsers` uses the following launch mechanism per browser ID:

- **macOS `webbrowser`**: `webbrowser::open_browser(Browser::..., url)` when the channel is `stable` and not overridden by `BROWSER_LOCATIONS_*` (`safari-stable`, `chrome-stable`, `firefox-stable`, `opera-stable`). If a `chrome-stable`/`firefox-stable`/`opera-stable` lookup falls back to a non-stable channel or uses an `Override` path, it instead uses the `.app` bundle or override path directly.
- **macOS `open -a`**: extracts the enclosing `.app` bundle path from `location.path` and runs `/usr/bin/open -a <bundle> <url>` so the browser activates properly as a macOS app (falls back to direct process spawn only if a `BROWSER_LOCATIONS_*` override points outside a `.app` bundle).
- **Windows / Linux direct spawn**: spawns `Command::new(resolved_path).arg(url)` with null stdio using the executable path returned by `browser-locations-core`.

| Browser ID | Display Name | Channel | macOS Mechanism | Windows Mechanism | Linux Mechanism |
|---|---|---|---|---|---|
| `arc-default` | Arc | `default` | `open -a <Arc.app> <url>` | Direct spawn (`Arc.exe`) | Unsupported (`NotInstalled`, no Linux release in `browser-locations-core`) |
| `brave-stable` | Brave | `stable` | `open -a <Brave Browser.app> <url>` | Direct spawn (`brave.exe`) | Direct spawn (`brave-browser` / Flatpak) |
| `brave-beta` | Brave Beta | `beta` | `open -a <Brave Browser Beta.app> <url>` | Direct spawn (`brave.exe`) | Direct spawn (`brave-browser-beta`) |
| `brave-nightly` | Brave Nightly | `nightly` | `open -a <Brave Browser Nightly.app> <url>` | Direct spawn (`brave.exe`) | Direct spawn (`brave-browser-nightly`) |
| `chrome-stable` | Chrome | `stable` | `webbrowser::open_browser(Chrome)` (or `open -a` / direct spawn on channel fallback or override) | Direct spawn (`chrome.exe`) | Direct spawn (`google-chrome` / Snap / Flatpak) |
| `chrome-beta` | Chrome Beta | `beta` | `open -a <Google Chrome Beta.app> <url>` | Direct spawn (`chrome.exe`) | Direct spawn (`google-chrome-beta`) |
| `chrome-dev` | Chrome Dev | `dev` | `open -a <Google Chrome Dev.app> <url>` | Direct spawn (`chrome.exe`) | Direct spawn (`google-chrome-unstable`) |
| `chrome-canary` | Chrome Canary | `canary` | `open -a <Google Chrome Canary.app> <url>` | Direct spawn (`chrome.exe`) | Unsupported on Linux (`browser-locations-core` has no Linux Canary candidate; falls back to `locate_any_stable(Chrome)`) |
| `chromium-default` | Chromium | `default` | `open -a <Chromium.app> <url>` | Direct spawn (`chrome.exe`) | Direct spawn (`chromium` / Snap / Flatpak) |
| `edge-stable` | Edge | `stable` | `open -a <Microsoft Edge.app> <url>` | Direct spawn (`msedge.exe`) | Direct spawn (`microsoft-edge` / Flatpak) |
| `edge-beta` | Edge Beta | `beta` | `open -a <Microsoft Edge Beta.app> <url>` | Direct spawn (`msedge.exe`) | Direct spawn (`microsoft-edge-beta`) |
| `edge-dev` | Edge Dev | `dev` | `open -a <Microsoft Edge Dev.app> <url>` | Direct spawn (`msedge.exe`) | Direct spawn (`microsoft-edge-dev`) |
| `edge-canary` | Edge Canary | `canary` | `open -a <Microsoft Edge Canary.app> <url>` | Direct spawn (`msedge.exe`) | Unsupported on Linux (falls back to `locate_any_stable(Edge)`) |
| `firefox-stable` | Firefox | `stable` | `webbrowser::open_browser(Firefox)` (or `open -a` / direct spawn on channel fallback or override) | Direct spawn (`firefox.exe`) | Direct spawn (`firefox` / Snap / Flatpak) |
| `firefox-beta` | Firefox Beta | `beta` | `open -a <Firefox Beta.app> <url>` | Direct spawn (`firefox.exe`) | Direct spawn (`firefox-beta`) |
| `firefox-developer-edition` | Firefox Developer Edition | `developer-edition` | `open -a <Firefox Developer Edition.app> <url>` | Direct spawn (`firefox.exe`) | Direct spawn (`firefox-developer-edition`) |
| `firefox-nightly` | Firefox Nightly | `nightly` | `open -a <Firefox Nightly.app> <url>` | Direct spawn (`firefox.exe`) | Direct spawn (`firefox-nightly`) |
| `firefox-esr` | Firefox ESR | `esr` | `open -a <Firefox ESR.app> <url>` | Direct spawn (`firefox.exe`) | Direct spawn (`firefox-esr`) |
| `floorp-default` | Floorp | `default` | `open -a <Floorp.app> <url>` | Direct spawn (`floorp.exe`) | Direct spawn (`floorp` / Flatpak) |
| `helium-default` | Helium | `default` | `open -a <Helium.app> <url>` | Direct spawn (`Helium.exe`) | Direct spawn (`helium` / AppImage) |
| `librewolf-default` | LibreWolf | `default` | `open -a <LibreWolf.app> <url>` | Direct spawn (`librewolf.exe`) | Direct spawn (`librewolf` / Flatpak) |
| `opera-stable` | Opera | `stable` | `webbrowser::open_browser(Opera)` (or `open -a` / direct spawn on channel fallback or override) | Direct spawn (`launcher.exe`) | Direct spawn (`opera`) |
| `opera-beta` | Opera Beta | `beta` | `open -a <Opera Beta.app> <url>` | Direct spawn (`launcher.exe`) | Direct spawn (`opera-beta`) |
| `opera-dev` | Opera Dev | `dev` | `open -a <Opera Developer.app> <url>` | Direct spawn (`launcher.exe`) | Direct spawn (`opera-developer`) |
| `safari-stable` | Safari | `stable` | `webbrowser::open_browser(Safari)` | Not available (`NotInstalled`) | Not available (`NotInstalled`) |
| `vivaldi-stable` | Vivaldi | `stable` | `open -a <Vivaldi.app> <url>` | Direct spawn (`vivaldi.exe`) | Direct spawn (`vivaldi`) |
| `vivaldi-snapshot` | Vivaldi Snapshot | `snapshot` | `open -a <Vivaldi Snapshot.app> <url>` | Direct spawn (`vivaldi.exe`) | Direct spawn (`vivaldi-snapshot`) |
| `zen-stable` | Zen | `stable` | `open -a <Zen.app> <url>` | Direct spawn (`zen.exe`) | Direct spawn (`zen-browser`) |
| `zen-twilight` | Zen Twilight | `twilight` | `open -a <Twilight.app> <url>` | Direct spawn (`zen.exe`) | Direct spawn (`zen-browser-twilight`) |

## Platform Support Matrix

| Platform | `listBrowsers()` | `openUrlWith(url, id)` | `isDefault` |
|---|---|---|---|
| **macOS** | Discovers installed browsers (`browser-locations-core` + `Safari` via `webbrowser`) | `webbrowser` for Safari / Chrome Stable / Firefox Stable / Opera Stable; `open -a <bundle> <url>` for all others | `NSWorkspace.URLForApplicationToOpenURL("https://example.com")` (truthful `boolean \| null`) |
| **Windows** | Discovers installed browsers (`browser-locations-core`) | Spawns resolved `.exe` path with URL argument | `AssocQueryStringW` (`ASSOCSTR_EXECUTABLE` for `https`) (truthful `boolean \| null`) |
| **Linux** (excluding `ohos`) | Discovers installed browsers (`browser-locations-core`, incl. Snap, Flatpak & AppImage) | Spawns resolved binary / wrapper path with URL argument | `xdg-mime query default x-scheme-handler/https` + `.desktop` `Exec=` canonical path match (truthful `boolean \| null`) |
| **Web (`wasm32`)** | Throws `ERR_FEATURE_UNAVAILABLE_ON_PLATFORM` (`platform: "web"`) | Throws `ERR_FEATURE_UNAVAILABLE_ON_PLATFORM` (`platform: "web"`) | N/A |
| **iOS** | Throws `ERR_FEATURE_UNAVAILABLE_ON_PLATFORM` (`platform: "ios"`) | Throws `ERR_FEATURE_UNAVAILABLE_ON_PLATFORM` (`platform: "ios"`) | N/A |
| **Android** | Throws `ERR_FEATURE_UNAVAILABLE_ON_PLATFORM` (`platform: "android"`) | Throws `ERR_FEATURE_UNAVAILABLE_ON_PLATFORM` (`platform: "android"`) | N/A |
| **HarmonyOS (`ohos`)** | Throws `ERR_FEATURE_UNAVAILABLE_ON_PLATFORM` (`platform: "harmonyos"`) | Throws `ERR_FEATURE_UNAVAILABLE_ON_PLATFORM` (`platform: "harmonyos"`) | N/A |

## `isDefault` Behavior & Per-Platform Limitations

`isDefault` is reported as `Option<bool>` (`boolean | null` in JS) and is **never guessed**: if an OS cannot reliably identify the HTTPS default handler, `isDefault` is `None` / `null` on every entry.

- **macOS**: Queries `NSWorkspace.sharedWorkspace.URLForApplicationToOpenURL("https://example.com")` and matches the canonicalized `.app` bundle path. Unlike `webbrowser::Browser::Default`, `nsh-browsers` does **not** fall back to Safari if `URLForApplicationToOpenURL` returns `nil`; in that case `isDefault` is `null`.
- **Windows**: Queries `AssocQueryStringW(ASSOCF_IS_PROTOCOL, ASSOCSTR_EXECUTABLE, "https")` in `shlwapi.dll` (which resolves the current per-user `UserChoice` / protocol association) and compares normalized canonical paths case-insensitively (with `opera.exe` / `launcher.exe` family matching for Opera). Returns `null` if `AssocQueryStringW` fails or returns an empty path.
- **Linux**: Runs `xdg-mime query default x-scheme-handler/https`, searches XDG, Flatpak, and Snap application directories for the returned `.desktop` file, parses the `[Desktop Entry]` `Exec=` command (unwrapping `env`, `flatpak run`, and `snap run`), and compares canonicalized executable paths (or Snap app names so `/snap/bin/*` symlinks to `/usr/bin/snap` do not collide). Returns `null` on headless/minimal environments where `xdg-mime` is absent, exits non-zero, returns empty, or the `.desktop` entry cannot be resolved to a real target.

## License

Dual-licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE).
