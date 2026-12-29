pub mod callback;
pub mod exchange;
pub mod pkce;
pub mod siwc;

use serde::{Deserialize, Serialize};
use url::Url;
use zeroize::Zeroizing;

use crate::error::{Error, Result};

use self::{
    callback::CALLBACK_PATH,
    pkce::{Pkce, random_token},
};

const OPENROUTER_AUTHORIZE: &str = "https://openrouter.ai/auth";
const OPENROUTER_KEYS: &str = "https://openrouter.ai/api/v1/auth/keys";
const HUGGING_FACE_AUTHORIZE: &str = "https://huggingface.co/oauth/authorize";
const HUGGING_FACE_TOKEN: &str = "https://huggingface.co/oauth/token";
const HUGGING_FACE_SCOPE: &str = "inference-api";
const NOT_CONFIGURED: &str = "this build has no Hugging Face sign-in; paste an API key instead";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OAuthProvider {
    OpenRouter,
    HuggingFace,
}

/// Runs one browser sign-in and returns the credential the provider issued. `open_browser`
/// receives the authorize URL; the caller decides how to open it. `hugging_face_client_id` is
/// the public client registered for this build and is only read for Hugging Face.
pub async fn sign_in(
    provider: OAuthProvider,
    hugging_face_client_id: &str,
    open_browser: impl FnOnce(&str) -> Result<()>,
) -> Result<Zeroizing<String>> {
    let pkce = Pkce::new()?;
    let (listener, port) = callback::bind().await?;
    match provider {
        OAuthProvider::OpenRouter => {
            let redirect = format!("http://localhost:{port}{CALLBACK_PATH}");
            let url = authorize_url(
                OPENROUTER_AUTHORIZE,
                &[
                    ("callback_url", redirect.as_str()),
                    ("code_challenge", pkce.challenge.as_str()),
                    ("code_challenge_method", "S256"),
                ],
            )?;
            open_browser(url.as_str())?;
            let code = callback::receive_code(listener, None).await?;
            exchange::openrouter_key(&exchange::client()?, OPENROUTER_KEYS, &code, &pkce.verifier)
                .await
        }
        OAuthProvider::HuggingFace => {
            if hugging_face_client_id.is_empty() {
                return Err(Error::Connection(NOT_CONFIGURED.to_owned()));
            }
            let state = random_token(16)?;
            let redirect = format!("http://127.0.0.1:{port}{CALLBACK_PATH}");
            let url = authorize_url(
                HUGGING_FACE_AUTHORIZE,
                &[
                    ("response_type", "code"),
                    ("client_id", hugging_face_client_id),
                    ("redirect_uri", redirect.as_str()),
                    ("scope", HUGGING_FACE_SCOPE),
                    ("state", state.as_str()),
                    ("code_challenge", pkce.challenge.as_str()),
                    ("code_challenge_method", "S256"),
                ],
            )?;
            open_browser(url.as_str())?;
            let code = callback::receive_code(listener, Some(&state)).await?;
            exchange::hugging_face_token(
                &exchange::client()?,
                HUGGING_FACE_TOKEN,
                hugging_face_client_id,
                &code,
                &redirect,
                &pkce.verifier,
            )
            .await
        }
    }
}

fn authorize_url(endpoint: &str, params: &[(&str, &str)]) -> Result<Url> {
    let mut url = Url::parse(endpoint)
        .map_err(|_| Error::Connection("could not start the sign-in".to_owned()))?;
    url.query_pairs_mut().extend_pairs(params.iter().copied());
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(url: &Url, name: &str) -> Option<String> {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    }

    #[tokio::test]
    async fn openrouter_sends_pkce_and_no_state() {
        let mut seen = None;
        let result = sign_in(OAuthProvider::OpenRouter, "", |url| {
            seen = Some(url.to_owned());
            Err(Error::Connection("stop before the browser".to_owned()))
        })
        .await;
        assert!(result.is_err());
        let url = Url::parse(&seen.expect("authorize URL")).expect("valid URL");
        assert_eq!(url.host_str(), Some("openrouter.ai"));
        assert_eq!(
            query(&url, "code_challenge_method").as_deref(),
            Some("S256")
        );
        assert!(query(&url, "code_challenge").is_some());
        assert!(query(&url, "state").is_none());
        assert!(query(&url, "callback_url").is_some_and(|value| {
            value.starts_with("http://localhost:") && value.ends_with("/callback")
        }));
    }

    #[tokio::test]
    async fn hugging_face_requests_inference_scope_and_a_state() {
        let mut seen = None;
        let result = sign_in(OAuthProvider::HuggingFace, "client-1", |url| {
            seen = Some(url.to_owned());
            Err(Error::Connection("stop before the browser".to_owned()))
        })
        .await;
        assert!(result.is_err());
        let url = Url::parse(&seen.expect("authorize URL")).expect("valid URL");
        assert_eq!(url.host_str(), Some("huggingface.co"));
        assert_eq!(query(&url, "scope").as_deref(), Some("inference-api"));
        assert_eq!(query(&url, "client_id").as_deref(), Some("client-1"));
        assert_eq!(query(&url, "response_type").as_deref(), Some("code"));
        assert!(query(&url, "state").is_some_and(|state| !state.is_empty()));
    }

    #[tokio::test]
    async fn hugging_face_without_a_build_client_id_is_refused_before_the_browser_opens() {
        let mut opened = false;
        let result = sign_in(OAuthProvider::HuggingFace, "", |_| {
            opened = true;
            Ok(())
        })
        .await;
        assert!(result.is_err());
        assert!(!opened);
    }
}
