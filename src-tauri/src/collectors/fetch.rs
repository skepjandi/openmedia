//! The network side of an `http` collector: one HTTPS GET from Rust. The request carries no
//! cookies, no referrer and no credentials, follows a few redirects that stay on HTTPS, and reads
//! at most `MAX_BODY_BYTES` of the answer.

use std::sync::LazyLock;
use std::time::Duration;

use reqwest::redirect::Policy;
use reqwest::{Client, header};

use crate::error::{Error, Result};

const MAX_BODY_BYTES: usize = 1 << 20;
const MAX_REDIRECTS: usize = 3;
const TIMEOUT: Duration = Duration::from_secs(15);

fn failure(message: &str) -> Error {
    Error::Collector(message.to_owned())
}

static CLIENT: LazyLock<std::result::Result<Client, String>> = LazyLock::new(|| {
    Client::builder()
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() >= MAX_REDIRECTS || attempt.url().scheme() != "https" {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .referer(false)
        .timeout(TIMEOUT)
        .user_agent("OpenMedia")
        .build()
        .map_err(|error| error.to_string())
});

pub async fn get(url: &str) -> Result<String> {
    let client = CLIENT
        .as_ref()
        .map_err(|error| Error::Collector(format!("the network client failed: {error}")))?;
    let mut response = client
        .get(url)
        .header(
            header::ACCEPT,
            "application/json, text/plain;q=0.9, */*;q=0.1",
        )
        .send()
        .await
        .map_err(|_| failure("the address could not be reached"))?;
    if !response.status().is_success() {
        return Err(Error::Collector(format!(
            "the server answered {}",
            response.status().as_u16()
        )));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_BODY_BYTES as u64)
    {
        return Err(failure("the answer is too large"));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| failure("the connection was lost"))?
    {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err(failure("the answer is too large"));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}
