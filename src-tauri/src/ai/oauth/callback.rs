use std::time::Duration;

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use url::Url;

use crate::error::{Error, Result};

pub const CALLBACK_PATH: &str = "/callback";
pub const SIWC_CALLBACK_PATH: &str = "/auth/callback";
const MAX_REQUEST_BYTES: usize = 8 * 1024;
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(300);
const DECLINED: &str = "the sign-in was declined or did not finish";

/// Binds an ephemeral loopback port for the provider to redirect back to.
pub async fn bind() -> Result<(TcpListener, u16)> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|_| Error::Connection("could not open a local port for the sign-in".to_owned()))?;
    let port = listener
        .local_addr()
        .map_err(|_| Error::Connection("could not open a local port for the sign-in".to_owned()))?
        .port();
    Ok((listener, port))
}

/// What the provider's redirect carried: the authorization code and, when the provider
/// registers the client during sign-in, the client id it issued.
#[derive(Debug, PartialEq, Eq)]
pub struct Redirect {
    pub code: String,
    pub client_id: Option<String>,
}

/// Waits for the provider's redirect and returns the authorization code. When `expected_state`
/// is given the redirect must carry the same value; a mismatch is refused.
pub async fn receive_code(listener: TcpListener, expected_state: Option<&str>) -> Result<String> {
    receive_redirect(listener, CALLBACK_PATH, expected_state)
        .await
        .map(|redirect| redirect.code)
}

/// Like [`receive_code`] for a callback at `path`, also returning an issued client id.
pub async fn receive_redirect(
    listener: TcpListener,
    path: &str,
    expected_state: Option<&str>,
) -> Result<Redirect> {
    tokio::time::timeout(
        SIGN_IN_TIMEOUT,
        accept_redirect(listener, path, expected_state),
    )
    .await
    .map_err(|_| Error::Connection("the sign-in timed out; try again".to_owned()))?
}

async fn accept_redirect(
    listener: TcpListener,
    path: &str,
    expected_state: Option<&str>,
) -> Result<Redirect> {
    loop {
        let (mut stream, _) = listener
            .accept()
            .await
            .map_err(|_| Error::Connection(DECLINED.to_owned()))?;
        let mut buffer = vec![0_u8; MAX_REQUEST_BYTES];
        let read = stream.read(&mut buffer).await.unwrap_or(0);
        let Some(target) = request_target(&buffer[..read]) else {
            respond(&mut stream, 400, "Bad request").await;
            continue;
        };
        if target.path() != path {
            respond(&mut stream, 404, "Not found").await;
            continue;
        }
        let outcome = redirect_outcome(&target, expected_state);
        let (status, message) = match &outcome {
            Ok(_) => (
                200,
                "Signed in. You can close this tab and return to OpenMedia.",
            ),
            Err(_) => (
                400,
                "The sign-in did not finish. You can close this tab and try again.",
            ),
        };
        respond(&mut stream, status, message).await;
        return outcome;
    }
}

fn request_target(request: &[u8]) -> Option<Url> {
    let line = request.split(|byte| *byte == b'\n').next()?;
    let line = std::str::from_utf8(line).ok()?;
    let mut parts = line.split_whitespace();
    if parts.next()? != "GET" {
        return None;
    }
    let target = parts.next()?;
    Url::parse(&format!("http://127.0.0.1{target}")).ok()
}

fn redirect_outcome(target: &Url, expected_state: Option<&str>) -> Result<Redirect> {
    let param = |name: &str| {
        target
            .query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    if param("error").is_some() {
        return Err(Error::Connection(DECLINED.to_owned()));
    }
    if expected_state.is_some_and(|expected| param("state").as_deref() != Some(expected)) {
        return Err(Error::Connection(DECLINED.to_owned()));
    }
    let code = param("code").ok_or_else(|| Error::Connection(DECLINED.to_owned()))?;
    Ok(Redirect {
        code,
        client_id: param("client_id"),
    })
}

async fn respond(stream: &mut tokio::net::TcpStream, status: u16, message: &str) {
    let reason = if status == 200 { "OK" } else { "Error" };
    let body =
        format!("<!doctype html><meta charset=\"utf-8\"><title>OpenMedia</title><p>{message}</p>");
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes()).await;
    let _ = stream.write_all(body.as_bytes()).await;
    let _ = stream.shutdown().await;
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::{io::AsyncWriteExt, net::TcpStream};

    use super::*;

    async fn redirect(port: u16, path_and_query: &str) {
        let mut stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("connect");
        let request = format!("GET {path_and_query} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
        stream.write_all(request.as_bytes()).await.expect("write");
        let mut sink = Vec::new();
        let _ = tokio::io::AsyncReadExt::read_to_end(&mut stream, &mut sink).await;
    }

    #[tokio::test]
    async fn returns_the_code_when_state_matches() {
        let (listener, port) = bind().await.expect("bind");
        let waiter = tokio::spawn(receive_code(listener, Some("s1")));
        redirect(port, "/callback?code=abc&state=s1").await;
        assert_eq!(waiter.await.expect("join").expect("code"), "abc");
    }

    #[tokio::test]
    async fn refuses_a_mismatched_state() {
        let (listener, port) = bind().await.expect("bind");
        let waiter = tokio::spawn(receive_code(listener, Some("s1")));
        redirect(port, "/callback?code=abc&state=other").await;
        assert!(waiter.await.expect("join").is_err());
    }

    #[tokio::test]
    async fn accepts_no_state_when_none_was_sent() {
        let (listener, port) = bind().await.expect("bind");
        let waiter = tokio::spawn(receive_code(listener, None));
        redirect(port, "/callback?code=abc").await;
        assert_eq!(waiter.await.expect("join").expect("code"), "abc");
    }

    #[tokio::test]
    async fn an_error_redirect_is_a_declined_sign_in() {
        let (listener, port) = bind().await.expect("bind");
        let waiter = tokio::spawn(receive_code(listener, Some("s1")));
        redirect(port, "/callback?error=access_denied&state=s1").await;
        assert!(waiter.await.expect("join").is_err());
    }

    #[tokio::test]
    async fn ignores_requests_to_other_paths() {
        let (listener, port) = bind().await.expect("bind");
        let waiter = tokio::spawn(receive_code(listener, None));
        redirect(port, "/favicon.ico").await;
        redirect(port, "/callback?code=abc").await;
        assert_eq!(waiter.await.expect("join").expect("code"), "abc");
    }

    #[tokio::test]
    async fn returns_the_issued_client_id_on_the_given_path() {
        let (listener, port) = bind().await.expect("bind");
        let waiter = tokio::spawn(receive_redirect(listener, SIWC_CALLBACK_PATH, Some("s1")));
        redirect(port, "/callback?code=wrong&state=s1").await;
        redirect(port, "/auth/callback?code=abc&state=s1&client_id=oaiapp_1").await;
        assert_eq!(
            waiter.await.expect("join").expect("redirect"),
            Redirect {
                code: "abc".to_owned(),
                client_id: Some("oaiapp_1".to_owned()),
            }
        );
    }

    #[tokio::test]
    async fn times_out_without_a_redirect() {
        let (listener, _port) = bind().await.expect("bind");
        let result = tokio::time::timeout(
            Duration::from_millis(50),
            accept_redirect(listener, CALLBACK_PATH, None),
        )
        .await;
        assert!(result.is_err());
    }
}
