//! What Windows and Linux do the same way: Tauri's own webview calls plus the page's callbacks.

use std::{
    collections::HashMap,
    path::Path,
    process::Command,
    sync::{Mutex, PoisonError},
};

use tauri::{AppHandle, Runtime, Webview, webview::WebviewBuilder};
use url::Url;
use uuid::Uuid;

use super::{PageSnapshot, Track, history};
use crate::{ContentRuleList, Error, FailureReason, Rect, Result};

/// The system web view's own user agent is one sites already accept for sign-in.
pub const USER_AGENT: Option<&str> = None;

/// Request-level blocking is not wired on this system, so changing the lists reloads nothing.
pub const APPLIES_RULE_LISTS: bool = false;

/// Only macOS filters the shell's clicks by region; here the regions are kept in the plugin state.
pub fn set_regions(_regions: Vec<Rect>) {}

/// These system web views give no pixel to read, so the page script's own color is used.
pub fn sample_color<R: Runtime>(_webview: &Webview<R>, _x: f64, _y: f64) -> Result<Option<String>> {
    Ok(None)
}

/// A page behind a sheet is hidden outright on these systems, so no reader meets it.
pub fn set_read_aloud<R: Runtime>(_page: &Webview<R>, _readable: bool) -> Result<()> {
    Ok(())
}

/// The shell's web view fills the window, so a page's coordinates need no offset.
pub fn content_insets<R: Runtime>(_webview: &Webview<R>) -> Result<(f64, f64, f64, f64)> {
    Ok((0.0, 0.0, 0.0, 0.0))
}

/// These system web views do not say where the keyboard is, so a click inside a page does not
/// make it the window in front; the shell's own controls for the window do.
pub fn has_keyboard<R: Runtime>(_webview: &Webview<R>) -> bool {
    false
}

pub fn enable_gestures<R: Runtime>(_webview: &Webview<R>) -> Result<()> {
    Ok(())
}

/// WebView2 and WebKitGTK show a page's `alert`, `confirm` and `prompt` themselves.
pub fn answer_dialogs<R: Runtime>(_webview: &Webview<R>) -> Result<()> {
    Ok(())
}

/// WebView2 and WebKitGTK show their own error page for a load that fails, and reload it.
pub fn watch_failures<R: Runtime>(
    _webview: &Webview<R>,
    _failed: impl Fn(String, FailureReason) + Send + 'static,
) -> Result<()> {
    Ok(())
}

/// A page's media is paused by its own script; frames of other origins are left to play.
pub fn set_media_suspended<R: Runtime>(_webview: &Webview<R>, _suspended: bool) -> Result<()> {
    Ok(())
}

/// The address and title come from Tauri and the page's callbacks; only the history is asked of
/// the system web view.
pub fn snapshot<R: Runtime>(webview: &Webview<R>, track: &Track) -> Result<PageSnapshot> {
    let painted = track.painted();
    let (can_go_back, can_go_forward) = history(webview)?;
    let loading = track.loading();
    let progress = if !loading {
        1.0
    } else {
        #[cfg(target_os = "linux")]
        {
            super::linux::estimated_progress(webview).unwrap_or_else(|_| track.progress())
        }
        #[cfg(windows)]
        {
            track.progress()
        }
    };
    Ok(PageSnapshot {
        url: webview.url().ok().map(|url| url.to_string()),
        title: track.title(),
        loading,
        progress,
        can_go_back,
        can_go_forward,
        playing: track.playing(),
        painted,
    })
}

static ZOOMS: Mutex<Option<HashMap<String, f64>>> = Mutex::new(None);

pub fn set_zoom<R: Runtime>(webview: &Webview<R>, zoom: f64) -> Result<()> {
    webview.set_zoom(zoom)?;
    let mut zooms = ZOOMS.lock().unwrap_or_else(PoisonError::into_inner);
    zooms
        .get_or_insert_with(HashMap::new)
        .insert(webview.label().to_owned(), zoom);
    Ok(())
}

/// A web view's init scripts cannot be swapped once built, so the caller rebuilds the view.
pub fn replace_user_script<R: Runtime>(
    _webview: &Webview<R>,
    _old: &str,
    _new: &str,
) -> Result<bool> {
    Ok(false)
}

/// Request-level blocking is not wired on this system: the lists are accepted and not applied.
pub fn set_rule_lists<R: Runtime>(
    _webview: &Webview<R>,
    _lists: Vec<ContentRuleList>,
) -> Result<()> {
    Ok(())
}

/// Selects the persistent data directory for a session.
pub fn configure_profile<R: Runtime>(
    builder: WebviewBuilder<R>,
    profiles: &Path,
    store: Uuid,
) -> WebviewBuilder<R> {
    builder.data_directory(profiles.join(store.to_string()))
}

/// Erases a profile by deleting its data folder. The system web view refuses while a view of the
/// profile still holds it.
pub fn remove_profile<R: Runtime>(
    _app: &AppHandle<R>,
    profiles: &Path,
    profile: Uuid,
) -> Result<()> {
    match std::fs::remove_dir_all(profiles.join(profile.to_string())) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(Error::Native(error.to_string()))
        }
        _ => Ok(()),
    }
}

/// Shows the folder holding a finished download.
pub fn reveal_file(file: &Path) {
    // Explorer wants only the path in quotes. `arg` would quote `/select,` along with it, or leave
    // a name with a comma unquoted, and Explorer then opens the Documents folder instead.
    #[cfg(windows)]
    let _ = std::os::windows::process::CommandExt::raw_arg(
        &mut Command::new("explorer.exe"),
        format!("/select,\"{}\"", file.display()),
    )
    .spawn();
    #[cfg(target_os = "linux")]
    if let Some(folder) = file.parent() {
        let _ = Command::new("xdg-open").arg(folder).spawn();
    }
}

/// Hands a link to the user's browser. The URL is http or https and is passed as one argument.
pub fn open_in_browser(url: &Url) {
    #[cfg(windows)]
    let _ = Command::new("rundll32.exe")
        .arg("url.dll,FileProtocolHandler")
        .arg(url.as_str())
        .spawn();
    #[cfg(target_os = "linux")]
    let _ = Command::new("xdg-open").arg(url.as_str()).spawn();
}

/// Notifications for a hidden session are not offered here yet.
pub mod notify {
    use crate::{Error, Result};

    pub fn install(_on_tap: impl Fn(String) + Send + Sync + 'static) {}

    pub fn notify(_session: &str, _title: &str, _body: &str) -> Result<()> {
        Err(Error::DesktopUnsupported("notifications"))
    }
}
