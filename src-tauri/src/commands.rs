use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State, ipc::Channel};
use tauri_plugin_siteview::{
    ClearSiteDataRequest, ColorScheme, ContentRuleList, EvaluateRequest, FetchFaviconRequest,
    OpenRequest, Rect, SampleColorRequest, SessionRequest, SetBackgroundMediaRequest,
    SetColorSchemeRequest, SetContentRuleListsRequest, SetDesktopSitesRequest,
    SetDocumentStartScriptRequest, SetPictureInPictureRequest, ShareRequest, SiteviewExt,
    validate::{parse_session_id, parse_web_url},
};
use url::Url;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::accessibility::Accessibility;
use crate::ad_block::AdBlock;
use crate::ai::snapshot::Snapshot;
use crate::ai::tabs;
use crate::ai::{
    ProviderConfig, ProviderInput,
    activity::Activity,
    agent::{
        self, Accepted, Agent, Model, Page, PrepareInput, PreparedRequest, RecipeContext, Reply,
    },
    chats::{ChatSession, Chats},
    collector_authoring::{self, Preview as CollectorPreview, Proposals as CollectorProposals},
    connection::{list_models, models_request},
    hub::{self, HubProposal, SavedHub},
    inspect,
    prompt::{self, EarlierTurn, Prompt},
    provider::{self, ModelReply, ToolDefinition, Turn},
    validate_key,
};
use crate::boot::{Boot, Startup};
use crate::collectors::{Collectors, commands::NetRuntime};
use crate::color_pick;
use crate::dark_mode::{DarkMode, SiteDark};
use crate::entitlement::Entitlement;
use crate::error::{Error, Result};
use crate::find_in_page;
use crate::incognito::Incognito;
use crate::library::{
    Bookmark, CommandBarMode, Favorite, FavoriteInput, Folder, Library, Mode, SearchEngine,
    StartPage, Theme,
};
use crate::recipes::{
    OptionValue, Recipe, Recipes,
    bundled::{self, SearchHit},
};
use crate::secrets::SecretStore;
use crate::sites::{self, SiteSettings};
use crate::tech_detect;
use crate::usage::{Usage, UsageReport};
use crate::video_controls::{SiteVideo, VideoControls};

/// The secret store, behind a trait so tests can swap it.
pub struct Secrets(pub Box<dyn SecretStore>);

/// Async so it runs off the main thread: at launch that thread is busy creating web views.
#[tauri::command]
pub async fn get_state(
    library: State<'_, Library>,
    profiles: State<'_, crate::profiles::Profiles>,
    boot: State<'_, Boot>,
) -> Result<Startup> {
    Ok(Startup {
        state: library.state()?,
        boot_session: boot.session(),
        profiles: profiles.list()?,
        desktop: cfg!(desktop),
    })
}

#[tauri::command]
pub fn set_favorites(
    library: State<'_, Library>,
    favorites: Vec<FavoriteInput>,
) -> Result<Vec<Favorite>> {
    library.set_favorites(favorites)
}

/// Replaces the folders, with their icons. Favorites keep naming the folder they are in.
#[tauri::command]
pub fn set_folders(library: State<'_, Library>, folders: Vec<Folder>) -> Result<Vec<Folder>> {
    library.set_folders(Mode::Normal, folders)
}

