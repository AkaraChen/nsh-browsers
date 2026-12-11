//! URL validation shared across pure Rust and NSH entry points.

use url::Url;

use crate::BrowserError;

/// Maximum URL length accepted (16 KiB, matching `nsh_core::open_url::MAX_URL_LEN`).
pub(crate) const MAX_URL_LEN: usize = 16 * 1024;

/// URL schemes that are never launched externally.
const REFUSED_SCHEMES: &[&str] = &["javascript", "vbscript", "data", "blob", "file", "about", "asset"];

/// Validates `url` before passing it to an external browser process.
pub(crate) fn validate_url(url: &str) -> Result<(), BrowserError> {
    if url.is_empty() {
        return Err(BrowserError::InvalidUrl {
            reason: "URL cannot be empty".to_owned(),
        });
    }
    if url.len() > MAX_URL_LEN {
        return Err(BrowserError::InvalidUrl {
            reason: format!("URL exceeds maximum length of {MAX_URL_LEN} bytes (got {})", url.len()),
        });
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(BrowserError::InvalidUrl {
            reason: "URL cannot contain whitespace or control characters".to_owned(),
        });
    }

    let parsed = Url::parse(url).map_err(|err| BrowserError::InvalidUrl {
        reason: format!("malformed URL ({url}): {err}"),
    })?;

    let scheme = parsed.scheme();

    // Reject single-letter schemes such as `C:\...` or `d:tool.cmd` on Windows.
    if scheme.len() == 1 {
        return Err(BrowserError::InvalidUrl {
            reason: format!("single-letter scheme `{scheme}:` looks like a local path ({url})"),
        });
    }

    if REFUSED_SCHEMES.contains(&scheme) {
        return Err(BrowserError::InvalidUrl {
            reason: format!("`{scheme}:` URLs are not allowed"),
        });
    }

    if matches!(scheme, "http" | "https") {
        let has_valid_authority_prefix = url
            .get(scheme.len()..)
            .is_some_and(|rest| rest.starts_with("://") && !rest.starts_with(":///"));
        if !has_valid_authority_prefix || !parsed.has_host() {
            return Err(BrowserError::InvalidUrl {
                reason: format!("`{scheme}:` URL must include a non-empty host ({url})"),
            });
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_external_urls() {
        for url in [
            "https://example.com",
            "https://example.com/path?a=1&b=2#frag",
            "http://localhost:3000/callback",
            "http://[::1]:8080/health",
            "https://user@example.com/private",
            "mailto:ada@example.com?subject=Hello",
            "tel:+1-555-0100",
        ] {
            assert_eq!(validate_url(url), Ok(()), "expected valid URL: {url}");
        }
    }

    #[test]
    fn rejects_dangerous_or_malformed_urls() {
        for url in [
            "",
            "--remote-debugging-port=9222",
            "example.com",
            "/relative/path",
            "https://example.com/a b",
            "https://example.com/\n",
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "vbscript:msgbox(1)",
            "data:text/html,hi",
            "blob:https://example.com/1",
            "file:///etc/passwd",
            "about:blank",
            "asset:/icon.png",
            r"C:\Windows\System32\cmd.exe",
            "c:/windows/notepad.exe",
            "d:tool.cmd",
            "https://",
            "https:///path",
            "http://:8080/path",
            "https://user@/path",
            "http:example.com",
        ] {
            assert!(
                matches!(validate_url(url), Err(BrowserError::InvalidUrl { .. })),
                "expected invalid URL rejection for: {url}"
            );
        }
        let oversized = format!("https://example.com/{}", "a".repeat(MAX_URL_LEN));
        assert!(matches!(validate_url(&oversized), Err(BrowserError::InvalidUrl { .. })));
    }
}
