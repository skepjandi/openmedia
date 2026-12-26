//! Windows: WebView2 through its COM interface, for what Tauri's webview API does not expose. The
//! calls run on the main thread and are waited for, so none may run on it.

use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, PoisonError, mpsc},
    time::Duration,
};

use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Runtime, Webview};
use url::Url;
use webview2_com::{
    AcceleratorKeyPressedEventHandler, CapturePreviewCompletedHandler,
    ClearBrowsingDataCompletedHandler,
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_BROWSING_DATA_KINDS, COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_DOM_STORAGE,
        COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE, COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES,
        COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE, COREWEBVIEW2_BROWSING_DATA_KINDS_INDEXED_DB,
        COREWEBVIEW2_BROWSING_DATA_KINDS_SERVICE_WORKERS, COREWEBVIEW2_BROWSING_DATA_KINDS_WEB_SQL,
        COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG, COREWEBVIEW2_KEY_EVENT_KIND,
        COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, ICoreWebView2, ICoreWebView2_13,
        ICoreWebView2AcceleratorKeyPressedEventArgs, ICoreWebView2Profile2,
        ICoreWebView2WebResourceRequestedEventArgs,
    },
    WebResourceRequestedEventHandler, take_pwstr,
};
use windows::{
    Security::Credentials::UI::{
        UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
    },
    Win32::{
        Foundation::{HGLOBAL, HWND, RECT},
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CombineRgn, CreateCompatibleBitmap,
            CreateCompatibleDC, CreateRectRgn, CreateRoundRectRgn, DIB_RGB_COLORS, DeleteDC,
            DeleteObject, GetDC, GetDIBits, HRGN, RDW_ALLCHILDREN, RDW_INVALIDATE, RDW_UPDATENOW,
            RGN_DIFF, RedrawWindow, ReleaseDC, SelectObject, SetWindowRgn,
        },
        Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow},
        System::{
            Com::{
                IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET,
                StructuredStorage::CreateStreamOnHGlobal,
            },
            WinRT::IUserConsentVerifierInterop,
        },
        UI::{
            Input::KeyboardAndMouse::{
                GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_RMENU, VK_SHIFT,
            },
            WindowsAndMessaging::{GetClientRect, GetParent},
        },
    },
    core::{BOOL, HSTRING, Interface, PWSTR},
};
use windows_future::IAsyncOperation;

use super::Clearance;
use crate::header::{SharedHeaderPolicy, header_for};
use crate::{
    Error, Rect, Result,
    clear::{ClearPlan, DataKind},
    desktop::{
        MAIN_WINDOW, layout,
        page_keys::{self, KeyPress, SharedPageKeys},
    },
};

/// How long to wait for the main thread. It only has to answer between two events.
const MAIN_THREAD_WAIT: Duration = Duration::from_secs(3);
/// How long a clear may take: WebView2 deletes the data before it reports back.
const CLEAR_DATA_WAIT: Duration = Duration::from_secs(15);

fn native(error: windows::core::Error) -> Error {
    Error::Native(error.to_string())
}

/// Runs `work` on the main thread with the page's `ICoreWebView2` and returns its result.
fn with_core<R, T>(
    webview: &Webview<R>,
    work: impl FnOnce(&ICoreWebView2) -> windows::core::Result<T> + Send + 'static,
) -> Result<T>
where
    R: Runtime,
    T: Send + 'static,
{
    let (sender, receiver) = mpsc::channel();
    webview.with_webview(move |platform| {
        // SAFETY: the controller is alive for the duration of this main-thread call. The error is
        // turned into text here because it is not `Send`.
        let outcome = unsafe { platform.controller().CoreWebView2() }
            .and_then(|core| work(&core))
            .map_err(|error| error.to_string());
        let _ = sender.send(outcome);
    })?;
    receiver
        .recv_timeout(MAIN_THREAD_WAIT)
        .map_err(|_| Error::PageTimeout)?
        .map_err(Error::Native)
}

