use std::{
    collections::BTreeMap,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::clear_data::AutoClear;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State, ipc::Channel};
#[cfg(mobile)]
use tauri_plugin_siteview::SetSitePermissionRequest;
use tauri_plugin_siteview::SitePermissionKind as NativeSitePermissionKind;
use tauri_plugin_siteview::{
    AllowHttpRequest, ClearBrowsingRequest, ClearCapabilities, ColorScheme, ContentRuleList,
    DataKind, EvaluateRequest, FetchFaviconRequest, ForgetProfileDataRequest, OpenRequest,
    ProxySettings, Rect, RemoveStoreRequest, SESSION_ERROR_EVENT, SampleColorRequest, SessionError,
    SessionRequest, SetBackgroundMediaRequest, SetColorSchemeRequest, SetContentRuleListsRequest,
    SetDesktopSitesRequest, SetDocumentStartScriptRequest, SetPictureInPictureRequest,
    ShareRequest, SitePermission, SiteviewExt,
    site::site_of_host,
    validate::{parse_profile_id, parse_session_id, parse_web_url},
};
use url::Url;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::accessibility::Accessibility;
use crate::ad_block::{self, AdBlock};
use crate::ai::rule_repair::{self, PreparedRepair, RepairProposal, RuleRepairs};
use crate::ai::snapshot::{self, Snapshot};
use crate::ai::tabs;
use crate::ai::{
    ProviderConfig, ProviderInput,
    activity::Activity,
    agent::{
        self, Accepted, Agent, Model, Page, PrepareInput, PreparedRequest, RecipeContext, Reply,
    },
    chats::{ChatSession, Chats},
    connection::{list_models, models_request},
    credential,
    gloss::{self, Glosses, PreparedGloss},
    hub::{self, HubProposal, SavedHub},
    inspect,
    page_actions::{self, Runs as PageActionRuns},
    page_translation::{self, PageTranslations, Preview},
    pdf_assistant::{self, Action as PdfAction, PdfAssistant, Preview as PdfPreview},
    prompt::{self, EarlierTurn, Prompt},
    provider::{self, ModelReply, ToolDefinition, Turn},
    rewrite::{self, Action, PreparedRewrite, RewriteResult, Rewrites, WriteOutcome},
    translation::{self, PreparedTranslation, Translations},
    usercss_assistant::{self, PreparedUserCss, Proposal, UserCssAssistant},
    userscript_review::{self, PreparedReview, Reviews},
    validate_key,
    video_subtitles::{self, PreparedSubtitles, Preview as SubtitlePreview},
};
use crate::autoplay::AutoplayMode;
use crate::block_categories::{BlockCategory, requires_owner_check};
use crate::boot::{Boot, Startup};
use crate::color_pick;
use crate::dark_mode::{DarkMode, SiteDark, SiteDarkMode};
use crate::entitlement::Entitlement;
use crate::error::{Error, Result};
use crate::find_in_page;
use crate::gpc::GpcMode;
use crate::grayscale::Grayscale;
use crate::hover_preview::HoverPreviewMode;
use crate::incognito::Incognito;
use crate::library::{
    BlockedAccount, Bookmarks, CommandBarMode, CustomSearchEngine, Favorite, FavoriteInput,
    FocusMode, Folder, Library, LocalBlockList, Mode, SearchEngine, SheetTool, SitePermissionKind,
    StartPage, Theme, VocabWord,
};
use crate::link_clean;
use crate::page_audit;
use crate::page_translate::{self, Progress};
use crate::reader_mode;
use crate::recipes::usercss;
use crate::recipes::{
    OptionChoices, OptionValue, Origin, Recipe, Recipes,
    bundled::{self, SearchHit},
};
use crate::secrets::SecretStore;
use crate::sites::{self, SiteSettings};
use crate::system_link::{self, SystemLink};
use crate::tech_detect;
use crate::usage::{Usage, UsageReport};
use crate::user_filters;
use crate::video_controls::{SiteVideo, VideoControls};

/// The secret store, behind a trait so tests can swap it.
pub struct Secrets(pub Box<dyn SecretStore>);

/// Async so startup storage cleanup runs away from the main thread before opening a page.
#[tauri::command]
pub async fn get_state(
    app: AppHandle,
    library: State<'_, Library>,
    profiles: State<'_, crate::profiles::Profiles>,
    boot: State<'_, Boot>,
) -> Result<Startup> {
    let forget_warning = boot
        .run_startup_forget(|| {
            let enabled = match library.forget_on_exit() {
                Ok(enabled) => enabled,
                Err(error) => {
                    return Some(format!(
                        "Forget on exit could not run because its setting could not be read: {error}."
                    ));
                }
            };
            if !enabled {
                return None;
            }
            if cfg!(desktop) {
                return library.set_forget_on_exit(false).err().map(|error| {
                    format!("Forget on exit could not be switched off on this platform: {error}.")
                });
            }
            if let Err(error) = forget_profile_data_inner(&app, &library) {
                return Some(format!(
                    "Forget on exit failed; site data may remain: {error}. Retry in Settings → Data and help → Forget."
                ));
            }
            boot.restart(&app, &library).err().map(|error| {
                format!(
                    "Forget on exit erased site data, but the start page could not be reopened: {error}."
                )
            })
        })
        .await;
    let recovery = profiles.take_recovery()?;
    Ok(Startup {
        state: library
            .state()?
            .in_effect(app.state::<Entitlement>().features_pro()),
        boot_session: boot.session(),
        profiles: profiles.list()?,
        recovery,
        desktop: cfg!(desktop),
        forget_warning,
    })
}

#[tauri::command]
pub async fn set_favorites(
    app: AppHandle,
    library: State<'_, Library>,
    favorites: Vec<FavoriteInput>,
    reason: String,
) -> Result<Option<Vec<Favorite>>> {
    if !library.dropped_locks(&favorites)?.is_empty()
        && !app
            .siteview()
            .authenticate(tauri_plugin_siteview::AuthenticateRequest { reason })?
    {
        return Ok(None);
    }
    let saved = library.set_favorites(favorites)?;
    crate::favorite_lock_commands::release_unlocked(&app)?;
    erase_pending_favorite_stores(&app, &library)?;
    Ok(Some(saved))
}

/// Erases the stores of favorites that were removed. They are listed in the library's own
/// pending set, written in the same save as the removal, so a failure or a restart retries them.
pub fn erase_pending_favorite_stores(app: &AppHandle, library: &Library) -> Result<()> {
    library.erase_pending_stores(|profile, store| {
        app.siteview()
            .remove_store(RemoveStoreRequest {
                profile: profile.to_string(),
                store: store.to_string(),
            })
            .map_err(Error::from)
    })
}

/// Replaces the folders, with their icons. Favorites keep naming the folder they are in.
#[tauri::command]
pub fn set_folders(library: State<'_, Library>, folders: Vec<Folder>) -> Result<Vec<Folder>> {
    library.set_folders(Mode::Normal, folders)
}

/// Adds a recipe's site to the favorites, or removes it; returns the new list.
#[tauri::command(async)]
pub fn set_site_favorite(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    recipe_id: String,
    favorite: bool,
) -> Result<Vec<Favorite>> {
    let inputs = sites::with_site_favorite(&recipes, &library.favorites()?, &recipe_id, favorite)?;
    let saved = library.set_favorites(inputs)?;
    erase_pending_favorite_stores(&app, &library)?;
    Ok(saved)
}

/// Remembers the page for the next launch, except while incognito: a restart is always back in
/// the normal set, so an incognito page must never be what it reopens.
#[tauri::command(async)]
pub fn set_last_url(
    library: State<'_, Library>,
    incognito: State<'_, Incognito>,
    url: String,
    back: Vec<String>,
) -> Result<()> {
    if incognito.is_active() {
        return Ok(());
    }
    library.set_last_url(&url, &back)
}

/// Records an address the user typed; returns the history, newest first. Nothing is recorded
/// while incognito.
#[tauri::command(async)]
pub fn add_history(
    library: State<'_, Library>,
    incognito: State<'_, Incognito>,
    url: String,
) -> Result<Vec<String>> {
    if incognito.is_active() {
        return library.history();
    }
    library.add_history(&url)
}

/// Forgets one searched address; returns the history that remains, newest first.
#[tauri::command]
pub fn remove_history(library: State<'_, Library>, url: String) -> Result<Vec<String>> {
    library.remove_history(&url)
}

/// Saves the page among the bookmarks, optionally in an existing folder, and returns the
/// bookmarks. Free. Nothing is saved while incognito, so an incognito page never shows in the
/// normal set; the bookmarks are then returned unchanged.
#[tauri::command(async)]
pub fn set_bookmark(
    library: State<'_, Library>,
    incognito: State<'_, Incognito>,
    url: String,
    title: String,
    folder: Option<String>,
) -> Result<Bookmarks> {
    if incognito.is_active() {
        return library.bookmarks();
    }
    library.add_bookmark(&url, &title, folder.as_deref())
}

/// Removes one bookmark by its address; returns the bookmarks that remain.
#[tauri::command]
pub fn remove_bookmark(library: State<'_, Library>, url: String) -> Result<Bookmarks> {
    library.remove_bookmark(&url)
}

/// Files a bookmark in a folder, or takes it out of its folder when `folder` is blank.
#[tauri::command]
pub fn move_bookmark(
    library: State<'_, Library>,
    url: String,
    folder: Option<String>,
) -> Result<Bookmarks> {
    library.move_bookmark(&url, folder.as_deref())
}

/// Creates a bookmark folder.
#[tauri::command]
pub fn add_bookmark_folder(library: State<'_, Library>, name: String) -> Result<Bookmarks> {
    library.add_bookmark_folder(&name)
}

/// Renames a bookmark folder; its bookmarks follow.
#[tauri::command]
pub fn rename_bookmark_folder(
    library: State<'_, Library>,
    from: String,
    to: String,
) -> Result<Bookmarks> {
    library.rename_bookmark_folder(&from, &to)
}

/// Deletes a bookmark folder; its bookmarks stay, without a folder.
#[tauri::command]
pub fn remove_bookmark_folder(library: State<'_, Library>, name: String) -> Result<Bookmarks> {
    library.remove_bookmark_folder(&name)
}

/// Forgets every searched address and the remembered last page.
#[tauri::command]
pub fn clear_history(library: State<'_, Library>) -> Result<()> {
    library.clear_history()
}

/// Erases site data and open sessions for the active profile, leaving its configured sites alone.
/// Async so the native plugin can answer on the main thread without waiting on itself.
#[tauri::command]
pub async fn forget_profile_data(app: AppHandle, library: State<'_, Library>) -> Result<()> {
    forget_profile_data_inner(&app, &library)
}

fn forget_profile_data_inner(app: &AppHandle, library: &Library) -> Result<()> {
    let state = library.state()?;
    let known_sites = library.forget_known_sites()?;
    app.siteview()
        .forget_profile_data(ForgetProfileDataRequest {
            profile: state.profile_id.to_string(),
            keep_sites: state.forget_keep_sites,
            known_sites,
            stores: library
                .favorite_store_ids()?
                .into_iter()
                .map(|store| store.to_string())
                .collect(),
        })?;
    crate::offline_reading::clear_profile(app, state.profile_id)?;
    library.clear_history()
}

#[tauri::command]
pub fn set_forget_keep_sites(
    library: State<'_, Library>,
    sites: Vec<String>,
) -> Result<Vec<String>> {
    library.set_forget_keep_sites(sites)?;
    library.forget_keep_sites()
}

#[tauri::command]
pub fn set_forget_on_exit(library: State<'_, Library>, enabled: bool) -> Result<bool> {
    library.set_forget_on_exit(enabled)?;
    library.forget_on_exit()
}

/// Adds seconds spent in one section of a site to the local usage stats for `day` (the shell's
/// local date). Shell-only: site webviews have no IPC.
#[tauri::command(async)]
pub fn record_usage(
    usage: State<'_, Usage>,
    day: String,
    host: String,
    section: String,
    seconds: u32,
) -> Result<()> {
    usage.record(&day, &host, &section, seconds)
}

/// Totals for the last `days` days ending at `today`, with recipe names (installed, else official) for sites a recipe covers.
#[tauri::command]
pub fn get_usage(
    usage: State<'_, Usage>,
    recipes: State<'_, Recipes>,
    today: String,
    days: u32,
) -> Result<UsageReport> {
    let mut report = usage.report(&today, days)?;
    for site in &mut report.sites {
        site.name = Url::parse(&format!("https://{}/", site.host))
            .ok()
            .and_then(|url| recipes.site_name(&url));
    }
    Ok(report)
}

/// Wipes every recorded usage second.
#[tauri::command]
pub fn clear_usage(usage: State<'_, Usage>) -> Result<()> {
    usage.clear()
}

#[tauri::command]
pub fn complete_onboarding(library: State<'_, Library>) -> Result<()> {
    library.set_onboarded(true)
}

#[tauri::command]
pub fn reset_onboarding(library: State<'_, Library>) -> Result<()> {
    library.set_onboarded(false)
}

/// Opens an address from the shell's own UI (a guide, a legal page) in the system browser. The shell
/// never navigates its own view or a site session for these. https only.
#[tauri::command]
pub fn open_external(app: AppHandle, url: String) -> Result<()> {
    use tauri_plugin_opener::OpenerExt;
    let url = parse_web_url(&url)?;
    if url.scheme() != "https" {
        return Err(Error::Connection(
            "only https addresses open outside the app".into(),
        ));
    }
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|e| Error::Connection(e.to_string()))
}

/// Whether this site's `mailto:`, `tel:` and `sms:` links may be handed to the system app. When they
/// may, returns the canonical link to show the user before anything opens.
#[tauri::command]
pub fn system_link_prompt(
    library: State<'_, Library>,
    site: String,
    url: String,
) -> Result<Option<SystemLink>> {
    if !library.system_links_allowed(&site)? {
        return Ok(None);
    }
    Ok(system_link::parse(&url))
}

/// Hands a `mailto:`, `tel:` or `sms:` link the user confirmed to the system app. The link is parsed
/// again here, so only what the confirmation showed can open.
#[tauri::command]
pub fn system_link_open(
    app: AppHandle,
    library: State<'_, Library>,
    site: String,
    url: String,
) -> Result<()> {
    use tauri_plugin_opener::OpenerExt;
    if !library.system_links_allowed(&site)? {
        return Err(Error::NotSystemLink);
    }
    let link = system_link::parse(&url).ok_or(Error::NotSystemLink)?;
    app.opener()
        .open_url(link.url.as_str(), None::<&str>)
        .map_err(|e| Error::Connection(e.to_string()))
}

#[tauri::command]
pub fn set_system_links(library: State<'_, Library>, enabled: bool) -> Result<()> {
    library.set_system_links(enabled)
}

