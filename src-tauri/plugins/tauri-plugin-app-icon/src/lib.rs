use tauri::{
    Manager, Runtime,
    plugin::{Builder, TauriPlugin},
};

mod error;

#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod mobile;

use serde::{Deserialize, Serialize};

pub use error::{Error, Result};

#[cfg(desktop)]
pub use desktop::AppIcon;
#[cfg(mobile)]
pub use mobile::AppIcon;

/// Which icon the home screen shows now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IconState {
    /// False where the system cannot switch icons, so the app offers no choice.
    pub supported: bool,
    /// The chosen alternative, or `None` for the icon the app ships with.
    pub name: Option<String>,
}

pub trait AppIconExt<R: Runtime> {
    fn app_icon(&self) -> &AppIcon<R>;
}

impl<R: Runtime, T: Manager<R>> AppIconExt<R> for T {
    fn app_icon(&self) -> &AppIcon<R> {
        self.state::<AppIcon<R>>().inner()
    }
}

/// Registers no commands: the plugin is Rust-only, so neither the shell nor a site view can
/// change the icon without the Pro check the app command makes first.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("app-icon")
        .setup(|app, api| {
            #[cfg(mobile)]
            let app_icon = mobile::init(app, api)?;
            #[cfg(desktop)]
            let app_icon = desktop::init(app, api)?;
            app.manage(app_icon);
            Ok(())
        })
        .build()
}
