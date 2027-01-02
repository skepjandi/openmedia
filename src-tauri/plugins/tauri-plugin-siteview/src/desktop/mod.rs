//! Site views on macOS, Windows and Linux: one Tauri child webview per session, stacked above the
//! shell.
//!
//! On macOS the shell is the window's own webview, kept above the page views and transparent, as
//! on mobile: it reports the rectangle the page takes (`set_rect`) and the regions where it wants
//! clicks (`set_interactive_regions`); everywhere else a click goes to the page below. On Windows
//! a web view cannot be made click-through, so the page sits above the shell: it keeps its size
//! and has a hole cut where each region is (`layout::holes`). On Linux a hole cannot be cut, so
//! the page is fitted around the regions (`layout::fit_page`). While an overlay such as a sheet is
//! open it is hidden, and the shell shows a picture of it meanwhile. What differs per system
//! lives in [`platform`].
//!
//! Tauri's webview API has no navigation state, so a poll thread reads it (from the `WKWebView`
//! on macOS, from Tauri's own address and the page callbacks elsewhere, see [`platform`]) and
//! reports changes as `siteview:state`, the same event mobile sends.
//!
//! Calls that reach a web view hop to the main thread and wait, so they must never run on it.

mod favicon;
mod layout;
#[cfg(any(windows, target_os = "linux", test))]
mod page_keys;
mod platform;

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, RwLock, Weak,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Serialize, de::DeserializeOwned};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Runtime, Theme, Webview, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, Window,
    plugin::PluginApi,
    webview::{
        DownloadEvent, NewWindowFeatures, NewWindowResponse, PageLoadEvent, PermissionResponse,
        WebviewBuilder,
    },
};
use url::Url;
use uuid::Uuid;

use platform::{Clearance, PageSnapshot, Track};

use crate::clear::{ClearBrowsingRequest, ClearCapabilities};
use crate::events::{
    BACKDROP_EVENT, BACKDROP_EXPOSED_EVENT, FOCUS_EVENT, HTTP_REQUEST_EVENT,
    NAVIGATION_REFUSED_EVENT, NOTIFICATION_TAP_EVENT, POPUP_BLOCKED_EVENT, SESSION_ERROR_EVENT,
    STATE_EVENT, SYSTEM_LINK_EVENT,
};
use crate::gate::{self, NavigationGate, SharedGate};
use crate::header::{HeaderPolicy, SharedHeaderPolicy};
use crate::models::*;
use crate::site::site_of_host;
use crate::validate::{
    check_auth_reason, check_evaluate_result, parse_profile_id, parse_session_id, parse_web_url,
    wrap_evaluate_script,
};
use crate::{Error, Result};

/// The longest page title, and address in bytes, the shell is told about.
const MAX_REPORTED_TITLE_CHARS: usize = 256;
const MAX_REPORTED_URL_BYTES: usize = 4096;

pub(crate) const MAIN_WINDOW: &str = "main";
/// How often each session's page state is read. Single-page sites change address without a page
/// load, so the state has to be asked for.
const POLL_INTERVAL: Duration = Duration::from_millis(400);
/// How long the shell is given to paint the pictures of the pages before they are hidden, and
/// before the pictures are taken away once the pages are back.
const BACKDROP_SETTLE: Duration = Duration::from_millis(60);
/// How long the page stays hidden behind its picture once its overlay closed: the overlay's dimming
/// fades out over the picture (200 ms and a frame).
const BACKDROP_RELEASE: Duration = Duration::from_millis(260);
/// How long a picture taken at a press stays on the shell when no overlay opens.
/// How long a picture left by a closed overlay is as good as a new one: a press that comes right
/// after the close opens its overlay over it, where a new picture would arrive too late.
const KEPT_FRESH: Duration = Duration::from_millis(700);
const PRECAPTURE_HOLD: Duration = Duration::from_millis(1500);
/// A page that has not finished loading is still shown after this long.
const PAINT_FALLBACK: Duration = Duration::from_millis(1500);
const EVALUATE_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(serde::Deserialize)]
struct CaptureMetrics {
    height: f64,
    viewport: f64,
    width: f64,
    dpr: f64,
    #[serde(rename = "scrollY")]
    scroll_y: f64,
}
/// Every this many polls each page is asked whether it is playing sound or video.
const PLAYING_PROBE_EVERY: u64 = 5;
/// True while a media element of the page's own document plays with sound the reader can hear.
const PLAYING_SCRIPT: &str = "(function(){var m=document.querySelectorAll('video,audio');for(var i=0;i<m.length;i++){var e=m[i];if(!e.paused&&!e.ended&&!e.muted&&e.volume>0&&e.readyState>2)return true}return false})()";
/// Read-only browser paint timing, queried from the page rather than inferred from navigation end.
const FIRST_CONTENTFUL_PAINT_SCRIPT: &str =
    "performance.getEntriesByName('first-contentful-paint').length > 0";
/// Chromium and WebKit expose the main response status through Navigation Timing where supported.
const HTTP_FAILURE_STATUS_SCRIPT: &str = "(()=>{const n=performance.getEntriesByType('navigation')[0];return n&&n.responseStatus?String(n.responseStatus):'0'})()";
/// How many closed sessions are remembered; the oldest are forgotten first.
const MAX_REMEMBERED_BLOCKED: usize = 32;
/// Pauses what is playing in a page that went out of sight and remembers which elements it
/// paused, so showing the page again resumes exactly those and nothing the visitor had paused.
const PAUSE_MEDIA_SCRIPT: &str = "(function(){window.__openmediaHold=true;var held=window.__openmediaPaused=window.__openmediaPaused||[];document.querySelectorAll('video,audio').forEach(function(m){if(m.webkitPresentationMode==='picture-in-picture'||m===document.pictureInPictureElement)return;if(!m.paused&&!m.ended&&held.indexOf(m)<0){held.push(m);m.pause()}})})()";
const RESUME_MEDIA_SCRIPT: &str = "(function(){window.__openmediaHold=false;var held=window.__openmediaPaused||[];window.__openmediaPaused=[];held.forEach(function(m){if(!m.isConnected)return;try{var p=m.play();if(p&&p.catch)p.catch(function(){})}catch(e){}});document.dispatchEvent(new Event('openmedia-resume'))})()";
const STOP_MEDIA_SCRIPT: &str =
    "document.querySelectorAll('video,audio').forEach(function(m){m.pause()});window.stop();";
/// True when a video of the page's own document floats in a picture-in-picture window.
const PICTURE_IN_PICTURE_SCRIPT: &str = "(function(){var v=document.querySelectorAll('video');for(var i=0;i<v.length;i++){if(v[i].webkitPresentationMode==='picture-in-picture')return true}return !!document.pictureInPictureElement})()";
/// How long the page gets to say whether a video floats.
const PICTURE_IN_PICTURE_WAIT: Duration = Duration::from_secs(1);

/// Keeps a video of a page whose site is not on the picture-in-picture list from offering one:
/// every such video carries `disablepictureinpicture`, so the web view's own PiP control and
/// auto-PiP are unavailable. Runs in every frame of each view, so an embedded player is
/// guarded too; no page or frame ever sees the list, only the answer for the page around it,
/// handed down by the top frame. Appended to each view's own init script when the view is
/// built, so a changed list never rebuilds a view: the top frame learns it as one boolean for
/// its own site, re-sent after each load by the view's page-load callback and by `report`
/// when the session's site changes.
const PIP_GUARD_SCRIPT: &str = include_str!("pip_guard.js");
/// Loads a clicked `target=_blank` link in the page's own view instead of refusing it as a pop-up.
const NEW_TAB_LINKS_SCRIPT: &str = include_str!("new_tab_links.js");
/// Whether the guard runs at all. Only WebKit, on macOS, is known to honour
/// `disablepictureinpicture`; elsewhere the script is not injected and nothing is told to a
/// page, leaving picture-in-picture to the web view as before.
const PIP_GUARD: bool = cfg!(target_os = "macos");

/// What was last told to the shell about a session, so only changes are sent.
#[derive(Debug, Clone, PartialEq)]
struct Reported {
    page: PageSnapshot,
    painted: bool,
    scope: String,
}

struct Session<R: Runtime> {
    webview: Webview<R>,
    profile: Uuid,
    store: Uuid,
    opened_url: String,
    opened_at: Instant,
    painted: bool,
    /// The registrable domain of the page now showing. New-window requests read it from the
    /// webview's own callbacks, which run on the main thread and must not wait on the state lock.
    scope: Arc<Mutex<String>>,
    /// What the page's callbacks reported, for systems whose web view cannot be asked.
    track: Arc<Track>,
    /// The page was opened under an older script; it is rebuilt when next shown.
    element_hiding: bool,
    rule_lists: Vec<ContentRuleList>,
    stale: bool,
    ask_before_http: Arc<AtomicBool>,
    allowed_http_url: Arc<Mutex<Option<String>>>,
    retry_url: RetryUrl,
    reported: Option<Reported>,
}

/// The address that has not opened: the one a view was opened at until a page commits, and the one
/// of a load that failed. Reload loads it, since the web view has nothing of it to reload.
type RetryUrl = Arc<Mutex<Option<Url>>>;

struct State<R: Runtime> {
    sessions: HashMap<String, Session<R>>,
    active: Option<String>,
    rect: Option<Rect>,
    regions: Vec<Rect>,
    document_start_script: String,
    blocked: Vec<String>,
    /// The sites whose media keeps playing while their page is hidden.
    background_media: Vec<String>,
    /// Sessions whose media was paused because their page went out of sight.
    media_paused: HashSet<String>,
    /// Sessions whose web view was told to suspend all media, each owed one resume.
    native_suspended: HashSet<String>,
    /// True while the window is minimized or the app is hidden: no page is in front then.
    window_hidden: bool,
    /// True while the shell covers the page in front with a page of its own (a new tab).
    covered: bool,
    /// The windows the page area is divided into; empty while one page fills it.
    panes: Vec<Pane>,
    /// True while the shell shows pictures of the pages that an overlay hides (`Clearance::Cut`).
    backdrop: bool,
    /// When the pictures on the shell were left by an overlay that closed, not taken at a press:
    /// the page may have changed since, so an overlay opened without a press, a moment later than
    /// `KEPT_FRESH`, takes new ones.
    backdrop_kept: Option<Instant>,
    /// The page in front when the pictures were taken. Pictures of another page are never kept or
    /// reused: through the controls' holes they showed the last page's colours around the
    /// floating button on the page that had just opened.
    backdrop_of: Option<String>,
    /// When the pictures held for a coming overlay are taken away if none opened; see `precapture`.
    backdrop_until: Option<Instant>,
    /// Whether the shell was last told that the pictures are on view (an overlay hides the pages).
    backdrop_exposed: bool,
    /// Whether an overlay was open when the views were last placed (`sync_views`).
    overlay: bool,
}

/// Whether the pictures on the shell were taken of the page now in front. Pictures of another page
/// are never kept or reused: through the controls' holes they show that page's colours.
fn picture_is_of(taken_of: Option<&str>, in_front: Option<&str>) -> bool {
    taken_of.is_some() && taken_of == in_front
}

/// Whether the person moved the keyboard to the window that has it now. The window it was last given
/// to still has it while the page opened after that one is being built: nobody chose it again.
fn person_took_keyboard(holder: &str, given_to: Option<&str>) -> bool {
    given_to != Some(holder)
}

/// A picture of a page for the shell to draw where the page was, under an overlay.
#[derive(Clone, Serialize)]
struct BackdropShot {
    /// A `data:` URL.
    image: String,
    #[serde(flatten)]
    rect: Rect,
}

/// Whether every one of `pages` pages has a picture: an overlay may rely on a picture taken
/// earlier only if none is missing.
fn pictured_all(shots: usize, pages: usize) -> bool {
    pages > 0 && shots == pages
}

/// What a page's media needs when its visibility changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MediaStep {
    Pause,
    Resume,
}

/// A closed session is left to the usage block, which already stops its media. Otherwise a hidden
/// page pauses unless its site may play in the background, and a shown page resumes what was
/// paused; a page paused and then allowed to play on resumes too.
fn media_step(shown: bool, blocked: bool, keeps_playing: bool, paused: bool) -> Option<MediaStep> {
    if blocked {
        return None;
    }
    match (shown || keeps_playing, paused) {
        (false, false) => Some(MediaStep::Pause),
        (true, true) => Some(MediaStep::Resume),
        _ => None,
    }
}

/// Whether a session already on hold still stands where the hold was taken (hidden, its site
/// not on the keep-playing list, not closed for the day), so the hold script is worth running
/// again: a page can start media while hidden.
fn reholds_media(shown: bool, blocked: bool, keeps_playing: bool) -> bool {
    media_step(shown, blocked, keeps_playing, false) == Some(MediaStep::Pause)
}