#[tauri::command]
pub fn set_system_link_disabled_site(
    library: State<'_, Library>,
    site: String,
    disabled: bool,
) -> Result<Vec<String>> {
    library.set_system_link_disabled_site(&site, disabled)
}

#[tauri::command]
pub fn set_theme(library: State<'_, Library>, theme: Theme) -> Result<()> {
    library.set_theme(theme)
}

/// Remembers the language the user picked. `None` puts the app back on the device's language.
#[tauri::command]
pub fn set_locale(library: State<'_, Library>, locale: Option<String>) -> Result<()> {
    library.set_locale(locale)
}

/// Remembers which search engine the command bar uses for text that is not an address.
#[tauri::command]
pub fn set_search_engine(library: State<'_, Library>, engine: SearchEngine) -> Result<()> {
    library.set_search_engine(engine)
}

#[tauri::command]
pub fn set_custom_search_engines(
    library: State<'_, Library>,
    engines: Vec<CustomSearchEngine>,
) -> Result<()> {
    library.set_custom_search_engines(engines)
}

#[tauri::command]
pub fn set_active_custom_search_engine(
    library: State<'_, Library>,
    nickname: Option<String>,
) -> Result<()> {
    library.set_active_custom_search_engine(nickname)
}

/// Remembers what the app opens at launch: the last page, or the search engine's home page.
#[tauri::command]
pub fn set_start_page(library: State<'_, Library>, start_page: StartPage) -> Result<()> {
    library.set_start_page(start_page)
}

/// Remembers what the command bar has selected when it opens: Auto, Link, Search or Chat.
#[tauri::command]
pub fn set_command_bar_mode(library: State<'_, Library>, mode: CommandBarMode) -> Result<()> {
    library.set_command_bar_mode(mode)
}

/// Remembers which tools the command sheet shows inline; the rest sit behind its More popup.
#[tauri::command]
pub fn set_sheet_tools(library: State<'_, Library>, tools: Vec<SheetTool>) -> Result<()> {
    library.set_sheet_tools(tools)
}

/// Reads the local favicon cache without making a network request.
#[tauri::command]
pub fn get_icons(library: State<'_, Library>) -> Result<BTreeMap<String, String>> {
    library.icons()
}

/// Fetches missing icons only when sites are added or entered in history.
#[tauri::command]
pub async fn refresh_icons(
    app: AppHandle,
    library: State<'_, Library>,
    urls: Vec<String>,
) -> Result<BTreeMap<String, String>> {
    for (host, url) in library.missing_icons(&urls)? {
        if let Ok(Some(icon)) = app.siteview().fetch_favicon(FetchFaviconRequest { url }) {
            library.set_icon(&host, &icon)?;
        }
    }
    library.icons_for(&urls)
}

/// The site view reports its errors on this event; the shell shows them in a banner.
const SITE_ERROR_EVENT: &str = "siteview:error";

/// Builds the rule lists on a blocking thread: the first run converts the bundled lists, which
/// parses several megabytes.
/// Builds the selected rule groups off the main thread.
async fn build_rule_lists(
    ad_block: &AdBlock,
    element_hiding: bool,
    cookie_notices: bool,
    categories: Vec<BlockCategory>,
    user_filters: String,
) -> Result<Vec<ContentRuleList>> {
    let ad_block = ad_block.clone();
    tauri::async_runtime::spawn_blocking(move || {
        ad_block.rule_lists_for(element_hiding, cookie_notices, &categories, &user_filters)
    })
    .await
    .map_err(|e| Error::AdBlock(e.to_string()))?
}

/// The page script with the reader's own `##` rules added where the lists cannot hide them
/// (Android). Pages that opt out of element hiding keep the lists' network rules only, so the
/// reader's hiding stays off there on every platform.
fn with_user_hiding(
    mut script: String,
    user_filters: &str,
    element_hiding: bool,
    lists_cannot_hide: bool,
) -> String {
    if element_hiding
        && lists_cannot_hide
        && let Some(hiding) = user_filters::hide_script(user_filters)
    {
        script.push_str(&hiding);
    }
    script
}

async fn build_page_script(
    ad_block: &AdBlock,
    url: String,
    user_filters: String,
    element_hiding: bool,
) -> Result<String> {
    let ad_block = AdBlock::clone(ad_block);
    tauri::async_runtime::spawn_blocking(move || {
        let script = ad_block.page_script_for_url(&url)?;
        Ok(with_user_hiding(
            script,
            &user_filters,
            element_hiding,
            cfg!(target_os = "android"),
        ))
    })
    .await
    .map_err(|error| Error::AdBlock(error.to_string()))?
}

/// Opens the page in the native site view with its recipe script, URL-matched adblock scriptlet,
/// and enabled network/CSS rule lists. Every page the shell shows is opened through here: the
/// plugin's own `open` is not granted to it.
///
/// A failure to build blocker data does not stop browsing; the reason comes back as the `Ok` value
/// for the caller to tell the shell.
///
/// Plugin calls wait for native code that needs the main thread, so this must never run there.
pub(crate) async fn open_session(
    app: &AppHandle,
    session: String,
    url: String,
    rect: Option<Rect>,
    background: bool,
    favorite_id: Option<Uuid>,
) -> Result<Option<String>> {
    let library = app.state::<Library>();
    let recipes = app.state::<Recipes>();
    parse_session_id(&session)?;
    let page = parse_web_url(&url)?;
    let site = site_of_host(page.host_str().unwrap_or_default());
    let page_zoom = library.page_zoom(&site)?;
    let element_hiding = !recipes.skips_element_hiding(&page);
    let url = recipes.entry_for(&page).map_or(url, String::from);
    let ad_block = app.state::<AdBlock>();
    let ad_block_disabled_sites = library.ad_block_disabled_sites()?;
    let site_ad_block_disabled = ad_block_disabled_sites
        .iter()
        .any(|disabled_site| disabled_site == &site);
    let ad_block_globally_enabled =
        app.state::<Entitlement>().features_pro() && library.ad_block_enabled()?;
    let ad_block_enabled = ad_block_globally_enabled && !site_ad_block_disabled;
    let mut blocking_failures = Vec::new();
    let rule_lists = if ad_block_globally_enabled {
        build_rule_lists(
            &ad_block,
            element_hiding,
            library.cookie_notices_enabled()?,
            library.block_categories()?,
            library.user_filters()?,
        )
        .await
        .unwrap_or_else(|error| {
            blocking_failures.push(error.to_string());
            Vec::new()
        })
    } else {
        Vec::new()
    };
    let content_rule_lists = if ad_block_enabled {
        rule_lists.clone()
    } else {
        Vec::new()
    };
    let android_content_rule_lists = if ad_block_globally_enabled && !ad_block_enabled {
        rule_lists
    } else {
        Vec::new()
    };
    // Built whenever blocking is on anywhere: the native side only registers it while the site's
    // own switch is on, so turning the site back on needs no new open.
    let ad_block_scriptlet = if ad_block_globally_enabled {
        match build_page_script(
            &ad_block,
            url.clone(),
            library.user_filters()?,
            element_hiding,
        )
        .await
        {
            Ok(scriptlet) => Some(scriptlet),
            Err(error) => {
                blocking_failures.push(error.to_string());
                None
            }
        }
    } else {
        None
    };
    // The app's own appearance (backdrop, status bar icons) must be right before the first frame.
    // On iOS and Android it never reaches the page: how pages look is the dark mode setting.
    // The window's appearance is the page's on macOS, where the view cannot be told apart.
    let _ = app.siteview().set_color_scheme(SetColorSchemeRequest {
        scheme: match library.theme()? {
            Theme::System => ColorScheme::System,
            Theme::Light => ColorScheme::Light,
            Theme::Dark => ColorScheme::Dark,
        },
    });
    let document_start_script = current_script(app, &library, &recipes)?;
    let site_permissions = library
        .site_permissions()?
        .into_iter()
        .map(|grant| SitePermission {
            site: grant.site,
            kind: match grant.kind {
                SitePermissionKind::Camera => NativeSitePermissionKind::Camera,
                SitePermissionKind::Microphone => NativeSitePermissionKind::Microphone,
                SitePermissionKind::Location => NativeSitePermissionKind::Location,
            },
            allowed: grant.allowed,
        })
        .collect();
    crate::favorite_lock_commands::register_session(app, &session, &site)?;
    let profile_id = library.profile_id()?;
    let proxy_url = app
        .state::<crate::profiles::Profiles>()
        .proxy_url(profile_id)?;
    let proxy = match proxy_url {
        Some(endpoint) if cfg!(target_os = "ios") => {
            let credentials = app
                .state::<Secrets>()
                .0
                .get_named(&crate::profiles::proxy_secret_name(profile_id))?;
            let credentials = credentials
                .map(|value| {
                    serde_json::from_str::<crate::proxy::ProxyCredentials>(&value)
                        .map_err(|_| crate::error::Error::InvalidProxy)
                })
                .transpose()?;
            Some(ProxySettings {
                endpoint,
                username: credentials.as_ref().map(|value| value.username.clone()),
                password: credentials.map(|value| value.password),
            })
        }
        Some(_) => return Err(crate::error::Error::ProxyUnsupported),
        None => None,
    };
    app.siteview().open(OpenRequest {
        session: session.clone(),
        store: favorite_id
            .map(|favorite_id| library.resolve_store(favorite_id, app.state::<Incognito>().mode()))
            .transpose()?
            .flatten()
            .map(|store| store.to_string()),
        profile: library.profile_id()?.to_string(),
        proxy,
        url,
        rect,
        document_start_script: Some(document_start_script),
        ad_block_scriptlet,
        ad_block_enabled,
        ad_block_globally_enabled,
        ad_block_disabled_sites,
        android_content_rule_lists,
        block_popups: library.popup_blocking_enabled()?,
        content_rule_lists,
        element_hiding,
        background,
        site_permissions,
        page_zoom,
        ask_before_http: library.ask_before_http()?,
    })?;
    crate::favorite_lock_commands::apply(app, &session)?;
    let blocking_failure = (!blocking_failures.is_empty()).then(|| blocking_failures.join("; "));
    Ok(blocking_failure)
}

fn report_site_error(app: &AppHandle, message: Option<String>) {
    if let Some(message) = message {
        let _ = app.emit(SITE_ERROR_EVENT, message);
    }
}

fn report_session_error(app: &AppHandle, error: Option<SessionError>) {
    if let Some(error) = error {
        let _ = app.emit(SESSION_ERROR_EVENT, error);
    }
}

/// Opens a page as a new session; earlier sessions stay open underneath it. Async for the reason
/// given at `open_session`: a synchronous command runs on the main thread and would deadlock.
#[tauri::command]
pub async fn open_site(
    app: AppHandle,
    session: String,
    url: String,
    rect: Rect,
    background: bool,
    favorite_id: Option<String>,
) -> Result<()> {
    let favorite_id = favorite_id.map(|id| parse_profile_id(&id)).transpose()?;
    let warning = open_session(&app, session, url, Some(rect), background, favorite_id).await?;
    report_site_error(&app, warning);
    Ok(())
}

/// Takes over the page opened at launch (`boot.rs`): waits for its open to finish, shows it and
/// re-announces its state, which the shell was not yet listening for. If there is no such page, or
/// opening it failed, opens `url` as `open_site` would, in `rect`.
///
/// The adopted page is not given `rect`: it was read when the shell started, while the shell was
/// still laying out, and the wait for the open can outlast later layouts. Applying it then put
/// the page back at the first layout's size (on iOS, 96 pt short of the screen, the safe areas'
/// height). The shell's own `set_rect`, sent at every layout, is the one source of the rectangle.
#[tauri::command]
pub async fn adopt_boot_session(
    app: AppHandle,
    boot: State<'_, Boot>,
    session: String,
    url: String,
    rect: Rect,
) -> Result<()> {
    let adopted = boot.adopt(&session).await;
    report_session_error(&app, boot.finish_adoption(&app, &session));
    let warning = match adopted {
        Some(warning) => {
            app.siteview().activate(SessionRequest { session })?;
            warning
        }
        None => open_session(&app, session, url, Some(rect), false, None).await?,
    };
    report_site_error(&app, warning);
    Ok(())
}

/// Turns ad blocking on or off. Disabling it asks the owner if adult filters are enabled.
/// An open page reloads under the new setting; async for the same reason as `open_site`.
#[tauri::command]
pub async fn set_ad_block(
    app: AppHandle,
    library: State<'_, Library>,
    ad_block: State<'_, AdBlock>,
    enabled: bool,
    entitlement: State<'_, Entitlement>,
) -> Result<bool> {
    entitlement.require_pro()?;
    let categories = library.block_categories()?;
    if !enabled
        && categories.contains(&BlockCategory::Adult)
        && !app
            .siteview()
            .authenticate(tauri_plugin_siteview::AuthenticateRequest {
                reason: "Disable ad blocking while adult-content filters are enabled".into(),
            })?
    {
        return Ok(false);
    }
    push_content_rules(&app, &library, &ad_block, enabled).await?;
    library.set_ad_block(enabled)?;
    Ok(true)
}

/// Installs the ad-blocking rule lists for the saved settings, or clears them when `enabled` is
/// false. The entitlement change calls it too, so a lapsed user's lists are cleared again.
pub(crate) async fn push_content_rules(
    app: &AppHandle,
    library: &Library,
    ad_block: &AdBlock,
    enabled: bool,
) -> Result<()> {
    let cookie_notices = library.cookie_notices_enabled()?;
    let user_filters = library.user_filters()?;
    let categories = library.block_categories()?;
    let (lists, variants) = if enabled {
        (
            build_rule_lists(
                ad_block,
                true,
                cookie_notices,
                categories.clone(),
                user_filters.clone(),
            )
            .await?,
            build_rule_lists(ad_block, false, cookie_notices, categories, user_filters).await?,
        )
    } else {
        (Vec::new(), Vec::new())
    };
    app.siteview()
        .set_content_rule_lists(SetContentRuleListsRequest {
            enabled,
            lists,
            variants,
            disabled_sites: library.ad_block_disabled_sites()?,
        })?;
    Ok(())
}

/// Re-installs the Pro-gated blocking and page script after the entitlement changes: a lapsed user
/// stops blocking, and a restored Pro user gets the saved settings back. Failures are logged; the
/// next change or launch installs them again.
pub(crate) fn reapply_pro_features(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let (Some(library), Some(ad_block), Some(recipes)) = (
            app.try_state::<Library>(),
            app.try_state::<AdBlock>(),
            app.try_state::<Recipes>(),
        ) else {
            return;
        };
        let Ok(ad_block_on) = library.ad_block_enabled() else {
            eprintln!("could not read ad blocking after an entitlement change");
            return;
        };
        let enabled = app.state::<Entitlement>().features_pro() && ad_block_on;
        if let Err(error) = push_content_rules(&app, &library, &ad_block, enabled).await {
            eprintln!("could not apply ad blocking after an entitlement change: {error}");
        }
        if let Err(error) = reload_script(&app, &library, &recipes) {
            eprintln!("could not apply the page script after an entitlement change: {error}");
        }
    });
}

