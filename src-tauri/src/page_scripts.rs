//! Tauri runs a plugin's page script in every web view, the site views included. The opener's
//! script cancels every `target=_blank` link and the dialog plugin's replaces `alert` and `confirm`;
//! both then call a command a site may not use. On a site that made such links dead and `confirm`
//! always true, since it answered with a promise. The app needs neither: it calls both from Rust.

use tauri::{Runtime, plugin::Plugin};

pub fn opener<R: Runtime>() -> impl Plugin<R> + 'static {
    tauri_plugin_opener::Builder::new()
        .open_js_links_on_click(false)
        .build()
}

#[cfg(desktop)]
pub fn dialog<R: Runtime>() -> impl Plugin<R> + 'static {
    RustOnly(tauri_plugin_dialog::init())
}

/// A plugin that only Rust uses: it is set up as usual, but adds no page script and no commands.
#[cfg(desktop)]
struct RustOnly<R: Runtime>(tauri::plugin::TauriPlugin<R>);

#[cfg(desktop)]
impl<R: Runtime> Plugin<R> for RustOnly<R> {
    fn name(&self) -> &'static str {
        self.0.name()
    }

    fn initialize(
        &mut self,
        app: &tauri::AppHandle<R>,
        config: serde_json::Value,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.0.initialize(app, config)
    }
}

#[cfg(all(test, desktop))]
mod tests {
    use super::*;

    #[test]
    fn neither_plugin_puts_a_script_in_a_site() {
        assert!(opener::<tauri::Wry>().initialization_script_2().is_none());
        assert!(dialog::<tauri::Wry>().initialization_script_2().is_none());
    }
}
