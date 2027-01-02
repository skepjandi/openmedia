//! macOS: the parts of a site view that Tauri's webview API does not expose, read from the
//! `WKWebView` itself. Every call hops to the main thread and waits for the answer, so none may
//! run on it.

use std::{path::Path, process::Command, ptr::NonNull, sync::mpsc, time::Duration};

use block2::RcBlock;
use objc2::{
    MainThreadMarker, MainThreadOnly, class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool},
};
use objc2_foundation::{NSArray, NSDate, NSEdgeInsets, NSError, NSRect, NSSet, NSString, NSUUID};
use objc2_local_authentication::{LAContext, LAPolicy};
use objc2_web_kit::{
    WKContentRuleList, WKContentRuleListStore, WKUserContentController, WKUserScript,
    WKUserScriptInjectionTime, WKWebView, WKWebsiteDataRecord, WKWebsiteDataStore,
    WKWebsiteDataTypeCookies, WKWebsiteDataTypeDiskCache, WKWebsiteDataTypeIndexedDBDatabases,
    WKWebsiteDataTypeLocalStorage, WKWebsiteDataTypeMemoryCache,
    WKWebsiteDataTypeServiceWorkerRegistrations, WKWebsiteDataTypeSessionStorage,
    WKWebsiteDataTypeWebSQLDatabases,
};
use tauri::{AppHandle, Runtime, Webview, webview::WebviewBuilder};
use url::Url;
use uuid::Uuid;

use super::{Clearance, PageSnapshot, Track};
use crate::clear::{ClearPlan, DataKind, record_belongs_to};
use crate::header::SharedHeaderPolicy;
use crate::{ContentRuleList, Error, FailureReason, Rect, Result};

mod dialogs;
mod failures;
pub mod notify;
mod shell;

/// How long to wait for the main thread. It only has to answer between two events.
const MAIN_THREAD_WAIT: Duration = Duration::from_secs(3);
/// How long to wait for the data store to finish erasing a site.
const CLEAR_DATA_WAIT: Duration = Duration::from_secs(15);

/// A `WKWebView` reports no `Safari` token, which Google reads as an embedded browser and refuses
/// to sign in from. This is what Safari on macOS sends (it freezes the OS version in the string).
pub const USER_AGENT: Option<&str> = Some(
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.6 Safari/605.1.15",
);

/// The shell is transparent and answers clicks only where it drew something, so the page sits
/// under it at full size (see `shell.rs`).
pub const CLEARANCE: Clearance = Clearance::ClickThrough;

/// The shell draws over the live page, so no picture is taken.
pub const PRECAPTURE: bool = false;

/// Safari content rule lists block requests inside the web view.
pub const APPLIES_RULE_LISTS: bool = true;

/// Where the shell wants clicks, in its own CSS pixels.
pub fn set_regions(regions: Vec<Rect>) {
    shell::set_regions(regions);
}

/// The shell is above the page here, so the page needs no holes.
pub fn cut_holes<R: Runtime>(_page: &Webview<R>, _holes: &[Rect]) -> Result<()> {
    Ok(())
}

/// The shell draws over the live page here, so no picture of it is needed.
pub fn capture<R: Runtime>(_page: &Webview<R>, _holes: &[Rect]) -> Result<Vec<u8>> {
    Err(Error::DesktopUnsupported("page capture"))
}

/// Puts the page view at `bounds` (window coordinates, logical pixels).
pub fn place<R: Runtime>(_shell: &Webview<R>, page: &Webview<R>, bounds: Rect) -> Result<()> {
    Ok(page.set_bounds(tauri::Rect {
        position: tauri::LogicalPosition::new(bounds.x, bounds.y).into(),
        size: tauri::LogicalSize::new(bounds.width, bounds.height).into(),
    })?)
}

/// Selects the persistent store identifier for a session on macOS 14 and later.
pub fn configure_profile<R: Runtime>(
    builder: WebviewBuilder<R>,
    _profiles: &Path,
    store: Uuid,
) -> WebviewBuilder<R> {
    builder.profile_identifier(store.into_bytes())
}