/// Turns the quiet opening of the most used favorites at launch on or off.
#[tauri::command]
pub fn set_preload_favorites(library: State<'_, Library>, enabled: bool) -> Result<()> {
    library.set_preload_favorites(enabled)
}

/// Turns pop-up and redirect blocking on or off. It takes effect for pages opened afterwards.
#[tauri::command]
pub fn set_block_popups(
    library: State<'_, Library>,
    enabled: bool,
    entitlement: State<'_, Entitlement>,
) -> Result<()> {
    entitlement.require_pro()?;
    library.set_block_popups(enabled)
}

/// Enables or disables the per-profile HTTP consent prompt on all open site views.
#[tauri::command(async)]
pub fn set_ask_before_http(
    app: AppHandle,
    library: State<'_, Library>,
    enabled: bool,
) -> Result<()> {
    library.set_ask_before_http(enabled)?;
    Ok(app.siteview().set_http_warnings(enabled)?)
}

/// Whether the active profile needs to ask before this HTTP navigation.
#[tauri::command]
pub fn http_request_needs_approval(
    library: State<'_, Library>,
    incognito: State<'_, Incognito>,
    url: String,
) -> Result<bool> {
    library.http_needs_approval(
        &url,
        unix_time_seconds(),
        incognito.mode() == Mode::Incognito,
    )
}

/// Continues a cancelled top-level HTTP navigation after consent. The native webview remains
/// responsible for loading the URL; the shell never fetches it.
#[tauri::command(async)]
pub fn allow_http_request(
    app: AppHandle,
    library: State<'_, Library>,
    incognito: State<'_, Incognito>,
    session: String,
    url: String,
    remember: bool,
) -> Result<()> {
    parse_session_id(&session)?;
    let url = parse_web_url(&url)?;
    if url.scheme() != "http" {
        return Err(tauri_plugin_siteview::Error::InvalidUrl(
            "HTTP consent requires an http URL".into(),
        )
        .into());
    }
    if remember
        && incognito.mode() == Mode::Normal
        && library.ask_before_http()?
        && let Some(host) = url.host_str()
        && crate::library::http_host_needs_warning(host)
    {
        library.remember_http_host(host, unix_time_seconds())?;
    }
    app.siteview().allow_http(AllowHttpRequest {
        session,
        url: url.to_string(),
    })?;
    Ok(())
}

fn unix_time_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

/// Turns ad and tracker blocking off for one registrable domain.
#[tauri::command]
pub async fn set_ad_block_disabled_site(
    app: AppHandle,
    library: State<'_, Library>,
    ad_block: State<'_, AdBlock>,
    site: String,
    disabled: bool,
    entitlement: State<'_, Entitlement>,
) -> Result<bool> {
    entitlement.require_pro()?;
    let disabled_sites = library.ad_block_disabled_sites_with(&site, disabled)?;
    let enabled = library.ad_block_enabled()?;
    let cookie_notices = library.cookie_notices_enabled()?;
    let user_filters = library.user_filters()?;
    let categories = library.block_categories()?;
    if disabled
        && enabled
        && categories.contains(&BlockCategory::Adult)
        && !app
            .siteview()
            .authenticate(tauri_plugin_siteview::AuthenticateRequest {
                reason: "Disable ad blocking on this site while adult-content filters are enabled"
                    .into(),
            })?
    {
        return Ok(false);
    }
    let (lists, variants) = if enabled {
        (
            build_rule_lists(
                &ad_block,
                true,
                cookie_notices,
                categories.clone(),
                user_filters.clone(),
            )
            .await?,
            build_rule_lists(&ad_block, false, cookie_notices, categories, user_filters).await?,
        )
    } else {
        (Vec::new(), Vec::new())
    };
    app.siteview()
        .set_content_rule_lists(SetContentRuleListsRequest {
            enabled,
            lists,
            variants,
            disabled_sites,
        })?;
    library.set_ad_block_disabled_site(&site, disabled)?;
    Ok(true)
}

/// Enables or disables the optional bundled cookie-notice filters.
#[tauri::command]
pub async fn set_cookie_notices(
    app: AppHandle,
    library: State<'_, Library>,
    ad_block: State<'_, AdBlock>,
    enabled: bool,
    entitlement: State<'_, Entitlement>,
) -> Result<()> {
    entitlement.require_pro()?;
    let blocking = library.ad_block_enabled()?;
    let user_filters = library.user_filters()?;
    let categories = library.block_categories()?;
    let (lists, variants) = if blocking {
        (
            build_rule_lists(
                &ad_block,
                true,
                enabled,
                categories.clone(),
                user_filters.clone(),
            )
            .await?,
            build_rule_lists(&ad_block, false, enabled, categories, user_filters).await?,
        )
    } else {
        (Vec::new(), Vec::new())
    };
    app.siteview()
        .set_content_rule_lists(SetContentRuleListsRequest {
            enabled: blocking,
            lists,
            variants,
            disabled_sites: library.ad_block_disabled_sites()?,
        })?;
    library.set_cookie_notices(enabled)
}

/// Switches one bundled category for the active profile. Disabling the adult list asks the owner.
#[tauri::command]
pub async fn set_block_category(
    app: AppHandle,
    library: State<'_, Library>,
    ad_block: State<'_, AdBlock>,
    category: BlockCategory,
    enabled: bool,
    reason: String,
    entitlement: State<'_, Entitlement>,
) -> Result<bool> {
    entitlement.require_pro()?;
    let current = library.block_categories()?;
    let was_enabled = current.contains(&category);
    if requires_owner_check(category, was_enabled, enabled)
        && !app
            .siteview()
            .authenticate(tauri_plugin_siteview::AuthenticateRequest { reason })?
    {
        return Ok(false);
    }

    let mut next = current;
    if enabled && !was_enabled {
        next.push(category);
    } else if !enabled {
        next.retain(|item| *item != category);
    }
    let blocking = library.ad_block_enabled()?;
    let (lists, variants) = if blocking {
        let cookie_notices = library.cookie_notices_enabled()?;
        let user_filters = library.user_filters()?;
        (
            build_rule_lists(
                &ad_block,
                true,
                cookie_notices,
                next.clone(),
                user_filters.clone(),
            )
            .await?,
            build_rule_lists(&ad_block, false, cookie_notices, next, user_filters).await?,
        )
    } else {
        (Vec::new(), Vec::new())
    };
    app.siteview()
        .set_content_rule_lists(SetContentRuleListsRequest {
            enabled: blocking,
            lists,
            variants,
            disabled_sites: library.ad_block_disabled_sites()?,
        })?;
    library.set_block_category(category, enabled)?;
    Ok(true)
}

/// What a text of the reader's own filter rules would become, without saving it.
#[tauri::command(async)]
pub fn check_user_filters(text: String) -> Result<user_filters::Report> {
    ad_block::check_user_filters(&text)
}

/// The reader's own filter rules as written, for the editor.
#[tauri::command(async)]
pub fn get_user_filters(library: State<'_, Library>) -> Result<String> {
    library.user_filters()
}

/// Saves the reader's own filter rules and applies them to every open page. The rules are cut
/// down to plain block and hide rules when they are converted; the text is kept as written.
/// Nothing is saved if the rules cannot be built, so a failure leaves the earlier ones in force.
#[tauri::command]
pub async fn set_user_filters(
    app: AppHandle,
    library: State<'_, Library>,
    ad_block: State<'_, AdBlock>,
    text: String,
    entitlement: State<'_, Entitlement>,
) -> Result<user_filters::Report> {
    entitlement.require_pro()?;
    let report = ad_block::check_user_filters(&text)?;
    let blocking = library.ad_block_enabled()?;
    let cookie_notices = library.cookie_notices_enabled()?;
    let categories = library.block_categories()?;
    let (lists, variants) = if blocking {
        (
            build_rule_lists(
                &ad_block,
                true,
                cookie_notices,
                categories.clone(),
                text.clone(),
            )
            .await?,
            build_rule_lists(&ad_block, false, cookie_notices, categories, text.clone()).await?,
        )
    } else {
        (Vec::new(), Vec::new())
    };
    app.siteview()
        .set_content_rule_lists(SetContentRuleListsRequest {
            enabled: blocking,
            lists,
            variants,
            disabled_sites: library.ad_block_disabled_sites()?,
        })?;
    library.set_user_filters(&text)?;
    Ok(report)
}

#[tauri::command(async)]
pub fn get_sites(
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    incognito: bool,
) -> Result<Vec<SiteSettings>> {
    let mode = Mode::from(incognito);
    let favorites = match mode {
        Mode::Normal => library.favorites()?,
        Mode::Incognito => library.incognito_favorites()?,
    };
    Ok(sites::site_settings_with_local(
        &recipes,
        &library.site_options(mode)?,
        &library.site_bottom_margins()?,
        &favorites,
        &library.local_mute_words()?,
        &library.local_block_lists()?,
    ))
}
#[tauri::command]
pub fn get_focus_modes(library: State<'_, Library>) -> Result<Vec<FocusMode>> {
    library.focus_modes()
}

#[tauri::command]
pub fn save_focus_mode(
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    id: Option<String>,
    name: String,
    options: OptionChoices,
) -> Result<Vec<FocusMode>> {
    for (recipe_id, values) in &options {
        let recipe = recipes.get(recipe_id).ok_or(Error::UnknownOption)?;
        for (option_id, value) in values {
            if !recipe
                .option(option_id)
                .is_some_and(|option| option.accepts(value))
            {
                return Err(Error::UnknownOption);
            }
        }
    }
    library.save_focus_mode(id.as_deref(), &name, options)
}

#[tauri::command]
pub fn remove_focus_mode(library: State<'_, Library>, id: String) -> Result<Vec<FocusMode>> {
    library.remove_focus_mode(&id)
}

/// Saves one site setting (a switch's boolean or a choice id) in the normal or the incognito set.
/// The open page reloads under the recompiled recipe script only when that set is the one in
/// play. Async for the same reason as `open_site`.
#[tauri::command]
pub async fn set_site_option(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    recipe_id: String,
    option_id: String,
    value: OptionValue,
    incognito: bool,
) -> Result<()> {
    recipes
        .get(&recipe_id)
        .filter(|recipe| {
            recipe
                .option(&option_id)
                .is_some_and(|option| option.accepts(&value))
        })
        .ok_or(Error::UnknownOption)?;
    app.state::<Usage>()
        .check_option_write(&recipe_id, &option_id, &value)?;
    let mode = Mode::from(incognito);
    library.set_site_option(mode, &recipe_id, &option_id, value)?;
    if mode == app.state::<Incognito>().mode() {
        reload_script(&app, &library, &recipes)?;
    }
    Ok(())
}
#[tauri::command(async)]
pub fn set_local_mute_words(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    recipe_id: String,
    rule_id: String,
    enabled: bool,
    words: Vec<String>,
) -> Result<()> {
    let supported = recipes.get(&recipe_id).is_some_and(|recipe| {
        recipe.rules.iter().any(|rule| match rule {
            crate::recipes::Rule::Hide { id, target, .. }
            | crate::recipes::Rule::Css { id, target, .. } => {
                id == &rule_id && target.text.is_some()
            }
            _ => false,
        })
    });
    if !supported {
        return Err(Error::UnknownOption);
    }
    library.set_local_mute_words(&recipe_id, &rule_id, enabled, words)?;
    reload_script(&app, &library, &recipes)
}

/// Replaces the reader's blocked and allowed accounts for one `blockList` rule. Only the account
/// keys the rule reads from its pages are kept: the rule's id must name a block list.
#[tauri::command(async)]
pub fn set_local_block_list(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    recipe_id: String,
    rule_id: String,
    blocked: Vec<BlockedAccount>,
    allowed: Vec<BlockedAccount>,
) -> Result<()> {
    require_block_list(&recipes, &recipe_id, &rule_id)?;
    library.set_local_block_list(&recipe_id, &rule_id, LocalBlockList { blocked, allowed })?;
    reload_script(&app, &library, &recipes)
}

/// The reader's block-list file for one recipe, as JSON text the shell saves.
#[tauri::command]
pub fn export_block_lists(library: State<'_, Library>, recipe_id: String) -> Result<String> {
    library.export_local_block_lists(&recipe_id)
}

/// Merges a block-list file the user chose into one recipe's lists. The file must name this
/// recipe, and each of its rules must be a `blockList` rule the recipe declares.
#[tauri::command(async)]
pub fn import_block_lists(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    recipe_id: String,
    text: String,
) -> Result<BTreeMap<String, LocalBlockList>> {
    let file = crate::library::parse_block_list_file(&text)?;
    if file.recipe != recipe_id {
        return Err(Error::Recipe(
            "this block list file is for another recipe".into(),
        ));
    }
    for rule in &file.lists {
        require_block_list(&recipes, &recipe_id, &rule.rule)?;
    }
    let rules = file
        .lists
        .into_iter()
        .map(|rule| {
            (
                rule.rule,
                LocalBlockList {
                    blocked: rule.blocked,
                    allowed: rule.allowed,
                },
            )
        })
        .collect();
    let lists = library.merge_local_block_lists(&recipe_id, rules)?;
    reload_script(&app, &library, &recipes)?;
    Ok(lists)
}

/// Fails unless the recipe declares a `blockList` rule with this id.
pub(crate) fn require_block_list(recipes: &Recipes, recipe_id: &str, rule_id: &str) -> Result<()> {
    let supported = recipes.get(recipe_id).is_some_and(|recipe| {
        recipe
            .rules
            .iter()
            .any(|rule| matches!(rule, crate::recipes::Rule::BlockList { id, .. } if id == rule_id))
    });
    if supported {
        Ok(())
    } else {
        Err(Error::UnknownOption)
    }
}

/// The page the shell names, when it is the one on screen and has a web address. Health
/// observations and repairs only ever read the page the user is looking at.
fn visible_session(
    app: &AppHandle,
    session: &str,
) -> Option<(tauri_plugin_siteview::SessionInfo, Url)> {
    let session = app
        .siteview()
        .list_sessions()
        .into_iter()
        .find(|candidate| candidate.session == session && candidate.active)?;
    let url = parse_web_url(&session.url).ok()?;
    Some((session, url))
}