/// Adds a recipe's site to the favorites, or removes it; returns the new list.
#[tauri::command]
pub fn set_site_favorite(
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    recipe_id: String,
    favorite: bool,
) -> Result<Vec<Favorite>> {
    let inputs = sites::with_site_favorite(&recipes, &library.favorites()?, &recipe_id, favorite)?;
    library.set_favorites(inputs)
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

/// Saves the page in the fan's bookmark slot and returns what the slot holds. Free: there is
/// one slot for everyone. Nothing is saved while incognito, so an incognito page never shows in
/// the normal set; the slot is then returned unchanged.
#[tauri::command(async)]
pub fn set_bookmark(
    library: State<'_, Library>,
    incognito: State<'_, Incognito>,
    url: String,
    title: String,
) -> Result<Option<Bookmark>> {
    if incognito.is_active() {
        return library.bookmark();
    }
    library.set_bookmark(&url, &title).map(Some)
}

/// Empties the bookmark slot.
#[tauri::command]
pub fn clear_bookmark(library: State<'_, Library>) -> Result<()> {
    library.clear_bookmark()
}

/// Forgets every searched address and the remembered last page.
#[tauri::command]
pub fn clear_history(library: State<'_, Library>) -> Result<()> {
    library.clear_history()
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
    entitlement: State<'_, Entitlement>,
    today: String,
    days: u32,
) -> Result<UsageReport> {
    entitlement.require_pro()?;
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
async fn build_rule_lists(
    ad_block: &AdBlock,
    element_hiding: bool,
) -> Result<Vec<ContentRuleList>> {
    let ad_block = ad_block.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if element_hiding {
            ad_block.rule_lists()
        } else {
            ad_block.rule_lists_without_hiding()
        }
    })
    .await
    .map_err(|e| Error::AdBlock(e.to_string()))?
}