/// Runs the app's shortcuts while the page has the keyboard: WebView2 reports each key that could be
/// one before the page or its own browser keys (find, print) get it. It only dispatches to the main
/// thread and does not wait there.
pub fn watch_keys<R: Runtime>(webview: &Webview<R>, keys: SharedPageKeys) -> Result<()> {
    webview.with_webview(move |platform| {
        let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                run_shortcut(&args, &keys)?;
            }
            Ok(())
        }));
        let mut token = 0;
        // SAFETY: the controller is alive for the duration of this main-thread call.
        let _ = unsafe {
            platform
                .controller()
                .add_AcceleratorKeyPressed(&handler, &mut token)
        };
    })?;
    Ok(())
}

/// Takes the key from the page when it is one of the app's shortcuts.
fn run_shortcut(
    args: &ICoreWebView2AcceleratorKeyPressedEventArgs,
    keys: &SharedPageKeys,
) -> windows::core::Result<()> {
    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
    let mut key = 0;
    // SAFETY: `args` is alive for the duration of its event, and both pointers are to locals.
    unsafe {
        args.KeyEventKind(&mut kind)?;
        args.VirtualKey(&mut key)?;
    }
    let pressed = kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
        || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN;
    let (ctrl, alt) = (held(VK_CONTROL), held(VK_MENU));
    // AltGr arrives as Ctrl with the right Alt key, and types a character on many keyboards.
    let types_a_character = ctrl && held(VK_RMENU);
    if !pressed || types_a_character {
        return Ok(());
    }
    let press = KeyPress {
        ctrl,
        alt,
        shift: held(VK_SHIFT),
        key,
    };
    if page_keys::run(keys, press) {
        // SAFETY: as above.
        unsafe { args.SetHandled(true)? };
    }
    Ok(())
}

fn held(key: VIRTUAL_KEY) -> bool {
    // SAFETY: reads this thread's keyboard state; it takes no pointers. The sign bit is "down".
    unsafe { GetKeyState(i32::from(key.0)) < 0 }
}

/// Adds the header the policy names to each request the page makes. It only dispatches to the main
/// thread and does not wait there, so a popup built on the main thread can call it too.
pub fn attach_request_headers<R: Runtime>(
    webview: &Webview<R>,
    policy: SharedHeaderPolicy,
) -> Result<()> {
    webview.with_webview(move |platform| {
        // SAFETY: the controller is alive for the duration of this main-thread call.
        if let Ok(core) = unsafe { platform.controller().CoreWebView2() } {
            let _ = add_request_headers(&core, policy);
        }
    })?;
    Ok(())
}

/// Registers the handler that adds the header to every request, whatever its resource type.
fn add_request_headers(
    core: &ICoreWebView2,
    policy: SharedHeaderPolicy,
) -> windows::core::Result<()> {
    let handler = WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
        if let (Some(sender), Some(args)) = (sender, args) {
            let _ = add_request_header(&policy, &sender, &args);
        }
        Ok(())
    }));
    let mut token = 0;
    unsafe {
        core.add_WebResourceRequested(&handler, &mut token)?;
        core.AddWebResourceRequestedFilter(
            &HSTRING::from("*"),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        )?;
    }
    Ok(())
}

/// Sets the header for one request. The page is the view's document address: WebView2 reports it
/// as `Source`, which during a main-frame navigation is still the page being left.
fn add_request_header(
    policy: &SharedHeaderPolicy,
    sender: &ICoreWebView2,
    args: &ICoreWebView2WebResourceRequestedEventArgs,
) -> windows::core::Result<()> {
    unsafe {
        let request = args.Request()?;
        let mut uri = PWSTR::null();
        request.Uri(&mut uri)?;
        let request_text = take_pwstr(uri);
        let mut source = PWSTR::null();
        sender.Source(&mut source)?;
        let page_text = take_pwstr(source);
        let (Ok(request_url), Ok(page)) = (Url::parse(&request_text), Url::parse(&page_text))
        else {
            return Ok(());
        };
        if let Some((name, value)) = header_for(policy, &page, &request_url) {
            request
                .Headers()?
                .SetHeader(&HSTRING::from(name), &HSTRING::from(value))?;
        }
    }
    Ok(())
}

