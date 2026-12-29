//! The shell's side of importing and of the password vault.
//!
//! The shell sends a file's text once (`import_read`) and receives a preview without passwords.
//! Every vault command except [`vault_unlock`] and [`vault_count_for_page`] needs an unlock window
//! that a device owner check opened ([`Unlock`]); it closes by itself after [`UNLOCK_SECONDS`] and
//! when the app is left ([`vault_lock`]). Commands that touch the page or wait for the owner check
//! are async: the iOS plugin answers from the main thread, so a synchronous command would wait for
//! itself.

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use serde::Deserialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_siteview::{AuthenticateRequest, EvaluateRequest, SiteviewExt};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::commands::Secrets;
use crate::error::{Error, Result};
use crate::fill;
use crate::import::{self, Choices, ImportResult, ImportState, Preview};
use crate::library::Library;
use crate::password_gen;
use crate::recipes::{bundled, current_platform_tag};
use crate::totp;
use crate::vault::{LoginEdit, Meta, NewEntry, TotpChange, Vault};

/// How long the vault stays open after the owner proved they are present.
pub const UNLOCK_SECONDS: u64 = 120;

/// When the vault's unlock window ends, if one is open.
#[derive(Default)]
pub struct Unlock(Mutex<Option<Instant>>);

impl Unlock {
    fn open(&self) {
        if let Ok(mut until) = self.0.lock() {
            *until = Some(Instant::now() + Duration::from_secs(UNLOCK_SECONDS));
        }
    }

    pub(crate) fn close(&self) {
        if let Ok(mut until) = self.0.lock() {
            *until = None;
        }
    }

    pub(crate) fn require(&self) -> Result<()> {
        let open = self
            .0
            .lock()
            .map_err(|_| Error::Poisoned)?
            .is_some_and(|until| Instant::now() < until);
        if open {
            Ok(())
        } else {
            Err(Error::VaultLocked)
        }
    }
}

/// The official recipes for this platform, in the order the preview offers them.
fn official() -> Vec<bundled::Bundled> {
    bundled::all()
        .iter()
        .filter(|b| b.is_official() && b.has_tag(current_platform_tag()))
        .cloned()
        .collect()
}

/// Reads one exported file's text and returns what is pending from all the files so far.
#[tauri::command]
pub fn import_read(state: State<'_, ImportState>, text: String) -> Result<Preview> {
    state.absorb(&text)?;
    state.preview(&official())
}

/// The browsers on this computer that can be imported from directly. Empty where the system keeps
/// other apps' folders out of reach (iOS, the stores' sandboxes): those use the exported files.
#[cfg(desktop)]
#[tauri::command]
pub async fn import_browsers() -> Result<Vec<import::browsers::Detected>> {
    tokio::task::spawn_blocking(|| {
        import::browsers::Roots::from_env()
            .map(|roots| import::browsers::detect(&roots))
            .unwrap_or_default()
    })
    .await
    .map_err(|_| Error::Import("could not look for browsers".into()))
}

#[cfg(not(desktop))]
#[tauri::command]
pub async fn import_browsers() -> Result<Vec<serde_json::Value>> {
    Ok(Vec::new())
}

/// Reads one profile of a browser found by [`import_browsers`] and returns what is pending. The
/// OS may ask the person to allow access to the browser's saved passwords while this runs.
#[tauri::command]
pub async fn import_from_browser(
    state: State<'_, ImportState>,
    browser: String,
    profile: String,
) -> Result<Preview> {
    #[cfg(desktop)]
    {
        let source = format!("{browser}/{profile}");
        let found = tokio::task::spawn_blocking(move || {
            let roots = import::browsers::Roots::from_env()
                .ok_or_else(|| Error::Import("could not find your home folder".into()))?;
            import::browsers::read(&roots, &browser, &profile)
        })
        .await
        .map_err(|_| Error::Import("could not read that browser".into()))??;
        state.add(Some(&source), found)?;
        state.preview(&official())
    }
    #[cfg(not(desktop))]
    {
        let _ = (state, browser, profile);
        Err(Error::Import(
            "importing straight from a browser is not available on this device".into(),
        ))
    }
}

