use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::header::CONTENT_TYPE;
use ring::signature;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;
use zeroize::{Zeroize, Zeroizing};

use crate::error::{Error, Result};
use crate::secrets::SecretStore;

use super::{
    callback::{self, SIWC_CALLBACK_PATH},
    exchange,
    pkce::{Pkce, random_token},
};

pub const ISSUER: &str = "https://auth.openai.com";
pub const AUTHORIZE: &str = "https://auth.openai.com/api/accounts/authorize";
pub const TOKEN: &str = "https://auth.openai.com/api/accounts/oauth/token";
pub const DISCOVERY: &str = "https://auth.openai.com/.well-known/openid-configuration";
pub const RESOURCE: &str = "https://api.openai.com/v1";
pub const IDENTITY_SCOPE: &str = "openid profile email";
pub const PLAN_SCOPE: &str = "offline_access resource.invoke chatgpt.tokens.use.direct";
pub const PLAN_USE_SCOPE: &str = "chatgpt.tokens.use.direct";
pub const REGISTRATION_CLIENT: &str = "dynamic_agent_client";

const SIGN_IN_FAILED: &str = "the ChatGPT sign-in did not finish; try again";
const PLAN_USE_OFF: &str = "ChatGPT plan use was not allowed for this sign-in";
const SIGNATURE_FAILED: &str = "the ChatGPT sign-in could not be verified";

pub struct AuthorizeRequest<'a> {
    pub client_id: &'a str,
    pub agent_name_hint: Option<&'a str>,
    pub ext_agent_host_id: &'a str,
    pub id_token_hint: Option<&'a str>,
    pub login_hint: Option<&'a str>,
    pub redirect_uri: &'a str,
    pub state: &'a str,
    pub nonce: &'a str,
    pub code_challenge: &'a str,
}

pub fn authorize_url(request: &AuthorizeRequest) -> Result<Url> {
    let mut url =
        Url::parse(AUTHORIZE).map_err(|_| Error::Connection(SIGN_IN_FAILED.to_owned()))?;
    {
        let mut query = url.query_pairs_mut();
        query.append_pair("client_id", request.client_id);
        if let Some(name) = request.agent_name_hint {
            query.append_pair("agent_name_hint", name);
        }
        query.append_pair("ext_agent_host_id", request.ext_agent_host_id);
        if let Some(token) = request.id_token_hint {
            query.append_pair("id_token_hint", token);
        }
        if let Some(email) = request.login_hint {
            query.append_pair("login_hint", email);
        }
        query
            .append_pair("response_type", "code")
            .append_pair("redirect_uri", request.redirect_uri)
            .append_pair("scope", &format!("{IDENTITY_SCOPE} {PLAN_SCOPE}"))
            .append_pair("resource", RESOURCE)
            .append_pair("state", request.state)
            .append_pair("nonce", request.nonce)
            .append_pair("code_challenge_method", "S256")
            .append_pair("code_challenge", request.code_challenge);
    }
    Ok(url)
}

pub fn redirect_uri(port: u16) -> String {
    format!("http://127.0.0.1:{port}{SIWC_CALLBACK_PATH}")
}

pub fn code_exchange_form(
    client_id: &str,
    code: &str,
    verifier: &str,
    redirect_uri: &str,
) -> String {
    form(&[
        ("grant_type", "authorization_code"),
        ("client_id", client_id),
        ("code", code),
        ("code_verifier", verifier),
        ("redirect_uri", redirect_uri),
        ("resource", RESOURCE),
    ])
}

pub fn refresh_form(client_id: &str, refresh_token: &str) -> String {
    form(&[
        ("grant_type", "refresh_token"),
        ("client_id", client_id),
        ("refresh_token", refresh_token),
        ("resource", RESOURCE),
    ])
}

pub fn revoke_form(client_id: &str, refresh_token: &str) -> String {
    form(&[
        ("token", refresh_token),
        ("token_type_hint", "refresh_token"),
        ("client_id", client_id),
    ])
}

fn form(pairs: &[(&str, &str)]) -> String {
    url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(pairs)
        .finish()
}