/// Clears `plan` from the profile behind the webview. WebView2 clears per profile, not per site,
/// so a plan for one site is refused; `ClearCapabilities` already says so.
pub fn clear_browsing<R: Runtime>(webview: &Webview<R>, plan: &ClearPlan) -> Result<()> {
    if plan.site.is_some() {
        return Err(Error::ClearUnsupported("clearing one site"));
    }
    let kinds = browsing_data_kinds(&plan.kinds);
    let since = plan.since;
    let (sender, receiver) = mpsc::channel();
    webview.with_webview(move |platform| {
        let failed = sender.clone();
        // SAFETY: the controller is alive for the duration of this main-thread call; the handler
        // runs later on the same thread and owns what it needs.
        let started = unsafe {
            platform.controller().CoreWebView2().and_then(|core| {
                let profile = core
                    .cast::<ICoreWebView2_13>()?
                    .Profile()?
                    .cast::<ICoreWebView2Profile2>()?;
                let handler = ClearBrowsingDataCompletedHandler::create(Box::new(move |result| {
                    let _ = sender.send(result.map_err(|error| error.to_string()));
                    Ok(())
                }));
                match since {
                    Some(since) => profile.ClearBrowsingDataInTimeRange(
                        kinds,
                        seconds(since),
                        f64::from(u32::MAX),
                        &handler,
                    ),
                    None => profile.ClearBrowsingData(kinds, &handler),
                }
            })
        };
        if let Err(error) = started {
            let _ = failed.send(Err(error.to_string()));
        }
    })?;
    receiver
        .recv_timeout(CLEAR_DATA_WAIT)
        .map_err(|_| Error::PageTimeout)?
        .map_err(Error::Native)
}

/// The WebView2 data kinds behind the kinds the user picked.
fn browsing_data_kinds(kinds: &[DataKind]) -> COREWEBVIEW2_BROWSING_DATA_KINDS {
    kinds
        .iter()
        .fold(COREWEBVIEW2_BROWSING_DATA_KINDS(0), |all, kind| {
            all | match kind {
                DataKind::Cache => COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE,
                DataKind::Cookies => COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES,
                DataKind::Storage => {
                    COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_DOM_STORAGE
                        | COREWEBVIEW2_BROWSING_DATA_KINDS_INDEXED_DB
                        | COREWEBVIEW2_BROWSING_DATA_KINDS_WEB_SQL
                        | COREWEBVIEW2_BROWSING_DATA_KINDS_SERVICE_WORKERS
                        | COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE
                }
            }
        })
}

/// WebView2 takes a time range in seconds since the epoch.
fn seconds(since: u64) -> f64 {
    since as f64
}

/// Whether the page's history has an entry before and after the one showing.
pub fn history<R: Runtime>(webview: &Webview<R>) -> Result<(bool, bool)> {
    with_core(webview, |core| {
        let (mut back, mut forward) = (BOOL::default(), BOOL::default());
        // SAFETY: plain reads into two locals, on the main thread.
        unsafe {
            core.CanGoBack(&mut back)?;
            core.CanGoForward(&mut forward)?;
        }
        Ok((back.as_bool(), forward.as_bool()))
    })
}

pub fn go_back<R: Runtime>(webview: &Webview<R>) -> Result<()> {
    // SAFETY: a navigation request on the main thread.
    with_core(webview, |core| unsafe { core.GoBack() })
}

pub fn go_forward<R: Runtime>(webview: &Webview<R>) -> Result<()> {
    // SAFETY: as for `go_back`.
    with_core(webview, |core| unsafe { core.GoForward() })
}

/// Windows child web views are windows of their own: one created after the shell is above it, so
/// nothing needs raising.
pub fn prepare_shell<R: Runtime>(_shell: &Webview<R>) -> Result<()> {
    Ok(())
}

/// The page sits above the shell at full size with a hole where each control is.
pub const CLEARANCE: Clearance = Clearance::Cut;

/// A picture of the page is taken when a control is pressed, so the overlay it opens finds one
/// ready: taking it then, `PrintWindow` and the JPEG, took long enough for the overlay's dimming
/// to show as a gray disc through the control's hole, or for the control to blink out.
pub const PRECAPTURE: bool = true;

/// A region taller and wider than any window, the start of every page's shape.
const WHOLE: i32 = 1 << 15;

/// What was last applied to each page view, by label.
type Given<T> = LazyLock<Mutex<HashMap<String, T>>>;