/// The browsers whose folder the person can choose, with where each keeps its data. Empty on
/// mobile, which has no folders to choose.
#[cfg(desktop)]
#[tauri::command]
pub fn import_folder_choices() -> Vec<import::browsers::FolderChoice> {
    import::browsers::Roots::from_env()
        .map(|roots| import::browsers::folder_choices(&roots.outside_container()))
        .unwrap_or_default()
}

#[cfg(not(desktop))]
#[tauri::command]
pub fn import_folder_choices() -> Vec<serde_json::Value> {
    Vec::new()
}

/// Opens the system's folder picker and reads the browser folder the person chooses, the route
/// that works inside the stores' sandboxes. `None` when the picker is dismissed. Rust opens the
/// picker and takes the path from it: nothing the shell sends is used as a path.
#[cfg(desktop)]
#[tauri::command]
pub async fn import_from_folder(
    app: AppHandle,
    state: State<'_, ImportState>,
    browser: Option<String>,
) -> Result<Option<Preview>> {
    use tauri_plugin_dialog::DialogExt;
    let found = tokio::task::spawn_blocking(move || {
        let start = browser.as_deref().and_then(|id| {
            let roots = import::browsers::Roots::from_env()?.outside_container();
            import::browsers::start_folder(&roots, id)
        });
        let mut dialog = app.dialog().file();
        if let Some(start) = start {
            dialog = dialog.set_directory(start);
        }
        let Some(picked) = dialog.blocking_pick_folder() else {
            return Ok(None);
        };
        let folder = picked
            .into_path()
            .map_err(|_| Error::Import("could not use that folder".into()))?;
        import::browsers::read_folder(&folder).map(Some)
    })
    .await
    .map_err(|_| Error::Import("could not read that folder".into()))??;
    let Some(profiles) = found else {
        return Ok(None);
    };
    for (source, profile) in profiles {
        state.add(Some(&source), profile)?;
    }
    state.preview(&official()).map(Some)
}

#[cfg(not(desktop))]
#[tauri::command]
pub async fn import_from_folder(_browser: Option<String>) -> Result<Option<Preview>> {
    Err(Error::Import(
        "choosing a browser folder is not available on this device".into(),
    ))
}

/// Forgets every pending file.
#[tauri::command]
pub fn import_cancel(state: State<'_, ImportState>) {
    state.cancel();
}

/// Does what the person ticked in the preview.
#[tauri::command]
pub async fn import_apply(
    app: AppHandle,
    state: State<'_, ImportState>,
    library: State<'_, Library>,
    recipes: State<'_, crate::recipes::Recipes>,
    choices: Choices,
) -> Result<ImportResult> {
    let vault = app.state::<Vault>();
    let secrets = app.state::<Secrets>();
    let official = official();
    let pro = app.state::<crate::entitlement::Entitlement>().is_pro();
    let install = |id: &str| crate::recipe_library::install(&recipes, id, pro);
    let result = import::apply(
        &state,
        &import::Targets {
            library: &library,
            vault: &vault,
            secrets: secrets.0.as_ref(),
            official: &official,
            install: &install,
        },
        &choices,
    )?;
    if result.recipes > 0 {
        crate::commands::reload_script(&app, &library, &recipes)?;
    }
    Ok(result)
}

/// Asks the device owner to prove they are present and opens the unlock window. `false` means
/// they cancelled or failed.
#[tauri::command]
pub async fn vault_unlock(
    app: AppHandle,
    unlock: State<'_, Unlock>,
    reason: String,
) -> Result<bool> {
    if !app
        .siteview()
        .authenticate(AuthenticateRequest { reason })?
    {
        return Ok(false);
    }
    unlock.open();
    Ok(true)
}

