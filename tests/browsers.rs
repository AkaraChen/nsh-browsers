#![allow(missing_docs)]

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use nsh_browsers::{BrowserError, BrowserInfo, list_browsers, open_url_with};

static ENV_LOCK: Mutex<()> = Mutex::new(());

struct EnvGuard {
    saved: Vec<(String, Option<OsString>)>,
}

impl EnvGuard {
    fn new(keys: &[&str]) -> Self {
        let saved = keys.iter().map(|&k| (k.to_owned(), std::env::var_os(k))).collect();
        Self { saved }
    }

    fn set(&self, key: &str, value: impl AsRef<std::ffi::OsStr>) {
        // Serialized across tests by `ENV_LOCK`.
        unsafe {
            std::env::set_var(key, value);
        }
    }

    fn remove(&self, key: &str) {
        // Serialized across tests by `ENV_LOCK`.
        unsafe {
            std::env::remove_var(key);
        }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (key, orig) in self.saved.iter().rev() {
            unsafe {
                match orig {
                    Some(v) => std::env::set_var(key, v),
                    None => std::env::remove_var(key),
                }
            }
        }
    }
}

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let path = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn create_url_recorder_script(dir: &Path, name: &str, log_file: &Path) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let script = dir.join(format!("{name}.sh"));
        let contents = format!("#!/bin/sh\nprintf '%s\\n' \"$1\" > \"{}\"\n", log_file.display());
        fs::write(&script, contents).expect("write test launcher script");
        let mut perms = fs::metadata(&script).expect("stat script").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&script, perms).expect("chmod script");
        script
    }
    #[cfg(windows)]
    {
        let script = dir.join(format!("{name}.cmd"));
        let contents = format!("@echo off\r\necho %~1>\"{}\"\r\n", log_file.display());
        fs::write(&script, contents).expect("write test launcher script");
        script
    }
}

fn wait_for_file(path: &Path, timeout: Duration) -> Option<String> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Ok(contents) = fs::read_to_string(path) {
            let trimmed = contents.trim().to_owned();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    None
}

#[test]
fn list_browsers_items_have_valid_fields_and_at_most_one_default() {
    let _lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let browsers = list_browsers().expect("list_browsers succeeds on desktop");
    let mut ids = BTreeSet::new();
    let mut default_count = 0usize;

    for browser in &browsers {
        assert!(!browser.id.is_empty());
        assert!(!browser.name.is_empty());
        assert!(!browser.channel.is_empty());
        assert!(ids.insert(browser.id.clone()), "duplicate id: {}", browser.id);
        if browser.is_default == Some(true) {
            default_count += 1;
        }
        let info_debug = format!("{browser:?}");
        assert!(
            !info_debug.contains("path:"),
            "BrowserInfo must not expose path: {info_debug}"
        );
    }

    assert!(
        default_count <= 1,
        "at most one browser can be default, found {default_count}: {browsers:?}"
    );
}

#[test]
fn open_url_with_rejects_unknown_id_and_invalid_urls() {
    let err = open_url_with("https://example.com", "definitely-unknown-browser").expect_err("unknown id should fail");
    assert_eq!(
        err,
        BrowserError::UnknownId {
            id: "definitely-unknown-browser".to_owned(),
        }
    );

    for bad_url in [
        "",
        "javascript:alert(1)",
        "file:///etc/passwd",
        r"C:\Windows\System32\cmd.exe",
        "https://example.com/with space",
    ] {
        let err = open_url_with(bad_url, "chrome-stable").expect_err("invalid URL must fail");
        assert!(
            matches!(err, BrowserError::InvalidUrl { .. }),
            "expected InvalidUrl for `{bad_url}`, got {err:?}"
        );
    }
}

