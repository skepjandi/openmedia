//! Handing a file the app made (a backup, a QR picture, a block list) to the user. On desktop a
//! save dialog; on mobile the system share sheet, where "Save to Files" is one of the choices. A
//! page cannot do this itself: a download link on a blob does nothing in the mobile web views.

use std::path::{Path, PathBuf};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::error::{Error, Result};

const EXPORT_DIR: &str = "exports";
const MAX_FILE_NAME_BYTES: usize = 120;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SaveOutcome {
    Saved,
    #[cfg(mobile)]
    Shared,
    Cancelled,
}

#[tauri::command]
pub async fn save_export_file(
    app: AppHandle,
    file_name: String,
    data: String,
) -> Result<SaveOutcome> {
    let file_name = checked_file_name(&file_name)?;
    let bytes = STANDARD
        .decode(data)
        .map_err(|error| Error::Export(error.to_string()))?;
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|error| Error::Export(error.to_string()))?
        .join(EXPORT_DIR)
        .join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(&file_name);
    let result = match std::fs::write(&path, bytes) {
        Ok(()) => share_or_save(&app, path, file_name).await,
        Err(error) => Err(error.into()),
    };
    if let Err(error) = std::fs::remove_dir_all(&dir)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        return Err(Error::Export(error.to_string()));
    }
    result
}

fn checked_file_name(name: &str) -> Result<String> {
    let plain = Path::new(name).file_name().and_then(|part| part.to_str());
    let valid = plain == Some(name)
        && !name.is_empty()
        && name.len() <= MAX_FILE_NAME_BYTES
        && !name.starts_with('.')
        && !name.chars().any(char::is_control);
    if valid {
        Ok(name.to_owned())
    } else {
        Err(Error::Export("the file name is not valid".to_owned()))
    }
}

#[cfg(desktop)]
pub(crate) async fn share_or_save(
    app: &AppHandle,
    path: PathBuf,
    file_name: String,
) -> Result<SaveOutcome> {
    use tauri_plugin_dialog::DialogExt;
    let dialog_app = app.clone();
    tokio::task::spawn_blocking(move || -> Result<SaveOutcome> {
        let mut dialog = dialog_app.dialog().file().set_file_name(&file_name);
        if let Some(extension) = Path::new(&file_name).extension().and_then(|e| e.to_str()) {
            dialog = dialog.add_filter(extension.to_uppercase(), &[extension]);
        }
        let outcome = match dialog.blocking_save_file() {
            Some(target) => {
                let target = target
                    .into_path()
                    .map_err(|error| Error::Export(error.to_string()))?;
                std::fs::copy(&path, &target)?;
                SaveOutcome::Saved
            }
            None => SaveOutcome::Cancelled,
        };
        Ok(outcome)
    })
    .await
    .map_err(|error| Error::Export(error.to_string()))?
}

#[cfg(mobile)]
pub(crate) async fn share_or_save(
    app: &AppHandle,
    path: PathBuf,
    _file_name: String,
) -> Result<SaveOutcome> {
    use tauri_plugin_siteview::SiteviewExt;
    let share_app = app.clone();
    tokio::task::spawn_blocking(move || share_app.siteview().share_file(&path))
        .await
        .map_err(|error| Error::Export(error.to_string()))??;
    Ok(SaveOutcome::Shared)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_file_name_is_accepted() {
        assert_eq!(
            checked_file_name("openmedia-backup-2026-12-19.json")
                .ok()
                .as_deref(),
            Some("openmedia-backup-2026-12-19.json")
        );
    }

    #[test]
    fn a_path_a_hidden_name_or_an_empty_name_is_refused() {
        for name in [
            "",
            "../x.json",
            "a/b.json",
            ".hidden",
            "a\nb.json",
            "..",
            "/etc/passwd",
        ] {
            assert!(checked_file_name(name).is_err(), "{name:?} was accepted");
        }
        assert!(checked_file_name(&"a".repeat(MAX_FILE_NAME_BYTES + 1)).is_err());
    }
}