/// Selects a file in Finder.
pub fn reveal_file(file: &Path) {
    let _ = Command::new("open").arg("-R").arg(file).spawn();
}

/// Hands a link to the user's browser. The URL is http or https and is passed as one argument.
pub fn open_in_browser(url: &Url) {
    let _ = Command::new("open").arg(url.as_str()).spawn();
}

/// Runs `work` on the main thread with the session's `WKWebView` and returns its result.
fn with_view<R, T>(
    webview: &Webview<R>,
    work: impl FnOnce(&WKWebView) -> T + Send + 'static,
) -> Result<T>
where
    R: Runtime,
    T: Send + 'static,
{
    let (sender, receiver) = mpsc::channel();
    webview.with_webview(move |platform| {
        // SAFETY: on macOS `inner()` is the session's `WKWebView`; it stays alive while this
        // closure runs on the main thread, and nothing keeps the reference past it.
        let view = unsafe { &*platform.inner().cast::<WKWebView>() };
        let _ = sender.send(work(view));
    })?;
    receiver
        .recv_timeout(MAIN_THREAD_WAIT)
        .map_err(|_| Error::PageTimeout)
}

pub fn snapshot<R: Runtime>(webview: &Webview<R>, track: &Track) -> Result<PageSnapshot> {
    let playing = track.playing();
    let painted = track.painted();
    with_view(webview, move |view| {
        // SAFETY: plain property reads on the main thread.
        unsafe {
            PageSnapshot {
                url: view
                    .URL()
                    .and_then(|url| url.absoluteString())
                    .map(|url| url.to_string()),
                title: view
                    .title()
                    .map(|title| title.to_string())
                    .filter(|title| !title.is_empty()),
                loading: view.isLoading(),
                progress: view.estimatedProgress(),
                can_go_back: view.canGoBack(),
                can_go_forward: view.canGoForward(),
                playing,
                painted,
            }
        }
    })
}

/// How far the web view's content is pushed in from its own frame, in points: `(left, top, right,
/// bottom)`. A web view under a full-size title bar lays its page out below it, so the page the
/// shell draws starts below the frame's top edge.
pub fn content_insets<R: Runtime>(webview: &Webview<R>) -> Result<(f64, f64, f64, f64)> {
    with_view(webview, |view| {
        // SAFETY: `safeAreaInsets` is a plain property of `NSView` (macOS 11 and later).
        let insets: NSEdgeInsets = unsafe { msg_send![view, safeAreaInsets] };
        (insets.left, insets.top, insets.right, insets.bottom)
    })
}

/// Whether the page's web view is where the keyboard is: the window's first responder is the web
/// view or something inside it. The shell's own web view is a sibling, so while it holds the
/// keyboard (a sheet is open) no page does.
pub fn has_keyboard<R: Runtime>(webview: &Webview<R>) -> bool {
    with_view(webview, |view| {
        // SAFETY: plain geometry and responder-chain reads on the main thread; every pointer is
        // checked for null before it is used and none is kept.
        unsafe {
            let window: *mut AnyObject = msg_send![view, window];
            if window.is_null() {
                return false;
            }
            let responder: *mut AnyObject = msg_send![window, firstResponder];
            if responder.is_null() {
                return false;
            }
            holds_responder((view as *const WKWebView).cast::<AnyObject>(), responder)
        }
    })
    .unwrap_or(false)
}

/// Whether `responder` is `view` or a view inside it. A window with no focused view is its own
/// first responder (closing the page that had the keyboard leaves it so), and a window does not
/// answer `isDescendantOf:`: sending it raises an exception that ends the app.
///
/// # Safety
///
/// `view` is a live `NSView` and `responder` a live object, both used on the main thread.
unsafe fn holds_responder(view: *const AnyObject, responder: *const AnyObject) -> bool {
    if std::ptr::eq(responder, view) {
        return true;
    }
    // SAFETY: the caller gives live objects; only a view is asked for its ancestors.
    unsafe {
        let is_view: Bool = msg_send![responder, isKindOfClass: class!(NSView)];
        if !is_view.as_bool() {
            return false;
        }
        let inside: Bool = msg_send![responder, isDescendantOf: view];
        inside.as_bool()
    }
}