/// Counts what the selector rules that expect a match find on the page that just finished
/// loading. The shell passes a native session id and waits a few seconds first, so a page that
/// fills in late is not blamed; the page receives no command or reporting authority, and nothing
/// is recorded in incognito. Only counts are kept (`recipes/health.rs`).
#[tauri::command(async)]
pub fn recipes_observe_rule_health(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    session: String,
) -> Result<()> {
    let incognito = app.state::<Incognito>();
    if incognito.is_active() {
        return Ok(());
    }
    let Some((session, url)) = visible_session(&app, &session) else {
        return Ok(());
    };
    let choices = library.site_options(incognito.mode())?;
    let probes = recipes.health_probes(&url, &choices);
    if probes.is_empty() {
        return Ok(());
    }
    let selectors: Vec<String> = probes.iter().map(|probe| probe.selector.clone()).collect();
    let answer = SessionPage {
        app: &app,
        session: &session.session,
    }
    .evaluate(snapshot::count_script(&selectors))?;
    let counts: Vec<i64> = serde_json::from_str(&answer)?;
    if counts.len() != probes.len() {
        return Ok(());
    }
    recipes.record_health(&probes, &counts)
}

#[tauri::command(async)]
pub fn recipes_disable_rule(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    recipe_id: String,
    rule_id: String,
) -> Result<()> {
    recipes.disable_rule(&recipe_id, &rule_id)?;
    reload_script(&app, &library, &recipes)
}

#[tauri::command(async)]
pub fn recipes_enable_rule(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    recipe_id: String,
    rule_id: String,
) -> Result<()> {
    recipes.enable_rule(&recipe_id, &rule_id)?;
    reload_script(&app, &library, &recipes)
}

#[tauri::command]
pub fn recipes_dismiss_rule_health(
    recipes: State<'_, Recipes>,
    recipe_id: String,
    rule_id: String,
    scope: usize,
) -> Result<()> {
    recipes.dismiss_rule_health(&recipe_id, &rule_id, scope)
}

/// Puts back the rule the last accepted repair replaced.
#[tauri::command(async)]
pub fn recipes_undo_rule_repair(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    recipe_id: String,
    rule_id: String,
) -> Result<()> {
    recipes.undo_rule_repair(&recipe_id, &rule_id)?;
    reload_script(&app, &library, &recipes)
}

/// The user asked for a repair proposal for one rule. Reads the open page (bounded, redacted, the
/// same path a request takes) and builds what would be sent; nothing leaves the device. The page
/// must be one the rule is written for.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn recipes_repair_prepare(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    secrets: State<'_, Secrets>,
    repairs: State<'_, RuleRepairs>,
    recipe_id: String,
    rule_id: String,
) -> Result<PreparedRepair> {
    let (provider, _key) = active_provider(&library, &secrets).await?;
    let current = app
        .siteview()
        .list_sessions()
        .into_iter()
        .find(|session| session.active)
        .ok_or_else(|| Error::Connection("The active tab could not be read.".into()))?;
    let url = parse_web_url(&current.url)?;
    if !recipes.rule_covers(&recipe_id, &rule_id, &url) {
        return Err(Error::Connection(
            "Open a page this rule is written for, then ask again.".into(),
        ));
    }
    let recipe = recipes.get(&recipe_id).ok_or(Error::UnknownSite)?;
    rule_repair::prepare(
        &repairs,
        &SessionPage {
            app: &app,
            session: &current.session,
        },
        &recipe,
        &rule_id,
        provider,
    )
}

/// Sends the reviewed repair request to the provider the preview named. The answer is validated
/// in Rust, previewed on the page and returned as a diff of the one rule; nothing is saved.
#[tauri::command]
pub async fn recipes_repair_send(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    repairs: State<'_, RuleRepairs>,
    id: Uuid,
) -> Result<RepairProposal> {
    let reviewed = repairs.provider(id)?;
    let config = library.provider(reviewed.id)?;
    if config != reviewed {
        return Err(Error::Connection(
            "The provider changed since this request was prepared. Ask again.".to_owned(),
        ));
    }
    let key = credential(&config, secrets.0.as_ref()).await?;
    rule_repair::send(&repairs, &LivePage(&app), &LiveModel { config, key }, id).await
}

/// Saves the previewed replacement into the user's own recipe, keeping the old rule so it can be
/// undone, then reloads the pages under it.
#[tauri::command]
pub async fn recipes_repair_accept(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    repairs: State<'_, RuleRepairs>,
    id: Uuid,
) -> Result<()> {
    let accepted = rule_repair::accept(&repairs, &LivePage(&app), id)?;
    recipes.replace_rule(
        &accepted.recipe_id,
        &accepted.expected,
        accepted.replacement,
    )?;
    reload_script(&app, &library, &recipes)
}

/// Takes the preview off the page and forgets the proposal; the recipe is untouched.
#[tauri::command]
pub async fn recipes_repair_reject(
    app: AppHandle,
    repairs: State<'_, RuleRepairs>,
    id: Uuid,
) -> Result<()> {
    rule_repair::reject(&repairs, &LivePage(&app), id);
    Ok(())
}

/// The page script for the set in play: its recipes, then the accessibility choices.
pub(crate) fn current_script(
    app: &AppHandle,
    library: &Library,
    recipes: &Recipes,
) -> Result<String> {
    script_for(
        library,
        recipes,
        app.state::<Incognito>().mode(),
        app.state::<Entitlement>().features_pro(),
    )
}

/// Keeps the video in view playing in full-screen feeds; see the file for what it does and spares.
const FEED_PLAYER_SCRIPT: &str = include_str!("feed_player.js");

/// The page script for `mode`. The accessibility choices follow the recipes and apply in both sets,
/// then autoplay, the feed player, the video controls and dark mode, which reads the recipes' dark
/// fixes.
pub(crate) fn script_for(
    library: &Library,
    recipes: &Recipes,
    mode: crate::library::Mode,
    pro: bool,
) -> Result<String> {
    let recipe_script = recipes.script_with_local_settings(
        &library.site_options(mode)?,
        &library.local_mute_words()?,
        &library.local_block_lists()?,
    )?;
    // Dark mode is a Pro feature: without Pro its page script and per-site choices are dropped.
    let (dark, dark_sites) = if pro {
        (library.dark_mode()?, library.dark_sites()?)
    } else {
        (DarkMode::default(), Default::default())
    };
    Ok(format!(
        "{recipe_script}\n{}\n{}\n{}\n{}\n{FEED_PLAYER_SCRIPT}\n{}\n{}\n{}\n{}",
        library.accessibility()?.page_script(),
        crate::autoplay::page_script(library.autoplay()?, &library.autoplay_sites()?),
        crate::gpc::page_script(library.gpc()?, &library.gpc_sites()?),
        crate::hover_preview::page_script(
            library.hover_preview()?,
            &library.hover_preview_sites()?
        ),
        library
            .video_controls()?
            .page_script(&library.video_sites()?),
        library
            .grayscale()?
            .page_script(&library.grayscale_script_sites()?),
        dark.page_script(&dark_sites),
        crate::snippets::page_script(
            &library.snippets()?,
            library.snippet_triggers()?,
            &library.snippet_trigger_sites()?,
        )
    ))
}

/// Recompiles the page script from the current recipes and choices and hands it to the open
/// pages.
pub(crate) fn reload_script(app: &AppHandle, library: &Library, recipes: &Recipes) -> Result<()> {
    let script = current_script(app, library, recipes)?;
    app.siteview()
        .set_document_start_script(SetDocumentStartScriptRequest { script })?;
    Ok(())
}

#[tauri::command]
pub fn set_bottom_margin(library: State<'_, Library>, pixels: u32) -> Result<()> {
    library.set_bottom_margin(pixels)
}

/// `pixels: None` returns the site to the shared margin.
#[tauri::command]
pub fn set_site_bottom_margin(
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    recipe_id: String,
    pixels: Option<u32>,
) -> Result<()> {
    recipes.get(&recipe_id).ok_or(Error::UnknownOption)?;
    library.set_site_bottom_margin(&recipe_id, pixels)
}

/// The margin to keep under the page at `url`.
#[tauri::command(async)]
pub fn bottom_margin_for(
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    url: String,
) -> Result<u32> {
    let url = parse_web_url(&url)?;
    Ok(sites::bottom_margin_for(
        &recipes,
        &library.site_bottom_margins()?,
        library.bottom_margin()?,
        &url,
    ))
}

/// Lets a site's media keep playing while its page is hidden or the app is in the background, or
/// pauses it again. Every site pauses by default. `site` is a registrable domain.
/// Async so it never runs on the main thread: the iOS plugin answers from there and would wait for itself.
#[tauri::command]
pub async fn set_site_background_media(
    app: AppHandle,
    library: State<'_, Library>,
    site: String,
    enabled: bool,
) -> Result<()> {
    let sites = library.set_background_media(&site, enabled)?;
    push_background_media(&app, sites)
}

/// Tells the site views which sites may play in the background; the rest pause when hidden.
pub(crate) fn push_background_media(app: &AppHandle, sites: Vec<String>) -> Result<()> {
    app.siteview()
        .set_background_media(SetBackgroundMediaRequest {
            sites: offered(sites),
        })?;
    Ok(())
}

/// iOS is given no sites: the app declares no `audio` background mode (App Review removed it), so
/// iOS freezes it seconds after it is left and neither a page's media playing on out of sight nor
/// a picture-in-picture window can be promised there. The shell shows no switch for either, and
/// the saved lists stay as they are.
fn offered(sites: Vec<String>) -> Vec<String> {
    if cfg!(target_os = "ios") {
        Vec::new()
    } else {
        sites
    }
}

/// Lets a site's videos open in a picture-in-picture window, or stops it. Every site is off by
/// default. `site` is a registrable domain. Async for the reason given at
/// `set_site_background_media`.
#[tauri::command]
pub async fn set_site_picture_in_picture(
    app: AppHandle,
    library: State<'_, Library>,
    site: String,
    enabled: bool,
) -> Result<()> {
    let sites = library.set_picture_in_picture(&site, enabled)?;
    push_picture_in_picture(&app, sites)
}

/// Tells the site views which sites may use picture-in-picture; the rest cannot.
pub(crate) fn push_picture_in_picture(app: &AppHandle, sites: Vec<String>) -> Result<()> {
    app.siteview()
        .set_picture_in_picture(SetPictureInPictureRequest {
            sites: offered(sites),
        })?;
    Ok(())
}

/// Shows or hides the color picker on the floating button's fan. The shell draws it.
#[tauri::command]
pub fn set_color_picker(
    library: State<'_, Library>,
    enabled: bool,
    entitlement: State<'_, Entitlement>,
) -> Result<()> {
    entitlement.require_pro()?;
    library.set_color_picker(enabled)
}

/// Puts the picking layer over the page in front. The scripts are fixed: the webview chooses
/// nothing but when to run them. Async, like every command that evaluates in the page: the iOS
/// plugin answers from the main thread, so a synchronous command (which runs there) would wait
/// for itself and freeze the app.
#[tauri::command]
pub async fn color_pick_start(app: AppHandle, entitlement: State<'_, Entitlement>) -> Result<()> {
    entitlement.require_pro()?;
    LivePage(&app).evaluate(color_pick::START_SCRIPT.to_owned())?;
    Ok(())
}

/// The color under the loupe so far, or the final pick.
#[tauri::command]
pub async fn color_pick_read(
    app: AppHandle,
    entitlement: State<'_, Entitlement>,
) -> Result<color_pick::Reading> {
    entitlement.require_pro()?;
    read_color_pick(&app, color_pick::READ_SCRIPT)
}

/// Ends the pick on the color the loupe last read and returns it.
#[tauri::command]
pub async fn color_pick_accept(
    app: AppHandle,
    entitlement: State<'_, Entitlement>,
) -> Result<color_pick::Reading> {
    entitlement.require_pro()?;
    read_color_pick(&app, color_pick::ACCEPT_SCRIPT)
}

/// Runs one of the picker's fixed scripts, then swaps the page's guess for the pixel the web
/// view shows at the loupe's center (the page cannot read cross-origin media, video, gradients
/// or text). A color that cannot be read natively leaves the page's own, and a waiting loupe is
/// handed the native one so its ring shows it. Only the async commands above call it: the iOS
/// plugin answers from the main thread, so a synchronous command would wait for itself.
fn read_color_pick(app: &AppHandle, script: &str) -> Result<color_pick::Reading> {
    let page = color_pick::parse_page_reading(&LivePage(app).evaluate(script.to_owned())?);
    let Some((x, y)) = page.point else {
        return Ok(page.reading);
    };
    let Ok(Some(hex)) = app.siteview().sample_color(SampleColorRequest { x, y }) else {
        return Ok(page.reading);
    };
    if !page.reading.differs_from(&hex) {
        return Ok(page.reading);
    }
    if matches!(page.reading, color_pick::Reading::Waiting { .. })
        && let Some(push) = color_pick::set_hex_script(&hex)
    {
        let _ = LivePage(app).evaluate(push);
    }
    Ok(page.reading.with_hex(&hex))
}

/// Takes the picking layer down.
#[tauri::command]
pub async fn color_pick_cancel(app: AppHandle) -> Result<()> {
    LivePage(&app).evaluate(color_pick::CANCEL_SCRIPT.to_owned())?;
    Ok(())
}

/// Searches the page in front for `query` and selects the first match. An empty query takes the
/// search down. The script is fixed and the query travels as a JSON string. Async, like every
/// command that evaluates in the page.
#[tauri::command]
pub async fn find_in_page(app: AppHandle, query: String) -> Result<find_in_page::FindResult> {
    run_find(&app, find_in_page::Operation::Search, &query)
}

/// Moves to the next or previous match of the search in progress.
#[tauri::command]
pub async fn find_in_page_step(app: AppHandle, forward: bool) -> Result<find_in_page::FindResult> {
    let operation = if forward {
        find_in_page::Operation::Next
    } else {
        find_in_page::Operation::Previous
    };
    run_find(&app, operation, "")
}

/// Takes the highlights and the selection of the search down.
#[tauri::command]
pub async fn find_in_page_clear(app: AppHandle) -> Result<()> {
    run_find(&app, find_in_page::Operation::Clear, "")?;
    Ok(())
}

/// Checks the page in front for readability and layout problems. Read-only: the page script
/// measures and sends counts and selectors, and the report is built in Rust.
#[tauri::command]
pub async fn page_audit(app: AppHandle) -> Result<page_audit::Report> {
    let json = LivePage(&app).evaluate(page_audit::SCRIPT.to_owned())?;
    page_audit::report_from(&json)
}

/// Marks one element of the page in front, or clears the mark when the selector is empty. The
/// selector comes from an audit report and is passed as a JSON string, never as code.
#[tauri::command]
pub async fn page_audit_highlight(app: AppHandle, selector: String) -> Result<String> {
    let answer = LivePage(&app).evaluate(page_audit::highlight_script(&selector)?)?;
    Ok(page_audit::parse_highlight(&answer).to_owned())
}

