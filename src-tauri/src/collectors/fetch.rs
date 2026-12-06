//! The network side of a collector: one HTTPS GET from Rust. The request carries no cookies, no
//! referrer and no credentials. Names that resolve to a private, loopback or link-local address
//! are refused, redirects stay on the same site, and the answer is read up to a size cap.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::Policy;
use reqwest::{Client, StatusCode, header};
use url::Url;

use super::Fetched;
use crate::error::{Error, Result};

const MAX_BODY_BYTES: usize = 4 << 20;
const MAX_REDIRECTS: usize = 3;
const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_RETRY_AFTER: Duration = Duration::from_secs(30);
const RETRY_PAUSE: Duration = Duration::from_secs(2);

fn failure(message: &str) -> Error {
    Error::Collector(message.to_owned())
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(mapped) => is_public_v4(mapped),
            None => is_public_v6(ip),
        },
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_multicast()
        || a == 0
        || (a == 100 && (64..128).contains(&b))
        || (a == 198 && (18..20).contains(&b))
        || a >= 240)
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let first = ip.segments()[0];
    !(ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (first & 0xfe00) == 0xfc00
        || (first & 0xffc0) == 0xfe80
        || (first == 0x2001 && ip.segments()[1] == 0x0db8))
}

/// Resolves names through the system and keeps only public addresses, so a public-looking host
/// name cannot point the app at something on the user's own network.
struct PublicResolver;

impl Resolve for PublicResolver {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let addresses: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|address| is_public(address.ip()))
                .collect();
            if addresses.is_empty() {
                return Err("the host resolves to a non-public address".into());
            }
            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}

fn same_site(left: &str, right: &str) -> bool {
    let strip = |host: &str| host.strip_prefix("www.").unwrap_or(host).to_owned();
    strip(left) == strip(right)
}

static CLIENT: LazyLock<std::result::Result<Client, String>> = LazyLock::new(|| {
    Client::builder()
        .redirect(Policy::custom(|attempt| {
            let stays = attempt.url().scheme() == "https"
                && attempt.previous().len() < MAX_REDIRECTS
                && attempt
                    .previous()
                    .last()
                    .and_then(Url::host_str)
                    .zip(attempt.url().host_str())
                    .is_some_and(|(from, to)| same_site(from, to));
            if stays {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .referer(false)
        .timeout(TIMEOUT)
        .dns_resolver(Arc::new(PublicResolver))
        .user_agent(concat!(
            "OpenMedia/",
            env!("CARGO_PKG_VERSION"),
            " (+https://github.com/skepjandi/openmedia)"
        ))
        .build()
        .map_err(|error| error.to_string())
});

fn retry_after(response: &reqwest::Response) -> Option<Duration> {
    response
        .headers()
        .get(header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
        .map(|wait| wait.min(MAX_RETRY_AFTER))
}

/// GETs `url`, retrying once after a timeout, a 429 or a 5xx. Redirects to another site and
/// non-text answers are errors.
pub async fn get(url: &Url) -> Result<Fetched> {
    let mut wait = None;
    for attempt in 0..2 {
        if let Some(pause) = wait.take() {
            tokio::time::sleep(pause).await;
        }
        match get_once(url).await {
            Ok(fetched) => return Ok(fetched),
            Err(Attempt::Retry(pause)) if attempt == 0 => wait = Some(pause),
            Err(Attempt::Retry(_)) => return Err(failure("the site did not answer in time")),
            Err(Attempt::Fatal(error)) => return Err(error),
        }
    }
    Err(failure("the site did not answer in time"))
}

enum Attempt {
    Retry(Duration),
    Fatal(Error),
}

impl From<Error> for Attempt {
    fn from(error: Error) -> Self {
        Self::Fatal(error)
    }
}

async fn get_once(url: &Url) -> std::result::Result<Fetched, Attempt> {
    let client = CLIENT
        .as_ref()
        .map_err(|error| Error::Collector(format!("the network client failed: {error}")))?;
    let mut response = client
        .get(url.clone())
        .header(
            header::ACCEPT,
            "text/html,application/xhtml+xml,application/json;q=0.9,*/*;q=0.5",
        )
        .send()
        .await
        .map_err(|error| {
            if error.is_timeout() || error.is_connect() {
                Attempt::Retry(RETRY_PAUSE)
            } else {
                Attempt::Fatal(failure("the address could not be reached"))
            }
        })?;
    let status = response.status();
    if status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error() {
        return Err(Attempt::Retry(
            retry_after(&response).unwrap_or(RETRY_PAUSE),
        ));
    }
    if !status.is_success() {
        return Err(Attempt::Fatal(Error::Collector(format!(
            "the server answered {}",
            status.as_u16()
        ))));
    }
    let final_url = response.url().clone();
    let textual = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_none_or(|kind| {
            let kind = kind.to_ascii_lowercase();
            kind.contains("html")
                || kind.contains("json")
                || kind.contains("xml")
                || kind.starts_with("text/")
        });
    if !textual {
        return Err(failure("the answer is not a web page or JSON").into());
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_BODY_BYTES as u64)
    {
        return Err(failure("the answer is too large").into());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| Attempt::Retry(RETRY_PAUSE))?
    {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err(failure("the answer is too large").into());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Fetched {
        url: final_url,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_and_special_addresses_are_not_public() {
        for ip in [
            "127.0.0.1",
            "10.0.0.5",
            "192.168.1.1",
            "169.254.1.1",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:10.0.0.1",
        ] {
            assert!(
                !is_public(ip.parse().unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))),
                "{ip}"
            );
        }
        for ip in ["8.8.8.8", "1.1.1.1", "2606:4700:4700::1111"] {
            assert!(
                is_public(ip.parse().unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))),
                "{ip}"
            );
        }
    }

    #[test]
    fn redirects_may_only_add_or_drop_www() {
        assert!(same_site("example.com", "www.example.com"));
        assert!(same_site("www.example.com", "example.com"));
        assert!(!same_site("example.com", "evil.example.org"));
    }
}