#[test]
fn open_url_with_reports_not_installed_when_browser_family_is_absent() {
    let _lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let installed_ids: BTreeSet<String> = list_browsers()
        .expect("list_browsers succeeds on desktop")
        .into_iter()
        .map(|b| b.id)
        .collect();
    let candidates = [
        ("helium-default", "helium-"),
        ("floorp-default", "floorp-"),
        ("librewolf-default", "librewolf-"),
        ("arc-default", "arc-"),
        ("zen-stable", "zen-"),
        ("safari-stable", "safari-"),
    ];

    let target = candidates
        .iter()
        .find(|(_, prefix)| !installed_ids.iter().any(|id| id.starts_with(prefix)))
        .map(|(id, _)| *id)
        .expect("at least one cataloged browser family should be absent on test host");

    assert_eq!(
        open_url_with("https://example.com", target),
        Err(BrowserError::NotInstalled { id: target.to_owned() })
    );
}

#[test]
fn saved_id_re_resolves_after_channel_change_and_fails_when_removed() {
    let _lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let temp = TempDirGuard::new("nsh-browsers-channel-change");
    let guard = EnvGuard::new(&[
        "BROWSER_LOCATIONS_ZEN_STABLE_PATH",
        "BROWSER_LOCATIONS_ZEN_TWILIGHT_PATH",
    ]);
    guard.remove("BROWSER_LOCATIONS_ZEN_STABLE_PATH");
    guard.remove("BROWSER_LOCATIONS_ZEN_TWILIGHT_PATH");

    let twilight_log = temp.path.join("twilight.log");
    let stable_log = temp.path.join("stable.log");
    let twilight_bin = create_url_recorder_script(&temp.path, "zen-twilight", &twilight_log);
    let stable_bin = create_url_recorder_script(&temp.path, "zen-stable", &stable_log);

    // 1. Saved ID `zen-twilight` resolves directly to the Twilight channel executable.
    guard.set("BROWSER_LOCATIONS_ZEN_TWILIGHT_PATH", &twilight_bin);
    let listed = list_browsers().expect("list_browsers succeeds on desktop");
    assert!(
        listed.iter().any(|b| b.id == "zen-twilight"),
        "expected zen-twilight in {listed:?}"
    );

    open_url_with("https://example.com/step-1", "zen-twilight").expect("launch initial channel executable");
    assert_eq!(
        wait_for_file(&twilight_log, Duration::from_secs(3)).as_deref(),
        Some("https://example.com/step-1")
    );

    // 2. Simulate channel change: Twilight is removed and Stable is installed instead.
    // Reusing the exact same saved ID `zen-twilight` re-resolves via `locate_any_stable(Zen)`.
    guard.remove("BROWSER_LOCATIONS_ZEN_TWILIGHT_PATH");
    guard.set("BROWSER_LOCATIONS_ZEN_STABLE_PATH", &stable_bin);

    open_url_with("https://example.com/step-2", "zen-twilight").expect("saved id should re-resolve to stable channel");
    assert_eq!(
        wait_for_file(&stable_log, Duration::from_secs(3)).as_deref(),
        Some("https://example.com/step-2")
    );

    // 3. Removing all overrides returns NotInstalled if Zen is not system-installed.
    guard.remove("BROWSER_LOCATIONS_ZEN_STABLE_PATH");
    if !list_browsers()
        .expect("list_browsers succeeds on desktop")
        .iter()
        .any(|b| b.id.starts_with("zen-"))
    {
        assert_eq!(
            open_url_with("https://example.com/step-3", "zen-twilight"),
            Err(BrowserError::NotInstalled {
                id: "zen-twilight".to_owned(),
            })
        );
    }
}

#[test]
fn spawn_failure_returns_typed_error_when_target_cannot_execute() {
    let _lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let temp = TempDirGuard::new("nsh-browsers-spawn-fail");
    let guard = EnvGuard::new(&["BROWSER_LOCATIONS_HELIUM_DEFAULT_PATH"]);

    // A directory exists on disk (`path.exists() == true`) but cannot be spawned as a binary.
    let unspawnable_dir = temp.path.join("not-an-executable");
    fs::create_dir_all(&unspawnable_dir).expect("create directory");
    guard.set("BROWSER_LOCATIONS_HELIUM_DEFAULT_PATH", &unspawnable_dir);

    let err = open_url_with("https://example.com/fail", "helium-default")
        .expect_err("spawning a directory must return SpawnFailed");
    assert!(
        matches!(err, BrowserError::SpawnFailed { ref id, .. } if id == "helium-default"),
        "expected SpawnFailed for helium-default, got {err:?}"
    );
}

