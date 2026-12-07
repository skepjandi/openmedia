//! The network side of a collector: one HTTPS GET from Rust. The request carries no cookies, no
//! referrer and no credentials. Names that resolve to a private, loopback or link-local address
//! are refused, redirects stay on the same site, and the answer is read up to a size cap.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::Policy;
use reqwest::{Client, StatusCode, header};
use url::Url;

use super::Fetched;
use super::block::{self, Kind};
use crate::error::{Error, Result};

const MAX_BODY_BYTES: usize = 4 << 20;
const BLOCK_SCAN_BYTES: usize = 64 << 10;
const MAX_REDIRECTS: usize = 3;
const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_RETRY_AFTER: Duration = Duration::from_secs(30);
/// Pauses before the second, third and fourth try of one page. A server that asks for longer wins.
const BACKOFF: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(6),
    Duration::from_secs(15),
];
const MAX_ATTEMPTS: usize = BACKOFF.len() + 1;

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
        .default_headers(default_headers())
        .user_agent(concat!(
            "Mozilla/5.0 (compatible; OpenMedia/",
            env!("CARGO_PKG_VERSION"),
            "; +https://github.com/skepjandi/openmedia)"
        ))
        .build()
        .map_err(|error| error.to_string())
});

fn default_headers() -> header::HeaderMap {
    let mut headers = header::HeaderMap::new();
    headers.insert(
        header::ACCEPT_LANGUAGE,
        header::HeaderValue::from_static("en-US,en;q=0.9"),
    );
    headers
}

fn retry_after(headers: &header::HeaderMap) -> Option<Duration> {
    headers
        .get(header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
        .map(|wait| wait.min(MAX_RETRY_AFTER))
}

/// The wait before try `attempt + 2`: the schedule's step, or what the server asked for if longer,
/// plus up to a quarter more so a fleet of devices does not come back in step.
fn pause(attempt: usize, asked: Option<Duration>) -> Duration {
    let base = BACKOFF
        .get(attempt)
        .copied()
        .unwrap_or(BACKOFF[BACKOFF.len() - 1]);
    jittered(asked.map_or(base, |asked| asked.max(base)))
}

fn jittered(pause: Duration) -> Duration {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.subsec_nanos());
    pause + pause.mul_f64(f64::from(nanos % 250) / 1000.0)
}

/// GETs `url`. A timeout, a dropped connection, a 429 and a 5xx are retried up to three times
/// with a growing pause (the server's `Retry-After` wins when it asks for longer). A browser check,
/// a refusal, a redirect to another site and a non-text answer are final.
pub async fn get(url: &Url) -> Result<Fetched> {
    for attempt in 0..MAX_ATTEMPTS {
        match get_once(url).await {
            Ok(fetched) => return Ok(fetched),
            Err(Attempt::Fatal(error)) => return Err(error),
            Err(Attempt::Retry { error, .. }) if attempt + 1 == MAX_ATTEMPTS => return Err(error),
            Err(Attempt::Retry { asked, .. }) => tokio::time::sleep(pause(attempt, asked)).await,
        }
    }
    Err(Error::Unreachable("the site did not answer in time"))
}

enum Attempt {
    Retry {
        asked: Option<Duration>,
        error: Error,
    },
    Fatal(Error),
}

impl Attempt {
    fn retry(error: Error) -> Self {
        Self::Retry { asked: None, error }
    }
}

impl From<Error> for Attempt {
    fn from(error: Error) -> Self {
        Self::Fatal(error)
    }
}

/// Up to `cap` bytes of what the server sent, for recognising a block page.
async fn read_prefix(response: &mut reqwest::Response, cap: usize) -> String {
    let mut body = Vec::new();
    while body.len() < cap {
        match response.chunk().await {
            Ok(Some(chunk)) => body.extend_from_slice(&chunk),
            _ => break,
        }
    }
    body.truncate(cap);
    String::from_utf8_lossy(&body).into_owned()
}

async fn refused(response: &mut reqwest::Response, status: StatusCode) -> Attempt {
    let headers = response.headers().clone();
    let asked = retry_after(&headers);
    let prefix = read_prefix(response, BLOCK_SCAN_BYTES).await;
    let answered = Error::Collector(format!("the server answered {}", status.as_u16()));
    match block::detect_response(status.as_u16(), &headers, &prefix) {
        Some(found) if found.kind == Kind::RateLimited => Attempt::Retry {
            asked,
            error: Error::Blocked(found),
        },
        Some(found) => Attempt::Fatal(Error::Blocked(found)),
        None if status.is_server_error() => Attempt::Retry {
            asked,
            error: answered,
        },
        None => Attempt::Fatal(answered),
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
                Attempt::retry(Error::Unreachable("the site did not answer in time"))
            } else {
                Attempt::Fatal(Error::Unreachable("the address could not be reached"))
            }
        })?;
    let status = response.status();
    if !status.is_success() {
        return Err(refused(&mut response, status).await);
    }
    let final_url = response.url().clone();
    let kind = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_ascii_lowercase);
    let textual = kind.as_deref().is_none_or(|kind| {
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
        .map_err(|_| Attempt::retry(Error::Unreachable("the connection dropped while reading")))?
    {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err(failure("the answer is too large").into());
        }
        body.extend_from_slice(&chunk);
    }
    let body = String::from_utf8_lossy(&body).into_owned();
    let is_json = kind.as_deref().is_some_and(|kind| kind.contains("json"));
    if !is_json && let Some(found) = block::detect_page(&body) {
        return Err(Attempt::Fatal(Error::Blocked(found)));
    }
    Ok(Fetched {
        url: final_url,
        body,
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

    #[test]
    fn retries_wait_longer_each_time_and_honour_what_the_server_asked() {
        for (attempt, base) in [(0, 2), (1, 6), (2, 15), (9, 15)] {
            let waited = pause(attempt, None);
            assert!(waited >= Duration::from_secs(base), "{attempt}: {waited:?}");
            assert!(
                waited <= Duration::from_secs(base).mul_f64(1.25),
                "{attempt}"
            );
        }
        assert!(pause(0, Some(Duration::from_secs(20))) >= Duration::from_secs(20));
        assert!(pause(2, Some(Duration::from_secs(1))) >= Duration::from_secs(15));
    }

    #[test]
    fn retry_after_is_read_in_seconds_and_capped() {
        let mut headers = header::HeaderMap::new();
        headers.insert(header::RETRY_AFTER, header::HeaderValue::from_static("7"));
        assert_eq!(retry_after(&headers), Some(Duration::from_secs(7)));
        headers.insert(
            header::RETRY_AFTER,
            header::HeaderValue::from_static("3600"),
        );
        assert_eq!(retry_after(&headers), Some(MAX_RETRY_AFTER));
        headers.insert(
            header::RETRY_AFTER,
            header::HeaderValue::from_static("Wed, 21 Oct 2026 07:28:00 GMT"),
        );
        assert_eq!(retry_after(&headers), None);
    }
}