/// The holes (page coordinates, logical pixels) and display scale each page view was last given.
/// Giving a window the shape or size it already has still makes it repaint, and the shell sends
/// its controls' places many times a second while the floating button is dragged.
static SHAPES: Given<(Vec<Rect>, f64)> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// The bounds (window coordinates, logical pixels) and display scale each page view last took.
static PLACES: Given<(Rect, f64)> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Whether `now` is what was last applied to `label`.
fn is_current<T: PartialEq>(cache: &Mutex<HashMap<String, T>>, label: &str, now: &T) -> bool {
    cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(label)
        == Some(now)
}

/// Records that `now` was applied to `label`. Only after the system accepted it: a call that
/// failed must be tried again.
fn remember<T>(cache: &Mutex<HashMap<String, T>>, label: &str, now: T) {
    cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(label.to_owned(), now);
}

/// Cuts `holes` (the page's own coordinates, logical pixels) out of the page view, so the shell
/// below shows and takes the clicks there. The system keeps the region it is given. No holes gives
/// the page its whole window back. It does not wait for the main thread, and does nothing when the
/// page already has these holes.
pub fn cut_holes<R: Runtime>(page: &Webview<R>, holes: &[Rect]) -> Result<()> {
    let scale = page.window().scale_factor()?;
    let now = (holes.to_vec(), scale);
    if is_current(&SHAPES, page.label(), &now) {
        return Ok(());
    }
    let label = page.label().to_owned();
    let shapes: Vec<(Rect, f64)> = holes
        .iter()
        .map(|hole| (*hole, layout::corner_radius(hole)))
        .collect();
    let origin = page.position()?;
    let exposed: Vec<[i32; 4]> = holes
        .iter()
        .map(|hole| layout::window_pixels(*hole, (origin.x, origin.y), scale))
        .collect();
    Ok(page.with_webview(move |platform| {
        let mut container = HWND::default();
        // SAFETY: the controller is alive for the duration of this main-thread call, and the
        // container window it reports is the page's own. A region the system did not take is
        // still ours, so it is deleted.
        unsafe {
            if platform.controller().ParentWindow(&mut container).is_err() {
                return;
            }
            let region = holed(&shapes, scale);
            if SetWindowRgn(container, region, true) == 0 {
                if let Some(region) = region {
                    let _ = DeleteObject(region.into());
                }
                return;
            }
            // What the new shape exposes of the page, and of what lies under it, is drawn again.
            let _ = RedrawWindow(
                Some(container),
                None,
                None,
                RDW_INVALIDATE | RDW_ALLCHILDREN,
            );
            // The shell under each hole is what the page covered until now; it is drawn again,
            // or WebView2 composes the stale part of it.
            if let Ok(window) = GetParent(container) {
                for [left, top, right, bottom] in exposed {
                    let rect = RECT {
                        left,
                        top,
                        right,
                        bottom,
                    };
                    let _ = RedrawWindow(
                        Some(window),
                        Some(std::ptr::from_ref(&rect)),
                        None,
                        RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW,
                    );
                }
            }
        }
        remember(&SHAPES, &label, now);
    })?)
}

/// The window shape with every hole cut out; `None` when there is none to cut.
///
/// # Safety
/// Plain GDI calls on regions made here; the caller hands the result to `SetWindowRgn`.
unsafe fn holed(holes: &[(Rect, f64)], scale: f64) -> Option<HRGN> {
    if holes.is_empty() {
        return None;
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a window is far smaller than i32"
    )]
    let device = |logical: f64| (logical * scale).round() as i32;
    // SAFETY: each region is deleted after it has been combined, and `whole` is returned for the
    // system to own.
    unsafe {
        let whole = CreateRectRgn(0, 0, WHOLE, WHOLE);
        for (hole, radius) in holes {
            let (left, top) = (device(hole.x), device(hole.y));
            let corner = device(radius * 2.0);
            let cut = CreateRoundRectRgn(
                left,
                top,
                left + device(hole.width),
                top + device(hole.height),
                corner,
                corner,
            );
            CombineRgn(Some(whole), Some(whole), Some(cut), RGN_DIFF);
            let _ = DeleteObject(cut.into());
        }
        Some(whole)
    }
}

/// How long to wait for the web view to hand over a picture.
const CAPTURE_WAIT: Duration = Duration::from_secs(2);