/// The color the page view shows at a point of its viewport, in CSS pixels: a one-pixel snapshot
/// of what WebKit rendered, so images, video frames, gradients and text read as well as
/// backgrounds do. `None` when WebKit gives no image. Never on the main thread: the snapshot
/// finishes there.
pub fn sample_color<R: Runtime>(webview: &Webview<R>, x: f64, y: f64) -> Result<Option<String>> {
    let (sender, receiver) = mpsc::channel();
    with_view(webview, move |view| {
        // SAFETY: main thread; every object is a live WebKit or AppKit object, and the block only
        // sends a plain value.
        unsafe {
            let bounds: NSRect = msg_send![view, bounds];
            let zoom = view.pageZoom();
            let point =
                |css: f64, extent: f64| (css * zoom).floor().clamp(0.0, (extent - 1.0).max(0.0));
            let mut rect = bounds;
            rect.origin.x = point(x, bounds.size.width);
            rect.origin.y = point(y, bounds.size.height);
            rect.size.width = 1.0;
            rect.size.height = 1.0;
            let configuration: Retained<AnyObject> =
                msg_send![class!(WKSnapshotConfiguration), new];
            let _: () = msg_send![&*configuration, setRect: rect];
            let width: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithDouble: 1.0f64];
            let _: () = msg_send![&*configuration, setSnapshotWidth: &*width];
            let done = RcBlock::new(move |image: *mut AnyObject, _error: *mut AnyObject| {
                let _ = sender.send(pixel_hex(image));
            });
            let _: () = msg_send![
                view,
                takeSnapshotWithConfiguration: &*configuration,
                completionHandler: &*done
            ];
        }
    })?;
    receiver
        .recv_timeout(MAIN_THREAD_WAIT)
        .map_err(|_| Error::PageTimeout)
}

/// The page as WebKit draws its visible viewport now, as PNG bytes. The page is not covered by
/// the shell's sheets here, which draw in their own web view. Never on the main thread: the
/// snapshot finishes there.
pub fn capture_visible<R: Runtime>(webview: &Webview<R>) -> Result<Vec<u8>> {
    let (sender, receiver) = mpsc::channel();
    with_view(webview, move |view| {
        // SAFETY: main thread; every object is a live WebKit object, and the block only sends
        // owned bytes.
        unsafe {
            let configuration: Retained<AnyObject> =
                msg_send![class!(WKSnapshotConfiguration), new];
            let done = RcBlock::new(move |image: *mut AnyObject, _error: *mut AnyObject| {
                let _ = sender.send(png_bytes(image));
            });
            let _: () = msg_send![
                view,
                takeSnapshotWithConfiguration: &*configuration,
                completionHandler: &*done
            ];
        }
    })?;
    receiver
        .recv_timeout(MAIN_THREAD_WAIT)
        .map_err(|_| Error::PageTimeout)?
        .ok_or_else(|| Error::Native("the page snapshot has no pixels".into()))
}

/// The PNG bytes of an `NSImage`, or `None` when it has none.
///
/// # Safety
/// Main thread; `image` is null or a live `NSImage`.
unsafe fn png_bytes(image: *mut AnyObject) -> Option<Vec<u8>> {
    if image.is_null() {
        return None;
    }
    // SAFETY: each receiver is checked for null before it is messaged; the bytes are copied out
    // while the autoreleased data object is still alive on this thread.
    unsafe {
        let tiff: *mut AnyObject = msg_send![image, TIFFRepresentation];
        if tiff.is_null() {
            return None;
        }
        let rep: *mut AnyObject = msg_send![class!(NSBitmapImageRep), imageRepWithData: tiff];
        if rep.is_null() {
            return None;
        }
        // NSBitmapImageFileTypePNG is 4.
        let png: *mut AnyObject = msg_send![
            rep,
            representationUsingType: 4usize,
            properties: std::ptr::null_mut::<AnyObject>()
        ];
        if png.is_null() {
            return None;
        }
        let length: usize = msg_send![png, length];
        let bytes: *const u8 = msg_send![png, bytes];
        if bytes.is_null() {
            return None;
        }
        Some(std::slice::from_raw_parts(bytes, length).to_vec())
    }
}