#[derive(Debug, Clone, Deserialize)]
pub struct Discovery {
    pub revocation_endpoint: String,
    pub jwks_uri: String,
    pub issuer: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Jwk {
    pub kid: Option<String>,
    pub kty: String,
    pub n: String,
    pub e: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Jwks {
    pub keys: Vec<Jwk>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityClaims {
    pub subject: String,
    pub email: Option<String>,
}

pub fn verify_id_token(
    token: &str,
    jwks: &Jwks,
    client_id: &str,
    nonce: &str,
    now: u64,
) -> Result<IdentityClaims> {
    let mut parts = token.split('.');
    let (Some(header_b64), Some(payload_b64), Some(signature_b64), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(Error::Connection(SIGNATURE_FAILED.to_owned()));
    };
    let header: Value = decode_json(header_b64)?;
    if header.get("alg").and_then(Value::as_str) != Some("RS256") {
        return Err(Error::Connection(SIGNATURE_FAILED.to_owned()));
    }
    let kid = header.get("kid").and_then(Value::as_str);
    let jwk = jwks
        .keys
        .iter()
        .find(|key| key.kty == "RSA" && (kid.is_none() || key.kid.as_deref() == kid))
        .ok_or_else(|| Error::Connection(SIGNATURE_FAILED.to_owned()))?;
    let modulus = decode_b64(&jwk.n)?;
    let exponent = decode_b64(&jwk.e)?;
    let public_key = rsa_public_key_der(&modulus, &exponent);
    let signed = format!("{header_b64}.{payload_b64}");
    let signature_bytes = decode_b64(signature_b64)?;
    signature::UnparsedPublicKey::new(&signature::RSA_PKCS1_2048_8192_SHA256, public_key)
        .verify(signed.as_bytes(), &signature_bytes)
        .map_err(|_| Error::Connection(SIGNATURE_FAILED.to_owned()))?;

    let claims: Value = decode_json(payload_b64)?;
    if claims.get("iss").and_then(Value::as_str) != Some(ISSUER) {
        return Err(Error::Connection(SIGNATURE_FAILED.to_owned()));
    }
    let audiences: Vec<&str> = match claims.get("aud") {
        Some(Value::String(one)) => vec![one.as_str()],
        Some(Value::Array(many)) => many.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    if !audiences.contains(&client_id) {
        return Err(Error::Connection(SIGNATURE_FAILED.to_owned()));
    }
    let expires = claims.get("exp").and_then(Value::as_u64).unwrap_or(0);
    if expires <= now {
        return Err(Error::Connection(SIGNATURE_FAILED.to_owned()));
    }
    if claims.get("nonce").and_then(Value::as_str) != Some(nonce) {
        return Err(Error::Connection(SIGNATURE_FAILED.to_owned()));
    }
    let subject = claims
        .get("sub")
        .and_then(Value::as_str)
        .filter(|sub| !sub.is_empty())
        .ok_or_else(|| Error::Connection(SIGNATURE_FAILED.to_owned()))?;
    Ok(IdentityClaims {
        subject: subject.to_owned(),
        email: claims
            .get("email")
            .and_then(Value::as_str)
            .map(str::to_owned),
    })
}

fn decode_json(part: &str) -> Result<Value> {
    serde_json::from_slice(&decode_b64(part)?)
        .map_err(|_| Error::Connection(SIGNATURE_FAILED.to_owned()))
}

fn decode_b64(part: &str) -> Result<Vec<u8>> {
    URL_SAFE_NO_PAD
        .decode(part)
        .map_err(|_| Error::Connection(SIGNATURE_FAILED.to_owned()))
}

fn rsa_public_key_der(modulus: &[u8], exponent: &[u8]) -> Vec<u8> {
    let body = [der_integer(modulus), der_integer(exponent)].concat();
    tlv(0x30, &body)
}

fn der_integer(value: &[u8]) -> Vec<u8> {
    let first_significant = value
        .iter()
        .position(|byte| *byte != 0)
        .unwrap_or(value.len().saturating_sub(1));
    let trimmed = &value[first_significant..];
    let mut body = Vec::with_capacity(trimmed.len() + 1);
    if trimmed.first().is_some_and(|byte| byte & 0x80 != 0) {
        body.push(0);
    }
    body.extend_from_slice(trimmed);
    tlv(0x02, &body)
}

fn tlv(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let len = body.len();
    if len < 0x80 {
        out.push(len as u8);
    } else {
        let bytes = len.to_be_bytes();
        let skip = bytes.iter().take_while(|byte| **byte == 0).count();
        out.push(0x80 | (bytes.len() - skip) as u8);
        out.extend_from_slice(&bytes[skip..]);
    }
    out.extend_from_slice(body);
    out
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct TokenSet {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub id_token: Option<String>,
    pub expires_in: u64,
    pub scopes: Vec<String>,
}

pub fn parse_token_set(body: &Value) -> Result<TokenSet> {
    let access_token = body
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
        .ok_or_else(|| Error::Connection(SIGN_IN_FAILED.to_owned()))?;
    let scopes = body
        .get("scope")
        .and_then(Value::as_str)
        .map(granted_scopes)
        .unwrap_or_default();
    Ok(TokenSet {
        access_token: access_token.to_owned(),
        refresh_token: body
            .get("refresh_token")
            .and_then(Value::as_str)
            .map(str::to_owned),
        id_token: body
            .get("id_token")
            .and_then(Value::as_str)
            .map(str::to_owned),
        expires_in: body
            .get("expires_in")
            .and_then(Value::as_u64)
            .unwrap_or(3600),
        scopes,
    })
}

pub fn granted_scopes(scope: &str) -> Vec<String> {
    scope.split_whitespace().map(str::to_owned).collect()
}

pub fn require_plan_use(scopes: &[String]) -> Result<()> {
    if scopes.iter().any(|scope| scope == PLAN_USE_SCOPE) {
        Ok(())
    } else {
        Err(Error::Connection(PLAN_USE_OFF.to_owned()))
    }
}

pub fn unusable_refresh(code: &str) -> bool {
    matches!(
        code,
        "invalid_grant"
            | "invalid_refresh_token"
            | "token_expired"
            | "refresh_token_expired"
            | "refresh_token_invalidated"
            | "refresh_token_reused"
    )
}

pub const SECRET_NAME: &str = "ai-oauth:chatgpt";
const HOST_SECRET_NAME: &str = "ai-oauth:chatgpt-host";
const AGENT_NAME: &str = "OpenMedia";
const REFRESH_SKEW_SECS: u64 = 60;

static REFRESH_LOCK: LazyLock<tokio::sync::Mutex<()>> =
    LazyLock::new(|| tokio::sync::Mutex::new(()));

#[derive(Serialize, Deserialize)]
struct Session {
    client_id: String,
    ext_agent_host_id: String,
    access_token: String,
    refresh_token: String,
    expires_at: u64,
    email: Option<String>,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.access_token.zeroize();
        self.refresh_token.zeroize();
    }
}

fn sign_in_error() -> Error {
    Error::Connection(SIGN_IN_FAILED.to_owned())
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

fn pinned(url: &str) -> Result<&str> {
    match url.strip_prefix(ISSUER) {
        Some(rest) if rest.starts_with('/') => Ok(url),
        _ => Err(sign_in_error()),
    }
}

async fn get_json<T: DeserializeOwned>(client: &reqwest::Client, url: &str) -> Result<T> {
    let response = client.get(url).send().await.map_err(|_| sign_in_error())?;
    if !response.status().is_success() {
        return Err(sign_in_error());
    }
    response.json().await.map_err(|_| sign_in_error())
}

async fn post_form(client: &reqwest::Client, url: &str, body: String) -> Result<reqwest::Response> {
    client
        .post(url)
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(body)
        .send()
        .await
        .map_err(|_| sign_in_error())
}

fn save(store: &dyn SecretStore, session: &Session) -> Result<()> {
    let json = Zeroizing::new(serde_json::to_string(session).map_err(|_| sign_in_error())?);
    store.set_named(SECRET_NAME, &json)
}

fn load(store: &dyn SecretStore) -> Result<Option<Session>> {
    let Some(json) = store.get_named(SECRET_NAME)? else {
        return Ok(None);
    };
    serde_json::from_str(&json)
        .map(Some)
        .map_err(|_| sign_in_error())
}

pub fn is_signed_in(store: &dyn SecretStore) -> Result<bool> {
    Ok(store.get_named(SECRET_NAME)?.is_some())
}

pub fn signed_in_email(store: &dyn SecretStore) -> Result<Option<String>> {
    Ok(load(store)?.and_then(|session| session.email.clone()))
}

/// The identifier OpenAI asks for per installation: made once, kept across sign-ins and
/// sign-outs, and sent only to OpenAI's authorize endpoint.
fn host_id(store: &dyn SecretStore) -> Result<String> {
    if let Some(existing) = store.get_named(HOST_SECRET_NAME)? {
        return Ok(existing.to_string());
    }
    let created = format!("urn:uuid:{}", uuid::Uuid::new_v4());
    store.set_named(HOST_SECRET_NAME, &created)?;
    Ok(created)
}

pub async fn sign_in(
    store: &dyn SecretStore,
    open_browser: impl FnOnce(&str) -> Result<()>,
) -> Result<()> {
    let client = exchange::client()?;
    let discovery: Discovery = get_json(&client, DISCOVERY).await?;
    if discovery.issuer != ISSUER {
        return Err(sign_in_error());
    }
    let jwks: Jwks = get_json(&client, pinned(&discovery.jwks_uri)?).await?;
    let pkce = Pkce::new()?;
    let state = random_token(16)?;
    let nonce = random_token(16)?;
    let ext_agent_host_id = host_id(store)?;
    let (listener, port) = callback::bind().await?;
    let redirect = redirect_uri(port);
    let url = authorize_url(&AuthorizeRequest {
        client_id: REGISTRATION_CLIENT,
        agent_name_hint: Some(AGENT_NAME),
        ext_agent_host_id: &ext_agent_host_id,
        id_token_hint: None,
        login_hint: None,
        redirect_uri: &redirect,
        state: &state,
        nonce: &nonce,
        code_challenge: &pkce.challenge,
    })?;
    open_browser(url.as_str())?;
    let redirected = callback::receive_redirect(listener, SIWC_CALLBACK_PATH, Some(&state)).await?;
    let client_id = redirected
        .client_id
        .filter(|issued| issued != REGISTRATION_CLIENT)
        .ok_or_else(sign_in_error)?;
    let response = post_form(
        &client,
        TOKEN,
        code_exchange_form(&client_id, &redirected.code, &pkce.verifier, &redirect),
    )
    .await?;
    if !response.status().is_success() {
        return Err(sign_in_error());
    }
    let body: Value = response.json().await.map_err(|_| sign_in_error())?;
    let tokens = parse_token_set(&body)?;
    require_plan_use(&tokens.scopes)?;
    let id_token = tokens.id_token.as_deref().ok_or_else(sign_in_error)?;
    let claims = verify_id_token(id_token, &jwks, &client_id, &nonce, now_secs())?;
    let refresh_token = tokens.refresh_token.ok_or_else(sign_in_error)?;
    save(
        store,
        &Session {
            client_id,
            ext_agent_host_id,
            access_token: tokens.access_token,
            refresh_token,
            expires_at: now_secs() + tokens.expires_in,
            email: claims.email,
        },
    )
}

pub async fn access_token(store: &dyn SecretStore) -> Result<Zeroizing<String>> {
    let _guard = REFRESH_LOCK.lock().await;
    let mut session = load(store)?.ok_or(Error::NoKey)?;
    if session.expires_at > now_secs() + REFRESH_SKEW_SECS {
        return Ok(Zeroizing::new(session.access_token.clone()));
    }
    let client = exchange::client()?;
    let response = post_form(
        &client,
        TOKEN,
        refresh_form(&session.client_id, &session.refresh_token),
    )
    .await?;
    if !response.status().is_success() {
        let code = response
            .json::<Value>()
            .await
            .ok()
            .and_then(|body| body.get("error").and_then(Value::as_str).map(str::to_owned));
        if code.as_deref().is_some_and(unusable_refresh) {
            store.delete_named(SECRET_NAME)?;
        }
        return Err(sign_in_error());
    }
    let body: Value = response.json().await.map_err(|_| sign_in_error())?;
    let tokens = parse_token_set(&body)?;
    session.access_token.zeroize();
    session.access_token = tokens.access_token;
    if let Some(rotated) = tokens.refresh_token {
        session.refresh_token.zeroize();
        session.refresh_token = rotated;
    }
    session.expires_at = now_secs() + tokens.expires_in;
    save(store, &session)?;
    Ok(Zeroizing::new(session.access_token.clone()))
}

pub async fn sign_out(store: &dyn SecretStore) -> Result<()> {
    let _guard = REFRESH_LOCK.lock().await;
    if let Some(session) = load(store).ok().flatten() {
        revoke_best_effort(&session.client_id, &session.refresh_token).await;
    }
    store.delete_named(SECRET_NAME)
}

async fn revoke_best_effort(client_id: &str, refresh_token: &str) {
    let Ok(client) = exchange::client() else {
        return;
    };
    let Ok(discovery) = get_json::<Discovery>(&client, DISCOVERY).await else {
        return;
    };
    let Ok(endpoint) = pinned(&discovery.revocation_endpoint) else {
        return;
    };
    let _ = post_form(&client, endpoint, revoke_form(client_id, refresh_token)).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    const N: &str = "vRzaMR93EHSBqqrtAqGJup07DawF0Q2tLTBWvON11t1Tvdb7QFdrWhB7OpWLhYfPYyW9ryA-w3LvGNhrZCefB0lA9Z_UkMNSp48gbfAasEwLA6Wkt28Psl66XPpJNn760QWJHSE63O8TY0gcIQJi8DkhjITXOOZ7OWxuanT-T3uU7hPzFEjQfdgvgH5g9gvFuwWOx9NptAd1_9oHOjJmI95EkeTzpCC73f-9KsU0uJABs5DA3QY1NQ8F3m0Rq9xaaOjsHx8TN8HtP0HtdUC0h9obUHbA_oX_2epDhPevfi7mSldAaafmQlYzIVDhAbvBSSm1kFis1Im5XCr6fJtg_w";
    const FIXTURE_TOKEN: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImZpeHR1cmUtMSIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImF1ZCI6ImFwcF9maXh0dXJlIiwic3ViIjoidXNlci1maXh0dXJlIiwiZW1haWwiOiJmaXh0dXJlQGV4YW1wbGUuaW52YWxpZCIsIm5vbmNlIjoibi1maXh0dXJlIiwiaWF0IjoxODAwMDAwMDAwLCJleHAiOjQxMDI0NDQ4MDB9.cCXQx-Ui97gUIod3eb9m7UrTTXyoriBCiMZYklSeRVjsYRVdCRLvab8xCcpuiRRzVj9Eq1TCElCjoKl4U4_hq7aSUaI3PcvPtvfodXRQhuPYmNLePF-cMwKvPcbQ1ccQmluuNckgSZMsSBl8pNCwuaUwUT72NNEg-lQBY_nQzb6WDp-7omfJ_lgxkFHP0tQBsUM_IcQikMW80RPo_E9JsQqhQpEoXLNCLlBSGlWz5UphClzv82znd46gMQQZBp5fuJc_m7PmaBI09qnyfa9vncTbCUS0qLo-dD1f_5uLArZFjlhp2fibO4ZJbeQIA0ayo0hYWFJxaCckYtk7uKIz_g";

    fn jwks() -> Jwks {
        Jwks {
            keys: vec![Jwk {
                kid: Some("fixture-1".to_owned()),
                kty: "RSA".to_owned(),
                n: N.to_owned(),
                e: "AQAB".to_owned(),
            }],
        }
    }

    fn request<'a>() -> AuthorizeRequest<'a> {
        AuthorizeRequest {
            client_id: "app_fixture",
            agent_name_hint: Some("OpenMedia"),
            ext_agent_host_id: "host-1",
            id_token_hint: None,
            login_hint: None,
            redirect_uri: "http://127.0.0.1:1455/callback",
            state: "s1",
            nonce: "n-fixture",
            code_challenge: "c1",
        }
    }

    fn param(url: &Url, name: &str) -> Option<String> {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    }

    #[test]
    fn the_host_id_is_a_uuid_urn_made_once_and_kept() {
        let store = crate::secrets::MemoryStore::default();
        let first = host_id(&store).unwrap();
        assert!(first.starts_with("urn:uuid:"));
        assert!(uuid::Uuid::parse_str(first.trim_start_matches("urn:uuid:")).is_ok());
        assert_eq!(host_id(&store).unwrap(), first);
    }

    #[test]
    fn authorize_url_carries_the_siwc_parameters() {
        let url = authorize_url(&request()).expect("url");
        assert_eq!(url.host_str(), Some("auth.openai.com"));
        assert_eq!(url.path(), "/api/accounts/authorize");
        assert_eq!(param(&url, "ext_agent_host_id").as_deref(), Some("host-1"));
        assert_eq!(param(&url, "resource").as_deref(), Some(RESOURCE));
        assert_eq!(
            param(&url, "code_challenge_method").as_deref(),
            Some("S256")
        );
        assert_eq!(
            param(&url, "redirect_uri").as_deref(),
            Some("http://127.0.0.1:1455/callback")
        );
        let scope = param(&url, "scope").expect("scope");
        assert!(granted_scopes(&scope).contains(&PLAN_USE_SCOPE.to_owned()));
        assert!(param(&url, "id_token_hint").is_none());
    }

    #[test]
    fn returning_sign_in_sends_the_hint_and_no_name() {
        let mut req = request();
        req.client_id = "oaiapp_issued";
        req.agent_name_hint = None;
        req.id_token_hint = Some("old.id.token");
        let url = authorize_url(&req).expect("url");
        assert_eq!(param(&url, "client_id").as_deref(), Some("oaiapp_issued"));
        assert!(param(&url, "agent_name_hint").is_none());
        assert_eq!(
            param(&url, "id_token_hint").as_deref(),
            Some("old.id.token")
        );
    }

    #[test]
    fn redirect_uses_loopback_ip_and_the_siwc_path() {
        assert_eq!(redirect_uri(1455), "http://127.0.0.1:1455/auth/callback");
    }

    #[test]
    fn exchange_form_sends_the_issued_client_and_resource() {
        let body = code_exchange_form(
            "oaiapp_issued",
            "code1",
            "ver",
            "http://127.0.0.1:1/callback",
        );
        assert!(body.contains("grant_type=authorization_code"));
        assert!(body.contains("client_id=oaiapp_issued"));
        assert!(body.contains("resource=https%3A%2F%2Fapi.openai.com%2Fv1"));
        assert!(!body.contains("client_secret"));
    }

    #[test]
    fn refresh_form_omits_scope() {
        let body = refresh_form("oaiapp_issued", "rt");
        assert!(body.contains("grant_type=refresh_token"));
        assert!(!body.contains("scope="));
    }

    #[test]
    fn a_valid_id_token_yields_the_subject() {
        let claims = verify_id_token(
            FIXTURE_TOKEN,
            &jwks(),
            "app_fixture",
            "n-fixture",
            1_800_000_000,
        )
        .expect("ok");
        assert_eq!(claims.subject, "user-fixture");
        assert_eq!(claims.email.as_deref(), Some("fixture@example.invalid"));
    }

    #[test]
    fn a_token_for_another_client_is_refused() {
        assert!(
            verify_id_token(FIXTURE_TOKEN, &jwks(), "other", "n-fixture", 1_800_000_000).is_err()
        );
    }

    #[test]
    fn a_nonce_mismatch_is_refused() {
        assert!(
            verify_id_token(
                FIXTURE_TOKEN,
                &jwks(),
                "app_fixture",
                "other",
                1_800_000_000
            )
            .is_err()
        );
    }

    #[test]
    fn an_expired_token_is_refused() {
        assert!(
            verify_id_token(
                FIXTURE_TOKEN,
                &jwks(),
                "app_fixture",
                "n-fixture",
                4_102_444_801
            )
            .is_err()
        );
    }

    #[test]
    fn a_tampered_payload_is_refused() {
        let mut parts: Vec<&str> = TOKEN.split('.').collect();
        let forged = URL_SAFE_NO_PAD.encode(br#"{"iss":"https://auth.openai.com","aud":"app_fixture","sub":"attacker","nonce":"n-fixture","exp":4102444800}"#);
        parts[1] = &forged;
        let token = parts.join(".");
        assert!(
            verify_id_token(&token, &jwks(), "app_fixture", "n-fixture", 1_800_000_000).is_err()
        );
    }

    #[test]
    fn a_token_signed_by_an_unknown_key_is_refused() {
        let mut keys = jwks();
        keys.keys[0].kid = Some("other-kid".to_owned());
        assert!(
            verify_id_token(
                FIXTURE_TOKEN,
                &keys,
                "app_fixture",
                "n-fixture",
                1_800_000_000
            )
            .is_err()
        );
    }

    #[test]
    fn plan_use_requires_its_scope() {
        let granted = granted_scopes("openid profile email offline_access");
        assert!(require_plan_use(&granted).is_err());
        let granted = granted_scopes(&format!("openid {PLAN_USE_SCOPE}"));
        assert!(require_plan_use(&granted).is_ok());
    }

    #[test]
    fn token_set_keeps_the_rotated_refresh_token() {
        let body = serde_json::json!({
            "access_token": "at",
            "refresh_token": "rt2",
            "expires_in": 3600,
            "scope": "openid chatgpt.tokens.use.direct"
        });
        let set = parse_token_set(&body).expect("set");
        assert_eq!(set.refresh_token.as_deref(), Some("rt2"));
        assert_eq!(set.scopes.len(), 2);
    }

    #[test]
    fn only_dead_refresh_codes_clear_the_session() {
        assert!(unusable_refresh("invalid_grant"));
        assert!(unusable_refresh("refresh_token_reused"));
        assert!(!unusable_refresh("temporarily_unavailable"));
    }
}