async fn build_page_script(ad_block: &AdBlock, url: String) -> Result<String> {
    let ad_block = AdBlock::clone(ad_block);
    tauri::async_runtime::spawn_blocking(move || ad_block.page_script_for_url(&url))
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
) -> Result<Option<String>> {
    let library = app.state::<Library>();
    let recipes = app.state::<Recipes>();
    parse_session_id(&session)?;
    let page = parse_web_url(&url)?;
    let element_hiding = !recipes.skips_element_hiding(&page);
    let url = recipes.entry_for(&page).map_or(url, String::from);
    let ad_block = app.state::<AdBlock>();
    let ad_block_enabled = library.ad_block_enabled()?;
    let mut blocking_failures = Vec::new();
    let content_rule_lists = if ad_block_enabled {
        build_rule_lists(&ad_block, element_hiding)
            .await
            .unwrap_or_else(|error| {
                blocking_failures.push(error.to_string());
                Vec::new()
            })
    } else {
        Vec::new()
    };
    let ad_block_scriptlet = match build_page_script(&ad_block, url.clone()).await {
        Ok(scriptlet) => Some(scriptlet),
        Err(error) => {
            blocking_failures.push(error.to_string());
            None
        }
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
    let document_start_script = format!(
        "{}\n{}",
        current_script(app, &library, &recipes)?,
        app.state::<Collectors>().widget_script(&url)?
    );
    app.siteview().open(OpenRequest {
        session,
        profile: library.profile_id()?.to_string(),
        url,
        rect,
        document_start_script: Some(document_start_script),
        ad_block_scriptlet,
        ad_block_enabled,
        block_popups: library.popup_blocking_enabled()?,
        content_rule_lists,
        element_hiding,
    })?;
    let blocking_failure = (!blocking_failures.is_empty()).then(|| blocking_failures.join("; "));
    Ok(blocking_failure)
}

fn report_site_error(app: &AppHandle, message: Option<String>) {
    if let Some(message) = message {
        let _ = app.emit(SITE_ERROR_EVENT, message);
    }
}

/// Opens a page as a new session; earlier sessions stay open underneath it. Async for the reason
/// given at `open_session`: a synchronous command runs on the main thread and would deadlock.
#[tauri::command]
pub async fn open_site(app: AppHandle, session: String, url: String, rect: Rect) -> Result<()> {
    let warning = open_session(&app, session, url, Some(rect)).await?;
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
    let warning = match boot.adopt(&session).await {
        Some(warning) => {
            app.siteview().activate(SessionRequest { session })?;
            warning
        }
        None => open_session(&app, session, url, Some(rect)).await?,
    };
    report_site_error(&app, warning);
    Ok(())
}

/// Turns ad blocking on or off. An open page reloads under the new setting. Async for the same
/// reason as `open_site`.
#[tauri::command]
pub async fn set_ad_block(
    app: AppHandle,
    library: State<'_, Library>,
    ad_block: State<'_, AdBlock>,
    enabled: bool,
) -> Result<()> {
    let (lists, variants) = if enabled {
        (
            build_rule_lists(&ad_block, true).await?,
            build_rule_lists(&ad_block, false).await?,
        )
    } else {
        (Vec::new(), Vec::new())
    };
    app.siteview()
        .set_content_rule_lists(SetContentRuleListsRequest {
            enabled,
            lists,
            variants,
        })?;
    library.set_ad_block(enabled)
}

/// Turns the quiet opening of the most used favorites at launch on or off.
#[tauri::command]
pub fn set_preload_favorites(library: State<'_, Library>, enabled: bool) -> Result<()> {
    library.set_preload_favorites(enabled)
}

/// Turns pop-up and redirect blocking on or off. It takes effect for pages opened afterwards.
#[tauri::command]
pub fn set_block_popups(library: State<'_, Library>, enabled: bool) -> Result<()> {
    library.set_block_popups(enabled)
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
    Ok(sites::site_settings(
        &recipes,
        &library.site_options(mode)?,
        &library.site_bottom_margins()?,
        &favorites,
    ))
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

/// The page script for the set in play: its recipes, then the accessibility choices.
pub(crate) fn current_script(
    app: &AppHandle,
    library: &Library,
    recipes: &Recipes,
) -> Result<String> {
    script_for(library, recipes, app.state::<Incognito>().mode())
}

/// Keeps the video in view playing in full-screen feeds; see the file for what it does and spares.
const FEED_PLAYER_SCRIPT: &str = include_str!("feed_player.js");

/// The page script for `mode`. The accessibility choices follow the recipes and apply in both sets,
/// then the feed player, the video controls and dark mode, which reads the recipes' dark fixes.
pub(crate) fn script_for(library: &Library, recipes: &Recipes, mode: Mode) -> Result<String> {
    let recipe_script = recipes.script(&library.site_options(mode)?)?;
    Ok(format!(
        "{recipe_script}\n{}\n{FEED_PLAYER_SCRIPT}\n{}\n{}",
        library.accessibility()?.page_script(),
        library
            .video_controls()?
            .page_script(&library.video_sites()?),
        library.dark_mode()?.page_script(&library.dark_sites()?)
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
pub fn set_color_picker(library: State<'_, Library>, enabled: bool) -> Result<()> {
    library.set_color_picker(enabled)
}

/// Puts the picking layer over the page in front. The scripts are fixed: the webview chooses
/// nothing but when to run them. Async, like every command that evaluates in the page: the iOS
/// plugin answers from the main thread, so a synchronous command (which runs there) would wait
/// for itself and freeze the app.
#[tauri::command]
pub async fn color_pick_start(app: AppHandle) -> Result<()> {
    LivePage(&app).evaluate(color_pick::START_SCRIPT.to_owned())?;
    Ok(())
}

/// The color under the loupe so far, or the final pick.
#[tauri::command]
pub async fn color_pick_read(app: AppHandle) -> Result<color_pick::Reading> {
    read_color_pick(&app, color_pick::READ_SCRIPT)
}

/// Ends the pick on the color the loupe last read and returns it.
#[tauri::command]
pub async fn color_pick_accept(app: AppHandle) -> Result<color_pick::Reading> {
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

fn run_find(
    app: &AppHandle,
    operation: find_in_page::Operation,
    query: &str,
) -> Result<find_in_page::FindResult> {
    let script = find_in_page::script(operation, query)?;
    Ok(find_in_page::parse_result(&LivePage(app).evaluate(script)?))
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

/// Erases one site's cookies, storage and cache from the profile of the page in front, then
/// reloads it: the person is signed out of that site and nothing else. `site` is a registrable
/// domain. Async for the reason given at `set_site_background_media`.
#[tauri::command]
pub async fn clear_site_data(app: AppHandle, site: String) -> Result<()> {
    app.siteview()
        .clear_site_data(ClearSiteDataRequest { site })?;
    Ok(())
}

/// Shows or hides the bookmark button on the floating button's fan. The shell draws it.
#[tauri::command]
pub fn set_bookmark_button(library: State<'_, Library>, enabled: bool) -> Result<()> {
    library.set_bookmark_button(enabled)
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
pub fn set_tech_detector(library: State<'_, Library>, enabled: bool) -> Result<()> {
    library.set_tech_detector(enabled)
}

/// What the page in front is built with, matched in Rust against its own table of technologies.
/// The evidence script runs in the page's own world, where its globals and the properties its
/// libraries leave on elements are visible; the page can forge what it returns, but only into
/// names the table already has. Async like every command that evaluates in the page.
#[tauri::command]
pub async fn tech_detect(app: AppHandle) -> Result<Vec<tech_detect::Detected>> {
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

/// Saves the dark mode choices. Open pages take them at once.
#[tauri::command]
pub async fn set_dark_mode(
    app: AppHandle,
    library: State<'_, Library>,
    recipes: State<'_, Recipes>,
    dark_mode: DarkMode,
) -> Result<()> {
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
) -> Result<()> {
    library.set_site_dark(&site, dark)?;
    reload_script(&app, &library, &recipes)
}

/// Turns the "show what will be sent" step of the AI assistant on or off.
#[tauri::command]
pub fn set_ai_preview(
    library: State<'_, Library>,
    entitlement: State<'_, Entitlement>,
    enabled: bool,
) -> Result<()> {
    entitlement.require_pro()?;
    library.set_ai_preview(enabled)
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

fn save_key(library: &Library, store: &dyn SecretStore, id: Uuid, key: &str) -> Result<()> {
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
    entitlement: State<'_, Entitlement>,
    provider: ProviderInput,
) -> Result<ProviderView> {
    entitlement.require_pro()?;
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
    entitlement: State<'_, Entitlement>,
    id: Uuid,
    key: String,
) -> Result<()> {
    entitlement.require_pro()?;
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
pub fn ai_set_active(
    library: State<'_, Library>,
    entitlement: State<'_, Entitlement>,
    id: Option<Uuid>,
) -> Result<()> {
    entitlement.require_pro()?;
    library.set_active_provider(id)
}

/// Asks the provider for its model list: proves the key works and returns the choices.
#[tauri::command]
pub async fn ai_test(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    entitlement: State<'_, Entitlement>,
    id: Uuid,
) -> Result<Vec<String>> {
    entitlement.require_pro()?;
    let provider = library.provider(id)?;
    let key = secrets.0.get(id)?.ok_or(Error::NoKey)?;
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

struct SessionPage<'a> {
    app: &'a AppHandle,
    session: &'a str,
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

pub(crate) fn active_provider(
    library: &Library,
    secrets: &Secrets,
) -> Result<(ProviderConfig, Zeroizing<String>)> {
    let settings = library.ai_settings()?;
    let config = settings
        .active_id
        .and_then(|id| settings.providers.into_iter().find(|p| p.id == id))
        .ok_or_else(|| Error::Connection("Choose an AI provider in Settings first.".to_owned()))?;
    let key = secrets.0.get(config.id)?.ok_or(Error::NoKey)?;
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
    entitlement: State<'_, Entitlement>,
    chat: ChatRequest,
) -> Result<PreparedRequest> {
    entitlement.require_pro()?;
    let (provider, _key) = active_provider(&library, &secrets)?;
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
        let snapshot_text = snapshot.to_text();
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
    entitlement: State<'_, Entitlement>,
    id: Uuid,
    on_activity: Channel<Activity>,
) -> Result<Reply> {
    entitlement.require_pro()?;
    // Send to the provider the preview named, not whichever one is active now.
    let reviewed = agent.get(id)?.provider;
    let config = library.provider(reviewed.id)?;
    if config != reviewed {
        return Err(Error::Connection(
            "The provider changed since this request was prepared. Ask again.".to_owned(),
        ));
    }
    let key = secrets.0.get(config.id)?.ok_or(Error::NoKey)?;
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectorProposalResult {
    pub id: Uuid,
    pub preview: CollectorPreview,
    pub payload_preview: String,
}

fn redacted_page_snapshot(page: &impl Page) -> Result<Snapshot> {
    tabs::read_snapshot(page)
}

#[allow(clippy::too_many_arguments)]
async fn create_collector_proposal(
    app: &AppHandle,
    library: &Library,
    secrets: &Secrets,
    proposals: &CollectorProposals,
    grants: &tabs::Grants,
    chat_id: Option<Uuid>,
    entitlement: &Entitlement,
    request: &str,
    repair_id: Option<&str>,
) -> Result<CollectorProposalResult> {
    entitlement.require_pro()?;
    let (config, key) = active_provider(library, secrets)?;
    let sessions = app.siteview().list_sessions();
    let current = sessions
        .iter()
        .find(|session| session.active)
        .cloned()
        .ok_or_else(|| Error::Connection("The active tab could not be read.".into()))?;
    let sessions: Vec<_> = sessions
        .into_iter()
        .filter(|session| session.profile == current.profile)
        .collect();
    let live_ids: Vec<String> = sessions
        .iter()
        .map(|session| session.session.clone())
        .collect();
    let session_ids = grants.sessions(chat_id, &current.session, &live_ids);
    let current_snapshot = redacted_page_snapshot(&SessionPage {
        app,
        session: &current.session,
    })?;
    let mut attached_tabs = Vec::new();
    for session_id in session_ids.iter().skip(1) {
        let session = sessions
            .iter()
            .find(|session| &session.session == session_id)
            .ok_or_else(|| Error::Connection("A selected tab is no longer open.".into()))?;
        let snapshot = redacted_page_snapshot(&SessionPage {
            app,
            session: session_id,
        })?;
        let snapshot_text = snapshot.to_text();
        attached_tabs.push(prompt::AttachedTab {
            title: session.title.clone(),
            host: snapshot.host,
            path: snapshot.path,
            snapshot: snapshot_text,
        });
    }
    let user_request = if repair_id.is_some() {
        request.to_owned()
    } else {
        request.chars().take(500).collect::<String>()
    };
    let snapshot_text = current_snapshot.to_text();
    let prompt = collector_authoring::request_prompt(
        &user_request,
        &current_snapshot.host,
        &current_snapshot.path,
        &snapshot_text,
        &attached_tabs,
    );
    let raw = collector_authoring::generate(
        &config,
        &key,
        &user_request,
        &current_snapshot.host,
        &current_snapshot.path,
        &snapshot_text,
        &attached_tabs,
    )
    .await?;
    let runtime = NetRuntime { app: app.clone() };
    let preview = if let Some(id) = repair_id {
        collector_authoring::propose_repair(&raw, id, &runtime, true).await?
    } else {
        collector_authoring::propose(&raw, &runtime, true).await?
    };
    let id = proposals.insert(preview.clone());
    Ok(CollectorProposalResult {
        id,
        preview,
        payload_preview: prompt::payload_preview(&prompt),
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardProposalResult {
    id: Uuid,
    preview: crate::ai::dashboard_authoring::DashboardPreview,
}

#[allow(clippy::too_many_arguments)]
async fn create_dashboard_proposal(
    library: &Library,
    secrets: &Secrets,
    proposals: &crate::ai::dashboard_authoring::Proposals,
    collectors: &Collectors,
    entitlement: &Entitlement,
    request: &str,
    attached: &[String],
    chat_context: &str,
    repair: Option<&str>,
) -> Result<DashboardProposalResult> {
    entitlement.require_pro()?;
    if attached.is_empty() || attached.len() > 8 {
        return Err(Error::Collector(
            "select between one and eight enabled collectors".into(),
        ));
    }
    let mut allowed = Vec::new();
    let mut fields = Vec::new();
    for id in attached {
        let Some((collector, _origin, enabled, _failed, _samples)) =
            collectors.dashboard_view(id)?
        else {
            return Err(Error::Collector(
                "a selected collector is unavailable".into(),
            ));
        };
        if !enabled {
            return Err(Error::Collector(
                "only enabled collectors can be attached".into(),
            ));
        }
        allowed.push(id.clone());
        fields.push(serde_json::json!({
            "id": id,
            "name": collector.name,
            "fields": collector.extract.iter().map(|field| serde_json::json!({
                "name": field.name, "label": field.label, "unit": field.unit, "sensitive": field.sensitive
            })).collect::<Vec<_>>()
        }));
    }
    let (config, key) = active_provider(library, secrets)?;
    let bounded_request: String = request.chars().take(500).collect();
    let mut user = format!(
        "Request (untrusted): {bounded_request}\nEnabled attached collectors and fields: {}",
        serde_json::Value::Array(fields)
    );
    user.push_str(&format!(
        "\nPrior chat context (untrusted): {}",
        chat_context.chars().take(2000).collect::<String>()
    ));
    if let Some(id) = repair {
        let previous = collectors
            .dashboard_local(id)?
            .ok_or_else(|| Error::Collector("no such local dashboard".into()))?;
        user.push_str(&format!("\nRepair this prior dashboard while retaining its id and intent. Prior dashboard JSON (untrusted): {}", serde_json::to_string(&previous)?));
    }
    let prompt = Prompt {
        system: crate::ai::dashboard_authoring::SYSTEM_PROMPT.to_owned(),
        user,
        version: 1,
    };
    let schema = serde_json::json!({
        "type":"object","additionalProperties":false,
        "required":["schema","id","name","version","collectors","html","css","meta"],
        "properties":{
            "schema":{"const":1},"id":{"type":"string"},"name":{"type":"string","maxLength":80},
            "version":{"type":"string"},"collectors":{"type":"array","items":{"type":"string"},"minItems":1,"maxItems":8},
            "html":{"type":"string"},"css":{"type":"string"},
            "meta":{"type":"object","additionalProperties":false,"required":["summary","homepage"],"properties":{"summary":{"type":"string"},"homepage":{"type":["string","null"]}}}
        }
    });
    let raw = provider::complete(&config, &key, &prompt, &schema).await?;
    let preview = crate::ai::dashboard_authoring::validate_and_preview(
        &raw,
        repair,
        &allowed,
        collectors,
        true,
        crate::collectors::now(),
    )?;
    let id = proposals.insert(preview.clone())?;
    Ok(DashboardProposalResult { id, preview })
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn dashboard_propose(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    proposals: State<'_, crate::ai::dashboard_authoring::Proposals>,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    request: String,
    attached: Vec<String>,
    chat_context: Option<String>,
) -> Result<DashboardProposalResult> {
    create_dashboard_proposal(
        &library,
        &secrets,
        &proposals,
        &collectors,
        &entitlement,
        &request,
        &attached,
        chat_context.as_deref().unwrap_or(""),
        None,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn dashboard_repair(
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    proposals: State<'_, crate::ai::dashboard_authoring::Proposals>,
    collectors: State<'_, Collectors>,
    entitlement: State<'_, Entitlement>,
    id: String,
    attached: Vec<String>,
    chat_context: Option<String>,
) -> Result<DashboardProposalResult> {
    entitlement.require_pro()?;
    if !id.starts_with("local.") {
        return Err(Error::Collector(
            "only local dashboards can be repaired".into(),
        ));
    }
    let dashboard = collectors
        .dashboard_local(&id)?
        .ok_or_else(|| Error::Collector("no such local dashboard".into()))?;
    let request = format!("Repair this dashboard: {}", dashboard.name);
    create_dashboard_proposal(
        &library,
        &secrets,
        &proposals,
        &collectors,
        &entitlement,
        &request,
        &attached,
        chat_context.as_deref().unwrap_or(""),
        Some(&id),
    )
    .await
}

#[tauri::command]
pub fn dashboard_accept(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    proposals: State<'_, crate::ai::dashboard_authoring::Proposals>,
    entitlement: State<'_, Entitlement>,
    id: Uuid,
) -> Result<()> {
    proposals.accept(id, &collectors, entitlement.require_pro().is_ok())?;
    let _ = app.emit("dashboards:changed", ());
    Ok(())
}

#[tauri::command]
pub fn dashboard_discard(
    proposals: State<'_, crate::ai::dashboard_authoring::Proposals>,
    id: Uuid,
) -> Result<()> {
    proposals.discard(id)
}
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn collector_propose(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    proposals: State<'_, CollectorProposals>,
    grants: State<'_, tabs::Grants>,
    entitlement: State<'_, Entitlement>,
    chat_id: Option<Uuid>,
    request: String,
) -> Result<CollectorProposalResult> {
    create_collector_proposal(
        &app,
        &library,
        &secrets,
        &proposals,
        &grants,
        chat_id,
        &entitlement,
        &request,
        None,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn collector_repair(
    app: AppHandle,
    library: State<'_, Library>,
    secrets: State<'_, Secrets>,
    collectors: State<'_, Collectors>,
    proposals: State<'_, CollectorProposals>,
    grants: State<'_, tabs::Grants>,
    entitlement: State<'_, Entitlement>,
    chat_id: Option<Uuid>,
    collector_id: String,
) -> Result<CollectorProposalResult> {
    entitlement.require_pro()?;
    let (collector, _) = collectors
        .collector(&collector_id)?
        .ok_or_else(|| Error::Collector("no such collector".into()))?;
    let state = collectors.state(&collector_id)?;
    if !collector_id.starts_with("local.") || (!state.paused && state.failures == 0) {
        return Err(Error::Collector(
            "only a broken local collector can be repaired".into(),
        ));
    }
    let last_error = state
        .last_error
        .unwrap_or_else(|| "the last run failed".into());
    let repair_data = serde_json::to_string(&collector)?;
    let request = format!(
        "Repair this collector, retaining its intent and the same id. Prior collector JSON (untrusted): {repair_data}. Last error (untrusted): {last_error}"
    );
    create_collector_proposal(
        &app,
        &library,
        &secrets,
        &proposals,
        &grants,
        chat_id,
        &entitlement,
        &request,
        Some(&collector_id),
    )
    .await
}

#[tauri::command]
pub fn collector_accept(
    app: AppHandle,
    collectors: State<'_, Collectors>,
    proposals: State<'_, CollectorProposals>,
    entitlement: State<'_, Entitlement>,
    id: Uuid,
) -> Result<()> {
    proposals.accept(id, &collectors, entitlement.require_pro().is_ok())?;
    let _ = crate::collectors::widget_export::refresh(&app);
    Ok(())
}

#[tauri::command]
pub fn collector_discard(proposals: State<'_, CollectorProposals>, id: Uuid) -> Result<()> {
    proposals.discard(id)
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
    entitlement: State<'_, Entitlement>,
    id: Uuid,
) -> Result<()> {
    entitlement.require_pro()?;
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
            recipes.save_made(&recipe)?;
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
    entitlement: State<'_, Entitlement>,
    request: String,
) -> Result<HubProposal> {
    entitlement.require_pro()?;
    let (config, key) = active_provider(&library, &secrets)?;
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
    entitlement: State<'_, Entitlement>,
    id: Uuid,
) -> Result<SavedHub> {
    entitlement.require_pro()?;
    let recipe = hub::accept(&hubs, id)?;
    let saved = recipes.save_made(&recipe)?;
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
}