fn run_find(
    app: &AppHandle,
    operation: find_in_page::Operation,
    query: &str,
) -> Result<find_in_page::FindResult> {
    let script = find_in_page::script(operation, query)?;
    Ok(find_in_page::parse_result(&LivePage(app).evaluate(script)?))
}

/// Extracts a likely article locally for the optional Reader view. The fixed script is read-only;
/// its page-derived result is validated as untrusted data before the shell receives it.
#[tauri::command]
pub async fn reader_extract(app: AppHandle) -> Result<Option<reader_mode::Article>> {
    let result = LivePage(&app).evaluate(reader_mode::SCRIPT.to_owned())?;
    Ok(reader_mode::parse_result(&result))
}

#[tauri::command]
pub async fn reader_translate_prepare(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    translations: State<'_, Translations>,
    target_language: String,
) -> Result<PreparedTranslation> {
    let (provider, _key) = active_provider(&library, &secrets).await?;
    let result = LivePage(&app).evaluate(reader_mode::SCRIPT.to_owned())?;
    let article = reader_mode::parse_result(&result)
        .ok_or_else(|| Error::Connection("No readable article text was found.".into()))?;
    translations.prepare(provider, &article.text, &target_language)
}

#[tauri::command]
pub async fn reader_translate_send(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    translations: State<'_, Translations>,
    id: Uuid,
) -> Result<String> {
    let (reviewed, prompts) = translations.take(id)?;
    let config = library.provider(reviewed.id)?;
    if config != reviewed {
        return Err(Error::Connection(
            "The provider changed since this translation was prepared. Review it again.".into(),
        ));
    }
    let key = credential(&config, secrets.0.as_ref()).await?;
    translation::send(&LiveModel { config, key }, &prompts).await
}

#[tauri::command]
pub fn reader_translate_cancel(translations: State<'_, Translations>, id: Uuid) {
    translations.discard(id);
}

#[tauri::command]
pub async fn gloss_prepare(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    glosses: State<'_, Glosses>,
    word: String,
    sentence: String,
    locale: String,
) -> Result<PreparedGloss> {
    let (provider, _key) = active_provider(&library, &secrets).await?;
    glosses.prepare(provider, &word, &sentence, &locale)
}

#[tauri::command]
pub async fn gloss_send(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    glosses: State<'_, Glosses>,
    id: Uuid,
) -> Result<String> {
    let (reviewed, prompt) = glosses.take(id)?;
    let config = library.provider(reviewed.id)?;
    if config != reviewed {
        return Err(Error::Connection(
            "The provider changed since this lookup was prepared. Look the word up again.".into(),
        ));
    }
    let key = credential(&config, secrets.0.as_ref()).await?;
    gloss::send(&LiveModel { config, key }, &prompt).await
}

#[tauri::command]
pub fn gloss_cancel(glosses: State<'_, Glosses>, id: Uuid) {
    glosses.discard(id);
}

#[tauri::command]
pub fn vocabulary_list(library: State<'_, Library>) -> Result<Vec<VocabWord>> {
    library.vocabulary()
}

#[tauri::command]
pub fn vocabulary_save(
    library: State<'_, Library>,
    word: String,
    gloss: String,
    source_url: String,
) -> Result<VocabWord> {
    library.save_vocabulary(&word, &gloss, &source_url)
}

#[tauri::command]
pub fn vocabulary_review(
    library: State<'_, Library>,
    id: String,
    level: u8,
    due_at: i64,
) -> Result<VocabWord> {
    library.review_vocabulary(&id, level, due_at)
}