/// What a page answered when asked whether a video floats in a picture-in-picture window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PipAnswer {
    Floating,
    NotFloating,
    /// The page was too busy to answer in time. Suspending its web view could close a live
    /// floating window, so a pause with this answer suspends nothing; the poller asks again.
    NoAnswer,
}

/// Whether a pause may suspend the web view's own media, given the page's answer. Only a page
/// that said no video floats may be suspended: a page that said nothing may have one.
fn pip_allows_suspend(answer: PipAnswer) -> bool {
    answer == PipAnswer::NotFloating
}

/// What the page says about a video floating in a picture-in-picture window.
fn pip_answer<R: Runtime>(webview: &Webview<R>) -> PipAnswer {
    let (sender, receiver) = mpsc::channel();
    let asked = webview.eval_with_callback(PICTURE_IN_PICTURE_SCRIPT, move |answer| {
        let _ = sender.send(answer);
    });
    if asked.is_err() {
        return PipAnswer::NoAnswer;
    }
    match receiver.recv_timeout(PICTURE_IN_PICTURE_WAIT) {
        Ok(answer) if answer == "true" => PipAnswer::Floating,
        Ok(_) => PipAnswer::NotFloating,
        Err(_) => PipAnswer::NoAnswer,
    }
}

/// Everything a new web view needs.
struct NewView<'a> {
    label: &'a str,
    url: Url,
    store: Uuid,
    script: &'a str,
    scope: &'a Arc<Mutex<String>>,
    track: &'a Arc<Track>,
    bounds: Rect,
    session: &'a str,
    ask_before_http: &'a Arc<AtomicBool>,
    allowed_http_url: &'a Arc<Mutex<Option<String>>>,
    retry_url: &'a RetryUrl,
}

/// What `sync_views` does with one session: where its window is (none when no layout gives it
/// one) and whether it shows.
struct ViewPlan<R: Runtime> {
    session: String,
    webview: Webview<R>,
    window: Option<Rect>,
    shown: bool,
}

/// A rectangle in the shell's coordinates, placed in the window whose page area starts at
/// `frame`.
fn within(frame: Rect, rect: Rect) -> Rect {
    Rect {
        x: frame.x + rect.x,
        y: frame.y + rect.y,
        ..rect
    }
}

fn store_matches(session_profile: Uuid, session_store: Uuid, profile: Uuid, store: Uuid) -> bool {
    session_profile == profile && session_store == store
}

struct Inner<R: Runtime> {
    app: AppHandle<R>,
    backgrounds: Mutex<HashMap<String, Webview<R>>>,
    state: Mutex<State<R>>,
    labels: AtomicU64,
    /// Held from deciding a media step to finishing it, so a pause and a resume decided in that
    /// order also finish in that order, and the poller re-taking a hold cannot interleave with
    /// either; see `settle_media` and `rehold_media`.
    media_gate: Mutex<()>,
    /// Held for a whole `sync_views`: one that finds an overlay open takes a picture of the pages
    /// before hiding them, and another must not hide them meanwhile.
    sync_gate: Mutex<()>,
    /// The label of the web view that was last given the keyboard.
    focused: Mutex<Option<String>>,
    /// Counts the times the keyboard was given to a window on purpose (by the shell, or by a
    /// sync). A click read from the system is only believed if none happened since it was read.
    keyboard_given: AtomicU64,
    /// True from the moment a control press asks for a backdrop picture until it is taken, so a
    /// press that reports its growth every frame asks once.
    precapturing: AtomicBool,
    /// Drop windows a page opens that are no sign-in; set by every `open`.
    block_popups: Arc<AtomicBool>,
    /// The sites whose videos may offer picture-in-picture, as registrable domains. Shared with
    /// every view's page-load callback, which cannot reach the state lock; replaced by
    /// `set_picture_in_picture`, which also tells the open pages.
    pip_sites: Arc<Mutex<Vec<String>>>,
    /// The app's answer for each address a site view is about to load; see `gate`.
    navigation_gate: SharedGate,
    /// The header the app answers for each request a site view makes; see `header`.
    header_policy: SharedHeaderPolicy,
    /// The app's shortcuts, for the page that has the keyboard; see `page_keys`.
    #[cfg(any(windows, target_os = "linux"))]
    page_keys: page_keys::SharedPageKeys,
}

pub struct Siteview<R: Runtime> {
    inner: Arc<Inner<R>>,
}

