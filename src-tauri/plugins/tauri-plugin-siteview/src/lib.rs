use tauri::{
    Manager, Runtime,
    plugin::{Builder, TauriPlugin},
};

pub mod capture;
pub mod clear;
mod commands;
mod error;
#[cfg(any(mobile, desktop))]
mod events;
mod gate;
mod header;
mod models;
pub mod recording;
pub mod site;
pub mod validate;

#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod mobile;

pub use capture::{CaptureCapabilities, CaptureMode, CapturedPage};
pub use clear::{ClearBrowsingRequest, ClearCapabilities, DataKind};
pub use error::{Error, Result};
#[cfg(mobile)]
pub use events::BACKGROUND_REFRESH_EVENT;
pub use events::HTTP_REQUEST_EVENT;
pub use events::NAVIGATION_REFUSED_EVENT;
pub use events::SESSION_ERROR_EVENT;
pub use gate::NavigationGate;
pub use header::{Header, HeaderPolicy};
pub use models::*;

#[cfg(desktop)]
pub use desktop::Siteview;
#[cfg(mobile)]
pub use mobile::Siteview;

/// The Android secret store. Android has no `keyring` backend, so the plugin's Android side
/// keeps the key in the Android Keystore.
#[cfg(target_os = "android")]
pub use mobile::AndroidSecretStore;

pub trait SiteviewExt<R: Runtime> {
    fn siteview(&self) -> &Siteview<R>;
}

impl<R: Runtime, T: Manager<R>> SiteviewExt<R> for T {
    fn siteview(&self) -> &Siteview<R> {
        self.state::<Siteview<R>>().inner()
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("siteview")
        .invoke_handler(tauri::generate_handler![
            commands::open,
            commands::activate,
            commands::close,
            commands::set_rect,
            commands::set_layout,
            commands::set_interactive_regions,
            commands::set_covered,
            commands::navigate,
            commands::go_back,
            commands::go_forward,
            commands::reload,
            commands::stop,
            commands::dismiss_failure,
            commands::set_color_scheme,
            commands::fetch_favicon,
            commands::set_content_rule_lists,
            commands::set_document_start_script,
            commands::notify,
            commands::set_focus_gate,
        ])
        .setup(|app, api| {
            #[cfg(mobile)]
            let siteview = mobile::init(app, api)?;
            #[cfg(desktop)]
            let siteview = desktop::init(app, api)?;
            app.manage(siteview);
            Ok(())
        })
        .build()
}
