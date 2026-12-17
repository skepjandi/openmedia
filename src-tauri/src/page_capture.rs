//! Saving the open page as a picture: what is on screen, or on iOS the whole page. The picture is
//! written to a cache folder first, then saved with a dialog (desktop) or handed to the share sheet
//! (mobile). Nothing is written while Incognito is on, and the picture never leaves the device.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_siteview::capture::capture_file_name;
use tauri_plugin_siteview::validate::parse_web_url;
use tauri_plugin_siteview::{CaptureCapabilities, CaptureMode, SiteviewExt};

use crate::error::{Error, Result};
use crate::incognito::Incognito;

const CAPTURE_DIR: &str = "page-captures";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SaveOutcome {
    Saved,
    #[cfg(mobile)]
    Shared,
    Cancelled,
}

#[tauri::command]
pub fn page_capture_capabilities() -> CaptureCapabilities {
    CaptureCapabilities::current()
}

#[tauri::command]
pub async fn save_page_image(
    app: AppHandle,
    incognito: State<'_, Incognito>,
    url: String,
    mode: CaptureMode,
) -> Result<SaveOutcome> {
    if incognito.is_active() {
        return Err(Error::PageCaptureInIncognito);
    }
    let url = parse_web_url(&url)?;
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| Error::PageCapture(e.to_string()))?
        .join(CAPTURE_DIR);
    clear_dir(&dir)?;
    std::fs::create_dir_all(&dir)?;
    let file_name = capture_file_name(url.host_str(), now_unix_seconds());
    let path = dir.join(&file_name);
    let capture_app = app.clone();
    let capture_path = path.clone();
    tokio::task::spawn_blocking(move || capture_app.siteview().capture_page(mode, &capture_path))
        .await
        .map_err(|e| Error::PageCapture(e.to_string()))??;
    share_or_save(&app, path, file_name).await
}

fn clear_dir(dir: &Path) -> Result<()> {
    match std::fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn now_unix_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() as i64)
}

#[cfg(desktop)]
async fn share_or_save(app: &AppHandle, path: PathBuf, file_name: String) -> Result<SaveOutcome> {
    use tauri_plugin_dialog::DialogExt;
    let dialog_app = app.clone();
    tokio::task::spawn_blocking(move || -> Result<SaveOutcome> {
        let picked = dialog_app
            .dialog()
            .file()
            .set_file_name(&file_name)
            .add_filter("PNG image", &["png"])
            .blocking_save_file();
        let outcome = match picked {
            Some(target) => {
                let target = target
                    .into_path()
                    .map_err(|e| Error::PageCapture(e.to_string()))?;
                std::fs::copy(&path, &target)?;
                SaveOutcome::Saved
            }
            None => SaveOutcome::Cancelled,
        };
        std::fs::remove_file(&path)?;
        Ok(outcome)
    })
    .await
    .map_err(|e| Error::PageCapture(e.to_string()))?
}

#[cfg(mobile)]
async fn share_or_save(app: &AppHandle, path: PathBuf, _file_name: String) -> Result<SaveOutcome> {
    let share_app = app.clone();
    tokio::task::spawn_blocking(move || share_app.siteview().share_file(&path))
        .await
        .map_err(|e| Error::PageCapture(e.to_string()))??;
    Ok(SaveOutcome::Shared)
}
