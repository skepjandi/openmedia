use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::error::{Error, Result};

const FAILED: &str = "the provider did not return a key; try signing in again";

#[derive(Serialize)]
struct OpenRouterExchange<'a> {
    code: &'a str,
    code_verifier: &'a str,
    code_challenge_method: &'static str,
}

#[derive(Deserialize)]
struct OpenRouterKey {
    key: String,
}

#[derive(Deserialize)]
struct HuggingFaceToken {
    access_token: String,
}

pub fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| Error::Connection("could not reach the provider".to_owned()))
}

/// Trades an OpenRouter authorization code for the API key it mints (PKCE, no secret).
pub async fn openrouter_key(
    client: &reqwest::Client,
    endpoint: &str,
    code: &str,
    verifier: &str,
) -> Result<Zeroizing<String>> {
    let body = OpenRouterExchange {
        code,
        code_verifier: verifier,
        code_challenge_method: "S256",
    };
    let response = client
        .post(endpoint)
        .json(&body)
        .send()
        .await
        .map_err(|_| Error::Connection("could not reach the provider".to_owned()))?;
    let key: OpenRouterKey = parse(response).await?;
    Ok(Zeroizing::new(key.key))
}

/// Trades a Hugging Face authorization code for a user access token (public client, PKCE).
pub async fn hugging_face_token(
    client: &reqwest::Client,
    endpoint: &str,
    client_id: &str,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> Result<Zeroizing<String>> {
    let response = client
        .post(endpoint)
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("client_id", client_id),
            ("code_verifier", verifier),
        ])
        .send()
        .await
        .map_err(|_| Error::Connection("could not reach the provider".to_owned()))?;
    let token: HuggingFaceToken = parse(response).await?;
    Ok(Zeroizing::new(token.access_token))
}

/// Error bodies can echo request fields, so only the status is surfaced and the body is dropped.
async fn parse<T: for<'de> Deserialize<'de>>(response: reqwest::Response) -> Result<T> {
    if !response.status().is_success() {
        return Err(Error::Connection(FAILED.to_owned()));
    }
    response
        .json::<T>()
        .await
        .map_err(|_| Error::Connection(FAILED.to_owned()))
}

#[cfg(test)]
mod tests {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    use super::*;

    /// Serves one canned HTTP response and returns the request it received.
    async fn one_shot(
        status: &str,
        body: &'static str,
    ) -> (String, tokio::task::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("addr");
        let status = status.to_owned();
        let handle = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.expect("accept");
            let mut buffer = vec![0_u8; 8192];
            let read = stream.read(&mut buffer).await.expect("read");
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).await.expect("write");
            String::from_utf8_lossy(&buffer[..read]).into_owned()
        });
        (format!("http://{address}/token"), handle)
    }

    #[tokio::test]
    async fn openrouter_returns_the_minted_key_and_sends_the_verifier() {
        let (endpoint, server) = one_shot("200 OK", r#"{"key":"sk-or-test"}"#).await;
        let key = openrouter_key(
            &client().expect("client"),
            &endpoint,
            "the-code",
            "the-verifier",
        )
        .await
        .expect("key");
        assert_eq!(key.as_str(), "sk-or-test");
        let request = server.await.expect("join");
        assert!(request.contains("\"code_verifier\":\"the-verifier\""));
        assert!(request.contains("\"code_challenge_method\":\"S256\""));
    }

    #[tokio::test]
    async fn hugging_face_returns_the_access_token_and_sends_the_public_client_form() {
        let (endpoint, server) = one_shot("200 OK", r#"{"access_token":"hf_test"}"#).await;
        let token = hugging_face_token(
            &client().expect("client"),
            &endpoint,
            "client-1",
            "the-code",
            "http://127.0.0.1:4000/callback",
            "the-verifier",
        )
        .await
        .expect("token");
        assert_eq!(token.as_str(), "hf_test");
        let request = server.await.expect("join");
        assert!(request.contains("grant_type=authorization_code"));
        assert!(request.contains("code_verifier=the-verifier"));
        assert!(request.contains("client_id=client-1"));
    }

    #[tokio::test]
    async fn a_failed_exchange_never_surfaces_the_provider_body() {
        let (endpoint, _server) = one_shot("400 Bad Request", r#"{"error":"echo the-code"}"#).await;
        let error = openrouter_key(&client().expect("client"), &endpoint, "the-code", "v")
            .await
            .expect_err("refused");
        assert!(!error.to_string().contains("the-code"));
    }
}