/// The first pixel of an `NSImage` as `#rrggbb`, drawn over white so a see-through pixel reads as
/// it looks on a page.
///
/// # Safety
/// Main thread; `image` is null or a live `NSImage`.
unsafe fn pixel_hex(image: *mut AnyObject) -> Option<String> {
    if image.is_null() {
        return None;
    }
    let (mut red, mut green, mut blue, mut alpha) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    // SAFETY: each receiver is checked for null before it is messaged.
    unsafe {
        let tiff: *mut AnyObject = msg_send![image, TIFFRepresentation];
        if tiff.is_null() {
            return None;
        }
        let rep: *mut AnyObject = msg_send![class!(NSBitmapImageRep), imageRepWithData: tiff];
        if rep.is_null() {
            return None;
        }
        let color: *mut AnyObject = msg_send![rep, colorAtX: 0isize, y: 0isize];
        if color.is_null() {
            return None;
        }
        let space: *mut AnyObject = msg_send![class!(NSColorSpace), sRGBColorSpace];
        let srgb: *mut AnyObject = msg_send![color, colorUsingColorSpace: space];
        if srgb.is_null() {
            return None;
        }
        let _: () = msg_send![
            srgb,
            getRed: &mut red as *mut f64,
            green: &mut green as *mut f64,
            blue: &mut blue as *mut f64,
            alpha: &mut alpha as *mut f64
        ];
    }
    let channel =
        |value: f64| ((value * alpha + (1.0 - alpha)).clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(format!(
        "#{:02x}{:02x}{:02x}",
        channel(red),
        channel(green),
        channel(blue)
    ))
}

/// Prepares the shell's web view (see `shell.rs`); run it again after each page view is added.
pub fn prepare_shell<R: Runtime>(shell: &Webview<R>) -> Result<()> {
    with_view(shell, shell::prepare)
}

/// Whether VoiceOver may read the page (see `shell.rs`).
pub fn set_read_aloud<R: Runtime>(page: &Webview<R>, readable: bool) -> Result<()> {
    with_view(page, move |view| shell::set_read_aloud(view, readable))
}

/// Turns on the trackpad gestures a Mac browser has: a two-finger swipe goes back and forward
/// through the page's history, and pinching or double-tapping with two fingers zooms.
pub fn enable_gestures<R: Runtime>(webview: &Webview<R>) -> Result<()> {
    // SAFETY: plain property writes on the main thread.
    with_view(webview, |view| unsafe {
        view.setAllowsBackForwardNavigationGestures(true);
        view.setAllowsMagnification(true);
    })
}

/// Shows the page's `alert`, `confirm` and `prompt` (see `dialogs.rs`).
pub fn answer_dialogs<R: Runtime>(webview: &Webview<R>) -> Result<()> {
    with_view(webview, dialogs::answer)
}

/// Calls `failed` with the address of each navigation that ends before a page arrives; see
/// `failures.rs`.
pub fn watch_failures<R: Runtime>(
    webview: &Webview<R>,
    failed: impl Fn(String, FailureReason) + Send + 'static,
) -> Result<()> {
    with_view(webview, move |view| failures::watch(view, failed))
}

/// Suspends or resumes the media of every frame of the page, the iframes of a player included,
/// which a script of the page's own document cannot reach. WebKit counts the calls: each suspend
/// needs one resume, so the caller keeps them in pairs.
pub fn set_media_suspended<R: Runtime>(webview: &Webview<R>, suspended: bool) -> Result<()> {
    // SAFETY: a plain call on the main thread; no completion handler is needed.
    with_view(webview, move |view| unsafe {
        view.setAllMediaPlaybackSuspended_completionHandler(suspended, None);
    })
}

pub fn set_zoom<R: Runtime>(webview: &Webview<R>, zoom: f64) -> Result<()> {
    with_view(webview, move |view| unsafe {
        view.setPageZoom(zoom);
        // Setting it scrolls the page up by half a view, even to the value it has.
        if view.magnification() != 1.0 {
            view.setMagnification(1.0);
        }
    })
}

/// Swaps the document-start script `old` for `new` among the web view's user scripts, keeping the
/// others (Tauri adds its own beside ours). `old` empty means no script was installed yet. Says
/// whether the swap happened: false when `old` is not among the scripts, which the caller answers
/// by rebuilding the view.
pub fn replace_user_script<R: Runtime>(webview: &Webview<R>, old: &str, new: &str) -> Result<bool> {
    let (old, new) = (old.to_owned(), new.to_owned());
    with_view(webview, move |view| {
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        // SAFETY: user-script bookkeeping on the main thread; every script that is removed is
        // added again unless it is the one being replaced.
        unsafe {
            let controller = view.configuration().userContentController();
            let kept: Vec<Retained<WKUserScript>> = controller
                .userScripts()
                .iter()
                .filter(|script| script.source().to_string() != old)
                .collect();
            if !old.is_empty() && kept.len() == controller.userScripts().len() {
                return false;
            }
            controller.removeAllUserScripts();
            for script in &kept {
                controller.addUserScript(script);
            }
            if !new.is_empty() {
                let script = WKUserScript::initWithSource_injectionTime_forMainFrameOnly(
                    WKUserScript::alloc(mtm),
                    &NSString::from_str(&new),
                    WKUserScriptInjectionTime::AtDocumentStart,
                    true,
                );
                controller.addUserScript(&script);
            }
            true
        }
    })
}

pub fn go_back<R: Runtime>(webview: &Webview<R>) -> Result<()> {
    // SAFETY: a navigation request on the main thread; the returned navigation is not needed.
    with_view(webview, |view| unsafe {
        view.goBack();
    })
}

pub fn go_forward<R: Runtime>(webview: &Webview<R>) -> Result<()> {
    // SAFETY: as for `go_back`.
    with_view(webview, |view| unsafe {
        view.goForward();
    })
}

/// Replaces the content rule lists on the web view with `lists` (none turns blocking off).
///
/// Lists the system already holds attach as soon as WebKit answers the lookup; missing ones are
/// read from their file and compiled in the background, then attach without a reload. So the very
/// first page after an install or a list update is not blocked, and its next navigation is.
/// Lists nobody asked for any more are dropped from the system's store.
pub fn set_rule_lists<R: Runtime>(webview: &Webview<R>, lists: Vec<ContentRuleList>) -> Result<()> {
    with_view(webview, move |view| {
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        // SAFETY: WebKit calls on the main thread; the blocks run there too, and own what they use.
        unsafe {
            let controller = view.configuration().userContentController();
            controller.removeAllContentRuleLists();
            let Some(store) = WKContentRuleListStore::defaultStore(main) else {
                return;
            };
            let keep: Vec<String> = lists.iter().map(|list| list.id.clone()).collect();
            for list in lists {
                attach_or_compile(&store, &controller, list);
            }
            remove_stale(&store, keep);
        }
    })
}

/// # Safety
/// Main thread only.
unsafe fn attach_or_compile(
    store: &objc2::rc::Retained<WKContentRuleListStore>,
    controller: &objc2::rc::Retained<WKUserContentController>,
    list: ContentRuleList,
) {
    let identifier = NSString::from_str(&list.id);
    let lookup = {
        let store = store.clone();
        let controller = controller.clone();
        RcBlock::new(move |found: *mut WKContentRuleList, _error: *mut NSError| {
            // SAFETY: WebKit hands over a valid list or null, on the main queue.
            if let Some(found) = unsafe { found.as_ref() } {
                unsafe { controller.addContentRuleList(found) };
            } else {
                unsafe { compile(&store, &controller, &list) };
            }
        })
    };
    unsafe {
        store.lookUpContentRuleListForIdentifier_completionHandler(Some(&identifier), Some(&lookup))
    };
}

/// # Safety
/// Main thread only.
unsafe fn compile(
    store: &WKContentRuleListStore,
    controller: &objc2::rc::Retained<WKUserContentController>,
    list: &ContentRuleList,
) {
    let Ok(json) = std::fs::read_to_string(&list.path) else {
        return;
    };
    let controller = controller.clone();
    let done = RcBlock::new(
        move |compiled: *mut WKContentRuleList, _error: *mut NSError| {
            // SAFETY: WebKit hands over a valid list or null, on the main queue.
            if let Some(compiled) = unsafe { compiled.as_ref() } {
                unsafe { controller.addContentRuleList(compiled) };
            }
        },
    );
    unsafe {
        store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
            Some(&NSString::from_str(&list.id)),
            Some(&NSString::from_str(&json)),
            Some(&done),
        );
    }
}