#[cfg(feature = "nsh")]
mod nsh_tests {
    use std::sync::Arc;

    use nsh_browsers::{
        nsh::{Browsers, ERR_INVALID_URL, ERR_NOT_INSTALLED, ERR_SPAWN_FAILED, ERR_UNKNOWN_ID},
        registry,
    };
    use nsh_core::{
        access::{Access, Capabilities, OpenUrlGrant},
        element::{
            JsError, System, codes,
            description::{ExportKind, SetDescription},
        },
    };

    use super::*;

    fn sys_with(declared: Capabilities, granted: Option<Capabilities>) -> System {
        System::new(
            Arc::new(Access { declared, granted }),
            None,
            Default::default(),
            Default::default(),
        )
    }

    #[test]
    fn registry_exposes_exactly_two_entry_points_without_paths() {
        let desc = SetDescription::of(&registry()).expect("registry has specifier");
        assert_eq!(desc.specifier, "nsh-browsers");

        let mut export_pairs: Vec<(&str, ExportKind)> =
            desc.exports.iter().map(|e| (e.name.as_str(), e.kind)).collect();
        export_pairs.sort_by_key(|(name, _)| *name);
        assert_eq!(
            export_pairs,
            vec![
                ("listBrowsers", ExportKind::Function),
                ("openUrlWith", ExportKind::Function),
            ],
            "expected strictly two entry points"
        );

        if nsh_core::element::DECLARATIONS {
            assert!(
                desc.undocumented.is_empty(),
                "undocumented exports: {:?}",
                desc.undocumented
            );
            for snippet in [
                "export interface BrowserInfo",
                "id: string;",
                "name: string;",
                "channel: string;",
                "isDefault?: boolean | null;",
                "export type BrowserErrorCode =",
                "\"ERR_NSH_BROWSERS_UNKNOWN_ID\"",
                "\"ERR_NSH_BROWSERS_NOT_INSTALLED\"",
                "\"ERR_NSH_BROWSERS_INVALID_URL\"",
                "\"ERR_NSH_BROWSERS_SPAWN_FAILED\"",
                "\"ERR_FEATURE_UNAVAILABLE_ON_PLATFORM\"",
                "\"ERR_ACCESS_DENIED\"",
                "export type BrowserError = Error & (",
                "{ code: \"ERR_NSH_BROWSERS_UNKNOWN_ID\"; browserId: string }",
                "{ code: \"ERR_NSH_BROWSERS_NOT_INSTALLED\"; browserId: string }",
                "{ code: \"ERR_NSH_BROWSERS_INVALID_URL\" }",
                "{ code: \"ERR_NSH_BROWSERS_SPAWN_FAILED\"; browserId: string }",
                "{ code: \"ERR_FEATURE_UNAVAILABLE_ON_PLATFORM\"; platform: string }",
                "{ code: \"ERR_ACCESS_DENIED\"; permission: string; resource: string }",
                "export declare function listBrowsers(): (BrowserInfo)[];",
                "export declare function openUrlWith(url: string, id: string): void;",
            ] {
                assert!(
                    desc.declarations.contains(snippet),
                    "missing `{snippet}` in declarations:\n{}",
                    desc.declarations
                );
            }
            assert!(
                !desc.declarations.contains("parseBrowserError"),
                "declarations must not export parseBrowserError:\n{}",
                desc.declarations
            );
            assert!(
                !desc.declarations.contains("path:") && !desc.declarations.contains("path?:"),
                "declarations must not expose executable path:\n{}",
                desc.declarations
            );
        }
    }

