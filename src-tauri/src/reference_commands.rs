//! The reference overlay's commands. The image is chosen and read here, never by the page; each
//! command then runs one of `reference_overlay.rs`'s fixed scripts in the tab in front, through the
//! plugin's Rust-only `evaluate`. The reader's settings are kept per site, by registrable domain,
//! from the tab's own address rather than anything the page reports.

use std::io::Read;

use tauri::{AppHandle, State};
use tauri_plugin_siteview::{SiteviewExt, site::registrable_domain, validate::parse_web_url};

use crate::ai::agent::Page;
use crate::commands::SessionPage;
use crate::error::{Error, Result};
use crate::library::Library;
use crate::reference_overlay::{
    Layer, MAX_IMAGE_BYTES, Settings, Status, parse_status, read_script, sniff, start_script,
    stop_script, update_script,
};

/// The tab in front and the site its settings are kept under.
struct Active {
    session: String,
    site: String,
}

fn active(app: &AppHandle) -> Result<Active> {
    let session = app
        .siteview()
        .list_sessions()
        .into_iter()
        .find(|session| session.active)
        .ok_or_else(|| Error::Connection("The active tab could not be read.".into()))?;
    let url = parse_web_url(&session.url)?;
    let site = url
        .host_str()
        .and_then(registrable_domain)
        .ok_or_else(|| Error::Recipe("the page has no site name to save settings under".into()))?;
    Ok(Active {
        session: session.session,
        site,
    })
}

/// The settings the reader kept for the site in front; the defaults when there are none.
#[tauri::command]
pub async fn reference_settings(app: AppHandle, library: State<'_, Library>) -> Result<Settings> {
    library.reference_settings(&active(&app)?.site)
}

/// Keeps the settings for the site in front and restyles the overlay on the page, if one is up.
#[tauri::command]
pub async fn reference_update(
    app: AppHandle,
    library: State<'_, Library>,
    layer: State<'_, Layer>,
    settings: Settings,
) -> Result<Status> {
    let settings = settings.checked()?;
    let active = active(&app)?;
    library.set_reference_settings(&active.site, Some(settings))?;
    if layer.current()?.as_deref() != Some(active.session.as_str()) {
        return Ok(Status::Idle);
    }
    let answer = SessionPage {
        app: &app,
        session: &active.session,
    }
    .evaluate(update_script(settings)?)?;
    Ok(parse_status(&answer))
}

#[cfg(desktop)]
#[tauri::command]
pub async fn reference_pick(
    app: AppHandle,
    library: State<'_, Library>,
    layer: State<'_, Layer>,
    settings: Settings,
) -> Result<Status> {
    use tauri_plugin_dialog::DialogExt;
    let settings = settings.checked()?;
    let active = active(&app)?;
    let picked = tokio::task::spawn_blocking({
        let app = app.clone();
        move || -> Result<Option<(&'static str, Vec<u8>)>> {
            let Some(picked) = app
                .dialog()
                .file()
                .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif"])
                .blocking_pick_file()
            else {
                return Ok(None);
            };
            let path = picked
                .into_path()
                .map_err(|_| Error::InvalidReferenceImage)?;
            let mut bytes = Vec::new();
            std::fs::File::open(&path)
                .map_err(|_| Error::InvalidReferenceImage)?
                .take(MAX_IMAGE_BYTES + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| Error::InvalidReferenceImage)?;
            if bytes.len() as u64 > MAX_IMAGE_BYTES {
                return Err(Error::InvalidReferenceImage);
            }
            let mime = sniff(&bytes).ok_or(Error::InvalidReferenceImage)?;
            Ok(Some((mime, bytes)))
        }
    })
    .await
    .map_err(|_| Error::InvalidReferenceImage)??;
    let Some((mime, bytes)) = picked else {
        return Ok(Status::Idle);
    };
    let script = start_script(mime, &bytes, settings)?;
    library.set_reference_settings(&active.site, Some(settings))?;
    if let Some(previous) = layer.begin(active.session.clone())? {
        if previous != active.session {
            let _ = (SessionPage {
                app: &app,
                session: &previous,
            })
            .evaluate(stop_script());
        }
    }
    let answer = SessionPage {
        app: &app,
        session: &active.session,
    }
    .evaluate(script)?;
    Ok(parse_status(&answer))
}

#[cfg(not(desktop))]
#[tauri::command]
pub async fn reference_pick(_settings: Settings) -> Result<Status> {
    Err(Error::ReferenceDesktopOnly)
}

/// Asks the page whether the overlay is still up. Gone if the tab has moved on or the page
/// refuses to answer.
#[tauri::command]
pub async fn reference_read(app: AppHandle, layer: State<'_, Layer>) -> Result<Status> {
    let Some(session) = layer.current()? else {
        return Ok(Status::Idle);
    };
    let answer = SessionPage {
        app: &app,
        session: &session,
    }
    .evaluate(read_script());
    let status = match answer {
        Ok(answer) => parse_status(&answer),
        Err(_) => Status::Idle,
    };
    if status == Status::Idle {
        layer.end()?;
    }
    Ok(status)
}

/// Takes the overlay off the page it is on.
#[tauri::command]
pub async fn reference_stop(app: AppHandle, layer: State<'_, Layer>) -> Result<()> {
    if let Some(session) = layer.end()? {
        let _ = (SessionPage {
            app: &app,
            session: &session,
        })
        .evaluate(stop_script());
    }
    Ok(())
}