/// `PrintWindow` flag: draw what the system composes, not only what the window paints itself.
const PW_RENDERFULLCONTENT: u32 = 2;
/// Quality of the picture of a hidden page; it sits under the dimming.
const JPEG_QUALITY: u8 = 80;

/// A JPEG of what the page shows now. Waits for the main thread, so it must not run on it; a page
/// that is hidden has nothing to give.
///
/// The window is printed (tens of milliseconds). `CapturePreview` took about 1.5 s on a Windows 11
/// PC, and the fan's dimming showed through the floating button's hole over the still-visible page
/// meanwhile, so it only answers where printing fails.
///
/// `holes` are where the page has holes (its own logical pixels): printing shows the shell through
/// them, so they are painted over with the colour round them.
pub fn capture<R: Runtime>(page: &Webview<R>, holes: &[Rect]) -> Result<Vec<u8>> {
    capture_printed(page, holes).or_else(|_| capture_preview(page))
}

fn capture_printed<R: Runtime>(page: &Webview<R>, holes: &[Rect]) -> Result<Vec<u8>> {
    let scale = page.window().scale_factor()?;
    let shapes: Vec<(Rect, f64)> = holes
        .iter()
        .map(|hole| (*hole, layout::corner_radius(hole)))
        .collect();
    let (sender, receiver) = mpsc::channel();
    page.with_webview(move |platform| {
        let mut container = HWND::default();
        // SAFETY: the controller is alive for the duration of this main-thread call, and the
        // container window it reports is the page's own.
        let picture = unsafe {
            platform
                .controller()
                .ParentWindow(&mut container)
                .map_err(|error| error.to_string())
                .and_then(|()| print_window(container, &shapes, scale))
        };
        let _ = sender.send(picture);
    })?;
    receiver
        .recv_timeout(CAPTURE_WAIT)
        .map_err(|_| Error::PageTimeout)?
        .map_err(Error::Native)
}

/// A JPEG of `window` as the system composes it, content of other processes' surfaces included.
///
/// # Safety
/// `window` is a live window of this process.
unsafe fn print_window(
    window: HWND,
    holes: &[(Rect, f64)],
    scale: f64,
) -> std::result::Result<Vec<u8>, String> {
    let mut rect = RECT::default();
    // SAFETY: `rect` is a local the call fills.
    unsafe { GetClientRect(window, &mut rect) }.map_err(|error| error.to_string())?;
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    let (columns, rows) = (
        u32::try_from(width).map_err(|error| error.to_string())?,
        u32::try_from(height).map_err(|error| error.to_string())?,
    );
    if columns == 0 || rows == 0 {
        return Err("the page has no size".into());
    }
    let mut pixels = vec![0_u8; columns as usize * rows as usize * 4];
    // SAFETY: every object made here is released before returning, and `pixels` holds the
    // `width * height * 4` bytes `GetDIBits` writes for a top-down 32-bit bitmap.
    let printed = unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let copied = if screen.is_invalid() || memory.is_invalid() || bitmap.is_invalid() {
            false
        } else {
            let previous = SelectObject(memory, bitmap.into());
            let printed =
                PrintWindow(window, memory, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool();
            // `GetDIBits` refuses a bitmap that is selected into a device context.
            SelectObject(memory, previous);
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let rows_copied = GetDIBits(
                memory,
                bitmap,
                0,
                rows,
                Some(pixels.as_mut_ptr().cast()),
                &mut info,
                DIB_RGB_COLORS,
            );
            printed && rows_copied != 0
        };
        if !bitmap.is_invalid() {
            let _ = DeleteObject(bitmap.into());
        }
        if !memory.is_invalid() {
            let _ = DeleteDC(memory);
        }
        if !screen.is_invalid() {
            ReleaseDC(None, screen);
        }
        copied
    };
    if !printed {
        return Err("the page could not be printed".into());
    }
    if layout::is_blank(&pixels) {
        return Err("the page printed as a blank picture".into());
    }
    layout::fill_holes(&mut pixels, columns as usize, rows as usize, holes, scale);
    let (pixels, _) = pixels.as_chunks::<4>();
    let rgb: Vec<u8> = pixels
        .iter()
        .flat_map(|[blue, green, red, _]| [*red, *green, *blue])
        .collect();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode(&rgb, columns, rows, image::ExtendedColorType::Rgb8)
        .map_err(|error| error.to_string())?;
    Ok(jpeg)
}