/// # Safety
/// Main thread only.
unsafe fn remove_stale(store: &objc2::rc::Retained<WKContentRuleListStore>, keep: Vec<String>) {
    let inner = store.clone();
    let available = RcBlock::new(move |identifiers: *mut NSArray<NSString>| {
        // SAFETY: WebKit hands over a valid array or null, on the main queue.
        let Some(identifiers) = (unsafe { identifiers.as_ref() }) else {
            return;
        };
        for identifier in identifiers.iter() {
            if !crate::models::is_kept_in_store(&keep, &identifier.to_string()) {
                let removed = RcBlock::new(|_error: *mut NSError| {});
                unsafe {
                    inner.removeContentRuleListForIdentifier_completionHandler(
                        Some(&identifier),
                        Some(&removed),
                    );
                }
            }
        }
    });
    unsafe { store.getAvailableContentRuleListIdentifiers(Some(&available)) };
}

/// How long the person has to answer the system's prompt.
const AUTHENTICATION_WAIT: Duration = Duration::from_secs(180);

/// Asks the Mac's owner to prove they are present: Touch ID or Apple Watch, with the account
/// password as the system's own fallback. `Ok(false)` means they cancelled or failed; a Mac with
/// neither a password nor Touch ID set up is an error, so the check fails closed. Waits for the
/// person, so it must not run on the main thread.
pub fn authenticate<R: Runtime>(_app: &AppHandle<R>, reason: &str) -> Result<bool> {
    // SAFETY: plain calls into LocalAuthentication; the reply block owns its sender and runs once.
    unsafe {
        let context = LAContext::new();
        context
            .canEvaluatePolicy_error(LAPolicy::DeviceOwnerAuthentication)
            .map_err(|_| Error::OwnerCheckUnavailable)?;
        let (sender, receiver) = mpsc::channel();
        let reply = RcBlock::new(move |passed: Bool, _error: *mut NSError| {
            let _ = sender.send(passed.as_bool());
        });
        context.evaluatePolicy_localizedReason_reply(
            LAPolicy::DeviceOwnerAuthentication,
            &NSString::from_str(reason),
            &reply,
        );
        receiver
            .recv_timeout(AUTHENTICATION_WAIT)
            .map_err(|_| Error::PageTimeout)
    }
}