#[tauri::command]
pub fn vocabulary_remove(library: State<'_, Library>, id: String) -> Result<()> {
    library.delete_vocabulary(&id)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn rewrite_prepare(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    rewrites: State<'_, Rewrites>,
    action: Action,
    target_language: Option<String>,
    custom_instruction: Option<String>,
) -> Result<PreparedRewrite> {
    if !library.assistant_rewrite_enabled()? {
        return Err(Error::Connection(
            "Assistant text rewrite is turned off.".into(),
        ));
    }
    let (provider, _key) = active_provider(&library, &secrets).await?;
    let raw = LivePage(&app).evaluate(rewrite::read_script()?)?;
    let target = rewrite::parse_target(&raw)?
        .ok_or_else(|| Error::Connection("Select text or focus an editable field first.".into()))?;
    let site = Url::parse(&target.origin)
        .ok()
        .and_then(|url| url.host_str().map(site_of_host));
    if let Some(site) = site
        && !library.assistant_rewrite_allowed(&site)?
    {
        return Err(Error::Connection(
            "Assistant text rewrite is turned off for this site.".into(),
        ));
    }
    rewrites.prepare_with_instruction(
        provider,
        target,
        action,
        target_language.as_deref(),
        custom_instruction.as_deref(),
    )
}

#[tauri::command]
pub fn set_assistant_rewrite(library: State<'_, Library>, enabled: bool) -> Result<()> {
    library.set_assistant_rewrite(enabled)
}

#[tauri::command]
pub fn set_assistant_rewrite_disabled_site(
    library: State<'_, Library>,
    site: String,
    disabled: bool,
) -> Result<()> {
    library.set_assistant_rewrite_disabled_site(&site, disabled)
}

#[tauri::command]
pub async fn rewrite_send(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    rewrites: State<'_, Rewrites>,
    id: Uuid,
) -> Result<RewriteResult> {
    let (reviewed, prompt) = rewrites.pending(id)?;
    let config = library.provider(reviewed.id)?;
    if config != reviewed {
        return Err(Error::Connection(
            "The provider changed since this rewrite was prepared. Review it again.".into(),
        ));
    }
    let key = credential(&config, secrets.0.as_ref()).await?;
    let reply = rewrite::send(&LiveModel { config, key }, &prompt).await?;
    rewrites.complete(id, &reply)
}

#[tauri::command]
pub async fn rewrite_apply(
    app: AppHandle,
    rewrites: State<'_, Rewrites>,
    id: Uuid,
) -> Result<WriteOutcome> {
    let plan = rewrites.write_plan(id)?;
    let raw = LivePage(&app).evaluate(rewrite::write_script(&plan)?)?;
    let outcome = rewrite::parse_write(&raw)?;
    rewrites.finish(id, outcome);
    Ok(outcome)
}

#[tauri::command]
pub fn rewrite_cancel(rewrites: State<'_, Rewrites>, id: Uuid) {
    rewrites.discard(id);
}

#[tauri::command]
pub async fn video_subtitles_prepare(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    subtitles: State<'_, PreparedSubtitles>,
    target_language: String,
) -> Result<SubtitlePreview> {
    let (provider, _key) = active_provider(&library, &secrets).await?;
    let raw = LivePage(&app).evaluate(video_subtitles::collect_script())?;
    let scan = video_subtitles::parse_scan(&raw)?;
    subtitles.prepare(
        &scan.url,
        &scan.session_id,
        provider,
        &target_language,
        &scan.cues,
    )
}

#[tauri::command]
pub async fn video_subtitles_send(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    subtitles: State<'_, PreparedSubtitles>,
    id: Uuid,
) -> Result<usize> {
    let pending = subtitles.take(id)?;
    let scan =
        video_subtitles::parse_scan(&LivePage(&app).evaluate(video_subtitles::collect_script())?)?;
    if scan.url != pending.url || scan.session_id != pending.session_id {
        return Err(Error::Connection(
            "The page changed before subtitles were translated.".into(),
        ));
    }
    let config = library.provider(pending.provider.id)?;
    if config != pending.provider {
        return Err(provider_changed());
    }
    let key = credential(&config, secrets.0.as_ref()).await?;
    let pairs = video_subtitles::translate(
        &LiveModel { config, key },
        &pending.target_language,
        &pending.batches,
    )
    .await?;
    let applied = LivePage(&app).evaluate(video_subtitles::apply_script(
        &pending.url,
        &pending.session_id,
        &pairs,
    ))?;
    if serde_json::from_str::<bool>(&applied).unwrap_or(false) {
        subtitles.start_session(pending);
        Ok(pairs.len())
    } else {
        Err(Error::Connection(
            "The page changed before subtitles could be applied.".into(),
        ))
    }
}

#[tauri::command]
pub async fn video_subtitles_update(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    subtitles: State<'_, PreparedSubtitles>,
) -> Result<Progress> {
    let Some(session) = subtitles.session() else {
        return Ok(Progress {
            applied: 0,
            done: true,
        });
    };
    let scan =
        video_subtitles::parse_scan(&LivePage(&app).evaluate(video_subtitles::collect_script())?)?;
    if scan.url != session.url || scan.session_id != session.session_id {
        subtitles.end();
        return Ok(Progress {
            applied: 0,
            done: true,
        });
    }
    let budget = page_translation::MAX_PAGE_CHARS.saturating_sub(session.sent);
    if budget == 0 || session.cue_count >= video_subtitles::MAX_CUES {
        subtitles.end();
        return Ok(Progress {
            applied: 0,
            done: true,
        });
    }
    let unseen = subtitles.unseen(&scan.url, &scan.session_id, &scan.cues);
    let batches = video_subtitles::plan_with_budget(&unseen, budget)?;
    if batches.is_empty() {
        return Ok(Progress {
            applied: 0,
            done: false,
        });
    }
    let config = library.provider(session.provider.id)?;
    if config != session.provider {
        subtitles.end();
        return Err(provider_changed());
    }
    let key = credential(&config, secrets.0.as_ref()).await?;
    let pairs = video_subtitles::translate(
        &LiveModel { config, key },
        &session.target_language,
        &batches,
    )
    .await?;
    let applied = LivePage(&app).evaluate(video_subtitles::apply_script(
        &session.url,
        &session.session_id,
        &pairs,
    ))?;
    if !serde_json::from_str::<bool>(&applied).unwrap_or(false) {
        subtitles.end();
        return Ok(Progress {
            applied: 0,
            done: true,
        });
    }
    let translated: Vec<_> = pairs.iter().map(|(cue, _)| cue.clone()).collect();
    subtitles.mark_seen(&translated);
    Ok(Progress {
        applied: pairs.len(),
        done: false,
    })
}

#[tauri::command(async)]
pub fn video_subtitles_stop(app: AppHandle, subtitles: State<'_, PreparedSubtitles>) -> Result<()> {
    subtitles.end();
    LivePage(&app).evaluate("(function(){var s=window[Symbol.for('openmedia.videoSubtitles')];if(s&&s.stop)s.stop();return true;})()".to_owned())?;
    Ok(())
}

#[tauri::command]
pub fn video_subtitles_cancel(subtitles: State<'_, PreparedSubtitles>, id: Uuid) {
    subtitles.cancel(id);
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn pdf_ai_prepare(
    manager: State<'_, crate::downloads::Manager>,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    assistant: State<'_, PdfAssistant>,
    id: Uuid,
    action: PdfAction,
    request: String,
) -> Result<PdfPreview> {
    let (provider, _) = active_provider(&library, &secrets).await?;
    let manager = manager.inner().clone();
    let (text, pages) = tokio::task::spawn_blocking(move || {
        crate::downloads::pdf_tools::extract_text(&manager, id)
    })
    .await
    .map_err(|_| Error::Download("PDF text extraction failed".into()))??;
    assistant.prepare(provider, action, &request, &text, pages)
}

#[tauri::command]
pub async fn pdf_ai_send(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    assistant: State<'_, PdfAssistant>,
    id: Uuid,
) -> Result<String> {
    let pending = assistant.take(id)?;
    let active_id = library.ai_settings()?.active_id;
    if active_id != Some(pending.provider.id) {
        return Err(provider_changed());
    }
    let provider = library.provider(pending.provider.id)?;
    if provider != pending.provider {
        return Err(provider_changed());
    }
    let key = credential(&provider, secrets.0.as_ref()).await?;
    pdf_assistant::send(
        &LiveModel {
            config: provider,
            key,
        },
        pending,
    )
    .await
}

#[tauri::command]
pub fn pdf_ai_cancel(assistant: State<'_, PdfAssistant>, id: Uuid) {
    assistant.cancel(id);
}

#[tauri::command]
pub async fn page_translate_prepare(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    translations: State<'_, PageTranslations>,
    target_language: String,
    mode: page_translation::Mode,
) -> Result<Preview> {
    let scan =
        page_translate::parse_scan(&LivePage(&app).evaluate(page_translate::scan_script(false))?)?;
    let site = Url::parse(&scan.url)
        .ok()
        .and_then(|url| url.host_str().map(site_of_host))
        .ok_or_else(|| Error::Connection("This page cannot be translated.".into()))?;
    if library.page_translate_excluded_sites()?.contains(&site) {
        return Err(Error::Connection(
            "Page translation is disabled for this site.".into(),
        ));
    }
    let (provider, _key) = active_provider(&library, &secrets).await?;
    translations.prepare(&scan.url, provider, &target_language, mode, &scan.units)
}

#[tauri::command]
pub fn set_page_translate_excluded_site(
    library: State<'_, Library>,
    site: String,
    excluded: bool,
) -> Result<()> {
    library.set_page_translate_excluded_site(&site, excluded)
}

#[tauri::command]
pub async fn page_translate_send(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    translations: State<'_, PageTranslations>,
    id: Uuid,
) -> Result<Progress> {
    let pending = translations.take_pending(id)?;
    let config = library.provider(pending.provider.id)?;
    if config != pending.provider {
        return Err(provider_changed());
    }
    let key = credential(&config, secrets.0.as_ref()).await?;
    let pairs = page_translation::translate(
        &LiveModel { config, key },
        &pending.target_language,
        &pending.batches,
    )
    .await?;
    let sent = page_translation::batch_chars(&pending.batches);
    let reply = apply_page(&app, &pending.url, pending.mode, &pairs)?;
    if reply.moved {
        return Err(Error::Connection(
            "The page changed before the translation could be applied.".into(),
        ));
    }
    let applied = reply.applied;
    translations.start_session(pending, sent);
    Ok(Progress {
        applied,
        done: false,
    })
}

#[tauri::command]
pub async fn page_translate_update(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    translations: State<'_, PageTranslations>,
) -> Result<Progress> {
    let Some(session) = translations.session() else {
        return Ok(Progress {
            applied: 0,
            done: true,
        });
    };
    let config = library.provider(session.provider.id)?;
    if config != session.provider {
        return Err(provider_changed());
    }
    let scan =
        page_translate::parse_scan(&LivePage(&app).evaluate(page_translate::scan_script(true))?)?;
    if scan.url != session.url {
        return end_session(&app, &translations);
    }
    let budget = page_translation::MAX_PAGE_CHARS.saturating_sub(session.sent);
    let plan = page_translation::plan_units(&scan.units, budget)?;
    if plan.batches.is_empty() {
        return Ok(Progress {
            applied: 0,
            done: session.sent >= page_translation::MAX_PAGE_CHARS,
        });
    }
    let key = credential(&config, secrets.0.as_ref()).await?;
    let pairs = page_translation::translate(
        &LiveModel { config, key },
        &session.target_language,
        &plan.batches,
    )
    .await?;
    let sent = page_translation::batch_chars(&plan.batches);
    let reply = apply_page(&app, &session.url, session.mode, &pairs)?;
    if reply.moved {
        return end_session(&app, &translations);
    }
    translations.add_sent(sent);
    Ok(Progress {
        applied: reply.applied,
        done: false,
    })
}

#[tauri::command]
pub async fn page_translate_stop(
    app: AppHandle,
    translations: State<'_, PageTranslations>,
) -> Result<()> {
    LivePage(&app).evaluate(page_translate::restore_script())?;
    translations.end();
    Ok(())
}

fn apply_page(
    app: &AppHandle,
    url: &str,
    mode: page_translation::Mode,
    pairs: &[(String, String)],
) -> Result<page_translate::ApplyReply> {
    page_translate::parse_apply(
        &LivePage(app).evaluate(page_translate::apply_script(url, mode, pairs))?,
    )
}

fn end_session(app: &AppHandle, translations: &PageTranslations) -> Result<Progress> {
    LivePage(app).evaluate(page_translate::restore_script())?;
    translations.end();
    Ok(Progress {
        applied: 0,
        done: true,
    })
}

fn provider_changed() -> Error {
    Error::Connection(
        "The provider changed since this translation was prepared. Review it again.".into(),
    )
}

/// Asks a site for its desktop page, or stops. `site` is a registrable domain. Pages already open
/// on that site reload. Async for the reason given at `set_site_background_media`.
#[tauri::command]
pub async fn set_site_desktop(
    app: AppHandle,
    library: State<'_, Library>,
    site: String,
    enabled: bool,
) -> Result<()> {
    let sites = library.set_desktop_site(&site, enabled)?;
    push_desktop_sites(&app, sites)
}

/// Tells the site views which sites are asked for a desktop page; the rest get the device's.
pub(crate) fn push_desktop_sites(app: &AppHandle, sites: Vec<String>) -> Result<()> {
    app.siteview()
        .set_desktop_sites(SetDesktopSitesRequest { sites })?;
    Ok(())
}

/// Opens the system's share sheet for the address of the page in front. Phones and tablets only:
/// the Mac and desktop builds have no sheet, and the shell copies the address there.
#[tauri::command]
pub async fn share_page(app: AppHandle, url: String, title: Option<String>) -> Result<()> {
    app.siteview().share(ShareRequest { url, title })?;
    Ok(())
}

/// The address as the link cleaner would rewrite a link to it, for copying, sharing and typed
/// addresses, which never pass through a click. Unchanged while blocking is off everywhere or for
/// the address's site, the same switches that decide whether the cleaner reaches the page.
#[tauri::command]
pub async fn clean_link(
    app: AppHandle,
    library: State<'_, Library>,
    url: String,
) -> Result<String> {
    let Ok(page) = Url::parse(&url) else {
        return Ok(url);
    };
    let site = site_of_host(page.host_str().unwrap_or_default());
    let site_disabled = library.ad_block_disabled_sites()?.contains(&site);
    if !app.state::<Entitlement>().features_pro() || !library.ad_block_enabled()? || site_disabled {
        return Ok(url);
    }
    link_clean::clean(&url)
}
/// Opens the active page in the platform's local print flow.
#[tauri::command]
pub async fn print_page(app: AppHandle) -> Result<()> {
    app.siteview().print_page()?;
    Ok(())
}

/// Clears the chosen kinds of site data, for one site or for every site, in the profile of the
/// page in front, then reloads it. Async for the reason given at `set_site_background_media`.
#[tauri::command]
pub async fn clear_browsing_data(
    app: AppHandle,
    library: State<'_, Library>,
    site: Option<String>,
    kinds: Vec<DataKind>,
    since: Option<u64>,
) -> Result<()> {
    let mut stores = vec![library.profile_id()?.to_string()];
    stores.extend(
        library
            .favorite_store_ids_for_site(site.as_deref())?
            .into_iter()
            .map(|store| store.to_string()),
    );
    app.siteview().clear_browsing(ClearBrowsingRequest {
        site,
        kinds,
        since,
        stores,
    })?;
    Ok(())
}

/// What this system can clear, so the sheet offers only that.
#[tauri::command]
pub fn clear_capabilities() -> ClearCapabilities {
    ClearCapabilities::current()
}

/// Whether the shell can clear every site's cache while idle: desktop only, because the shell's
/// own timer runs there, and only where every site can be cleared.
#[tauri::command]
pub fn auto_clear_supported() -> bool {
    cfg!(desktop) && ClearCapabilities::current().all_sites
}

/// Sets the idle minutes before the active profile's cache is cleared; 0 turns it off. Returns
/// the saved value.
#[tauri::command]
pub fn set_auto_clear_idle_minutes(library: State<'_, Library>, minutes: u32) -> Result<u32> {
    if minutes != 0 && !auto_clear_supported() {
        return Err(Error::AutoClearUnsupported);
    }
    library.set_auto_clear_idle_minutes(minutes, crate::clear_data::unix_now())?;
    library.auto_clear_idle_minutes()
}

/// Records input in the shell window. Only the shell can call this; site webviews have no IPC.
#[tauri::command]
pub fn mark_active(library: State<'_, Library>) -> Result<()> {
    library.note_auto_clear_input(crate::clear_data::unix_now())
}

/// Records whether any site in the window is playing media, which holds off the idle clear.
#[tauri::command]
pub fn set_clear_media_playing(auto_clear: State<'_, AutoClear>, playing: bool) {
    auto_clear.set_playing(playing);
}

/// Lists the decisions saved for sites in the active profile.
#[tauri::command]
pub fn site_permissions(
    library: State<'_, Library>,
) -> Result<Vec<crate::library::SitePermissionGrant>> {
    library.site_permissions()
}

/// Remembers a site's native browser permission decision in the active profile.
#[tauri::command]
pub async fn set_site_permission(
    _app: AppHandle,
    library: State<'_, Library>,
    site: String,
    kind: SitePermissionKind,
    allowed: bool,
) -> Result<()> {
    library.set_site_permission(&site, kind, allowed)?;
    #[cfg(mobile)]
    _app.siteview()
        .set_site_permission(SetSitePermissionRequest {
            profile: library.profile_id()?.to_string(),
            site: tauri_plugin_siteview::site::site_of_host(&site),
            kind: match kind {
                SitePermissionKind::Camera => NativeSitePermissionKind::Camera,
                SitePermissionKind::Microphone => NativeSitePermissionKind::Microphone,
                SitePermissionKind::Location => NativeSitePermissionKind::Location,
            },
            allowed: Some(allowed),
        })?;
    Ok(())
}

/// Forgets a site's decision; a new request asks again.
#[tauri::command]
pub async fn remove_site_permission(
    _app: AppHandle,
    library: State<'_, Library>,
    site: String,
    kind: SitePermissionKind,
) -> Result<()> {
    library.remove_site_permission(&site, kind)?;
    #[cfg(mobile)]
    _app.siteview()
        .set_site_permission(SetSitePermissionRequest {
            profile: library.profile_id()?.to_string(),
            site: tauri_plugin_siteview::site::site_of_host(&site),
            kind: match kind {
                SitePermissionKind::Camera => NativeSitePermissionKind::Camera,
                SitePermissionKind::Microphone => NativeSitePermissionKind::Microphone,
                SitePermissionKind::Location => NativeSitePermissionKind::Location,
            },
            allowed: None,
        })?;
    Ok(())
}

/// Shows or hides the bookmark button on the floating button's fan. The shell draws it.
#[tauri::command]
pub fn set_bookmark_button(library: State<'_, Library>, enabled: bool) -> Result<()> {
    library.set_bookmark_button(enabled)
}

/// Shows or hides the Reload / Stop button on the floating button's fan.
#[tauri::command]
pub fn set_reload_button(library: State<'_, Library>, enabled: bool) -> Result<()> {
    library.set_reload_button(enabled)
}

/// Hides or shows one of the floating button's fan buttons. Settings cannot be hidden. The shell
/// draws the fan.
#[tauri::command]
pub fn set_fan_button_hidden(
    library: State<'_, Library>,
    button: String,
    hidden: bool,
) -> Result<()> {
    library.set_fan_button_hidden(&button, hidden)
}

/// Shows or hides the technology detector on the floating button's fan. The shell draws it.
#[tauri::command]
pub fn set_tech_detector(
    library: State<'_, Library>,
    enabled: bool,
    entitlement: State<'_, Entitlement>,
) -> Result<()> {
    entitlement.require_pro()?;
    library.set_tech_detector(enabled)
}

/// Shows or hides the reference overlay button on the floating button's fan (desktop only).
#[tauri::command]
pub fn set_reference_overlay(library: State<'_, Library>, enabled: bool) -> Result<()> {
    library.set_reference_overlay(enabled)
}

/// Shows or hides the Collectors button on the floating button's fan. Off until the user turns it on.
#[tauri::command]
pub fn set_collectors_button(library: State<'_, Library>, enabled: bool) -> Result<()> {
    library.set_collectors_button(enabled)
}

/// What the page in front is built with, matched in Rust against its own table of technologies.
/// The evidence script runs in the page's own world, where its globals and the properties its
/// libraries leave on elements are visible; the page can forge what it returns, but only into
/// names the table already has. Async like every command that evaluates in the page.
#[tauri::command]
pub async fn tech_detect(
    app: AppHandle,
    entitlement: State<'_, Entitlement>,
) -> Result<Vec<tech_detect::Detected>> {
    entitlement.require_pro()?;
    let evidence = app.siteview().evaluate(EvaluateRequest {
        script: tech_detect::script(),
        page_world: true,
    })?;
    Ok(tech_detect::detect(&evidence))
}

/// Shows or hides the floating back button. The shell draws it; nothing native changes.
#[tauri::command]
pub fn set_back_button(library: State<'_, Library>, enabled: bool) -> Result<()> {
    library.set_back_button(enabled)
}

/// Saves the accessibility choices. The open pages take them at once, as with a recipe switch,
/// so this is async for the reason given at `open_site`.
#[tauri::command]
pub async fn set_accessibility(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    accessibility: Accessibility,
) -> Result<()> {
    library.set_accessibility(accessibility)?;
    reload_script(&app, &library, &recipes)
}

/// Saves the choices for the video controls in full-screen feeds. Open pages take them at once.
#[tauri::command]
pub async fn set_video_controls(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    video_controls: VideoControls,
) -> Result<()> {
    library.set_video_controls(video_controls)?;
    reload_script(&app, &library, &recipes)
}

/// Saves what the user chose for one site's video controls (`site` is a registrable domain); a
/// choice with nothing in it returns the site to the shared one. Open pages take it at once.
#[tauri::command]
pub async fn set_site_video_controls(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    site: String,
    video: SiteVideo,
) -> Result<()> {
    library.set_site_video(&site, video)?;
    reload_script(&app, &library, &recipes)
}

/// Saves the grayscale look. Open pages take it at once.
#[tauri::command]
pub async fn set_grayscale(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    grayscale: Grayscale,
) -> Result<()> {
    library.set_grayscale(grayscale)?;
    reload_script(&app, &library, &recipes)
}

/// Saves one site's grayscale choice (`site` is a registrable domain); `None` returns the site to
/// the global switch. Open pages take it at once.
#[tauri::command]
pub async fn set_site_grayscale(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    site: String,
    mode: Option<SiteDarkMode>,
) -> Result<()> {
    library.set_site_grayscale(&site, mode)?;
    reload_script(&app, &library, &recipes)
}

/// Sets the sites a usage reminder has turned grey today, and tells the page in front whether it
/// is one of them. Nothing is saved: the shell sends it again whenever it reads the day's usage or
/// the page in front changes. The page is told that one fact about itself, not the list, and
/// nothing reloads.
#[tauri::command]
pub async fn set_usage_grayscale(
    app: AppHandle,
    library: State<'_, Library>,
    sites: Vec<String>,
    active: bool,
) -> Result<()> {
    library.set_usage_grayscale(&sites)?;
    let _ = app.siteview().evaluate(EvaluateRequest {
        script: format!(
            "(function(){{var f=document.__openmediaGrayscaleUsage;if(typeof f==='function')f({active});return 1}})()"
        ),
        page_world: true,
    });
    Ok(())
}

/// Saves the autoplay choice for every site. Open pages take it at once.
#[tauri::command]
pub async fn set_autoplay(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    mode: AutoplayMode,
) -> Result<()> {
    library.set_autoplay(mode)?;
    reload_script(&app, &library, &recipes)
}

/// Saves one site's autoplay choice (`site` is a registrable domain); `None` returns the site to
/// the global choice. Open pages take it at once.
#[tauri::command]
pub async fn set_site_autoplay(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    site: String,
    mode: Option<AutoplayMode>,
) -> Result<()> {
    library.set_site_autoplay(&site, mode)?;
    reload_script(&app, &library, &recipes)
}

/// Saves the hover preview choice for every site. Open pages take it at once.
#[tauri::command]
pub async fn set_hover_preview(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    mode: HoverPreviewMode,
) -> Result<()> {
    library.set_hover_preview(mode)?;
    reload_script(&app, &library, &recipes)
}

/// Saves one site's hover preview choice (`site` is a registrable domain); `None` returns the site
/// to the global choice. Open pages take it at once.
#[tauri::command]
pub async fn set_site_hover_preview(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    site: String,
    mode: Option<HoverPreviewMode>,
) -> Result<()> {
    library.set_site_hover_preview(&site, mode)?;
    reload_script(&app, &library, &recipes)
}

/// Saves the Global Privacy Control choice for every site. Open pages take it at once.
#[tauri::command]
pub async fn set_gpc(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    mode: GpcMode,
) -> Result<()> {
    library.set_gpc(mode)?;
    reload_script(&app, &library, &recipes)
}

/// Saves one site's Global Privacy Control choice (`site` is a registrable domain); `None` returns the site to
/// the global choice. Open pages take it at once.
#[tauri::command]
pub async fn set_site_gpc(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    site: String,
    mode: Option<GpcMode>,
) -> Result<()> {
    library.set_site_gpc(&site, mode)?;
    reload_script(&app, &library, &recipes)
}

/// Saves the dark mode choices. Open pages take them at once.
#[tauri::command]
pub async fn set_dark_mode(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    dark_mode: DarkMode,
    entitlement: State<'_, Entitlement>,
) -> Result<()> {
    entitlement.require_pro()?;
    library.set_dark_mode(dark_mode)?;
    reload_script(&app, &library, &recipes)
}

/// Saves what the user chose for one site's dark mode (`site` is a registrable domain); a choice
/// with nothing in it returns the site to the global settings. Open pages take it at once.
#[tauri::command]
pub async fn set_site_dark_mode(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    site: String,
    dark: SiteDark,
    entitlement: State<'_, Entitlement>,
) -> Result<()> {
    entitlement.require_pro()?;
    library.set_site_dark(&site, dark)?;
    reload_script(&app, &library, &recipes)
}

/// Turns the "show what will be sent" step of the AI assistant on or off.
#[tauri::command]
pub fn set_ai_preview(library: State<'_, Library>, enabled: bool) -> Result<()> {
    library.set_ai_preview(enabled)
}

/// Selects the compact semantic snapshot for future AI requests.
#[tauri::command]
pub fn set_ai_compact_snapshot(library: State<'_, Library>, enabled: bool) -> Result<()> {
    library.set_ai_compact_snapshot(enabled)
}

/// A provider as the shell sees it: settings plus whether a key exists, never the key itself.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    #[serde(flatten)]
    config: ProviderConfig,
    has_key: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiState {
    providers: Vec<ProviderView>,
    active_id: Option<Uuid>,
}

pub(crate) fn save_key(
    library: &Library,
    store: &dyn SecretStore,
    id: Uuid,
    key: &str,
) -> Result<()> {
    library.provider(id)?;
    validate_key(key)?;
    store.set(id, key)
}

fn forget_provider(library: &Library, store: &dyn SecretStore, id: Uuid) -> Result<()> {
    library.delete_provider(id)?;
    store.delete(id)
}

fn view(secrets: &Secrets, config: ProviderConfig) -> Result<ProviderView> {
    let has_key = secrets.0.exists(config.id)?;
    Ok(ProviderView { config, has_key })
}

#[tauri::command]
pub fn ai_state(library: State<'_, Library>, secrets: State<'_, Secrets>) -> Result<AiState> {
    let settings = library.ai_settings()?;
    Ok(AiState {
        providers: settings
            .providers
            .into_iter()
            .map(|config| view(&secrets, config))
            .collect::<Result<_>>()?,
        active_id: settings.active_id,
    })
}

#[tauri::command]
pub fn ai_save_provider(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    provider: ProviderInput,
) -> Result<ProviderView> {
    let before = provider.id.and_then(|id| library.provider(id).ok());
    let saved = library.upsert_provider(provider)?;
    // A stored key belongs to the endpoint it was entered for: pointing the provider elsewhere
    // would send that key to a different host, so it has to be entered again.
    if before.is_some_and(|before| before.base_url != saved.base_url || before.kind != saved.kind) {
        secrets.0.delete(saved.id)?;
    }
    view(&secrets, saved)
}

#[tauri::command]
pub fn ai_delete_provider(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    id: Uuid,
) -> Result<()> {
    forget_provider(&library, secrets.0.as_ref(), id)
}

/// The key travels shell to Rust once and is written straight to the secure store. It is never
/// returned, logged, or put in an error.
#[tauri::command]
pub fn ai_set_key(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    id: Uuid,
    key: String,
) -> Result<()> {
    save_key(&library, secrets.0.as_ref(), id, &key)
}

#[tauri::command]
pub fn ai_remove_key(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    id: Uuid,
) -> Result<()> {
    library.provider(id)?;
    secrets.0.delete(id)
}

#[tauri::command]
pub fn ai_set_active(library: State<'_, Library>, id: Option<Uuid>) -> Result<()> {
    library.set_active_provider(id)
}

/// Asks the provider for its model list: proves the key works and returns the choices.
#[tauri::command]
pub async fn ai_test(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    id: Uuid,
) -> Result<Vec<String>> {
    let provider = library.provider(id)?;
    let key = credential(&provider, secrets.0.as_ref()).await?;
    list_models(models_request(provider.kind, &provider.base_url, &key)).await
}

/// The page the user is looking at, as the assistant reads and previews it. The plugin's
/// `evaluate` is Rust-only: no webview can call it.
struct LivePage<'a>(&'a AppHandle);

impl Page for LivePage<'_> {
    fn evaluate(&self, script: String) -> Result<String> {
        Ok(self.0.siteview().evaluate(EvaluateRequest {
            script,
            page_world: false,
        })?)
    }
}

