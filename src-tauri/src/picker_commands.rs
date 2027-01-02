//! The element picker's commands. Each one runs one of `picker.rs`'s fixed scripts in the tab the
//! pick started on, through the plugin's Rust-only `evaluate`; the webview chooses nothing but
//! when to run them. Async like every command that evaluates in a page: the iOS plugin answers
//! from the main thread, so a synchronous command would wait for itself.

use tauri::{AppHandle, Manager, State};
use tauri_plugin_siteview::{SiteviewExt, site::registrable_domain, validate::parse_web_url};

use crate::ai::agent::Page;
use crate::commands::{SessionPage, reload_script};
use crate::error::{Error, Result};
use crate::library::Library;
use crate::picker::{self, Added, PageState, Picker, Reading, Target};
use crate::recipes::Recipes;
use crate::rule_editor::RuleEditorError;

fn page_of<'a>(app: &'a AppHandle, session: &'a str) -> SessionPage<'a> {
    SessionPage { app, session }
}

/// Puts the picking layer over the page in front. Nothing is read or changed until the reader
/// taps an element. Resolves with the free plan's recipe limit when adding a rule here would need
/// Pro, so the reader learns it before doing the work.
#[tauri::command]
pub async fn picker_start(
    app: AppHandle,
    recipes: State<'_, Recipes>,
    picker: State<'_, Picker>,
) -> Result<Option<usize>> {
    let session = app
        .siteview()
        .list_sessions()
        .into_iter()
        .find(|session| session.active)
        .ok_or_else(|| Error::Connection("The active tab could not be read.".into()))?;
    let url = parse_web_url(&session.url)?;
    let domain = url
        .host_str()
        .and_then(registrable_domain)
        .ok_or(RuleEditorError::SiteUnnamed)?;
    take_down(&app, &picker);
    page_of(&app, &session.session).evaluate(picker::START_SCRIPT.to_owned())?;
    picker.begin(Target {
        session: session.session,
        url: url.to_string(),
        domain,
    });
    Ok(picker.recipe_limit(
        &recipes,
        app.state::<crate::entitlement::Entitlement>().is_pro(),
    ))
}

/// What is picked so far, with its match count on the page.
#[tauri::command]
pub async fn picker_read(app: AppHandle, picker: State<'_, Picker>) -> Result<Reading> {
    read_with(&app, &picker, picker::READ_SCRIPT)
}

/// Moves the pick to the element around the one chosen.
#[tauri::command]
pub async fn picker_widen(app: AppHandle, picker: State<'_, Picker>) -> Result<Reading> {
    read_with(&app, &picker, picker::WIDEN_SCRIPT)
}

/// Moves the pick back to the element inside the one chosen.
#[tauri::command]
pub async fn picker_narrow(app: AppHandle, picker: State<'_, Picker>) -> Result<Reading> {
    read_with(&app, &picker, picker::NARROW_SCRIPT)
}

fn read_with(app: &AppHandle, picker: &Picker, script: &str) -> Result<Reading> {
    let Ok(session) = picker.session() else {
        return Ok(Reading::Idle);
    };
    let page = page_of(app, &session);
    let state = page
        .evaluate(script.to_owned())
        .map_or(PageState::Idle, |json| picker::parse_page_state(&json));
    picker.settle(&page, state)
}

/// Shows what the rule would hide, or puts the page back.
#[tauri::command]
pub async fn picker_preview(
    app: AppHandle,
    picker: State<'_, Picker>,
    enabled: bool,
) -> Result<()> {
    let session = picker.session()?;
    picker.preview(&page_of(&app, &session), enabled)
}

/// Adds the chosen element as a switchable `hide` rule in the user's own recipe for the site.
/// `selector` is the one the reader was shown; Rust refuses a choice that changed since.
#[tauri::command]
pub async fn picker_accept(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    picker: State<'_, Picker>,
    selector: String,
) -> Result<Added> {
    let added = picker.accept(
        &recipes,
        &selector,
        app.state::<crate::entitlement::Entitlement>().is_pro(),
    )?;
    reload_script(&app, &library, &recipes)?;
    close_layer(&app, &picker);
    Ok(added)
}

/// Hides every item of the account the pick is on in the `blockList` rule that reads it, and
/// ends the pick. The ids and key are the account the reader was shown; Rust refuses one that
/// changed since.
#[tauri::command]
pub async fn picker_block_account(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    picker: State<'_, Picker>,
    recipe_id: String,
    rule_id: String,
    key: String,
) -> Result<()> {
    let (recipe, rule, account) = picker.account_to_block(&recipes, &recipe_id, &rule_id, &key)?;
    library.block_account(&recipe, &rule, account)?;
    reload_script(&app, &library, &recipes)?;
    close_layer(&app, &picker);
    Ok(())
}

/// Takes back the rule the last accept added.
#[tauri::command]
pub async fn picker_undo(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    picker: State<'_, Picker>,
) -> Result<()> {
    picker.undo(&recipes)?;
    reload_script(&app, &library, &recipes)
}

/// Ends the pick: the layer and any preview come off, and nothing is saved.
#[tauri::command]
pub async fn picker_cancel(app: AppHandle, picker: State<'_, Picker>) -> Result<()> {
    take_down(&app, &picker);
    Ok(())
}

/// Takes the layer and any preview off the page, leaving the pick's state (and its undo) alone.
fn close_layer(app: &AppHandle, picker: &Picker) {
    let Ok(session) = picker.session() else {
        return;
    };
    let page = page_of(app, &session);
    let _ = picker.settle(&page, PageState::Cancelled);
    let _ = page.evaluate(picker::CANCEL_SCRIPT.to_owned());
}

fn take_down(app: &AppHandle, picker: &Picker) {
    close_layer(app, picker);
    picker.finish();
}
