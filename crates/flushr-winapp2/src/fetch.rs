//! Downloading winapp2.ini over HTTPS with the Windows TLS stack.

use std::time::Duration;

use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::MAX_FILE_BYTES;

/// Where the file is downloaded from by default.
pub const DEFAULT_URL: &str =
    "https://raw.githubusercontent.com/MoscaDotTo/Winapp2/master/Winapp2.ini";

/// Time allowed for a whole download.
pub const TIMEOUT: Duration = Duration::from_secs(30);

/// Redirects followed at most.
pub const MAX_REDIRECTS: u32 = 3;

/// Why a download failed.
#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    /// Only HTTPS is allowed (plain HTTP only to this machine).
    #[error("refusing `{url}`: only https:// addresses are allowed")]
    InsecureUrl {
        /// The address refused.
        url: String,
    },
    /// The server answered with an error status.
    #[error("the server answered with status {0}")]
    Status(u16),
    /// The file is larger than [`MAX_FILE_BYTES`].
    #[error("the file is larger than {MAX_FILE_BYTES} bytes")]
    TooLarge,
    /// The file is not UTF-8 text.
    #[error("the file is not UTF-8 text")]
    NotText,
    /// The connection or transfer failed.
    #[error("download failed: {0}")]
    Network(String),
}

/// Whether `url` may be fetched, and whether it is HTTPS.
fn check_url(url: &str) -> Result<bool, FetchError> {
    let insecure = || FetchError::InsecureUrl {
        url: url.to_owned(),
    };
    let (scheme, rest) = url.split_once("://").ok_or_else(insecure)?;
    if scheme.eq_ignore_ascii_case("https") {
        return Ok(true);
    }
    if !scheme.eq_ignore_ascii_case("http") {
        return Err(insecure());
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let authority = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = if let Some(bracketed) = authority.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or_default()
    };
    if host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1" {
        Ok(false)
    } else {
        Err(insecure())
    }
}

/// Downloads `url` and returns its text.
///
/// HTTPS uses schannel and the Windows certificate store; redirects must stay on HTTPS.
/// Plain HTTP is refused before connecting unless the host is this machine.
///
/// # Errors
///
/// See [`FetchError`].
pub fn fetch(url: &str) -> Result<String, FetchError> {
    let https = check_url(url)?;
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .max_redirects(MAX_REDIRECTS)
        .https_only(https)
        .user_agent(concat!("flushr/", env!("CARGO_PKG_VERSION")))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .new_agent();
    let mut response = agent.get(url).call().map_err(network)?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(MAX_FILE_BYTES as u64 + 1)
        .read_to_vec()
        .map_err(network)?;
    if bytes.len() > MAX_FILE_BYTES {
        return Err(FetchError::TooLarge);
    }
    String::from_utf8(bytes).map_err(|_| FetchError::NotText)
}

fn network(error: ureq::Error) -> FetchError {
    match error {
        ureq::Error::StatusCode(code) => FetchError::Status(code),
        ureq::Error::BodyExceedsLimit(_) => FetchError::TooLarge,
        other => FetchError::Network(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::{FetchError, check_url, fetch};

    #[test]
    fn only_https_or_loopback_http() {
        assert!(check_url("https://example.com/x").unwrap());
        assert!(!check_url("http://127.0.0.1:8080/x").unwrap());
        assert!(!check_url("http://localhost/x").unwrap());
        assert!(!check_url("http://[::1]:9/x").unwrap());
        for url in [
            "http://example.com/x",
            "http://127.0.0.1.example.com/x",
            "http://localhost@example.com/x",
            "ftp://example.com/x",
            "file:///C:/x",
            "example.com",
        ] {
            assert!(check_url(url).is_err(), "{url}");
        }
    }

    #[test]
    fn refused_without_connecting() {
        assert!(matches!(
            fetch("http://example.com/Winapp2.ini"),
            Err(FetchError::InsecureUrl { .. })
        ));
    }
}