    #[test]
    fn nsh_open_url_with_enforces_open_url_capability() {
        let denied_systems = [
            sys_with(Capabilities::default(), None),
            sys_with(Capabilities::all(), Some(Capabilities::default())),
        ];
        for sys in denied_systems {
            let err = Browsers::open_url_with("https://example.com".to_owned(), "chrome-stable".to_owned(), sys)
                .expect_err("openUrl capability must be enforced");
            assert_eq!(err.code(), Some(codes::ACCESS_DENIED));
            match err {
                JsError::Fields(fields) => {
                    assert_eq!(fields.field("permission").and_then(|v| v.as_str()), Some("openUrl"));
                    assert_eq!(
                        fields.field("resource").and_then(|v| v.as_str()),
                        Some("https://example.com")
                    );
                }
                other => panic!("expected JsError::Fields, got {other:?}"),
            }
        }

        // Narrowing `openUrl` to `https` rejects `http:` / `mailto:` while letting `https:` through.
        let mut https_grant = OpenUrlGrant::default();
        https_grant.schemes = vec!["https".to_owned()];
        let mut https_caps = Capabilities::default();
        https_caps.open_url = Some(https_grant);
        let https_only = sys_with(https_caps, None);
        let http_denied = Browsers::open_url_with(
            "http://example.com".to_owned(),
            "chrome-stable".to_owned(),
            https_only.clone(),
        )
        .expect_err("http must be denied when only https is granted");
        assert_eq!(http_denied.code(), Some(codes::ACCESS_DENIED));

        let unknown_after_grant = Browsers::open_url_with(
            "https://example.com".to_owned(),
            "unknown-browser-id".to_owned(),
            https_only,
        )
        .expect_err("granted https call reaches browser id lookup");
        assert_eq!(unknown_after_grant.code(), Some(ERR_UNKNOWN_ID));
    }

    #[test]
    fn js_error_mapping_preserves_all_typed_error_codes() {
        let unknown = JsError::from(BrowserError::UnknownId { id: "nope".to_owned() });
        assert_eq!(unknown.code(), Some(ERR_UNKNOWN_ID));

        let not_installed = JsError::from(BrowserError::NotInstalled {
            id: "zen-stable".to_owned(),
        });
        assert_eq!(not_installed.code(), Some(ERR_NOT_INSTALLED));

        for platform in ["web", "ios", "android", "harmonyos"] {
            let unsupported = JsError::from(BrowserError::Unsupported { platform });
            assert_eq!(unsupported.code(), Some(codes::UNAVAILABLE));
            match unsupported {
                JsError::Fields(fields) => {
                    assert_eq!(fields.field("platform").and_then(|v| v.as_str()), Some(platform));
                }
                other => panic!("expected JsError::Fields, got {other:?}"),
            }
        }

        let invalid_url = JsError::from(BrowserError::InvalidUrl {
            reason: "bad".to_owned(),
        });
        assert_eq!(invalid_url.code(), Some(ERR_INVALID_URL));

        let spawn_failed = JsError::from(BrowserError::SpawnFailed {
            id: "chrome-stable".to_owned(),
            message: "permission denied".to_owned(),
        });
        assert_eq!(spawn_failed.code(), Some(ERR_SPAWN_FAILED));
    }

    #[test]
    fn nsh_list_browsers_matches_rust_api() {
        let _lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let rust_list = list_browsers().expect("list_browsers succeeds on desktop");
        let nsh_list = Browsers::list_browsers().expect("nsh list_browsers succeeds on desktop");
        assert_eq!(nsh_list.len(), rust_list.len());
        for (js, rust) in nsh_list.iter().zip(rust_list.iter()) {
            assert_eq!(js.id, rust.id);
            assert_eq!(js.name, rust.name);
            assert_eq!(js.channel, rust.channel);
            assert_eq!(js.is_default, rust.is_default);
        }
    }
}

