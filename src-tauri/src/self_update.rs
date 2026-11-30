//! Replaces the desktop app itself, for builds distributed outside the stores. The store builds
//! (iOS, Android, Mac App Store) are updated by their store, which forbids self-replacement, so
//! they are compiled without the `self-update` feature and these commands answer
//! `SelfUpdateUnavailable`. `scripts/updater.mjs app` builds and publishes the feature-enabled
//! builds; `latest.json` on the repository's latest release tells them what is new, and the
//! updater plugin checks its Minisign signature before anything is installed.
//!
//! Only the shell can start either step: the plugin's own JS commands carry no capability.

use serde::Serialize;
use tauri::{AppHandle, Runtime};

use crate::error::{Error, Result};

const AVAILABLE: bool = cfg!(all(desktop, feature = "self-update"));

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    version: String,
    /// Whether this build can replace itself; false for store builds, which the store updates.
    self_update: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Available {
    version: String,
    notes: Option<String>,
}

#[tauri::command]
pub fn app_info<R: Runtime>(app: AppHandle<R>) -> Info {
    Info {
        version: app.package_info().version.to_string(),
        self_update: AVAILABLE,
    }
}

#[cfg(all(desktop, feature = "self-update"))]
async fn newest<R: Runtime>(app: &AppHandle<R>) -> Result<Option<tauri_plugin_updater::Update>> {
    use tauri_plugin_updater::UpdaterExt;

    let unreachable = |_| Error::Connection("Could not check for updates.".into());
    app.updater()
        .map_err(unreachable)?
        .check()
        .await
        .map_err(unreachable)
}

#[tauri::command]
pub async fn app_update_check<R: Runtime>(app: AppHandle<R>) -> Result<Option<Available>> {
    #[cfg(all(desktop, feature = "self-update"))]
    {
        Ok(newest(&app).await?.map(|update| Available {
            version: update.version,
            notes: update.body,
        }))
    }
    #[cfg(not(all(desktop, feature = "self-update")))]
    {
        let _ = app;
        Err(Error::SelfUpdateUnavailable)
    }
}

/// Downloads the update, installs it, and restarts the app.
#[tauri::command]
pub async fn app_update_install<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    #[cfg(all(desktop, feature = "self-update"))]
    {
        let Some(update) = newest(&app).await? else {
            return Ok(());
        };
        update
            .download_and_install(|_, _| {}, || {})
            .await
            .map_err(|_| Error::Connection("The update could not be installed.".into()))?;
        app.restart()
    }
    #[cfg(not(all(desktop, feature = "self-update")))]
    {
        let _ = app;
        Err(Error::SelfUpdateUnavailable)
    }
}