pub(crate) struct SessionPage<'a> {
    pub(crate) app: &'a AppHandle,
    pub(crate) session: &'a str,
}

impl Page for SessionPage<'_> {
    fn evaluate(&self, script: String) -> Result<String> {
        Ok(self.app.siteview().evaluate_in(
            self.session,
            EvaluateRequest {
                script,
                page_world: false,
            },
        )?)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenTab {
    pub id: String,
    pub title: Option<String>,
    pub host: String,
}

#[tauri::command]
pub fn collector_tabs_list(app: AppHandle) -> Vec<OpenTab> {
    let sessions = app.siteview().list_sessions();
    let Some(profile) = sessions
        .iter()
        .find(|session| session.active)
        .map(|session| session.profile.clone())
    else {
        return Vec::new();
    };
    sessions
        .into_iter()
        .filter(|session| session.profile == profile)
        .map(|session| OpenTab {
            id: session.session,
            title: session.title,
            host: session.host,
        })
        .collect()
}

#[tauri::command]
pub fn collector_tabs_attach(
    app: AppHandle,
    grants: State<'_, tabs::Grants>,
    chat_id: Uuid,
    session_ids: Vec<String>,
) -> Result<()> {
    let sessions = app.siteview().list_sessions();
    let profile = sessions
        .iter()
        .find(|session| session.active)
        .map(|session| session.profile.clone())
        .ok_or_else(|| Error::Connection("The active tab could not be read.".into()))?;
    let live: Vec<String> = sessions
        .into_iter()
        .filter(|session| session.profile == profile)
        .map(|session| session.session)
        .collect();
    grants.set(chat_id, &session_ids, &live)
}

#[tauri::command]
pub fn collector_tabs_end(grants: State<'_, tabs::Grants>, chat_id: Uuid) {
    grants.close_chat(chat_id);
}

/// The user's active provider. The key is read here, in Rust, and never leaves this struct except
/// inside the provider request.
struct LiveModel {
    config: ProviderConfig,
    key: Zeroizing<String>,
}

impl Model for LiveModel {
    async fn complete(&self, prompt: &Prompt, schema: &serde_json::Value) -> Result<String> {
        provider::complete(&self.config, &self.key, prompt, schema).await
    }

    async fn investigate(
        &self,
        prompt: &Prompt,
        tools: &[ToolDefinition],
        run: &(dyn Fn(&str, &serde_json::Value) -> Result<String> + Sync),
    ) -> Result<String> {
        inspect::investigate(self, prompt, tools, run).await
    }
}

impl hub::Model for LiveModel {
    async fn complete_with_tools(
        &self,
        system: &str,
        tools: &[ToolDefinition],
        turns: &[Turn],
    ) -> Result<ModelReply> {
        provider::complete_with_tools(&self.config, &self.key, system, tools, turns).await
    }
}

pub(crate) async fn active_provider(
    library: &Library,
    secrets: &Secrets,
) -> Result<(ProviderConfig, Zeroizing<String>)> {
    let settings = library.ai_settings()?;
    let config = settings
        .active_id
        .and_then(|id| settings.providers.into_iter().find(|p| p.id == id))
        .ok_or_else(|| Error::Connection("Choose an AI provider in Settings first.".to_owned()))?;
    let key = credential(&config, secrets.0.as_ref()).await?;
    Ok((config, key))
}

/// What the shell sends with a request: the words, and the earlier turns of the chat it
/// continues (only the user's own words and how each ended).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatRequest {
    request: String,
    #[serde(default)]
    earlier: Vec<EarlierTurn>,
    #[serde(default)]
    chat_id: Option<Uuid>,
}

/// Reads the page and builds what would be sent; nothing leaves the device. Async for the same
/// reason as `open_site`.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn ai_prepare(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    secrets: State<'_, Secrets>,
    agent: State<'_, Agent>,
    grants: State<'_, tabs::Grants>,
    chat: ChatRequest,
) -> Result<PreparedRequest> {
    let compact_snapshot = library.state()?.ai_compact_snapshot;
    let (provider, _key) = active_provider(&library, &secrets).await?;
    let choices = library.site_options(app.state::<Incognito>().mode())?;
    let mut sessions = app.siteview().list_sessions();
    let current = sessions
        .iter()
        .find(|session| session.active)
        .cloned()
        .ok_or_else(|| Error::Connection("The active tab could not be read.".into()))?;
    sessions.retain(|session| session.profile == current.profile);
    let live_ids: Vec<String> = sessions
        .iter()
        .map(|session| session.session.clone())
        .collect();
    let session_ids = grants.sessions(chat.chat_id, &current.session, &live_ids);
    let mut attached_tabs = Vec::new();
    for session_id in session_ids.iter().skip(1) {
        let session = sessions
            .iter()
            .find(|session| &session.session == session_id)
            .ok_or_else(|| Error::Connection("A selected tab is no longer open.".into()))?;
        let snapshot = redacted_page_snapshot(&SessionPage {
            app: &app,
            session: session_id,
        })?;
        let snapshot_text = if compact_snapshot {
            snapshot.to_compact_prompt_json()
        } else {
            snapshot.to_text()
        };
        attached_tabs.push(prompt::AttachedTab {
            title: session.title.clone(),
            host: snapshot.host,
            path: snapshot.path,
            snapshot: snapshot_text,
        });
    }
    agent::prepare(
        &agent,
        &SessionPage {
            app: &app,
            session: &current.session,
        },
        PrepareInput {
            request: chat.request,
            earlier: chat.earlier,
            attached_tabs,
            provider,
            compact_snapshot,
            context: |host: &str, path: &str| {
                let base = Url::parse(&format!("https://{host}{path}"))
                    .ok()
                    .and_then(|url| recipes.for_url(&url));
                RecipeContext {
                    option_states: base
                        .as_ref()
                        .and_then(|recipe| choices.get(&recipe.id).cloned())
                        .unwrap_or_default(),
                    base,
                }
            },
        },
    )
}

/// Sends the prepared request to the user's provider. A change is previewed on the page and
/// returned as what it would change; a question comes back as an answer and leaves nothing
/// behind. Each step is reported on `on_activity` as it happens, so the shell can show the work
/// while the model answers.
#[tauri::command]
pub async fn ai_send(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    agent: State<'_, Agent>,
    id: Uuid,
    on_activity: Channel<Activity>,
) -> Result<Reply> {
    // Send to the provider the preview named, not whichever one is active now.
    let reviewed = agent.get(id)?.provider;
    let config = library.provider(reviewed.id)?;
    if config != reviewed {
        return Err(Error::Connection(
            "The provider changed since this request was prepared. Ask again.".to_owned(),
        ));
    }
    let key = credential(&config, secrets.0.as_ref()).await?;
    agent::send(
        &agent,
        &LivePage(&app),
        &LiveModel { config, key },
        &|step| {
            let _ = on_activity.send(step);
        },
        id,
    )
    .await
}

pub(crate) fn redacted_page_snapshot(page: &impl Page) -> Result<Snapshot> {
    tabs::read_snapshot(page)
}

fn action_page_context(page: &impl Page, snapshot: &Snapshot) -> Result<(String, String)> {
    let raw = page.evaluate("location.href".to_owned())?;
    let page_url = serde_json::from_str::<String>(&raw).unwrap_or(raw);
    let url = Url::parse(&page_url).map_err(|_| {
        Error::Connection("The page action stopped because the page changed.".into())
    })?;
    if !matches!(url.scheme(), "http" | "https")
        || !url
            .host_str()
            .is_some_and(|host| host.eq_ignore_ascii_case(&snapshot.host))
        || url.path() != snapshot.path
    {
        return Err(Error::Connection(
            "The page action stopped because the page changed.".into(),
        ));
    }
    Ok((url.origin().ascii_serialization(), page_url))
}

fn ensure_action_session(app: &AppHandle, session: &str) -> Result<()> {
    if app.state::<Incognito>().is_active()
        || !app
            .siteview()
            .list_sessions()
            .iter()
            .any(|item| item.active && item.session == session)
    {
        return Err(Error::Connection(
            "Page actions are unavailable for this tab.".into(),
        ));
    }
    Ok(())
}

fn action_page<'a>(app: &'a AppHandle, session: &'a str) -> SessionPage<'a> {
    SessionPage { app, session }
}

#[tauri::command]
pub async fn ai_page_action_prepare(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    runs: State<'_, PageActionRuns>,
    session: String,
    goal: String,
) -> Result<page_actions::PreparedAction> {
    ensure_action_session(&app, &session)?;
    let page = action_page(&app, &session);
    let snapshot = redacted_page_snapshot(&page)?;
    let (origin, page_url) = action_page_context(&page, &snapshot)?;
    let (provider, _key) = active_provider(&library, &secrets).await?;
    runs.stop_session(&session);
    runs.create(page_actions::NewRun {
        session,
        origin,
        page_url,
        goal,
        snapshot,
        provider_id: provider.id,
        provider_name: provider.name,
        model: provider.model,
    })
}

#[tauri::command]
pub async fn ai_page_action_send(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    runs: State<'_, PageActionRuns>,
    id: Uuid,
) -> Result<page_actions::ActionCard> {
    let (goal, snapshot, provider_id, session, origin, page_url, provider_name, model_name) =
        runs.request(id)?;
    ensure_action_session(&app, &session)?;
    let (config, key) = active_provider(&library, &secrets).await?;
    if config.id != provider_id || config.name != provider_name || config.model != model_name {
        runs.stop(id);
        return Err(Error::Connection(
            "The selected AI provider changed. Start the page action again.".into(),
        ));
    }
    let proposal = match page_actions::propose(&LiveModel { config, key }, &goal, &snapshot).await {
        Ok(proposal) => proposal,
        Err(error) => {
            runs.stop(id);
            return Err(error);
        }
    };
    let result = (|| {
        let page = action_page(&app, &session);
        let current_snapshot = redacted_page_snapshot(&page)?;
        let (current_origin, current_url) = action_page_context(&page, &current_snapshot)?;
        if origin != current_origin || page_url != current_url {
            return Err(Error::Connection(
                "The page changed while the assistant was responding.".into(),
            ));
        }
        runs.accept_proposal(id, proposal)
    })();
    if result.is_err() {
        runs.stop(id);
    }
    result
}

