//! URL validation shared across pure Rust and NSH entry points.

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

    let Some((scheme_raw, after_colon)) = url.split_once(':') else {
        return Err(BrowserError::InvalidUrl {
            reason: format!("URL must include an explicit scheme ({url})"),
        });
    };

    if !is_valid_scheme(scheme_raw) {
        return Err(BrowserError::InvalidUrl {
            reason: format!("URL has an invalid scheme ({url})"),
        });
    }

    // Reject single-letter schemes such as `C:\...` or `d:tool.cmd` on Windows.
    if scheme_raw.len() == 1 {
        return Err(BrowserError::InvalidUrl {
            reason: format!("single-letter scheme `{scheme_raw}:` looks like a local path ({url})"),
        });
    }

    let scheme = scheme_raw.to_ascii_lowercase();
    if REFUSED_SCHEMES.contains(&scheme.as_str()) {
        return Err(BrowserError::InvalidUrl {
            reason: format!("`{scheme}:` URLs are not allowed"),
        });
    }

    if matches!(scheme.as_str(), "http" | "https") && !has_non_empty_http_host(after_colon) {
        return Err(BrowserError::InvalidUrl {
            reason: format!("`{scheme}:` URL must include a non-empty host ({url})"),
        });
    }

    Ok(())
}

fn is_valid_scheme(scheme: &str) -> bool {
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphabetic() && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn has_non_empty_http_host(after_colon: &str) -> bool {
    let Some(after_slashes) = after_colon.strip_prefix("//") else {
        return false;
    };
    let authority = after_slashes.split(['/', '?', '#']).next().unwrap_or_default();
    let host_port = authority.rsplit('@').next().unwrap_or_default();
    if host_port.is_empty() {
        return false;
    }
    if let Some(rest) = host_port.strip_prefix('[') {
        return rest.split_once(']').is_some_and(|(inside, _)| !inside.is_empty());
    }
    let host = host_port.split(':').next().unwrap_or_default();
    !host.is_empty()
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
