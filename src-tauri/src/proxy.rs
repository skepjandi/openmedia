use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::{Error, Result};

/// The proxy authentication values stored only in the OS secure store.
#[derive(Deserialize, Serialize)]
pub struct ProxyCredentials {
    pub username: String,
    pub password: String,
}

/// Validates the reader-entered proxy endpoint without allowing credentials or app-controlled
/// request parameters to be smuggled in the URL.
pub fn validate_proxy_url(value: &str) -> Result<String> {
    if value.len() > 2_048 || value.trim() != value {
        return Err(Error::InvalidProxy);
    }
    let authority = value
        .split_once("://")
        .map(|(_, rest)| rest.split(['/', '?', '#']).next().unwrap_or_default());
    let has_explicit_port = authority
        .and_then(|authority| authority.rsplit_once(':'))
        .is_some_and(|(_, port)| matches!(port.parse::<u16>(), Ok(1..=u16::MAX)));
    let url = Url::parse(value).map_err(|_| Error::InvalidProxy)?;
    if !matches!(url.scheme(), "http" | "https" | "socks5")
        || url.host_str().is_none()
        || !has_explicit_port
        || !url.username().is_empty()
        || url.password().is_some()
        || (url.path() != "" && url.path() != "/")
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(Error::InvalidProxy);
    }
    Ok(value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_supported_explicit_proxy_endpoints() {
        for url in [
            "http://proxy.example:8080",
            "http://proxy.example:80",
            "https://proxy.example:8443/",
            "socks5://[2001:db8::1]:1080",
        ] {
            assert!(validate_proxy_url(url).is_ok(), "{url}");
        }
    }

    #[test]
    fn refuses_unsafe_or_ambiguous_proxy_addresses() {
        for url in [
            "ftp://proxy.example:21",
            "http://proxy.example:0",
            "http://proxy.example",
            "http://user:password@proxy.example:8080",
            "http://proxy.example:8080/private",
            "http://proxy.example:8080?token=x",
            "http://proxy.example:8080#fragment",
            " http://proxy.example:8080",
        ] {
            assert!(validate_proxy_url(url).is_err(), "{url}");
        }
    }
}