#[test]
#[ignore = "queries real host OS browser installations"]
fn live_list_browsers() {
    let browsers: Vec<BrowserInfo> = list_browsers().expect("list_browsers succeeds on desktop");
    println!(
        "[live_list_browsers] os={} count={}",
        std::env::consts::OS,
        browsers.len()
    );
    for browser in &browsers {
        println!(
            "  - id={} name={:?} channel={} is_default={:?}",
            browser.id, browser.name, browser.channel, browser.is_default
        );
    }
}

#[test]
#[ignore = "launches a real installed browser on the host OS"]
fn live_open_url_with() {
    let browsers = list_browsers().expect("list_browsers succeeds on desktop");
    println!(
        "[live_open_url_with] os={} discovered={browsers:?}",
        std::env::consts::OS
    );
    let preferred_id = std::env::var("NSH_BROWSERS_TEST_ID").ok();
    let target = if let Some(ref wanted) = preferred_id {
        browsers
            .iter()
            .find(|b| b.id == *wanted)
            .cloned()
            .unwrap_or_else(|| panic!("requested NSH_BROWSERS_TEST_ID={wanted} not in {browsers:?}"))
    } else {
        // Prefer browsers that load LaunchServices/CLI URLs without a blocking first-run modal
        // on fresh CI runners (`safari-stable` on macOS; `firefox-stable` on Linux/Windows).
        let preference = ["safari-stable", "firefox-stable", "edge-stable", "chrome-stable"];
        preference
            .iter()
            .find_map(|id| browsers.iter().find(|b| b.id == *id))
            .or_else(|| browsers.first())
            .cloned()
            .expect("expected at least one installed browser for live_open_url_with")
    };

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral HTTP port");
    let port = listener.local_addr().expect("local addr").port();
    let url = format!("http://127.0.0.1:{port}/nsh-browsers-smoke");
    let (tx, rx) = mpsc::channel::<String>();

    std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(50);
        let _ = listener.set_nonblocking(true);
        while Instant::now() < deadline {
            match listener.accept() {
                Ok((mut stream, addr)) => {
                    let mut buf = [0_u8; 4096];
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).into_owned();
                    let body = "<html><body><h1>nsh-browsers smoke OK</h1></body></html>";
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    if n > 0 {
                        let _ = tx.send(format!("peer={addr}\n{req}"));
                        break;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(_) => break,
            }
        }
    });

    println!(
        "[live_open_url_with] calling open_url_with(url={url:?}, id={:?})",
        target.id
    );
    let result = open_url_with(&url, &target.id);
    println!("[live_open_url_with] open_url_with returned: {result:?}");
    assert_eq!(result, Ok(()));

    let received = rx.recv_timeout(Duration::from_secs(45));
    println!("[live_open_url_with] local HTTP server observation: {received:?}");

    #[cfg(unix)]
    if let Ok(out) = Command::new("ps").args(["-eo", "pid,comm,args"]).output() {
        let lines: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| {
                let lower = l.to_ascii_lowercase();
                lower.contains("chrome")
                    || lower.contains("chromium")
                    || lower.contains("firefox")
                    || lower.contains("safari")
                    || lower.contains("edge")
                    || lower.contains("brave")
                    || lower.contains("nsh-browsers-smoke")
            })
            .take(25)
            .map(str::to_owned)
            .collect();
        println!("[live_open_url_with] matching processes: {lines:#?}");
    }

    #[cfg(windows)]
    if let Ok(out) = Command::new("tasklist").output() {
        let lines: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| {
                let lower = l.to_ascii_lowercase();
                lower.contains("chrome")
                    || lower.contains("msedge")
                    || lower.contains("firefox")
                    || lower.contains("brave")
            })
            .take(12)
            .map(str::to_owned)
            .collect();
        println!("[live_open_url_with] matching processes: {lines:#?}");
    }

    assert!(
        received.is_ok(),
        "expected launched browser `{}` to request {url}",
        target.id
    );
}