pub fn init<R: Runtime, C: DeserializeOwned>(
    app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> Result<Siteview<R>> {
    let inner = Arc::new(Inner {
        app: app.clone(),
        state: Mutex::new(State {
            sessions: HashMap::new(),
            active: None,
            rect: None,
            regions: Vec::new(),
            document_start_script: String::new(),
            blocked: Vec::new(),
            background_media: Vec::new(),
            media_paused: HashSet::new(),
            native_suspended: HashSet::new(),
            window_hidden: false,
            covered: false,
            panes: Vec::new(),
            backdrop: false,
            backdrop_kept: None,
            backdrop_of: None,
            backdrop_until: None,
            backdrop_exposed: false,
            overlay: false,
        }),
        backgrounds: Mutex::new(HashMap::new()),
        labels: AtomicU64::new(0),
        media_gate: Mutex::new(()),
        sync_gate: Mutex::new(()),
        focused: Mutex::new(None),
        keyboard_given: AtomicU64::new(0),
        precapturing: AtomicBool::new(false),
        block_popups: Arc::new(AtomicBool::new(true)),
        pip_sites: Arc::new(Mutex::new(Vec::new())),
        navigation_gate: Arc::new(RwLock::new(None)),
        header_policy: Arc::new(RwLock::new(None)),
        #[cfg(any(windows, target_os = "linux"))]
        page_keys: Arc::new(RwLock::new(None)),
    });
    spawn_poller(Arc::downgrade(&inner))?;
    let tapped = app.clone();
    platform::notify::install(move |session| {
        let _ = tapped.emit(NOTIFICATION_TAP_EVENT, session);
    });
    Ok(Siteview { inner })
}

fn spawn_poller<R: Runtime>(inner: Weak<Inner<R>>) -> Result<()> {
    std::thread::Builder::new()
        .name("siteview-poll".into())
        .spawn(move || {
            let mut tick: u64 = 0;
            while let Some(inner) = inner.upgrade() {
                inner.poll(tick.is_multiple_of(PLAYING_PROBE_EVERY));
                drop(inner);
                tick = tick.wrapping_add(1);
                std::thread::sleep(POLL_INTERVAL);
            }
        })?;
    Ok(())
}

/// Direction marks let a file name show an ending it does not have (an `.exe` that reads as a
/// `.pdf`), so they are replaced; the new name gets a number when it is taken.
fn show_real_name(file: &mut PathBuf) {
    let misleading = |c: char| {
        c.is_control()
            || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    let Some(name) = file.file_name().and_then(|name| name.to_str()) else {
        return;
    };
    if !name.contains(misleading) {
        return;
    }
    let name = name.replace(misleading, "_");
    let (stem, ending) = name.split_at(name.find('.').unwrap_or(name.len()));
    file.set_file_name(&name);
    let mut number = 1;
    while file.exists() {
        file.set_file_name(format!("{stem} ({number}){ending}"));
        number += 1;
    }
}

/// Only web pages are shown: every other scheme (`mailto:`, `tel:`, app store links) is refused,
/// as on mobile. `about:` covers blank and `srcdoc` frames. The popup-close address is refused
/// too, so a page that is not a popup cannot load it. WebKitGTK asks here before it saves a file the
/// page made (`blob:`), as if it were a page to open, so Linux lets those through; the other systems
/// know a download from a page.
fn allows_navigation(url: &Url) -> bool {
    let shown = matches!(url.scheme(), "http" | "https" | "about");
    let made_by_the_page = cfg!(target_os = "linux") && url.scheme() == "blob";
    url.as_str() != POPUP_CLOSE_URL && (shown || made_by_the_page)
}

/// `mailto:`, `tel:` and `sms:` links leave the app only after the user confirms in the shell.
fn is_system_link(url: &Url) -> bool {
    matches!(url.scheme(), "mailto" | "tel" | "sms")
}

/// The hidden collector view loads only https, unlike a site view, which also loads `http`. A
/// redirect to another https host is allowed, and so are the empty `about:blank` and `about:srcdoc`
/// frames a browser check builds its widget in: refusing them leaves the check at "Verification
/// successful" and the page never loads. Every other scheme is refused.
fn allows_background_navigation(url: &Url) -> bool {
    match url.scheme() {
        "https" => true,
        "about" => matches!(url.as_str(), "about:blank" | "about:srcdoc"),
        _ => false,
    }
}

fn scope_contains(scope: &str, host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    host == scope || host.ends_with(&format!(".{scope}"))
}

/// Whether a host's site is on the picture-in-picture list: a listed site, or a subdomain of
/// one, may offer floating videos; every other host is guarded.
fn pip_allowed(sites: &[String], host: &str) -> bool {
    sites.iter().any(|site| scope_contains(site, host))
}

/// What a page is told about picture-in-picture: one boolean for its own site, never the list,
/// plus the call that has the guard act on it.
fn pip_allowed_script(allowed: bool) -> String {
    format!(
        "window.__openmediaPipAllowed={allowed};if(window.__openmediaPipApply)window.__openmediaPipApply()"
    )
}

/// Hosts, and their subdomains, that only identity providers and payment pages use.
const SIGN_IN_HOSTS: [&str; 9] = [
    "accounts.google.com",
    "accounts.youtube.com",
    "appleid.apple.com",
    "login.microsoftonline.com",
    "login.live.com",
    "checkout.stripe.com",
    "paypal.com",
    "okta.com",
    "auth0.com",
];
/// Path pieces that name a sign-in or an authorization step.
const SIGN_IN_PATHS: [&str; 9] = [
    "/oauth",
    "/authorize",
    "/saml",
    "/sso",
    "/openid",
    "/signin",
    "/sign-in",
    "/login",
    "/log-in",
];

/// Whether an address outside the session's site is plausibly a sign-in or a payment, the only
/// reason a page has to open another window on its own. Ad networks use throwaway domains with
/// none of these marks, so every other window a page opens is refused. Heuristic: an unknown
/// identity provider that uses none of these marks is refused too. Twin of
/// `DomainScope.looksLikeSignIn` on iOS and Android.
fn looks_like_sign_in(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    if SIGN_IN_HOSTS
        .iter()
        .any(|known| host == *known || host.ends_with(&format!(".{known}")))
    {
        return true;
    }
    let path = url.path().to_ascii_lowercase();
    if SIGN_IN_PATHS.iter().any(|piece| path.contains(piece))
        || path.ends_with("/auth")
        || path.contains("/auth/")
    {
        return true;
    }
    let names: Vec<String> = url
        .query_pairs()
        .map(|(name, _)| name.to_ascii_lowercase())
        .collect();
    let has = |name: &str| names.iter().any(|candidate| candidate == name);
    has("samlrequest") || (has("client_id") && (has("redirect_uri") || has("response_type")))
}

/// WebKit does not tell the app when a page calls `window.close()`, which is how a sign-in popup
/// ends. The script turns that call into a navigation to this address, which the popup refuses
/// and closes itself on. A popup is built on its opener's web view configuration and so shares the
/// opener's user content controller: wry skips a popup's own initialization scripts, and the script
/// reaches it only through the one the site view was built with.
const POPUP_CLOSE_URL: &str = "https://openmedia.invalid/__close_popup__";
const POPUP_CLOSE_SCRIPT: &str = "(function(){var c=function(){location.href='https://openmedia.invalid/__close_popup__'};try{Object.defineProperty(window,'close',{value:c,configurable:true,writable:true})}catch(e){window.close=c}})();";
static POPUPS: AtomicU64 = AtomicU64::new(0);

/// Builds the window for a page's `window.open`. `features` ties it to the opener's web view
/// configuration. Must run on the main thread, where WebKit calls the new-window handler.
fn open_popup<R: Runtime>(
    app: &AppHandle<R>,
    features: NewWindowFeatures,
    navigation_gate: SharedGate,
) -> Result<WebviewWindow<R>> {
    let label = format!("popup-{}", POPUPS.fetch_add(1, Ordering::Relaxed));
    let closing = app.clone();
    let closing_label = label.clone();
    let blank = Url::parse("about:blank").map_err(|e| Error::InvalidUrl(e.to_string()))?;
    let mut builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::External(blank))
        .window_features(features);
    if let Some(agent) = platform::USER_AGENT {
        builder = builder.user_agent(agent);
    }
    Ok(builder
        .on_document_title_changed(|window, title| {
            let _ = window.set_title(&title);
        })
        .on_navigation(move |url| {
            if url.as_str() == POPUP_CLOSE_URL {
                // Closing from inside the navigation callback would re-enter the web view.
                let app = closing.clone();
                let label = closing_label.clone();
                let _ = closing.run_on_main_thread(move || {
                    if let Some(window) = app.get_webview_window(&label) {
                        let _ = window.destroy();
                    }
                });
                return false;
            }
            allows_navigation(url) && gate::permits(&navigation_gate, url)
        })
        .build()?)
}

fn scope_of(url: &str) -> Option<String> {
    let url = Url::parse(url).ok()?;
    matches!(url.scheme(), "http" | "https").then(|| url.host_str().map(site_of_host))?
}

impl<R: Runtime> Inner<R> {
    fn state(&self) -> MutexGuard<'_, State<R>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn window(&self) -> Result<Window<R>> {
        self.app
            .get_window(MAIN_WINDOW)
            .ok_or(Error::MainWindowMissing)
    }

    /// Where the shell's page is drawn in the window, in logical pixels. The shell reports the
    /// page's rectangle in its own coordinates, and its web view reaches under the title bar while
    /// the page it draws starts below it, so the page is placed relative to that, not to the
    /// window.
    fn shell_frame(&self) -> Result<Rect> {
        let shell = self
            .app
            .get_webview(MAIN_WINDOW)
            .ok_or(Error::MainWindowMissing)?;
        let scale = shell.window().scale_factor()?;
        let bounds = shell.bounds()?;
        let position = bounds.position.to_logical::<f64>(scale);
        let size = bounds.size.to_logical::<f64>(scale);
        let (left, top, right, bottom) = platform::content_insets(&shell)?;
        Ok(Rect {
            x: position.x + left,
            y: position.y + top,
            width: size.width - left - right,
            height: size.height - top - bottom,
        })
    }

    /// Where the page goes in the window for a rectangle in the shell's coordinates; the whole
    /// shell while the shell has not reported one.
    fn page_bounds(&self, rect: Option<Rect>) -> Result<Rect> {
        let frame = self.shell_frame()?;
        Ok(rect
            .and_then(layout::usable)
            .map_or(frame, |rect| within(frame, rect)))
    }

    fn next_label(&self, session: &str) -> String {
        format!(
            "site-{session}-{}",
            self.labels.fetch_add(1, Ordering::Relaxed)
        )
    }

    /// Whether a site page is showing in front of the shell, not behind a shell overlay.
    fn site_in_front(&self) -> bool {
        let state = self.state();
        !state.covered && !Self::pages_in_front(&state).is_empty()
    }

    fn active_webview(&self) -> Result<Webview<R>> {
        let state = self.state();
        state
            .active
            .as_ref()
            .and_then(|id| state.sessions.get(id))
            .map(|session| session.webview.clone())
            .ok_or(Error::UnknownSession)
    }

    fn active_retry_url(&self) -> Result<RetryUrl> {
        let state = self.state();
        state
            .active
            .as_ref()
            .and_then(|id| state.sessions.get(id))
            .map(|session| Arc::clone(&session.retry_url))
            .ok_or(Error::UnknownSession)
    }

    fn profiles_dir(&self) -> Result<PathBuf> {
        Ok(self
            .app
            .path()
            .app_data_dir()
            .map_err(|error| Error::Native(error.to_string()))?
            .join("profiles"))
    }

    fn build_webview(&self, window: &Window<R>, view: NewView<'_>) -> Result<Webview<R>> {
        let NewView {
            label,
            url,
            store,
            script,
            scope,
            track,
            bounds,
            session,
            ask_before_http,
            allowed_http_url,
            retry_url,
        } = view;
        let initial_http = ask_before_http.load(Ordering::Relaxed) && url.scheme() == "http";
        let initial_url = url.to_string();
        *retry_url.lock().unwrap_or_else(PoisonError::into_inner) = Some(url.clone());
        let builder_url = if initial_http {
            Url::parse("about:blank").map_err(|error| Error::InvalidUrl(error.to_string()))?
        } else {
            url
        };
        let app = self.app.clone();
        let navigation_app = app.clone();
        let block_popups = Arc::clone(&self.block_popups);
        let scope = Arc::clone(scope);
        let own_label = label.to_owned();
        let navigation_session = session.to_owned();
        let navigation_scope = Arc::clone(&scope);
        let navigation_ask_before_http = Arc::clone(ask_before_http);
        let navigation_allowed_http_url = Arc::clone(allowed_http_url);
        let downloading = Mutex::new(None::<PathBuf>);
        let page_track = Arc::clone(track);
        let page_retry = Arc::clone(retry_url);
        let title_track = Arc::clone(track);
        let pip_sites = Arc::clone(&self.pip_sites);
        let navigation_gate = Arc::clone(&self.navigation_gate);
        let window_gate = Arc::clone(&self.navigation_gate);
        let window_header_policy = Arc::clone(&self.header_policy);
        let window_session = navigation_session.clone();
        let mut builder = WebviewBuilder::new(label, WebviewUrl::External(builder_url))
            .on_navigation(move |url| {
                if is_system_link(url) {
                    let site = navigation_scope
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .clone();
                    let _ = navigation_app.emit(
                        SYSTEM_LINK_EVENT,
                        serde_json::json!({
                            "session": navigation_session,
                            "site": site,
                            "url": url.as_str(),
                        }),
                    );
                    return false;
                }
                if !allows_navigation(url) {
                    return false;
                }
                if !gate::permits(&navigation_gate, url) {
                    let _ = navigation_app.emit(
                        NAVIGATION_REFUSED_EVENT,
                        serde_json::json!({ "session": navigation_session, "url": url.as_str() }),
                    );
                    return false;
                }
                if url.scheme() == "http" && navigation_ask_before_http.load(Ordering::Relaxed) {
                    let allowed = navigation_allowed_http_url
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .take()
                        .as_deref()
                        == Some(url.as_str());
                    if allowed {
                        return true;
                    }
                    let _ = navigation_app.emit(
                        HTTP_REQUEST_EVENT,
                        serde_json::json!({
                            "session": navigation_session,
                            "url": url.as_str(),
                        }),
                    );
                    return false;
                }
                true
            })
            .on_page_load(move |webview, payload| {
                let started = payload.event() == PageLoadEvent::Started;
                // The blank page an unanswered HTTP question starts on is not a page.
                if started && matches!(payload.url().scheme(), "http" | "https") {
                    *page_retry.lock().unwrap_or_else(PoisonError::into_inner) = None;
                }
                if started {
                    page_track.reset_server_failure_reported();
                    page_track.begin_navigation();
                }
                page_track.set_progress(if started { 0.0 } else { 1.0 });
                page_track.set_loading(started);
                // A new document lost `__openmediaPipAllowed`; say it again for this site.
                if PIP_GUARD && payload.event() == PageLoadEvent::Finished {
                    let allowed = {
                        let sites = pip_sites.lock().unwrap_or_else(PoisonError::into_inner);
                        payload
                            .url()
                            .host_str()
                            .is_some_and(|host| pip_allowed(&sites, host))
                    };
                    let _ = webview.eval(pip_allowed_script(allowed));
                }
            })
            .on_document_title_changed(move |_, title| title_track.set_title(&title))
            // A site never gets the camera, the microphone or the location: wry would otherwise
            // grant media capture when nothing handles the request.
            .on_permission_request(|_, _| PermissionResponse::Deny)
            // WebKit picks the Downloads folder and a free file name; the file is shown in Finder
            // once it is complete, since nothing else says a download happened.
            .on_download(move |_, event| {
                let mut pending = downloading.lock().unwrap_or_else(PoisonError::into_inner);
                match event {
                    DownloadEvent::Requested { destination, .. } => {
                        show_real_name(destination);
                        *pending = Some(destination.clone());
                    }
                    DownloadEvent::Finished { success: true, .. } => {
                        if let Some(file) = pending.take() {
                            platform::reveal_file(&file);
                        }
                    }
                    _ => *pending = None,
                }
                true
            })
            .on_new_window(move |url, features| {
                if !matches!(url.scheme(), "http" | "https") {
                    return NewWindowResponse::Deny;
                }
                if !gate::permits(&window_gate, &url) {
                    let _ = app.emit(
                        NAVIGATION_REFUSED_EVENT,
                        serde_json::json!({ "session": window_session, "url": url.as_str() }),
                    );
                    return NewWindowResponse::Deny;
                }
                let inside = url.host_str().is_some_and(|host| {
                    scope_contains(&scope.lock().unwrap_or_else(PoisonError::into_inner), host)
                });
                if inside {
                    if let Some(webview) = app.get_webview(&own_label) {
                        let _ = webview.navigate(url);
                    }
                    return NewWindowResponse::Deny;
                }
                if block_popups.load(Ordering::Relaxed) && !looks_like_sign_in(&url) {
                    // Not the site and not a sign-in: a popunder or an ad window. Say so, so a
                    // sign-in that was refused by mistake can be switched off.
                    let _ = app.emit(POPUP_BLOCKED_EVENT, url.host_str().unwrap_or_default());
                    return NewWindowResponse::Deny;
                }
                // Sign-in (Google, Apple) opens in a popup inside the app. It is
                // built on the opener's configuration, so it shares the session's data store and
                // keeps `window.opener`, which sign-in flows report back through.
                match open_popup(&app, features, Arc::clone(&window_gate)) {
                    Ok(window) => {
                        // Best-effort: a popup that cannot take the header still loads without it.
                        let _ = platform::attach_request_headers(
                            window.as_ref(),
                            Arc::clone(&window_header_policy),
                        );
                        NewWindowResponse::Create { window }
                    }
                    Err(_) => {
                        platform::open_in_browser(&url);
                        NewWindowResponse::Deny
                    }
                }
            });
        builder = platform::configure_profile(builder, &self.profiles_dir()?, store);
        if let Some(agent) = platform::USER_AGENT {
            builder = builder.user_agent(agent);
        }
        builder = builder
            .initialization_script(POPUP_CLOSE_SCRIPT)
            .initialization_script(NEW_TAB_LINKS_SCRIPT);
        if !script.is_empty() {
            builder = builder.initialization_script_for_all_frames(script);
        }
        if PIP_GUARD {
            builder = builder.initialization_script_for_all_frames(PIP_GUARD_SCRIPT);
        }
        let webview = window.add_child(
            builder,
            LogicalPosition::new(bounds.x, bounds.y),
            LogicalSize::new(bounds.width, bounds.height),
        )?;
        if initial_http {
            let _ = self.app.emit(
                HTTP_REQUEST_EVENT,
                serde_json::json!({ "session": session, "url": initial_url }),
            );
        }
        // A busy main thread answers late, and the work still runs then. Failing here would leave the
        // view in the window, above every page, with no session to close it.
        let _ = platform::enable_gestures(&webview);
        let _ = platform::answer_dialogs(&webview);
        let failure_app = self.app.clone();
        let failure_session = session.to_owned();
        let failure_retry = Arc::clone(retry_url);
        let _ = platform::watch_failures(&webview, move |url, reason| {
            let failed = parse_web_url(&url).ok();
            let _ = failure_app.emit(
                SESSION_ERROR_EVENT,
                SessionError {
                    session: failure_session.clone(),
                    reason,
                    url: failed.as_ref().map(Url::to_string),
                },
            );
            *failure_retry.lock().unwrap_or_else(PoisonError::into_inner) = failed;
        });
        #[cfg(any(windows, target_os = "linux"))]
        let _ = platform::watch_keys(&webview, Arc::clone(&self.page_keys));
        Ok(webview)
    }

    /// Whether a session is among the windows showing: with a layout, those in it; without one,
    /// the session in front.
    fn in_front(panes: &[Pane], active: Option<&str>, id: &str) -> bool {
        if panes.is_empty() {
            active == Some(id)
        } else {
            panes.iter().any(|pane| pane.session == id)
        }
    }

    /// The pages showing in front, each with the rectangle it takes.
    fn pages_in_front(state: &State<R>) -> Vec<(Webview<R>, Rect)> {
        let rect = state.rect.and_then(layout::usable);
        let mut pages = Vec::new();
        for (id, session) in &state.sessions {
            let shown = Self::in_front(&state.panes, state.active.as_deref(), id)
                && !state.blocked.contains(id);
            let window = state
                .panes
                .iter()
                .find(|pane| pane.session == *id)
                .map(|pane| pane.rect);
            if let (true, Some(target)) = (shown, window.and_then(layout::usable).or(rect)) {
                pages.push((session.webview.clone(), target));
            }
        }
        pages
    }

    /// Takes the pictures of the pages in front before an overlay asks for them, and keeps them on
    /// the shell for `PRECAPTURE_HOLD` (`expire_backdrop` takes them away), or until an overlay
    /// opens and closes. The overlay then finds them ready: the shell paints its dimming over a
    /// picture of the page instead of over nothing, and the controls stay where they are. Does
    /// nothing while an overlay is open.
    fn precapture(&self) {
        {
            let _serial = self
                .sync_gate
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let (pages, regions) = {
                let state = self.state();
                let open = state.covered
                    || state
                        .rect
                        .and_then(layout::usable)
                        .is_some_and(|rect| layout::overlay_open(&rect, &state.regions));
                let pages = if open {
                    Vec::new()
                } else {
                    Self::pages_in_front(&state)
                };
                (pages, state.regions.clone())
            };
            self.precapturing.store(false, Ordering::SeqCst);
            if pages.is_empty() || self.picture_is_fresh() {
                return;
            }
            // An overlay that finds no picture takes its own, so a press whose picture failed
            // (or came only for some pages) leaves nothing behind.
            if !self.show_backdrop(
                pages.iter().map(|(webview, rect)| (webview, *rect)),
                &regions,
            ) {
                let _ = self.app.emit(BACKDROP_EVENT, Vec::<BackdropShot>::new());
                return;
            }
            let mut state = self.state();
            state.backdrop = true;
            state.backdrop_kept = None;
            state.backdrop_of = state.active.clone();
            state.backdrop_until = Some(Instant::now() + PRECAPTURE_HOLD);
        }
    }

    /// Whether the pictures on the shell are less than `KEPT_FRESH` old: taken at a press or left by
    /// an overlay that just closed. Taking new ones holds the sync gate for a capture, and an overlay
    /// that opens meanwhile waits behind it with the page still shown, where its dimming reaches
    /// through the controls' holes as a gray disc: a quick second tap, a moment after the first.
    fn picture_is_fresh(&self) -> bool {
        let state = self.state();
        state.backdrop
            && picture_is_of(state.backdrop_of.as_deref(), state.active.as_deref())
            && state.backdrop_until.is_some_and(|until| {
                PRECAPTURE_HOLD.saturating_sub(until.saturating_duration_since(Instant::now()))
                    < KEPT_FRESH
            })
    }

    /// Takes away pictures held for an overlay that did not open (or whose hold ran out after it
    /// closed), once their time is up.
    fn expire_backdrop(&self) {
        let _serial = self
            .sync_gate
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut state = self.state();
        let due = state
            .backdrop_until
            .is_some_and(|until| until <= Instant::now());
        if due && !state.overlay {
            state.backdrop = false;
            state.backdrop_kept = None;
            state.backdrop_until = None;
            drop(state);
            let _ = self.app.emit(BACKDROP_EVENT, Vec::<BackdropShot>::new());
        }
    }

    /// Tells the shell whether the pictures are on view, once per change. A picture under a page
    /// in front shows through the controls' holes as the colours the last page had round the
    /// floating button, so the shell keeps it out of the holes until the pages are hidden.
    fn expose_backdrop(&self, exposed: bool) {
        let changed = {
            let mut state = self.state();
            std::mem::replace(&mut state.backdrop_exposed, exposed) != exposed
        };
        if changed {
            let _ = self.app.emit(BACKDROP_EXPOSED_EVENT, exposed);
        }
    }

    /// Follows the shell's controls with the pages in front, when that is all that changed: no view
    /// is shown, hidden or moved to another window, so the media, the keyboard and the pictures of
    /// the pages are left alone. Dragging the floating button reports its place every frame, and a
    /// whole `sync_views` for each report made the hole trail the button, so the page covered it.
    /// False when the views need a whole `sync_views`: an overlay opened or closed.
    fn sync_clearance(&self) -> bool {
        let _serial = self
            .sync_gate
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let (regions, pages) = {
            let state = self.state();
            let rect = state.rect.and_then(layout::usable);
            let overlay = rect.is_some_and(|rect| layout::overlay_open(&rect, &state.regions));
            if overlay != state.overlay {
                return false;
            }
            let pages = if overlay || state.covered {
                Vec::new()
            } else {
                Self::pages_in_front(&state)
            };
            (state.regions.clone(), pages)
        };
        for (webview, target) in &pages {
            if platform::cut_holes(webview, &layout::holes(target, &regions)).is_ok() {
                continue;
            }
            let shell = self.app.get_webview(MAIN_WINDOW);
            let (Some(shell), Ok(frame)) = (shell, self.shell_frame()) else {
                return false;
            };
            let fitted = layout::fit_page(target, &regions);
            let _ = platform::place(&shell, webview, within(frame, fitted));
        }
        self.shape_shell();
        true
    }

    /// Shapes the shell to its controls (Linux), or leaves it whole while it has to show more: an
    /// overlay is open (or was, until the pages are back), the shell covers the page with one of
    /// its own, or no page is in front. Dimming and sheets are the shell's, over a picture of the
    /// page, so the shell must be whole before the pages are hidden and until they are shown.
    #[cfg(target_os = "linux")]
    fn shape_shell(&self) {
        let shape = {
            let state = self.state();
            let rect = state.rect.and_then(layout::usable);
            let overlay_now = rect.is_some_and(|rect| layout::overlay_open(&rect, &state.regions));
            let whole = state.covered
                || state.overlay
                || overlay_now
                || Self::pages_in_front(&state).is_empty();
            (!whole).then(|| layout::shell_shape(rect.as_ref(), &state.regions))
        };
        if let Some(shell) = self.app.get_webview(MAIN_WINDOW) {
            let _ = platform::shape_shell(&shell, shape.as_deref());
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn shape_shell(&self) {}

    /// Follows the shell's controls: the pages alone where that is enough, every view otherwise
    /// (and always where the shell is above the page, which has nothing to keep clear of).
    fn follow_controls(&self) {
        #[cfg(target_os = "linux")]
        {
            let unchanged = {
                let state = self.state();
                let overlay = state
                    .rect
                    .and_then(layout::usable)
                    .is_some_and(|rect| layout::overlay_open(&rect, &state.regions));
                overlay == state.overlay
            };
            if unchanged {
                // The page snapshot can take the sync gate; it must not stall the moving shape.
                self.shape_shell();
                return;
            }
        }
        if platform::CLEARANCE != Clearance::Cut || !self.sync_clearance() {
            self.sync_views();
        }
    }

    /// Puts every view where it belongs: the windows of the layout (or the active session when
    /// there is none) visible, each at its own rectangle, unless the shell covers them or the
    /// session is closed for the day; the rest hidden.
    fn sync_views(&self) {
        let _serial = self
            .sync_gate
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let (rect, mut regions, overlay, covered, views, active, backdrop, kept, was_open) = {
            let state = self.state();
            let rect = state.rect.and_then(layout::usable);
            let overlay = rect.is_some_and(|rect| layout::overlay_open(&rect, &state.regions));
            let views: Vec<ViewPlan<R>> = state
                .sessions
                .iter()
                .map(|(id, session)| ViewPlan {
                    session: id.clone(),
                    webview: session.webview.clone(),
                    window: state
                        .panes
                        .iter()
                        .find(|pane| pane.session == *id)
                        .map(|pane| pane.rect),
                    shown: Self::in_front(&state.panes, state.active.as_deref(), id)
                        && !state.blocked.contains(id),
                })
                .collect();
            (
                rect,
                state.regions.clone(),
                overlay,
                state.covered,
                views,
                state.active.clone(),
                state.backdrop,
                state.backdrop_kept,
                state.overlay,
            )
        };
        if covered || overlay {
            self.shape_shell();
        }
        self.settle_media();
        // Without click-through the page would hide whatever the shell draws over it: it steps
        // aside for an overlay or a page of the shell's own, and keeps clear of the small controls.
        let clearance = platform::CLEARANCE;
        let shell_in_front = clearance != Clearance::ClickThrough && (overlay || covered);
        // Where an overlay hides a page, the shell shows a picture of it, as long as the shell is
        // not covering it with a page of its own.
        let backdrop_wanted = clearance != Clearance::ClickThrough && overlay && !covered;
        if shell_in_front {
            self.expose_backdrop(true);
        }
        // Asked of the main thread, so never while the state lock is held.
        let frame = rect.and_then(|_| self.shell_frame().ok());
        let shell = self.app.get_webview(MAIN_WINDOW);
        let targets: Vec<Option<Rect>> = views
            .iter()
            .map(|view| view.window.and_then(layout::usable).or(rect))
            .collect();
        // A picture left by the last overlay is trusted only when a press is about to take a new one
        // (it replaces the old on the shell); an overlay with no press in front of it takes its own.
        let stale = kept.is_some_and(|at| at.elapsed() >= KEPT_FRESH)
            && !self.precapturing.load(Ordering::SeqCst);
        if backdrop_wanted && (!backdrop || stale) {
            // The shell paints the overlay's dimming under the page, and a hole showed it as a gray
            // disc over the still-visible page until the picture was taken. With the holes closed
            // the page covers the controls for that moment instead.
            for view in views.iter().filter(|view| view.shown) {
                let _ = platform::cut_holes(&view.webview, &[]);
            }
            let shown = views
                .iter()
                .zip(&targets)
                .filter(|(view, _)| view.shown)
                .filter_map(|(view, target)| Some((&view.webview, (*target)?)));
            self.show_backdrop(shown, &[]);
        }
        if backdrop && !backdrop_wanted {
            // The overlay's dimming fades out over the picture. The page stays hidden until it has:
            // shown at once, it left the fade visible through the controls' holes as a gray disc.
            std::thread::sleep(BACKDROP_RELEASE);
            // A press that opened an overlay again while this waited has its dimming on the shell
            // already, and a page shown now would let it through the controls' holes as a gray
            // disc until the sync that follows hides the page again. So the pages stay hidden, and
            // the state is that of an open overlay over the picture it never lost.
            let reopened = platform::PRECAPTURE && was_open && {
                let state = self.state();
                state
                    .rect
                    .and_then(layout::usable)
                    .is_some_and(|rect| layout::overlay_open(&rect, &state.regions))
            };
            if reopened {
                {
                    let mut state = self.state();
                    state.backdrop = true;
                    state.backdrop_kept = None;
                    state.backdrop_until = None;
                    state.overlay = true;
                }
                self.focus(MAIN_WINDOW);
                return;
            }
            // The controls kept moving while this waited: the floating button shrinks back from
            // its held size as the fan closes. The holes are cut where they are now, not where they
            // were when the overlay closed, or the page opens with a ring of the old picture round
            // the button.
            regions = self.state().regions.clone();
        }
        let mut front = None;
        for (view, target) in views.iter().zip(targets) {
            if let (Some(target), Some(frame), Some(shell)) = (target, frame, &shell) {
                let fitted = match clearance {
                    Clearance::ClickThrough => target,
                    Clearance::Cut => {
                        let holes = layout::holes(&target, &regions);
                        match platform::cut_holes(&view.webview, &holes) {
                            Ok(()) => target,
                            Err(_) => layout::fit_page(&target, &regions),
                        }
                    }
                };
                let _ = platform::place(shell, &view.webview, within(frame, fitted));
            }
            let behind = target.is_some_and(|target| layout::covered_whole(&target, &regions));
            let _ = platform::set_read_aloud(&view.webview, !behind);
            let shown = view.shown && !shell_in_front;
            let _ = if shown {
                view.webview.show()
            } else {
                view.webview.hide()
            };
            if shown && active.as_deref() == Some(view.session.as_str()) {
                front = Some(view.webview.label().to_owned());
            }
        }
        if !shell_in_front {
            self.expose_backdrop(false);
        }
        // Windows: the pictures stay on the shell a while after the overlay closed, as after a press.
        // Another press right away then finds one under the overlay's dimming, where waiting for a
        // new one (taken after this sync) showed the dimming through the controls' holes as a
        // gray disc.
        let same_page = picture_is_of(self.state().backdrop_of.as_deref(), active.as_deref());
        let keep = platform::PRECAPTURE
            && was_open
            && backdrop
            && same_page
            && !backdrop_wanted
            && !shell_in_front;
        if backdrop && !backdrop_wanted && !keep {
            std::thread::sleep(BACKDROP_SETTLE);
            let _ = self.app.emit(BACKDROP_EVENT, Vec::<BackdropShot>::new());
        }
        if let Some(shell) = &shell {
            let _ = platform::prepare_shell(shell);
        }
        {
            let mut state = self.state();
            state.backdrop = backdrop_wanted || keep;
            if backdrop_wanted && (!backdrop || stale) {
                state.backdrop_of = active.clone();
            }
            state.backdrop_kept = keep.then(Instant::now);
            state.backdrop_until = keep.then(|| Instant::now() + PRECAPTURE_HOLD);
            state.overlay = overlay;
        }
        self.shape_shell();
        let focus = match front {
            Some(label) if !overlay => label,
            _ => MAIN_WINDOW.to_owned(),
        };
        self.focus(&focus);
    }

    /// Hands the shell a picture of each page about to be hidden, and gives it a moment to paint
    /// them, so the overlay opens over the page instead of over an empty window. A page that
    /// cannot be pictured is simply left out. True when every page was pictured.
    fn show_backdrop<'a>(
        &self,
        pages: impl Iterator<Item = (&'a Webview<R>, Rect)>,
        regions: &[Rect],
    ) -> bool {
        let mut wanted = 0;
        let shots: Vec<BackdropShot> = pages
            .inspect(|_| wanted += 1)
            .filter_map(|(webview, rect)| {
                let picture = platform::capture(webview, &layout::holes(&rect, regions)).ok()?;
                Some(BackdropShot {
                    image: format!("data:image/jpeg;base64,{}", STANDARD.encode(picture)),
                    rect,
                })
            })
            .collect();
        let complete = pictured_all(shots.len(), wanted);
        let _ = self.app.emit(BACKDROP_EVENT, shots);
        std::thread::sleep(BACKDROP_SETTLE);
        complete
    }

    /// Decides what each session's media needs and does it. The decision and the work happen under
    /// one gate: the pause waits up to a second for the page's answer, and a resume decided
    /// meanwhile (the window came back) must not run before it, or it would find nothing to undo
    /// and the late pause would leave the page's media suspended for good.
    fn settle_media(&self) {
        let _gate = self
            .media_gate
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let media = Self::media_steps(&mut self.state());
        self.apply_media(media);
    }

    /// Does what `media_steps` recorded. The page's script pauses what its own document plays and
    /// is told it is on hold; the web view then suspends every frame's media as well, which reaches
    /// the iframes of a player, unless a video of the page floats in a picture-in-picture window
    /// (suspending would close it) or the page never said in time (suspending might, so the
    /// session is left alone and `rehold_media` asks again while it stays paused). A pause whose
    /// script never reached the page is taken out of `media_paused` again, so the next settle
    /// decides it anew. A resume undoes exactly the suspend that was made. Never on the main
    /// thread: the page is asked for its answer.
    fn apply_media(&self, steps: Vec<(String, Webview<R>, MediaStep)>) {
        for (id, webview, step) in steps {
            match step {
                MediaStep::Pause => {
                    if webview.eval(PAUSE_MEDIA_SCRIPT).is_err() {
                        self.state().media_paused.remove(&id);
                        continue;
                    }
                    if !pip_allows_suspend(pip_answer(&webview)) {
                        continue;
                    }
                    let suspend = self.state().native_suspended.insert(id.clone());
                    if suspend && platform::set_media_suspended(&webview, true).is_err() {
                        self.state().native_suspended.remove(&id);
                    }
                }
                MediaStep::Resume => {
                    let resume = self.state().native_suspended.remove(&id);
                    if resume {
                        let _ = platform::set_media_suspended(&webview, false);
                    }
                    let _ = webview.eval(RESUME_MEDIA_SCRIPT);
                }
            }
        }
    }

    /// The pause or resume each session needs for where it now stands, recorded as done. Run the
    /// scripts after the state lock is released.
    fn media_steps(state: &mut State<R>) -> Vec<(String, Webview<R>, MediaStep)> {
        let mut steps = Vec::new();
        for (id, session) in &state.sessions {
            let shown = Self::in_front(&state.panes, state.active.as_deref(), id)
                && !state.window_hidden
                && !state.covered;
            let blocked = state.blocked.contains(id);
            let scope = session
                .scope
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            let keeps_playing = state.background_media.contains(&scope);
            let paused = state.media_paused.contains(id);
            let Some(step) = media_step(shown, blocked, keeps_playing, paused) else {
                continue;
            };
            match step {
                MediaStep::Pause => state.media_paused.insert(id.clone()),
                MediaStep::Resume => state.media_paused.remove(id),
            };
            steps.push((id.clone(), session.webview.clone(), step));
        }
        steps
    }

    /// Runs on the poller's probe cadence, under the same gate as `settle_media`. The hold script
    /// is a snapshot, so it runs again while a session still stands where its page was paused:
    /// media a page starts while hidden (a recycled feed element, a queued autoplay) would
    /// otherwise play on. The script is idempotent: it skips what it already holds and any
    /// floating video. A pause whose picture-in-picture answer never came is asked again, and the
    /// web view is suspended natively once the page says no video floats. Never on the main
    /// thread: the page is asked for its answer.
    fn rehold_media(&self) {
        let _gate = self
            .media_gate
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut held: Vec<(String, Webview<R>, bool)> = Vec::new();
        {
            let state = self.state();
            for (id, session) in &state.sessions {
                if !state.media_paused.contains(id) {
                    continue;
                }
                let shown = Self::in_front(&state.panes, state.active.as_deref(), id)
                    && !state.window_hidden
                    && !state.covered;
                let blocked = state.blocked.contains(id);
                let scope = session
                    .scope
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                if !reholds_media(shown, blocked, state.background_media.contains(&scope)) {
                    continue;
                }
                held.push((
                    id.clone(),
                    session.webview.clone(),
                    state.native_suspended.contains(id),
                ));
            }
        }
        for (id, webview, suspended) in held {
            let _ = webview.eval(PAUSE_MEDIA_SCRIPT);
            if suspended || !pip_allows_suspend(pip_answer(&webview)) {
                continue;
            }
            let suspend = {
                let mut state = self.state();
                state.sessions.contains_key(&id)
                    && state.media_paused.contains(&id)
                    && state.native_suspended.insert(id.clone())
            };
            if suspend && platform::set_media_suspended(&webview, true).is_err() {
                self.state().native_suspended.remove(&id);
            }
        }
    }

    /// Gives the keyboard to the page showing, or to the shell while an overlay is open: the page
    /// would otherwise keep every key press, and Escape would never reach the shell.
    fn focus(&self, label: &str) {
        let already = {
            let focused = self.focused.lock().unwrap_or_else(PoisonError::into_inner);
            focused.as_deref() == Some(label)
        };
        if !already {
            self.give_keyboard(label);
        }
    }

    /// Gives the keyboard to `label` whether or not it was last given it: a click in the page
    /// takes the keyboard without telling us.
    fn give_keyboard(&self, label: &str) {
        self.keyboard_given.fetch_add(1, Ordering::SeqCst);
        let mut focused = self.focused.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(webview) = self.app.get_webview(label) {
            let _ = webview.set_focus();
        }
        *focused = Some(label.to_owned());
    }

    /// Keeps the shell above the page views; a view added later would otherwise cover it.
    fn raise_shell(&self) {
        if let Some(shell) = self.app.get_webview(MAIN_WINDOW) {
            let _ = platform::prepare_shell(&shell);
        }
    }

    fn attach_rule_lists(&self, session: &str, webview: &Webview<R>) {
        let lists = self
            .state()
            .sessions
            .get(session)
            .map(|entry| entry.rule_lists.clone())
            .unwrap_or_default();
        let _ = platform::set_rule_lists(webview, lists);
    }

    /// Replaces a session's view with a new one at the page's current address, so the page loads
    /// under the current script. The page's history is not carried over.
    fn rebuild(&self, session: &str) -> Result<()> {
        let window = self.window()?;
        let (
            old,
            old_track,
            store,
            scope,
            opened_url,
            script,
            rect,
            ask_before_http,
            allowed_http_url,
            retry_url,
            rule_lists,
        ) = {
            let state = self.state();
            let entry = state.sessions.get(session).ok_or(Error::UnknownSession)?;
            (
                entry.webview.clone(),
                Arc::clone(&entry.track),
                entry.store,
                Arc::clone(&entry.scope),
                entry.opened_url.clone(),
                state.document_start_script.clone(),
                state.rect,
                Arc::clone(&entry.ask_before_http),
                Arc::clone(&entry.allowed_http_url),
                Arc::clone(&entry.retry_url),
                entry.rule_lists.clone(),
            )
        };
        let track = Arc::new(Track::default());
        let url = platform::snapshot(&old, &old_track)
            .ok()
            .and_then(|page| page.url)
            .and_then(|url| parse_web_url(&url).ok())
            .map_or_else(|| parse_web_url(&opened_url), Ok)?;
        let bounds = self.page_bounds(rect)?;
        let label = self.next_label(session);
        let view = NewView {
            label: &label,
            url,
            store,
            script: &script,
            scope: &scope,
            track: &track,
            bounds,
            session,
            ask_before_http: &ask_before_http,
            allowed_http_url: &allowed_http_url,
            retry_url: &retry_url,
        };
        let webview = self.build_webview(&window, view)?;
        {
            let mut state = self.state();
            // The new view has not been paused: the next sync works that out afresh.
            state.media_paused.remove(session);
            state.native_suspended.remove(session);
            if let Some(entry) = state.sessions.get_mut(session) {
                entry.webview = webview.clone();
                entry.track = track;
                entry.stale = false;
                entry.rule_lists = rule_lists;
                entry.reported = None;
            }
        }
        let _ = old.close();
        self.raise_shell();
        self.attach_rule_lists(session, &webview);
        platform::attach_request_headers(&webview, Arc::clone(&self.header_policy))?;
        self.sync_views();
        Ok(())
    }

    /// A minimized window or a hidden app has no page in front: its media is paused as a page out
    /// of sight is (a video in a picture-in-picture window is spared by the script), and resumed
    /// when the window is back.
    fn follow_window(&self) {
        let Some(window) = self.app.get_window(MAIN_WINDOW) else {
            return;
        };
        let hidden = window.is_minimized().unwrap_or(false) || !window.is_visible().unwrap_or(true);
        {
            let mut state = self.state();
            if state.window_hidden == hidden {
                return;
            }
            state.window_hidden = hidden;
        }
        self.settle_media();
    }

    /// Rebuilds the windows showing whose page was built under an older script; a page out of
    /// sight waits for the moment it is shown, but a window on screen cannot.
    fn rebuild_stale_windows(&self) -> Result<()> {
        let stale: Vec<String> = {
            let state = self.state();
            state
                .panes
                .iter()
                .filter(|pane| {
                    state
                        .sessions
                        .get(&pane.session)
                        .is_some_and(|session| session.stale)
                })
                .map(|pane| pane.session.clone())
                .collect()
        };
        stale.iter().try_for_each(|session| self.rebuild(session))
    }

    /// With several windows showing, the one the person clicked in holds the keyboard, so it is
    /// the one in front: keys, Back and Reload then act on it. A system whose web view cannot say
    /// where the keyboard is leaves the choice to the shell (a click on a window's title).
    fn follow_keyboard(&self) {
        let given = self.keyboard_given.load(Ordering::SeqCst);
        let given_to = self
            .focused
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let candidates: Vec<(String, Webview<R>)> = {
            let state = self.state();
            if state.panes.len() < 2 || state.window_hidden || state.covered {
                return;
            }
            state
                .panes
                .iter()
                .filter(|pane| !state.blocked.contains(&pane.session))
                .filter_map(|pane| {
                    state
                        .sessions
                        .get(&pane.session)
                        .map(|session| (pane.session.clone(), session.webview.clone()))
                })
                .collect()
        };
        let Some((id, webview)) = candidates
            .into_iter()
            .find(|(_, webview)| platform::has_keyboard(webview))
        else {
            return;
        };
        let changed = {
            let mut state = self.state();
            // The shell may have chosen a window while the system was being asked.
            let changed = self.keyboard_given.load(Ordering::SeqCst) == given
                && state.active.as_deref() != Some(id.as_str())
                && person_took_keyboard(webview.label(), given_to.as_deref());
            if changed {
                state.active = Some(id.clone());
            }
            changed
        };
        if changed {
            *self.focused.lock().unwrap_or_else(PoisonError::into_inner) =
                Some(webview.label().to_owned());
            let _ = self.app.emit(FOCUS_EVENT, id);
        }
    }

    fn poll(&self, probe_playing: bool) {
        self.expire_backdrop();
        self.follow_window();
        self.follow_keyboard();
        if probe_playing {
            self.rehold_media();
        }
        let targets: Vec<(String, Webview<R>, Arc<Track>)> = self
            .state()
            .sessions
            .iter()
            .map(|(id, session)| {
                (
                    id.clone(),
                    session.webview.clone(),
                    Arc::clone(&session.track),
                )
            })
            .collect();
        for (id, webview, track) in targets {
            if probe_playing {
                let answer_track = Arc::clone(&track);
                let _ = webview.eval_with_callback(PLAYING_SCRIPT, move |answer| {
                    answer_track.set_playing(answer == "true");
                });
            }
            let paint_generation = track.paint_generation();
            if paint_generation != 0 && !track.painted() {
                let paint_track = Arc::clone(&track);
                let _ = webview.eval_with_callback(FIRST_CONTENTFUL_PAINT_SCRIPT, move |answer| {
                    if answer == "true" {
                        paint_track.set_painted(paint_generation);
                    }
                });
            }
            let status_app = self.app.clone();
            let status_session = id.clone();
            let status_track = Arc::clone(&track);
            let status_url = webview.url().ok().map(|url| url.to_string());
            let _ = webview.eval_with_callback(HTTP_FAILURE_STATUS_SCRIPT, move |answer| {
                let status = answer.parse::<u16>().unwrap_or(0);
                if (500..600).contains(&status) && status_track.mark_server_failure_reported() {
                    let _ = status_app.emit(
                        SESSION_ERROR_EVENT,
                        SessionError {
                            session: status_session.clone(),
                            reason: FailureReason::CannotFindServer,
                            url: status_url.clone(),
                        },
                    );
                }
            });
            if let Ok(page) = platform::snapshot(&webview, &track) {
                self.report(&id, webview.label(), page);
            }
        }
    }

    /// Tells the shell about a session whose page state changed. `label` names the view the state
    /// was read from; a view that was replaced meanwhile is ignored.
    fn report(&self, session: &str, label: &str, mut page: PageSnapshot) {
        // Title and address are the page's own words: bound them before they reach the shell.
        page.title = page
            .title
            .map(|title| title.chars().take(MAX_REPORTED_TITLE_CHARS).collect());
        page.url = page.url.filter(|url| url.len() <= MAX_REPORTED_URL_BYTES);
        let (event, resend) = {
            let mut state = self.state();
            let Some(entry) = state.sessions.get_mut(session) else {
                return;
            };
            if entry.webview.label() != label {
                return;
            }
            let mut scope = entry.scope.lock().unwrap_or_else(PoisonError::into_inner);
            let mut scope_moved = false;
            if let Some(current) = page.url.as_deref().and_then(scope_of) {
                scope_moved = *scope != current;
                *scope = current;
            }
            let scope = scope.clone();
            let resend = (PIP_GUARD && scope_moved).then(|| (entry.webview.clone(), scope.clone()));
            entry.painted |= page.painted || entry.opened_at.elapsed() >= PAINT_FALLBACK;
            let reported = Reported {
                page,
                painted: entry.painted,
                scope,
            };
            if entry.reported.as_ref() == Some(&reported) {
                return;
            }
            let event = SiteViewEvent::State {
                session: session.to_owned(),
                url: reported.page.url.clone(),
                title: reported.page.title.clone(),
                loading: reported.page.loading,
                progress: reported.page.progress,
                can_go_back: reported.page.can_go_back,
                can_go_forward: reported.page.can_go_forward,
                playing: reported.page.playing,
                painted: reported.painted,
                scope: reported.scope.clone(),
            };
            entry.reported = Some(reported);
            (event, resend)
        };
        let _ = self.app.emit(STATE_EVENT, event);
        if let Some((webview, scope)) = resend {
            let allowed = {
                let sites = self
                    .pip_sites
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                pip_allowed(&sites, &scope)
            };
            let _ = webview.eval(pip_allowed_script(allowed));
        }
    }
}

impl<R: Runtime> Siteview<R> {
    pub fn open(&self, request: OpenRequest) -> Result<()> {
        let inner = &self.inner;
        parse_session_id(&request.session)?;
        let url = parse_web_url(&request.url)?;
        if !gate::permits(&inner.navigation_gate, &url) {
            return Err(Error::NavigationRefused);
        }
        let profile = parse_profile_id(&request.profile)?;
        let store = request
            .store
            .as_deref()
            .map(parse_profile_id)
            .transpose()?
            .unwrap_or(profile);
        let window = inner.window()?;
        if inner.state().sessions.contains_key(&request.session) {
            self.close(SessionRequest {
                session: request.session.clone(),
            })?;
        }
        let (script, bounds) = {
            let mut state = inner.state();
            if let Some(rect) = request.rect {
                state.rect = Some(rect);
            }
            if let Some(script) = request.document_start_script {
                state.document_start_script = script;
            }
            inner
                .block_popups
                .store(request.block_popups, Ordering::Relaxed);

            (state.document_start_script.clone(), state.rect)
        };
        let bounds = inner.page_bounds(bounds)?;
        let scope = Arc::new(Mutex::new(
            url.host_str().map(site_of_host).unwrap_or_default(),
        ));
        let track = Arc::new(Track::default());
        let ask_before_http = Arc::new(AtomicBool::new(request.ask_before_http));
        let allowed_http_url = Arc::new(Mutex::new(None));
        let retry_url = RetryUrl::default();
        let label = inner.next_label(&request.session);
        let view = NewView {
            label: &label,
            url,
            store,
            script: &script,
            scope: &scope,
            track: &track,
            bounds,
            session: &request.session,
            ask_before_http: &ask_before_http,
            allowed_http_url: &allowed_http_url,
            retry_url: &retry_url,
        };
        let webview = inner.build_webview(&window, view)?;
        let _ = platform::set_zoom(&webview, f64::from(request.page_zoom) / 100.0);
        {
            let mut state = inner.state();
            state.sessions.insert(
                request.session.clone(),
                Session {
                    webview: webview.clone(),
                    profile,
                    store,
                    opened_url: request.url,
                    opened_at: Instant::now(),
                    painted: false,
                    scope,
                    track,
                    stale: false,
                    ask_before_http,
                    allowed_http_url,
                    retry_url,
                    reported: None,
                    element_hiding: request.element_hiding,
                    rule_lists: request.content_rule_lists,
                },
            );
            if !request.background {
                state.active = Some(request.session.clone());
            }
        }
        inner.raise_shell();
        inner.attach_rule_lists(&request.session, &webview);
        if let Err(error) =
            platform::attach_request_headers(&webview, Arc::clone(&inner.header_policy))
        {
            // The shell forgets a page that failed to open, so its view must not stay behind.
            let _ = self.close(SessionRequest {
                session: request.session,
            });
            return Err(error);
        }
        inner.sync_views();
        Ok(())
    }

    pub fn activate(&self, request: SessionRequest) -> Result<()> {
        let inner = &self.inner;
        parse_session_id(&request.session)?;
        let stale = {
            let mut state = inner.state();
            let stale = state
                .sessions
                .get(&request.session)
                .ok_or(Error::UnknownSession)?
                .stale;
            state.active = Some(request.session.clone());
            inner.keyboard_given.fetch_add(1, Ordering::SeqCst);
            stale
        };
        if stale {
            inner.rebuild(&request.session)?;
        }
        inner.sync_views();
        Ok(())
    }

    pub fn close(&self, request: SessionRequest) -> Result<()> {
        let removed = {
            let mut state = self.inner.state();
            if state.active.as_deref() == Some(request.session.as_str()) {
                state.active = None;
            }
            state.media_paused.remove(&request.session);
            state.native_suspended.remove(&request.session);
            state.sessions.remove(&request.session)
        };
        if let Some(session) = removed {
            session.webview.close()?;
        }
        Ok(())
    }

    pub fn set_rect(&self, request: SetRectRequest) -> Result<()> {
        self.inner.state().rect = Some(request.rect);
        self.inner.sync_views();
        Ok(())
    }

    pub fn set_interactive_regions(&self, request: SetInteractiveRegionsRequest) -> Result<()> {
        #[cfg(target_os = "linux")]
        platform::set_drag_region(request.drag_region);
        platform::set_regions(request.regions.clone());
        let pressed = {
            let mut state = self.inner.state();
            let pressed = platform::PRECAPTURE && layout::pressed(&state.regions, &request.regions);
            state.regions = request.regions;
            pressed
        };
        self.inner.follow_controls();
        if pressed && !self.inner.precapturing.swap(true, Ordering::SeqCst) {
            let inner = Arc::clone(&self.inner);
            let started = std::thread::Builder::new()
                .name("siteview-backdrop".into())
                .spawn(move || inner.precapture());
            if started.is_err() {
                self.inner.precapturing.store(false, Ordering::SeqCst);
            }
        }
        Ok(())
    }

    pub fn set_covered(&self, request: SetCoveredRequest) -> Result<()> {
        self.inner.state().covered = request.covered;
        self.inner.sync_views();
        Ok(())
    }

    /// Divides the page area into windows. Each window's session is shown at its rectangle and
    /// every other session is hidden; an empty list puts the session in front back over the
    /// whole area.
    pub fn set_layout(&self, request: SetLayoutRequest) -> Result<()> {
        self.inner.state().panes = request.panes;
        self.inner.rebuild_stale_windows()?;
        self.inner.sync_views();
        Ok(())
    }

    pub fn navigate(&self, request: NavigateRequest) -> Result<()> {
        let url = parse_web_url(&request.url)?;
        if !gate::permits(&self.inner.navigation_gate, &url) {
            return Err(Error::NavigationRefused);
        }
        Ok(self.inner.active_webview()?.navigate(url)?)
    }

    pub fn go_back(&self) -> Result<()> {
        platform::go_back(&self.inner.active_webview()?)
    }

    pub fn go_forward(&self) -> Result<()> {
        platform::go_forward(&self.inner.active_webview()?)
    }
    /// Hands printing to the system's native browser print facility.
    pub fn print_page(&self) -> Result<()> {
        self.inner.active_webview()?.eval("window.print()")?;
        Ok(())
    }

    /// Writes the active page as a PNG to `path`, scrolling and stitching viewport snapshots for
    /// full-page mode. The page metrics come through the Rust-only evaluation callback, not a
    /// bridge reachable from the site.
    pub fn capture_page(
        &self,
        mode: crate::CaptureMode,
        path: &std::path::Path,
    ) -> Result<crate::CapturedPage> {
        let mode = crate::capture::plan(mode, crate::CaptureCapabilities::current())?;
        let png = match mode {
            crate::CaptureMode::Visible => {
                let page = self.inner.active_webview()?;
                platform::capture_visible(&page)?
            }
            crate::CaptureMode::FullPage => {
                let metrics: CaptureMetrics = serde_json::from_str(&self.evaluate(EvaluateRequest {
                    script: "({height:Math.max(document.documentElement.scrollHeight,document.body?.scrollHeight||0),viewport:window.innerHeight,width:document.documentElement.clientWidth,dpr:window.devicePixelRatio,scrollY:window.scrollY})".into(),
                    page_world: false,
                })?)
                .map_err(|_| Error::BridgeMessageInvalid)?;
                crate::capture::validate_metrics(
                    metrics.height,
                    metrics.viewport,
                    metrics.width,
                    metrics.dpr,
                )?;
                let offsets = crate::capture::strip_offsets(metrics.height, metrics.viewport)?;
                let result = (|| {
                    let mut strips = Vec::with_capacity(offsets.len());
                    for offset in &offsets {
                        let script = format!(
                            "(window.scrollTo({{top:{offset},behavior:'instant'}}),window.scrollY)"
                        );
                        self.evaluate(EvaluateRequest {
                            script,
                            page_world: false,
                        })?;
                        std::thread::sleep(Duration::from_millis(120));
                        let page = self.inner.active_webview()?;
                        strips.push(platform::capture_visible(&page)?);
                    }
                    crate::capture::stitch_strips(
                        &strips,
                        &offsets,
                        metrics.height,
                        metrics.viewport,
                    )
                })();
                let _ = self.evaluate(EvaluateRequest {
                    script: format!("window.scrollTo(0,{})", metrics.scroll_y),
                    page_world: false,
                });
                result?
            }
        };
        let png = if png.starts_with(&[0xff, 0xd8]) {
            crate::capture::png_from_jpeg(&png)?
        } else {
            png
        };
        crate::capture::store(&png, path)
    }

    /// Applies the stored page zoom to the active web view.
    pub fn set_page_zoom(&self, request: SetPageZoomRequest) -> Result<()> {
        platform::set_zoom(
            &self.inner.active_webview()?,
            f64::from(request.percent) / 100.0,
        )
    }

    /// Gives the keyboard to the shell, whose shortcuts then see every key, or back to the page
    /// showing. Rust-only: raised by the shell's own shortcuts.
    pub fn focus_keyboard(&self, to_shell: bool) -> Result<()> {
        let label = if to_shell {
            MAIN_WINDOW.to_owned()
        } else {
            self.inner.active_webview()?.label().to_owned()
        };
        self.inner.give_keyboard(&label);
        Ok(())
    }

    pub fn reload(&self) -> Result<()> {
        let webview = self.inner.active_webview()?;
        let failed = self.inner.active_retry_url()?;
        let url = failed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        // A navigation, not a reload, so the gate and the HTTP question apply to it.
        match url {
            Some(url) => webview.navigate(url)?,
            None => webview.reload()?,
        }
        Ok(())
    }

    pub fn stop(&self) -> Result<()> {
        self.inner.active_webview()?.eval("window.stop()")?;
        Ok(())
    }

    pub fn dismiss_failure(&self) -> Result<()> {
        *self
            .inner
            .active_retry_url()?
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
        Ok(())
    }

    /// A local notification for a hidden session; tapping it reports the session to the shell.
    pub fn notify(&self, request: NotifyRequest) -> Result<()> {
        platform::notify::notify(&request.session, &request.title, &request.body)
    }
}

impl<R: Runtime> Siteview<R> {
    /// The window's appearance decides `prefers-color-scheme` for every page in it.
    pub fn set_color_scheme(&self, request: SetColorSchemeRequest) -> Result<()> {
        self.inner.app.set_theme(match request.scheme {
            ColorScheme::System => None,
            ColorScheme::Light => Some(Theme::Light),
            ColorScheme::Dark => Some(Theme::Dark),
        });
        Ok(())
    }

    /// Fetches a small PNG for the site's icon. Blocks on the network, so callers stay off the
    /// main thread.
    pub fn fetch_favicon(&self, request: FetchFaviconRequest) -> Result<Option<String>> {
        Ok(favicon::fetch(&parse_web_url(&request.url)?))
    }

    /// Replaces the script injected at document start. Every view gets the new script for the
    /// pages it loads next and runs it on the page it shows now, so a switch changed in Settings
    /// shows at once and the page keeps its place. A view whose user scripts cannot be swapped is
    /// rebuilt at its address instead (the visible one now, a hidden one when next shown).
    pub fn set_document_start_script(&self, request: SetDocumentStartScriptRequest) -> Result<()> {
        let script = request.script;
        let (previous, views, active) = {
            let mut state = self.inner.state();
            let previous = std::mem::replace(&mut state.document_start_script, script.clone());
            let views: Vec<(String, Webview<R>)> = state
                .sessions
                .iter()
                .map(|(id, session)| (id.clone(), session.webview.clone()))
                .collect();
            (previous, views, state.active.clone())
        };
        let live = format!(
            "document.querySelectorAll('style[data-openmedia]').forEach(function(s){{s.remove()}});{script}"
        );
        let mut rebuild_active = false;
        for (id, webview) in views {
            let swapped =
                platform::replace_user_script(&webview, &previous, &script).unwrap_or(false);
            if swapped {
                let _ = webview.eval(&live);
                continue;
            }
            if active.as_deref() == Some(id.as_str()) {
                rebuild_active = true;
            } else if let Some(session) = self.inner.state().sessions.get_mut(&id) {
                session.stale = true;
            }
        }
        let rebuilt = match active {
            Some(session) if rebuild_active => self.inner.rebuild(&session),
            _ => Ok(()),
        };
        rebuilt.and(self.inner.rebuild_stale_windows())
    }

    /// Replaces the rule lists on every open view and reloads the visible one.
    pub fn set_content_rule_lists(&self, request: SetContentRuleListsRequest) -> Result<()> {
        let (views, active) = {
            let mut state = self.inner.state();
            let mut views = Vec::with_capacity(state.sessions.len());
            for session in state.sessions.values_mut() {
                let scope = session.scope.lock().unwrap_or_else(PoisonError::into_inner);
                let enabled = request.enabled && !request.disabled_sites.contains(&*scope);
                session.rule_lists = if !enabled {
                    Vec::new()
                } else if session.element_hiding {
                    request.lists.clone()
                } else {
                    request.variants.clone()
                };
                views.push((session.webview.clone(), session.rule_lists.clone()));
            }
            (views, state.active.is_some())
        };
        for (webview, lists) in views {
            platform::set_rule_lists(&webview, lists)?;
        }
        if active && platform::APPLIES_RULE_LISTS {
            self.reload()?;
        }
        Ok(())
    }

    /// Sets the gate every site view's navigation passes through. The app sets it once at startup.
    pub fn set_navigation_gate(&self, gate: NavigationGate) {
        *self
            .inner
            .navigation_gate
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Some(gate);
    }

    pub fn set_focus_gate(&self, _snapshot: FocusGateSnapshot) -> Result<()> {
        Ok(())
    }

    /// Sets the header policy every site view request passes through. The app sets it once at startup.
    pub fn set_request_header_policy(&self, policy: HeaderPolicy) {
        *self
            .inner
            .header_policy
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Some(policy);
    }

    /// The app's shortcuts, as pairs of a menu accelerator and an id, and what runs one pressed while
    /// a page has the keyboard. Replaces the earlier list, also for the pages already open.
    /// Rust-only, and only on Windows and Linux: on a Mac the app's menu sees these keys first.
    #[cfg(any(windows, target_os = "linux"))]
    pub fn set_page_keys(
        &self,
        shortcuts: impl IntoIterator<Item = (String, String)>,
        run: impl Fn(&str) + Send + Sync + 'static,
    ) {
        *self
            .inner
            .page_keys
            .write()
            .unwrap_or_else(PoisonError::into_inner) =
            Some(page_keys::PageKeys::new(shortcuts, run));
    }

    /// Closes a session for the day: the view is hidden, its media stops and its load is cut.
    /// Rust-only: there is no command for it, so no webview can call it.
    pub fn set_blocked(&self, request: SetBlockedRequest) -> Result<()> {
        let webview = {
            let mut state = self.inner.state();
            state.blocked.retain(|id| id != &request.session);
            if request.blocked {
                state.blocked.push(request.session.clone());
                if state.blocked.len() > MAX_REMEMBERED_BLOCKED {
                    state.blocked.remove(0);
                }
            }
            state
                .sessions
                .get(&request.session)
                .map(|session| session.webview.clone())
        };
        if let (Some(webview), true) = (webview, request.blocked) {
            let _ = webview.eval(STOP_MEDIA_SCRIPT);
        }
        self.inner.sync_views();
        Ok(())
    }

    /// Names the sites whose media may keep playing while hidden. Rust-only: there is no command
    /// for it, so no webview can call it.
    pub fn set_background_media(&self, request: SetBackgroundMediaRequest) -> Result<()> {
        self.inner.state().background_media = request.sites;
        self.inner.sync_views();
        Ok(())
    }

    /// Names the sites whose videos may offer picture-in-picture; on macOS every other page's
    /// videos carry `disablepictureinpicture`, so the web view's own PiP control and auto-PiP
    /// are unavailable on unlisted sites. The page only ever learns a boolean for its own site,
    /// never the list. Told to the open pages at once, and to each new document by the view's
    /// page-load callback. Elsewhere the list is only kept for when it is next asked for.
    /// Rust-only: there is no command for it, so no webview can call it.
    pub fn set_picture_in_picture(&self, request: SetPictureInPictureRequest) -> Result<()> {
        let sends: Vec<(Webview<R>, String)> = if PIP_GUARD {
            let state = self.inner.state();
            state
                .sessions
                .values()
                .map(|session| {
                    let scope = session
                        .scope
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .clone();
                    (
                        session.webview.clone(),
                        pip_allowed_script(pip_allowed(&request.sites, &scope)),
                    )
                })
                .collect()
        } else {
            Vec::new()
        };
        *self
            .inner
            .pip_sites
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = request.sites;
        for (webview, script) in sends {
            let _ = webview.eval(&script);
        }
        Ok(())
    }

    /// Desktop system web views already send a desktop user agent and lay pages out at desktop
    /// width, so the list is accepted and not acted on.
    pub fn set_desktop_sites(&self, _request: SetDesktopSitesRequest) -> Result<()> {
        Ok(())
    }

    pub fn set_http_warnings(&self, enabled: bool) -> Result<()> {
        for session in self.inner.state().sessions.values() {
            session.ask_before_http.store(enabled, Ordering::Relaxed);
        }
        Ok(())
    }

    pub fn allow_http(&self, request: AllowHttpRequest) -> Result<()> {
        parse_session_id(&request.session)?;
        let url = parse_web_url(&request.url)?;
        if url.scheme() != "http" {
            return Err(Error::InvalidUrl(
                "HTTP consent requires an http URL".into(),
            ));
        }
        let (webview, allowed_http_url) = {
            let state = self.inner.state();
            let session = state
                .sessions
                .get(&request.session)
                .ok_or(Error::UnknownSession)?;
            (
                session.webview.clone(),
                Arc::clone(&session.allowed_http_url),
            )
        };
        *allowed_http_url
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(url.to_string());
        webview.navigate(url)?;
        Ok(())
    }

    /// No desktop system has a share sheet in this build: the shell copies the address instead.
    pub fn share(&self, _request: ShareRequest) -> Result<()> {
        Err(Error::DesktopUnsupported("sharing"))
    }
    pub fn pin_collector_widget(&self, _collector_id: String, _widget_id: String) -> Result<()> {
        Err(Error::Unsupported)
    }

    /// Whether a site page is in front of the shell, so the shell is not the only thing on screen.
    pub fn site_in_front(&self) -> bool {
        self.inner.site_in_front()
    }

    /// Erases website data of the chosen kinds and time range, for one site or every site of the
    /// profile, then reloads the active page. Rust-only: no webview can call it. A request the
    /// system cannot honour is refused before anything is erased.
    pub fn clear_browsing(&self, request: ClearBrowsingRequest) -> Result<()> {
        let plan = crate::clear::validate(&request, ClearCapabilities::current())?;
        let state = self.inner.state();
        let active_id = state.active.as_ref().ok_or(Error::UnknownSession)?;
        let active = state.sessions.get(active_id).ok_or(Error::UnknownSession)?;
        let profile = active.profile;
        let active_store = active.store;
        let sessions = state
            .sessions
            .values()
            .filter(|session| session.profile == profile)
            .map(|session| (session.store, session.webview.clone()))
            .collect::<Vec<_>>();
        drop(state);

        let mut stores = request
            .stores
            .iter()
            .map(|store| parse_profile_id(store))
            .collect::<Result<HashSet<_>>>()?;
        if stores.is_empty() {
            stores.insert(active_store);
        }
        let window = self.inner.window()?;
        for store in stores {
            let views = sessions
                .iter()
                .filter(|(session_store, _)| *session_store == store)
                .map(|(_, webview)| webview.clone())
                .collect::<Vec<_>>();
            if let Some(webview) = views.first() {
                platform::clear_browsing(webview, &plan)?;
                for view in views {
                    view.reload()?;
                }
                continue;
            }

            let label = self.inner.next_label("clear");
            let url =
                Url::parse("about:blank").map_err(|error| Error::InvalidUrl(error.to_string()))?;
            let builder = WebviewBuilder::new(&label, WebviewUrl::External(url))
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .on_permission_request(|_, _| PermissionResponse::Deny)
                .on_download(|_, _| false);
            let builder = platform::configure_profile(builder, &self.inner.profiles_dir()?, store);
            let temporary = window.add_child(
                builder,
                LogicalPosition::new(-10_000.0, -10_000.0),
                LogicalSize::new(1.0, 1.0),
            )?;
            temporary.hide()?;
            let cleared = platform::clear_browsing(&temporary, &plan);
            let closed = temporary.close();
            cleared?;
            closed?;
        }
        Ok(())
    }

    /// What this system can clear, so the shell offers only that.
    pub fn clear_capabilities(&self) -> ClearCapabilities {
        ClearCapabilities::current()
    }

    /// Profile-wide site data clearing is available only on mobile's profile-bound stores.
    pub fn forget_profile_data(&self, _request: ForgetProfileDataRequest) -> Result<()> {
        Err(Error::Unsupported)
    }

    /// Erases a deleted profile's whole site data store. Rust-only, like `clear_browsing`.
    /// Refused while a page of the profile is open: the system web view cannot erase a store in
    /// use.
    pub fn remove_profile(&self, request: RemoveProfileRequest) -> Result<()> {
        let profile = parse_profile_id(&request.profile)?;
        let sessions = self
            .inner
            .state()
            .sessions
            .iter()
            .filter(|(_, session)| session.profile == profile)
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>();
        for session in sessions {
            self.close(SessionRequest { session })?;
        }
        platform::remove_profile(&self.inner.app, &self.inner.profiles_dir()?, profile)
    }

    /// Erases one favorite store after closing every view that uses it.
    pub fn remove_store(&self, request: RemoveStoreRequest) -> Result<()> {
        let profile = parse_profile_id(&request.profile)?;
        let store = parse_profile_id(&request.store)?;
        let sessions = self
            .inner
            .state()
            .sessions
            .iter()
            .filter(|(_, session)| store_matches(session.profile, session.store, profile, store))
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>();
        for session in sessions {
            self.close(SessionRequest { session })?;
        }
        platform::remove_profile(&self.inner.app, &self.inner.profiles_dir()?, store)
    }

    /// The system's owner check (Touch ID or the account password on a Mac, Windows Hello on
    /// Windows, the PolicyKit prompt on Linux). Rust-only: there is no command for it, so no
    /// webview can raise or answer the prompt. Waits for the person.
    pub fn authenticate(&self, request: AuthenticateRequest) -> Result<bool> {
        platform::authenticate(&self.inner.app, check_auth_reason(&request.reason)?)
    }

    /// The generic fingerprint icon is shown on every desktop system.
    pub fn biometry_kind(&self) -> Result<BiometryKind> {
        Ok(BiometryKind::Fingerprint)
    }

    /// Runs `request.script` (an expression) in the active session's main frame and returns its
    /// value as JSON text. Rust-only: no webview can call it. The result is hostile page data.
    pub fn evaluate(&self, request: EvaluateRequest) -> Result<String> {
        let script = wrap_evaluate_script(&request.script)?;
        let webview = self.inner.active_webview()?;
        let (sender, receiver) = mpsc::channel();
        webview.eval_with_callback(script, move |answer| {
            let _ = sender.send(answer);
        })?;
        let answer = receiver
            .recv_timeout(EVALUATE_TIMEOUT)
            .map_err(|_| Error::PageTimeout)?;
        // The page returned `JSON.stringify(...)`, a string, and the callback JSON-encodes it again.
        let json: String =
            serde_json::from_str(&answer).map_err(|_| Error::BridgeMessageInvalid)?;
        check_evaluate_result(json)
    }

    pub fn list_sessions(&self) -> Vec<SessionInfo> {
        let state = self.inner.state();
        let mut sessions: Vec<_> = state
            .sessions
            .iter()
            .filter_map(|(id, session)| {
                let url = session
                    .reported
                    .as_ref()
                    .and_then(|reported| reported.page.url.clone())
                    .unwrap_or_else(|| session.opened_url.clone());
                let host = Url::parse(&url)
                    .ok()
                    .and_then(|parsed| parsed.host_str().map(str::to_owned))?;
                Some(SessionInfo {
                    session: id.clone(),
                    url,
                    host,
                    title: session
                        .reported
                        .as_ref()
                        .and_then(|reported| reported.page.title.clone()),
                    profile: session.profile.to_string(),
                    store: session.store.to_string(),
                    active: state.active.as_deref() == Some(id),
                    background: false,
                })
            })
            .collect();
        sessions.sort_by(|left, right| left.session.cmp(&right.session));
        sessions
    }

    /// Creates a temporary hidden webview in the supplied profile's store. It has no recipe
    /// script, bridge, active-session state, or layout entry. Its profile holds the user's
    /// cookies, so it keeps the navigation, popup, permission and download guards of a site view
    /// without the page scripts: it loads only https, opens no windows, grants no permissions
    /// and saves no downloads. It sends the engine's own user agent, not the Safari one the tabs
    /// claim: a Cloudflare browser check never clears for a frozen `Version/x Safari/x` string on a
    /// web view that is not that Safari, and clears in seconds for the engine's own.
    pub fn open_background(&self, request: BackgroundRequest) -> Result<String> {
        let session = uuid::Uuid::new_v4().to_string();
        let profile = parse_profile_id(&request.profile)?;
        let url = parse_web_url(&request.url)?;
        if !(1_000..=30_000).contains(&request.timeout_ms) {
            return Err(Error::InvalidBackgroundTimeout);
        }
        let mut backgrounds = self
            .inner
            .backgrounds
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if !backgrounds.is_empty() {
            return Err(Error::InvalidSession);
        }
        let window = self.inner.window()?;
        let label = format!("collector-{session}");
        let (loaded_sender, loaded_receiver) = mpsc::channel::<()>();
        let builder = WebviewBuilder::new(&label, WebviewUrl::External(url))
            .on_navigation(allows_background_navigation)
            .on_page_load(move |_, payload| {
                if payload.event() == PageLoadEvent::Started {
                    let _ = loaded_sender.send(());
                }
            })
            .on_new_window(|_, _| NewWindowResponse::Deny)
            .on_permission_request(|_, _| PermissionResponse::Deny)
            .on_download(|_, _| false);
        let builder = platform::configure_profile(builder, &self.inner.profiles_dir()?, profile);
        let view = window.add_child(
            builder,
            LogicalPosition::new(-10_000.0, -10_000.0),
            LogicalSize::new(1.0, 1.0),
        )?;
        view.hide()?;
        if loaded_receiver
            .recv_timeout(Duration::from_millis(u64::from(request.timeout_ms)))
            .is_err()
        {
            view.close()?;
            return Err(Error::PageLoadTimeout);
        }
        backgrounds.insert(session.clone(), view);
        Ok(session)
    }

    pub fn evaluate_in(&self, session: &str, request: EvaluateRequest) -> Result<String> {
        parse_session_id(session)?;
        let webview = self
            .inner
            .backgrounds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(session)
            .cloned()
            .or_else(|| {
                self.inner
                    .state()
                    .sessions
                    .get(session)
                    .map(|entry| entry.webview.clone())
            })
            .ok_or(Error::UnknownSession)?;
        let script = wrap_evaluate_script(&request.script)?;
        let (sender, receiver) = mpsc::channel();
        webview.eval_with_callback(script, move |answer| {
            let _ = sender.send(answer);
        })?;
        let answer = receiver
            .recv_timeout(EVALUATE_TIMEOUT)
            .map_err(|_| Error::PageTimeout)?;
        let json: String =
            serde_json::from_str(&answer).map_err(|_| Error::BridgeMessageInvalid)?;
        check_evaluate_result(json)
    }

    pub fn close_background(&self, session: &str) -> Result<()> {
        parse_session_id(session)?;
        let view = self
            .inner
            .backgrounds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(session)
            .ok_or(Error::UnknownSession)?;
        view.close()?;
        Ok(())
    }

    /// The color the active page shows at a point of its viewport. Rust-only like `evaluate`.
    /// `None` where the system web view gives no pixel (Windows, Linux): the page script's own
    /// color is used there.
    pub fn sample_color(&self, request: SampleColorRequest) -> Result<Option<String>> {
        if !request.x.is_finite() || !request.y.is_finite() {
            return Ok(None);
        }
        let webview = self.inner.active_webview()?;
        platform::sample_color(&webview, request.x, request.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_serves_only_the_page_it_was_taken_of() {
        assert!(picture_is_of(Some("a"), Some("a")));
        assert!(!picture_is_of(Some("a"), Some("b")));
        assert!(!picture_is_of(Some("a"), None));
        assert!(!picture_is_of(None, None));
    }

    #[test]
    fn a_window_still_holding_the_keyboard_it_was_given_was_not_chosen() {
        assert!(!person_took_keyboard("page-a", Some("page-a")));
        assert!(person_took_keyboard("page-b", Some("page-a")));
        assert!(person_took_keyboard("page-a", Some("main")));
        assert!(person_took_keyboard("page-a", None));
    }

    #[test]
    fn session_store_matching_requires_the_same_profile_and_store() {
        let profile = Uuid::new_v4();
        let other_profile = Uuid::new_v4();
        let shared_store = profile;
        let favorite_store = Uuid::new_v4();
        assert!(store_matches(profile, shared_store, profile, shared_store));
        assert!(!store_matches(
            profile,
            favorite_store,
            profile,
            shared_store
        ));
        assert!(!store_matches(
            other_profile,
            shared_store,
            profile,
            shared_store
        ));
    }

    #[test]
    fn a_downloaded_file_shows_its_real_ending_and_replaces_no_other_file() {
        let folder = std::env::temp_dir().join(format!("openmedia-names-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let named = |name: &str| {
            let mut file = folder.join(name);
            show_real_name(&mut file);
            file.file_name().unwrap().to_str().unwrap().to_owned()
        };
        assert_eq!(named("report.pdf"), "report.pdf");
        assert_eq!(named("bill\u{202e}fdp.exe"), "bill_fdp.exe");
        std::fs::write(folder.join("bill_fdp.exe"), "").unwrap();
        assert_eq!(named("bill\u{202e}fdp.exe"), "bill_fdp (1).exe");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_hidden_collector_page_loads_only_https_and_the_empty_frames_of_a_browser_check() {
        let allowed = |url: &str| allows_background_navigation(&Url::parse(url).unwrap());
        assert!(allowed("https://example.com/prices"));
        assert!(allowed("https://login.example.org/redirect?next=/prices"));
        assert!(!allowed("http://example.com/prices"));
        assert!(allowed("about:blank"));
        assert!(allowed("about:srcdoc"));
        assert!(!allowed("about:config"));
        assert!(!allowed("data:text/html,<p>hi</p>"));
        assert!(!allowed("blob:https://example.com/0c4f"));
        assert!(!allowed("mailto:someone@example.com"));
        assert!(!allowed("openmedia-popup-close://close"));
    }

    #[test]
    fn a_hidden_page_pauses_unless_its_site_plays_on_and_a_shown_one_resumes() {
        assert_eq!(
            media_step(false, false, false, false),
            Some(MediaStep::Pause)
        );
        assert_eq!(media_step(false, false, false, true), None);
        assert_eq!(media_step(false, false, true, false), None);
        assert_eq!(
            media_step(true, false, false, true),
            Some(MediaStep::Resume)
        );
        assert_eq!(media_step(true, false, false, false), None);
        assert_eq!(
            media_step(false, false, true, true),
            Some(MediaStep::Resume)
        );
    }

    #[test]
    fn a_closed_session_is_left_to_the_usage_block() {
        assert_eq!(media_step(false, true, false, false), None);
        assert_eq!(media_step(true, true, false, true), None);
    }

    #[test]
    fn a_page_that_says_nothing_about_a_floating_video_is_never_suspended_natively() {
        assert!(pip_allows_suspend(PipAnswer::NotFloating));
        assert!(!pip_allows_suspend(PipAnswer::Floating));
        assert!(!pip_allows_suspend(PipAnswer::NoAnswer));
    }

    #[test]
    fn a_hold_is_taken_again_only_while_the_page_stays_out_of_sight() {
        assert!(reholds_media(false, false, false));
        assert!(!reholds_media(true, false, false));
        assert!(!reholds_media(false, true, false));
        assert!(!reholds_media(false, false, true));
    }

    #[test]
    fn a_site_off_the_picture_in_picture_list_is_guarded_and_one_on_it_is_not() {
        let sites = vec!["youtube.com".to_owned()];
        assert!(pip_allowed(&sites, "youtube.com"));
        assert!(pip_allowed(&sites, "m.youtube.com"));
        assert!(!pip_allowed(&sites, "notyoutube.com"));
        assert!(!pip_allowed(&sites, "youtube.com.evil.net"));
        assert!(!pip_allowed(&sites, ""));
    }

    #[test]
    fn the_page_is_told_one_boolean_for_its_own_site_and_never_the_list() {
        for allowed in [true, false] {
            let script = pip_allowed_script(allowed);
            assert!(script.contains(&format!("window.__openmediaPipAllowed={allowed}")));
            assert!(script.contains("window.__openmediaPipApply()"));
        }
    }

    #[test]
    fn only_web_pages_may_load() {
        for allowed in [
            "https://example.com/",
            "http://localhost:8080/",
            "about:blank",
        ] {
            assert!(
                allows_navigation(&Url::parse(allowed).unwrap()),
                "{allowed}"
            );
        }
        for refused in [
            "mailto:a@b.c",
            "tel:123",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "tauri://localhost/",
            "itms-apps://apps.apple.com/",
            POPUP_CLOSE_URL,
        ] {
            assert!(
                !allows_navigation(&Url::parse(refused).unwrap()),
                "{refused}"
            );
        }
    }

    #[test]
    fn linux_lets_a_page_save_the_file_it_made() {
        let blob = Url::parse("blob:https://example.com/0c4f").unwrap();
        assert_eq!(allows_navigation(&blob), cfg!(target_os = "linux"));
        assert!(!allows_navigation(
            &Url::parse("data:text/html,<p>hi</p>").unwrap()
        ));
    }

    #[test]
    fn a_scope_covers_itself_and_its_subdomains_only() {
        assert!(scope_contains("instagram.com", "instagram.com"));
        assert!(scope_contains("instagram.com", "WWW.Instagram.com."));
        assert!(!scope_contains("instagram.com", "notinstagram.com"));
        assert!(!scope_contains("instagram.com", "instagram.com.evil.net"));
    }

    #[test]
    fn the_scope_of_a_page_is_its_registrable_domain() {
        assert_eq!(
            scope_of("https://m.youtube.com/watch"),
            Some("youtube.com".into())
        );
        assert_eq!(
            scope_of("https://news.bbc.co.uk/"),
            Some("bbc.co.uk".into())
        );
        assert_eq!(scope_of("about:blank"), None);
    }

    #[test]
    fn a_picture_taken_early_is_relied_on_only_when_no_page_lacks_one() {
        assert!(pictured_all(2, 2));
        assert!(!pictured_all(1, 2));
        assert!(!pictured_all(0, 1));
        assert!(!pictured_all(0, 0));
    }

    #[test]
    fn sign_in_windows_are_told_from_ad_windows() {
        let yes = |url: &str| looks_like_sign_in(&Url::parse(url).unwrap());
        assert!(yes("https://accounts.google.com/o/oauth2/v2/auth?x=1"));
        assert!(yes("https://appleid.apple.com/auth/authorize?a=b"));
        assert!(yes("https://sub.okta.com/app/x"));
        assert!(yes("https://idp.example/oauth2/authorize?client_id=1"));
        assert!(yes(
            "https://idp.example/start?client_id=1&redirect_uri=https%3A%2F%2Fa"
        ));
        assert!(yes("https://idp.example/x?SAMLRequest=abc"));
        assert!(!yes("https://mv.auditsupcast.click/sbx/b/abc?xy=1"));
        assert!(!yes("https://evil.io/author/page"));
        assert!(!yes("https://notpaypal.com/"));
        assert!(!yes("https://x.example/?client_id=1"));
    }
}
