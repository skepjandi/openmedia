//! The commands the shell uses for the "require unlock" lock. Each one only reads or moves the
//! lock state in [`FavoriteLocks`]; the native cover is applied from here, never from the page.

use tauri::{AppHandle, Manager, State};
use tauri_plugin_siteview::{
    AuthenticateRequest, SetBlockedRequest, SiteviewExt, validate::parse_session_id,
};

use crate::error::{Error, Result};
use crate::favorite_lock::{FavoriteLocks, unix_now};
use crate::library::Library;

/// Covers or uncovers one session's native view to match its lock and its usage limit.
pub(crate) fn apply(app: &AppHandle, session: &str) -> Result<()> {
    let blocked = app.state::<FavoriteLocks>().shielded(session, unix_now());
    app.siteview().set_blocked(SetBlockedRequest {
        session: session.to_owned(),
        blocked,
    })?;
    Ok(())
}

/// Covers or uncovers every locked session again, after the lock state changed.
pub(crate) fn apply_all(app: &AppHandle, sessions: &[String]) -> Result<()> {
    sessions.iter().try_for_each(|session| apply(app, session))
}

/// Uncovers the sessions whose site lost its last locked favorite, after the favorites were saved.
pub(crate) fn release_unlocked(app: &AppHandle) -> Result<()> {
    let library = app.state::<Library>();
    let released = app
        .state::<FavoriteLocks>()
        .forget_sites_not_in(&library.locked_sites()?);
    apply_all(app, &released)
}

/// Records whether a session shows a locked site, so the cover applies from its first frame.
pub(crate) fn register_session(app: &AppHandle, session: &str, site: &str) -> Result<()> {
    let locked = app
        .state::<Library>()
        .locked_sites()?
        .iter()
        .any(|locked| locked == site);
    app.state::<FavoriteLocks>()
        .register(session, locked.then(|| site.to_owned()));
    Ok(())
}

/// Whether the shell must show the lock cover over this session now.
#[tauri::command]
pub async fn favorite_lock_status(
    locks: State<'_, FavoriteLocks>,
    session: String,
) -> Result<bool> {
    parse_session_id(&session)?;
    Ok(locks.cover_needed(&session, unix_now()))
}

/// Asks the device owner for this session's locked site. The site stays unlocked until the app
/// has been away for the idle period; a refused or unavailable check leaves it locked.
///
/// Async because the plugin waits for native code that needs the main thread: a synchronous
/// command would deadlock the app.
#[tauri::command]
pub async fn favorite_lock_unlock(app: AppHandle, session: String, reason: String) -> Result<bool> {
    parse_session_id(&session)?;
    let locks = app.state::<FavoriteLocks>();
    let site = locks.site_of(&session).ok_or(Error::NotLocked)?;
    if !app
        .siteview()
        .authenticate(AuthenticateRequest { reason })?
    {
        return Ok(false);
    }
    locks.unlock(&site, unix_now());
    apply_all(&app, &locks.sessions_of(&site))?;
    Ok(true)
}

/// The app went to the background: every locked session is covered until it is back, so the
/// app switcher shows no page.
#[tauri::command]
pub async fn favorite_lock_leave(app: AppHandle) -> Result<()> {
    let locks = app.state::<FavoriteLocks>();
    locks.leave(unix_now());
    apply_all(&app, &locks.locked_sessions())
}

/// The app is in front again. A locked site asks only if the idle period has passed.
#[tauri::command]
pub async fn favorite_lock_resume(app: AppHandle) -> Result<()> {
    let locks = app.state::<FavoriteLocks>();
    locks.resume();
    apply_all(&app, &locks.locked_sessions())
}
