use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

use crate::{
    commands::{Secrets, save_key},
    error::{Error, Result},
    library::Library,
};

use super::{
    ProviderInput, ProviderKind,
    oauth::{OAuthProvider, sign_in, siwc},
    presets::{PRESETS, Preset, login_preset},
};

const HUGGING_FACE_CLIENT_ID: &str = env!("OPENMEDIA_HF_CLIENT_ID");

const SIWC_STORE_APPROVED: &str = env!("OPENMEDIA_SIWC_STORE_APPROVED");

pub fn siwc_available() -> bool {
    cfg!(any(windows, target_os = "linux")) || SIWC_STORE_APPROVED == "1"
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatGptStatus {
    available: bool,
    signed_in: bool,
    email: Option<String>,
}

#[tauri::command]
pub fn ai_presets() -> &'static [Preset] {
    PRESETS
}

/// Signs the provider in through its browser login and stores the credential it issues. The
/// provider must already exist and sit on the endpoint its login is registered for, so the
/// credential can only ever be sent to that host.
#[tauri::command]
pub async fn ai_oauth_login(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    id: Uuid,
    provider: OAuthProvider,
) -> Result<()> {
    let config = library.provider(id)?;
    let preset = login_preset(provider).ok_or(Error::InvalidProvider(
        "this provider has no sign-in in this build".to_owned(),
    ))?;
    if config.base_url != preset.base_url {
        return Err(Error::InvalidProvider(
            "this provider is not on the endpoint its sign-in uses".to_owned(),
        ));
    }
    let key = sign_in(provider, HUGGING_FACE_CLIENT_ID, |url| {
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|_| Error::Connection("could not open the browser for the sign-in".to_owned()))
    })
    .await?;
    save_key(&library, secrets.0.as_ref(), id, &key)
}

#[tauri::command]
pub fn ai_chatgpt_status(secrets: State<'_, Secrets>) -> Result<ChatGptStatus> {
    let store = secrets.0.as_ref();
    let signed_in = siwc::is_signed_in(store)?;
    Ok(ChatGptStatus {
        available: siwc_available(),
        signed_in,
        email: siwc::signed_in_email(store)?,
    })
}

#[tauri::command]
pub async fn ai_chatgpt_sign_in(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
) -> Result<()> {
    if !siwc_available() {
        return Err(Error::InvalidProvider(
            "ChatGPT sign-in is not available in this build".to_owned(),
        ));
    }
    siwc::sign_in(secrets.0.as_ref(), |url| {
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|_| Error::Connection("could not open the browser for the sign-in".to_owned()))
    })
    .await?;
    let settings = library.ai_settings()?;
    if settings
        .providers
        .iter()
        .any(|p| p.kind == ProviderKind::ChatGptPlan)
    {
        return Ok(());
    }
    let config = library.upsert_provider(ProviderInput {
        id: None,
        name: "ChatGPT".to_owned(),
        kind: ProviderKind::ChatGptPlan,
        base_url: siwc::RESOURCE.to_owned(),
        model: None,
    })?;
    if settings.active_id.is_none() {
        library.set_active_provider(Some(config.id))?;
    }
    Ok(())
}

#[tauri::command]
pub async fn ai_chatgpt_sign_out(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
) -> Result<()> {
    siwc::sign_out(secrets.0.as_ref()).await?;
    for provider in library.ai_settings()?.providers {
        if provider.kind == ProviderKind::ChatGptPlan {
            library.delete_provider(provider.id)?;
        }
    }
    Ok(())
}