/// A JPEG from the web view's own `CapturePreview`; slow, but the web view's own word for what it
/// shows.
fn capture_preview<R: Runtime>(page: &Webview<R>) -> Result<Vec<u8>> {
    let (sender, receiver) = mpsc::channel();
    page.with_webview(move |platform| {
        let failed = sender.clone();
        // SAFETY: the controller is alive for the duration of this main-thread call; the handler
        // runs later on the same thread and owns what it needs.
        let started = unsafe {
            platform.controller().CoreWebView2().and_then(|core| {
                let stream = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
                let done = stream.clone();
                let handler = CapturePreviewCompletedHandler::create(Box::new(move |result| {
                    let picture = result
                        .and_then(|()| read_stream(&done))
                        .map_err(|error| error.to_string());
                    let _ = sender.send(picture);
                    Ok(())
                }));
                core.CapturePreview(
                    COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG,
                    &stream,
                    &handler,
                )
            })
        };
        if let Err(error) = started {
            let _ = failed.send(Err(error.to_string()));
        }
    })?;
    receiver
        .recv_timeout(CAPTURE_WAIT)
        .map_err(|_| Error::PageTimeout)?
        .map_err(Error::Native)
}

/// Everything in `stream`, from its start.
fn read_stream(stream: &IStream) -> windows::core::Result<Vec<u8>> {
    let mut info = STATSTG::default();
    // SAFETY: plain reads from a stream this call owns, into locals and a buffer of the size the
    // stream reported.
    unsafe {
        stream.Stat(&mut info, STATFLAG_NONAME)?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let size = u32::try_from(info.cbSize).map_err(|_| {
            windows::core::Error::from_hresult(windows::Win32::Foundation::E_OUTOFMEMORY)
        })?;
        let mut bytes = vec![0_u8; size as usize];
        let mut read = 0_u32;
        stream
            .Read(bytes.as_mut_ptr().cast(), size, Some(&mut read))
            .ok()?;
        bytes.truncate(read as usize);
        Ok(bytes)
    }
}

/// The page's visible viewport now, as PNG bytes.
pub fn capture_visible<R: Runtime>(page: &Webview<R>) -> Result<Vec<u8>> {
    capture(page, &[]).and_then(|jpeg| crate::capture::png_from_jpeg(&jpeg))
}

/// Puts the page view at `bounds` (window coordinates, logical pixels).
pub fn place<R: Runtime>(_shell: &Webview<R>, page: &Webview<R>, bounds: Rect) -> Result<()> {
    let now = (bounds, page.window().scale_factor()?);
    if is_current(&PLACES, page.label(), &now) {
        return Ok(());
    }
    page.set_bounds(tauri::Rect {
        position: LogicalPosition::new(bounds.x, bounds.y).into(),
        size: LogicalSize::new(bounds.width, bounds.height).into(),
    })?;
    remember(&PLACES, page.label(), now);
    Ok(())
}

/// Asks the PC's owner to prove they are present, with Windows Hello (face, fingerprint or PIN).
/// `Ok(false)` means they cancelled or failed; a PC with no Hello set up is an error, so the check
/// fails closed. Waits for the person, so it must not run on the main thread.
pub fn authenticate<R: Runtime>(app: &AppHandle<R>, reason: &str) -> Result<bool> {
    let availability = UserConsentVerifier::CheckAvailabilityAsync()
        .and_then(|asked| asked.join())
        .map_err(native)?;
    if availability != UserConsentVerifierAvailability::Available {
        return Err(Error::OwnerCheckUnavailable);
    }
    let window = app
        .get_window(MAIN_WINDOW)
        .ok_or(Error::MainWindowMissing)?
        .hwnd()?;
    let message = HSTRING::from(reason);
    let answer = windows::core::factory::<UserConsentVerifier, IUserConsentVerifierInterop>()
        .and_then(|interop| {
            // SAFETY: `window` is the live main window and `message` outlives the call.
            unsafe {
                interop.RequestVerificationForWindowAsync::<IAsyncOperation<
                    UserConsentVerificationResult,
                >>(window, &message)
            }
        })
        .and_then(|asked| asked.join())
        .map_err(native)?;
    Ok(answer == UserConsentVerificationResult::Verified)
}