/// The WebKit data types that the chosen kinds of data cover.
fn data_types(kinds: &[DataKind]) -> Retained<NSSet<NSString>> {
    let mut names: Vec<&NSString> = Vec::new();
    // SAFETY: WebKit's data-type constants are process-wide and never change.
    unsafe {
        for kind in kinds {
            match kind {
                DataKind::Cache => {
                    names.extend([WKWebsiteDataTypeDiskCache, WKWebsiteDataTypeMemoryCache]);
                }
                DataKind::Cookies => names.push(WKWebsiteDataTypeCookies),
                DataKind::Storage => names.extend([
                    WKWebsiteDataTypeLocalStorage,
                    WKWebsiteDataTypeSessionStorage,
                    WKWebsiteDataTypeIndexedDBDatabases,
                    WKWebsiteDataTypeWebSQLDatabases,
                    WKWebsiteDataTypeServiceWorkerRegistrations,
                ]),
            }
        }
    }
    NSSet::from_slice(&names)
}

/// WebKit offers no hook that changes a request's headers before it is sent, so the header is not
/// added on macOS. See `docs/wiki/platform-support.md`.
pub fn attach_request_headers<R: Runtime>(
    _webview: &Webview<R>,
    _policy: SharedHeaderPolicy,
) -> Result<()> {
    Ok(())
}