/// Closes the unlock window now.
#[tauri::command]
pub fn vault_lock(unlock: State<'_, Unlock>) {
    unlock.close();
}

/// Every saved login without its password.
#[tauri::command]
pub fn vault_list(
    unlock: State<'_, Unlock>,
    vault: State<'_, Vault>,
    secrets: State<'_, Secrets>,
) -> Result<Vec<Meta>> {
    unlock.require()?;
    vault.list(secrets.0.as_ref())
}

/// How many logins are saved for the page's site: a number and nothing else, so the shell can
/// offer a fill button without an owner check.
#[tauri::command]
pub fn vault_count_for_page(
    vault: State<'_, Vault>,
    secrets: State<'_, Secrets>,
    url: String,
) -> Result<usize> {
    let Some(page) = fill::page_origin(&url) else {
        return Ok(0);
    };
    vault.count_for_site(secrets.0.as_ref(), &page.site)
}

/// The logins that may be filled into the page, without passwords.
#[tauri::command]
pub fn vault_matches(
    unlock: State<'_, Unlock>,
    vault: State<'_, Vault>,
    secrets: State<'_, Secrets>,
    url: String,
) -> Result<Vec<Meta>> {
    unlock.require()?;
    let Some(page) = fill::page_origin(&url) else {
        return Ok(Vec::new());
    };
    Ok(vault
        .list(secrets.0.as_ref())?
        .into_iter()
        .filter(|meta| fill::allowed(&meta.origin, &meta.site, &page))
        .collect())
}

/// One password, to show on the person's screen.
#[tauri::command]
pub fn vault_reveal(
    unlock: State<'_, Unlock>,
    vault: State<'_, Vault>,
    secrets: State<'_, Secrets>,
    id: Uuid,
) -> Result<String> {
    unlock.require()?;
    let entry = vault
        .get(secrets.0.as_ref(), id)?
        .ok_or(Error::Vault("no such login"))?;
    Ok(entry.password.clone())
}

#[tauri::command]
pub fn vault_delete(
    unlock: State<'_, Unlock>,
    vault: State<'_, Vault>,
    secrets: State<'_, Secrets>,
    id: Uuid,
) -> Result<()> {
    unlock.require()?;
    vault.delete(secrets.0.as_ref(), id)
}

/// Forgets every login and the key that sealed them.
#[tauri::command]
pub fn vault_clear(
    unlock: State<'_, Unlock>,
    vault: State<'_, Vault>,
    secrets: State<'_, Secrets>,
) -> Result<()> {
    unlock.require()?;
    unlock.close();
    vault.clear(secrets.0.as_ref())
}

/// Fills a login into the page in front: its username field and its password field, nothing
/// submitted. `url` is the address the shell last heard the page report; the page is asked to
/// agree with it again as the fill happens.
#[tauri::command]
pub async fn vault_fill(
    app: AppHandle,
    unlock: State<'_, Unlock>,
    vault: State<'_, Vault>,
    secrets: State<'_, Secrets>,
    id: Uuid,
    url: String,
) -> Result<fill::Filled> {
    unlock.require()?;
    let page =
        fill::page_origin(&url).ok_or(Error::Vault("logins are filled into secure pages only"))?;
    let entry = vault
        .get(secrets.0.as_ref(), id)?
        .ok_or(Error::Vault("no such login"))?;
    if !fill::allowed(&entry.origin, &entry.site, &page) {
        return Err(Error::Vault("that login is for another site"));
    }
    let password = Zeroizing::new(entry.password.clone());
    let script = fill::script(&page, &entry.username, &password)?;
    let mut filled = fill::Filled::default();
    for attempt in 0..fill::ATTEMPTS {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(fill::RETRY_AFTER_MS)).await;
        }
        let json = app.siteview().evaluate(EvaluateRequest {
            script: script.to_string(),
            page_world: false,
        })?;
        let (answer, on_origin) = fill::parse_answer(&json);
        filled = answer;
        if !fill::should_retry(filled, on_origin) {
            break;
        }
    }
    Ok(filled)
}

