use serde::de::DeserializeOwned;
use tauri::{
    AppHandle, Runtime,
    plugin::{PluginApi, PluginHandle},
};

use crate::{Error, IconState, Result};

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_app_icon);

pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    api: PluginApi<R, C>,
) -> Result<AppIcon<R>> {
    #[cfg(target_os = "ios")]
    let handle = api.register_ios_plugin(init_plugin_app_icon)?;
    #[cfg(target_os = "android")]
    let handle = api.register_android_plugin("surf.openmedia.appicon", "AppIconPlugin")?;
    Ok(AppIcon { handle })
}

pub struct AppIcon<R: Runtime> {
    handle: PluginHandle<R>,
}

impl<R: Runtime> AppIcon<R> {
    /// `all` names every alternative the app ships: Android has to look each one up, iOS ignores it.
    pub fn current(&self, all: &[&str]) -> Result<IconState> {
        self.handle
            .run_mobile_plugin("currentIcon", serde_json::json!({ "all": all }))
            .map_err(Error::from)
    }

    /// `None` goes back to the icon the app ships with.
    pub fn set(&self, name: Option<&str>, all: &[&str]) -> Result<IconState> {
        self.handle
            .run_mobile_plugin("setIcon", serde_json::json!({ "name": name, "all": all }))
            .map_err(Error::from)
    }
}