/// Erases the planned kinds of website data from the data store the session's web view uses,
/// which is the session's profile only. For one site that is its records; for all sites it is
/// everything changed since the planned time, or everything when there is no time.
pub fn clear_browsing<R: Runtime>(webview: &Webview<R>, plan: &ClearPlan) -> Result<()> {
    let (done, finished) = mpsc::channel();
    let plan = plan.clone();
    with_view(webview, move |view| {
        // Without the main thread WebKit must not be touched; the dropped sender reports it.
        if MainThreadMarker::new().is_none() {
            return;
        }
        // SAFETY: WebKit calls on the main thread; the blocks run there too and own what they use.
        unsafe {
            let store = view.configuration().websiteDataStore();
            let types = data_types(&plan.kinds);
            match plan.site {
                None => {
                    let since = match plan.since {
                        Some(secs) => NSDate::dateWithTimeIntervalSince1970(secs as f64),
                        None => NSDate::distantPast(),
                    };
                    let finish = RcBlock::new(move || {
                        let _ = done.send(());
                    });
                    store
                        .removeDataOfTypes_modifiedSince_completionHandler(&types, &since, &finish);
                }
                Some(site) => {
                    let removing_store = store.clone();
                    let removing_types = types.clone();
                    let fetched =
                        RcBlock::new(move |records: NonNull<NSArray<WKWebsiteDataRecord>>| {
                            let matching: Vec<Retained<WKWebsiteDataRecord>> = records
                                .as_ref()
                                .iter()
                                .filter(|record| {
                                    record_belongs_to(&record.displayName().to_string(), &site)
                                })
                                .collect();
                            if matching.is_empty() {
                                let _ = done.send(());
                                return;
                            }
                            let finished = done.clone();
                            removing_store.removeDataOfTypes_forDataRecords_completionHandler(
                                &removing_types,
                                &NSArray::from_retained_slice(&matching),
                                &RcBlock::new(move || {
                                    let _ = finished.send(());
                                }),
                            );
                        });
                    store.fetchDataRecordsOfTypes_completionHandler(&types, &fetched);
                }
            }
        }
    })?;
    finished
        .recv_timeout(CLEAR_DATA_WAIT)
        .map_err(|_| Error::PageTimeout)
}

/// Erases profile `profile`'s whole data store. WebKit refuses while a web view of it is alive.
pub fn remove_profile<R: Runtime>(
    app: &AppHandle<R>,
    _profiles: &Path,
    profile: Uuid,
) -> Result<()> {
    let (done, finished) = mpsc::channel();
    app.run_on_main_thread(move || {
        let Some(main) = MainThreadMarker::new() else {
            let _ = done.send(false);
            return;
        };
        let identifier = NSUUID::from_bytes(profile.into_bytes());
        let removed = RcBlock::new(move |error: *mut NSError| {
            let _ = done.send(error.is_null());
        });
        // SAFETY: a WebKit call on the main thread; the block owns its sender and runs once.
        unsafe {
            WKWebsiteDataStore::removeDataStoreForIdentifier_completionHandler(
                &identifier,
                &removed,
                main,
            );
        }
    })?;
    match finished.recv_timeout(CLEAR_DATA_WAIT) {
        Ok(true) => Ok(()),
        Ok(false) => Err(Error::ProfileInUse),
        Err(_) => Err(Error::PageTimeout),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_responder_that_is_not_a_view_is_in_no_page() {
        // SAFETY: plain objects made and released on this thread; neither is in a window.
        unsafe {
            let page: Retained<AnyObject> = msg_send![class!(NSObject), new];
            let window: Retained<AnyObject> = msg_send![class!(NSResponder), new];
            assert!(!holds_responder(&*page, &*window));
            assert!(holds_responder(&*page, &*page));
        }
    }

    #[test]
    fn a_data_record_belongs_to_its_site_and_its_subdomains() {
        assert!(record_belongs_to("example.com", "example.com"));
        assert!(record_belongs_to(".example.com", "example.com"));
        assert!(record_belongs_to("www.Example.com", "example.com"));
        assert!(!record_belongs_to("badexample.com", "example.com"));
        assert!(!record_belongs_to("example.com.evil.org", "example.com"));
    }
}