/// A login as the add and edit forms send it. `password` is `None` when the form left it empty
/// (kept, on edit); `totp` is `None` when the field was left out.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginForm {
    url: String,
    username: String,
    password: Option<String>,
    totp: Option<String>,
}

/// Longest address, username, or password a form may send.
const FIELD_BYTES: usize = 1024;

fn form_origin(url: &str) -> Result<fill::PageOrigin> {
    if url.len() > FIELD_BYTES {
        return Err(Error::LoginForm("login-url"));
    }
    let address = if url.contains("://") {
        url.trim().to_string()
    } else {
        format!("https://{}", url.trim())
    };
    fill::page_origin(&address).ok_or(Error::LoginForm("login-url"))
}

fn username_text(text: &str) -> Result<String> {
    if text.len() > FIELD_BYTES {
        return Err(Error::LoginForm("login-invalid"));
    }
    Ok(text.trim().to_string())
}

fn password_text(text: &str) -> Result<Zeroizing<String>> {
    if text.is_empty() || text.len() > FIELD_BYTES {
        return Err(Error::LoginForm("login-password"));
    }
    Ok(Zeroizing::new(text.to_string()))
}

/// Adds a login the person typed in. Its site is the one the address names.
#[tauri::command]
pub fn vault_add_login(
    unlock: State<'_, Unlock>,
    vault: State<'_, Vault>,
    secrets: State<'_, Secrets>,
    login: LoginForm,
) -> Result<Uuid> {
    unlock.require()?;
    let fill::PageOrigin { origin, site } = form_origin(&login.url)?;
    let password = password_text(login.password.as_deref().unwrap_or_default())?;
    let totp = match login.totp.as_deref().map(str::trim) {
        Some(text) if !text.is_empty() => Some(totp::parse(text)?),
        _ => None,
    };
    vault.add_login(
        secrets.0.as_ref(),
        NewEntry {
            name: site.clone(),
            site,
            origin,
            username: username_text(&login.username)?,
            password,
            totp,
        },
    )
}

/// Changes a saved login. An empty password keeps the saved one; an empty authenticator key
/// removes it, and an omitted one keeps it.
#[tauri::command]
pub fn vault_update_login(
    unlock: State<'_, Unlock>,
    vault: State<'_, Vault>,
    secrets: State<'_, Secrets>,
    id: Uuid,
    login: LoginForm,
) -> Result<()> {
    unlock.require()?;
    let fill::PageOrigin { origin, site } = form_origin(&login.url)?;
    let password = login.password.as_deref().map(password_text).transpose()?;
    let totp = match login.totp.as_deref() {
        None => TotpChange::Keep,
        Some(text) if text.trim().is_empty() => TotpChange::Remove,
        Some(text) => TotpChange::Set(totp::parse(text)?),
    };
    vault.update_login(
        secrets.0.as_ref(),
        id,
        LoginEdit {
            site,
            origin,
            username: username_text(&login.username)?,
            password,
            totp,
        },
    )
}

/// A new password from the system's secure random source, for the person to keep or change.
#[tauri::command]
pub fn vault_generate_password(
    unlock: State<'_, Unlock>,
    options: password_gen::Options,
) -> Result<String> {
    unlock.require()?;
    Ok(password_gen::generate(options)?.to_string())
}

/// The current one-time code of a login that has an authenticator key: the code and the seconds
/// until it changes. The key itself never leaves Rust.
#[tauri::command]
pub fn vault_totp_code(
    unlock: State<'_, Unlock>,
    vault: State<'_, Vault>,
    secrets: State<'_, Secrets>,
    id: Uuid,
) -> Result<totp::Code> {
    unlock.require()?;
    let entry = vault
        .get(secrets.0.as_ref(), id)?
        .ok_or(Error::Vault("no such login"))?;
    let key = entry
        .totp
        .as_ref()
        .ok_or(Error::Vault("that login has no authenticator key"))?;
    totp::code_now(key)
}
