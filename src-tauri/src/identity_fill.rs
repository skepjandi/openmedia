//! Identity details in forms, filled from Page tools. `identity_fill.js` finds the fields of the
//! form in front of the person, and fills only the ones they picked, with the value Rust reads from
//! the identity. It runs in an isolated world and checks the page origin first. The page never
//! receives the identity, only the values of the picked fields.

use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_plugin_siteview::{EvaluateRequest, SiteviewExt};

use crate::error::{Error, Result};
use crate::fill;
use crate::identity::{Identity, Kind};

const IDENTITY_SCRIPT: &str = include_str!("identity_fill.js");

#[derive(Serialize)]
struct Config<'a> {
    mode: &'static str,
    origin: &'a str,
    picks: Vec<PickValue>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PickValue {
    index: usize,
    kind: Kind,
    value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormField {
    pub index: usize,
    pub kind: Kind,
    pub label: String,
}

#[derive(Deserialize)]
struct DetectAnswer {
    fields: Vec<FormField>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pick {
    pub index: usize,
    pub kind: Kind,
}

#[derive(Deserialize)]
struct FillAnswer {
    filled: usize,
}

fn script(config: &Config<'_>) -> Result<String> {
    let config = serde_json::to_string(config)
        .map_err(|_| Error::Vault("the identity fill could not be encoded"))?;
    Ok(format!("({IDENTITY_SCRIPT})({config});"))
}

/// The fields of the form in front of the person on the page at `url`, in page order. A page that
/// is not a secure page of a normal site is refused, so the shell can say why nothing is offered.
#[tauri::command]
pub async fn identity_detect(app: AppHandle, url: String) -> Result<Vec<FormField>> {
    let page = fill::page_origin(&url).ok_or(Error::PageNotSecure)?;
    let script = script(&Config {
        mode: "detect",
        origin: &page.origin,
        picks: Vec::new(),
    })?;
    let json = app.siteview().evaluate(EvaluateRequest {
        script,
        page_world: false,
    })?;
    Ok(serde_json::from_str::<DetectAnswer>(&json)
        .map(|answer| answer.fields)
        .unwrap_or_default())
}

/// Fills the picked fields of the form in front of the person with `identity`. Returns how many
/// fields were written; fields that already hold text are left alone.
#[tauri::command]
pub async fn identity_fill(
    app: AppHandle,
    url: String,
    identity: Identity,
    picks: Vec<Pick>,
) -> Result<usize> {
    let Some(page) = fill::page_origin(&url) else {
        return Ok(0);
    };
    let picks = picks
        .into_iter()
        .filter_map(|pick| {
            let value = identity.value(pick.kind);
            (!value.is_empty()).then_some(PickValue {
                index: pick.index,
                kind: pick.kind,
                value,
            })
        })
        .collect();
    let script = script(&Config {
        mode: "fill",
        origin: &page.origin,
        picks,
    })?;
    let json = app.siteview().evaluate(EvaluateRequest {
        script,
        page_world: false,
    })?;
    Ok(serde_json::from_str::<FillAnswer>(&json)
        .map(|answer| answer.filled)
        .unwrap_or(0))
}
