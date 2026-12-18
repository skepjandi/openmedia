//! The commands behind focus sessions: a timer during which only the sites the user allowed open.
//!
//! These are app commands, not plugin commands, so no capability reaches them from a site view.
//! The navigation gate built from `navigation_permitted` is the enforcement: the shell's cover is
//! only a view of the same decision, so a modified shell still cannot reach a refused site.

use tauri::State;
use url::Url;

use crate::entitlement::Entitlement;
use crate::error::Result;
use crate::focus_session::{FocusRequest, FocusStatus};
use crate::usage::Usage;

use tauri_plugin_siteview::SiteviewExt;

fn push_focus_gate<R: tauri::Runtime>(app: &tauri::AppHandle<R>, usage: &Usage) -> Result<()> {
    app.siteview()
        .set_focus_gate(usage.focus_gate_snapshot()?)?;
    Ok(())
}

/// The focus session as it stands now, with the time left and the rules it enforces.
#[tauri::command]
pub fn get_focus_session(usage: State<'_, Usage>) -> Result<FocusStatus> {
    usage.focus_status()
}

/// Starts a focus session. Refused while another one runs.
#[tauri::command]
pub async fn start_focus_session(
    app: tauri::AppHandle,
    usage: State<'_, Usage>,
    entitlement: State<'_, Entitlement>,
    request: FocusRequest,
) -> Result<FocusStatus> {
    entitlement.require_pro()?;
    let status = usage.start_focus_session(request)?;
    push_focus_gate(&app, &usage)?;
    Ok(status)
}

/// Ends the focus session early, unless it was started with no early exit and still runs.
#[tauri::command]
pub async fn end_focus_session(
    app: tauri::AppHandle,
    usage: State<'_, Usage>,
) -> Result<FocusStatus> {
    let status = usage.end_focus_session()?;
    push_focus_gate(&app, &usage)?;
    Ok(status)
}

/// Whether the shell may show this page. The shell asks about the page it is showing, so a
/// string that does not parse as a URL is not a page the gate judges and is shown.
#[tauri::command]
pub fn focus_session_permits(usage: State<'_, Usage>, url: String) -> Result<bool> {
    let Ok(url) = Url::parse(&url) else {
        return Ok(true);
    };
    navigation_permitted(&usage, &url)
}

/// Whether a navigation to `url` may proceed. Only web addresses are judged: a focus session
/// limits the sites the user opens, not `about:` or other internal pages.
pub fn navigation_permitted(usage: &Usage, url: &Url) -> Result<bool> {
    if !matches!(url.scheme(), "http" | "https") {
        return Ok(true);
    }
    match url.host_str() {
        Some(host) => {
            let snapshot = usage.focus_gate_snapshot()?;
            Ok(crate::focus_session::snapshot_permits(
                &snapshot,
                unix_now_ms(),
                host,
            ))
        }
        None => Ok(false),
    }
}

fn unix_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