#[tauri::command]
pub async fn ai_page_action_approve(
    app: AppHandle,
    runs: State<'_, PageActionRuns>,
    id: Uuid,
) -> Result<Option<page_actions::PreparedAction>> {
    let (session, origin, expected_url, action, _step) = runs.take_approval(id)?;
    let result = (|| {
        ensure_action_session(&app, &session)?;
        let page = action_page(&app, &session);
        let current_snapshot = redacted_page_snapshot(&page)?;
        let (current_origin, current_url) = action_page_context(&page, &current_snapshot)?;
        if origin != current_origin || expected_url != current_url {
            return Err(Error::Connection(
                "The page changed before approval could run.".into(),
            ));
        }
        let result = page_actions::parse_action_result(
            &page.evaluate(page_actions::action_script(&action, &origin)?)?,
        )?;
        if !result.ok {
            return Err(Error::Connection(
                "The approved page action could not run safely.".into(),
            ));
        }
        let snapshot = redacted_page_snapshot(&page)?;
        let (next_origin, next_url) = action_page_context(&page, &snapshot)?;
        runs.next_snapshot(id, snapshot, &next_origin, &next_url)
    })();
    if result.is_err() {
        runs.stop(id);
    }
    result
}

#[tauri::command]
pub async fn ai_page_action_skip(
    app: AppHandle,
    runs: State<'_, PageActionRuns>,
    id: Uuid,
) -> Result<Option<page_actions::PreparedAction>> {
    let (session, origin, expected_url, _action, _step) = runs.take_approval(id)?;
    let result = (|| {
        ensure_action_session(&app, &session)?;
        let page = action_page(&app, &session);
        let snapshot = redacted_page_snapshot(&page)?;
        let (next_origin, next_url) = action_page_context(&page, &snapshot)?;
        if expected_url != next_url || origin != next_origin {
            return Err(Error::Connection(
                "The page changed before the step was skipped.".into(),
            ));
        }
        runs.next_snapshot(id, snapshot, &next_origin, &next_url)
    })();
    if result.is_err() {
        runs.stop(id);
    }
    result
}

#[tauri::command]
pub fn ai_page_action_stop(runs: State<'_, PageActionRuns>, id: Uuid) {
    runs.stop(id);
}

/// Saves the previewed change as a `custom.` recipe of the user's own; installed recipes are never
/// edited. Then the page reloads under it.
#[tauri::command]
pub async fn ai_accept(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    agent: State<'_, Agent>,
    usage: State<'_, Usage>,
    id: Uuid,
) -> Result<()> {
    match agent::accept(&agent, &LivePage(&app), id)? {
        Accepted::EnableOption {
            recipe_id,
            option_id,
            value,
        } => {
            usage.check_option_write(&recipe_id, &option_id, &value)?;
            library.set_site_option(
                app.state::<Incognito>().mode(),
                &recipe_id,
                &option_id,
                value,
            )?
        }
        Accepted::SaveRecipe(recipe) => {
            recipes.install_made(
                &recipe,
                app.state::<crate::entitlement::Entitlement>().is_pro(),
            )?;
        }
    }
    reload_script(&app, &library, &recipes)
}

/// Takes the preview off the page and forgets the request.
#[tauri::command]
pub async fn ai_reject(app: AppHandle, agent: State<'_, Agent>, id: Uuid) -> Result<()> {
    agent::reject(&agent, &LivePage(&app), id);
    Ok(())
}

/// The bundled recipe library, as the hub builder sees it. It only reads recipes that ship with
/// this build.
struct LiveLibrary;

impl hub::RecipeLibrary for LiveLibrary {
    fn search(&self, query: &str) -> Result<Vec<SearchHit>> {
        Ok(bundled::search(query))
    }

    fn read(&self, id: &str) -> Result<Recipe> {
        bundled::find(id)
            .map(|bundled| bundled.recipe.clone())
            .ok_or_else(|| Error::Library("not in the recipe library".into()))
    }
}

/// The provider, as the hub builder sees it. The key stays in Rust and goes only into the
/// provider request.
struct LiveToolModel {
    config: ProviderConfig,
    key: Zeroizing<String>,
}

impl hub::Model for LiveToolModel {
    async fn complete_with_tools(
        &self,
        system: &str,
        tools: &[ToolDefinition],
        turns: &[Turn],
    ) -> Result<ModelReply> {
        provider::complete_with_tools(&self.config, &self.key, system, tools, turns).await
    }
}

/// Asks the provider for a set of pages to open together as tabs. The model may only look
/// things up with the two read-only recipe tools, and nothing is saved: the answer comes
/// back as a proposal the user has to accept.
#[tauri::command]
pub async fn ai_hub_build(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    hubs: State<'_, hub::Hubs>,
    request: String,
) -> Result<HubProposal> {
    let (config, key) = active_provider(&library, &secrets).await?;
    let model = LiveToolModel { config, key };
    hub::build(&hubs, &LiveLibrary, &model, &request).await
}

/// Saves the proposed hub as a `custom.` recipe of the user's own. Installed recipes are never
/// edited, and nothing is saved before this call.
#[tauri::command]
pub async fn ai_hub_accept(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    hubs: State<'_, hub::Hubs>,
    id: Uuid,
) -> Result<SavedHub> {
    let recipe = hub::accept(&hubs, id)?;
    let saved = recipes.install_made(
        &recipe,
        app.state::<crate::entitlement::Entitlement>().is_pro(),
    )?;
    reload_script(&app, &library, &recipes)?;
    Ok(SavedHub {
        recipe_id: saved.id,
        name: saved.name,
    })
}

/// Forgets the proposal. Nothing was saved, so there is nothing to undo.
#[tauri::command]
pub async fn ai_hub_reject(hubs: State<'_, hub::Hubs>, id: Uuid) -> Result<()> {
    hub::reject(&hubs, id);
    Ok(())
}

/// Converts a Stylus UserCSS style into a recipe of the reader's own, with a report of what was
/// kept and what was left out. Nothing is saved.
#[tauri::command(async)]
pub fn usercss_convert(recipes: State<'_, Recipes>, text: String) -> Result<usercss::Conversion> {
    let taken: std::collections::HashSet<String> =
        recipes.all().into_iter().map(|recipe| recipe.id).collect();
    Ok(usercss::convert(&text, |id| taken.contains(id)))
}

/// Parses a local userscript into a personal recipe preview; it does not save or run the code.
#[tauri::command(async)]
pub fn userscript_convert(
    recipes: State<'_, Recipes>,
    reviews: State<'_, Reviews>,
    text: String,
) -> Result<crate::recipes::userscript::Conversion> {
    let taken: std::collections::HashSet<String> =
        recipes.all().into_iter().map(|recipe| recipe.id).collect();
    let conversion = crate::recipes::userscript::convert(&text, |id| taken.contains(id));
    reviews.register_import(conversion.import_id, &text);
    Ok(conversion)
}

/// Prepares the exact redacted userscript review request. No provider request is made here.
#[tauri::command]
pub async fn userscript_review_prepare(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    reviews: State<'_, Reviews>,
    import_id: Uuid,
) -> Result<PreparedReview> {
    let (provider, _) = active_provider(&library, &secrets).await?;
    reviews.prepare(import_id, provider)
}

/// Sends only the reviewed userscript payload; the untrusted answer is returned as plain text.
#[tauri::command]
pub async fn userscript_review_send(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    reviews: State<'_, Reviews>,
    id: Uuid,
) -> Result<String> {
    let reviewed_provider = reviews.provider(id)?;
    let config = library.provider(reviewed_provider.id)?;
    if config != reviewed_provider {
        return Err(provider_changed());
    }
    let key = credential(&config, secrets.0.as_ref()).await?;
    let model = LiveModel { config, key };
    userscript_review::send_prepared(&reviews, id, &reviewed_provider, &model).await
}

#[tauri::command]
pub async fn userscript_review_cancel(reviews: State<'_, Reviews>, id: Uuid) -> Result<()> {
    reviews.cancel(id);
    Ok(())
}

/// Creates an exact, redacted preview for a UserCSS conversion request.
#[tauri::command]
pub async fn usercss_ai_prepare(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    assistant: State<'_, UserCssAssistant>,
    text: String,
) -> Result<PreparedUserCss> {
    let (provider, _) = active_provider(&library, &secrets).await?;
    assistant.prepare(&text, provider)
}

/// Sends only the reviewed UserCSS payload and validates the untrusted recipe reply in Rust.
#[tauri::command]
pub async fn usercss_ai_send(
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    secrets: State<'_, Secrets>,
    assistant: State<'_, UserCssAssistant>,
    id: Uuid,
) -> Result<Proposal> {
    let reviewed_provider = assistant.provider(id)?;
    let config = library.provider(reviewed_provider.id)?;
    if config != reviewed_provider {
        return Err(provider_changed());
    }
    let reviewed = assistant.take(id, &config)?;
    let key = credential(&config, secrets.0.as_ref()).await?;
    let proposal = usercss_assistant::send(&LiveModel { config, key }, reviewed).await?;
    if recipes
        .all()
        .iter()
        .any(|recipe| recipe.id == proposal.recipe["id"].as_str().unwrap_or_default())
    {
        return Err(Error::Recipe(
            "the assistant reused an existing recipe id; prepare the conversion again".into(),
        ));
    }
    Ok(proposal)
}

#[tauri::command]
pub async fn usercss_ai_cancel(assistant: State<'_, UserCssAssistant>, id: Uuid) -> Result<()> {
    assistant.cancel(id);
    Ok(())
}

/// Saves a converted recipe as the reader's own. It is validated again here, whatever the
/// frontend sent, and returns the saved id.
#[tauri::command]
pub async fn usercss_save(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    recipe: serde_json::Value,
) -> Result<String> {
    let recipe = Recipe::parse(&recipe.to_string())?;
    if recipe.origin == Origin::Ai
        && recipes
            .all()
            .iter()
            .any(|existing| existing.id == recipe.id)
    {
        return Err(Error::Recipe(
            "a recipe with this id already exists; ask the assistant for a new id".into(),
        ));
    }
    let saved = recipes.install_made(
        &recipe,
        app.state::<crate::entitlement::Entitlement>().is_pro(),
    )?;
    reload_script(&app, &library, &recipes)?;
    Ok(saved.id)
}

/// The saved chats, newest first. Incognito has none: it neither reads nor writes them.
#[tauri::command]
pub fn chat_list(
    chats: State<'_, Chats>,
    incognito: State<'_, Incognito>,
) -> Result<Vec<ChatSession>> {
    if incognito.is_active() {
        return Ok(Vec::new());
    }
    chats.list()
}

/// Saves a chat. Nothing is written in incognito: the chat lives in the shell until it is left.
#[tauri::command]
pub fn chat_save(
    chats: State<'_, Chats>,
    incognito: State<'_, Incognito>,
    session: ChatSession,
) -> Result<()> {
    if incognito.is_active() {
        return Ok(());
    }
    chats.save(session)
}

#[tauri::command]
pub fn chat_delete(chats: State<'_, Chats>, id: Uuid) -> Result<()> {
    chats.delete(id)
}

/// Deletes every saved chat. Not Pro-gated: a user who lets Pro lapse can still erase them.
#[tauri::command]
pub fn chat_clear(chats: State<'_, Chats>) -> Result<()> {
    chats.clear()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::ProviderKind;
    use crate::secrets::MemoryStore;

    #[test]
    fn the_readers_hiding_is_added_only_where_lists_cannot_hide_and_the_page_allows_it() {
        let filters = "example.org##.banner";
        let added = with_user_hiding("base();".into(), filters, true, true);
        assert!(added.starts_with("base();") && added.contains(".banner"));
        assert_eq!(
            with_user_hiding("base();".into(), filters, false, true),
            "base();",
            "a page that opted out of element hiding keeps none"
        );
        assert_eq!(
            with_user_hiding("base();".into(), filters, true, false),
            "base();",
            "where the lists hide, no second copy is injected"
        );
        assert_eq!(
            with_user_hiding("base();".into(), "||ads^", true, true),
            "base();"
        );
    }

    fn setup() -> (tempfile::TempDir, Library, Secrets, ProviderConfig) {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::load(dir.path().join("library.json")).unwrap();
        let provider = library
            .upsert_provider(ProviderInput {
                id: None,
                name: "Claude".into(),
                kind: ProviderKind::Anthropic,
                base_url: "https://api.anthropic.com".into(),
                model: None,
            })
            .unwrap();
        (
            dir,
            library,
            Secrets(Box::new(MemoryStore::default())),
            provider,
        )
    }

    #[test]
    fn a_saved_key_is_reported_as_present_but_never_serialized() {
        let (_dir, library, secrets, provider) = setup();
        assert!(!view(&secrets, provider.clone()).unwrap().has_key);
        save_key(
            &library,
            secrets.0.as_ref(),
            provider.id,
            "sk-ant-very-secret",
        )
        .unwrap();
        let shown = view(&secrets, provider).unwrap();
        assert!(shown.has_key);
        assert!(
            !serde_json::to_string(&shown)
                .unwrap()
                .contains("very-secret")
        );
    }

    #[test]
    fn the_key_never_reaches_the_library_file() {
        let (dir, library, secrets, provider) = setup();
        save_key(
            &library,
            secrets.0.as_ref(),
            provider.id,
            "sk-ant-very-secret",
        )
        .unwrap();
        let file = std::fs::read_to_string(dir.path().join("library.json")).unwrap();
        assert!(!file.contains("very-secret"));
    }

    #[test]
    fn bad_keys_and_unknown_providers_are_refused() {
        let (_dir, library, secrets, provider) = setup();
        assert!(save_key(&library, secrets.0.as_ref(), provider.id, "two words").is_err());
        assert!(save_key(&library, secrets.0.as_ref(), Uuid::new_v4(), "sk-fine").is_err());
        assert!(!secrets.0.exists(provider.id).unwrap());
    }

    #[test]
    fn deleting_a_provider_deletes_its_key() {
        let (_dir, library, secrets, provider) = setup();
        save_key(&library, secrets.0.as_ref(), provider.id, "sk-ant-abc").unwrap();
        forget_provider(&library, secrets.0.as_ref(), provider.id).unwrap();
        assert!(!secrets.0.exists(provider.id).unwrap());
        assert!(library.provider(provider.id).is_err());
    }

    #[test]
    fn the_composed_page_script_is_valid_javascript() {
        let dir = tempfile::tempdir().unwrap();
        let (library, _) =
            crate::library::Library::open(dir.path().join("library.json"), uuid::Uuid::new_v4())
                .unwrap();
        let recipes = crate::recipes::Recipes::load(dir.path().join("recipes")).unwrap();
        for mode in [
            crate::library::Mode::Normal,
            crate::library::Mode::Incognito,
        ] {
            let script = script_for(&library, &recipes, mode, true).unwrap();
            crate::js_syntax::assert_parses("composed-page-script", &script);
        }
    }
}
