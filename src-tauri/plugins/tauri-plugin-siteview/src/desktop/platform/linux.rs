//! Linux: WebKitGTK through its GTK widget, for what Tauri's webview API does not expose.
//!
//! Tauri puts every web view of a window into one `GtkFixed`, the shell among them, so nothing
//! keeps the shell above the pages. The shell is therefore moved out: that `GtkFixed` becomes the
//! main child of a `GtkOverlay` and keeps the page views, each at the rectangle the shell asked for,
//! and the shell becomes the overlay above it, shaped to its controls (`shape_shell`): where the
//! shell has no shape the page shows and takes the clicks. The page keeps its full size,
//! so a control moving over it never reflows it. (A shell transparent over its whole area does not
//! work: WebKit repaints only what changed, and a window beside it painting over the rest erases
//! what it left. Inside a shape that is only the control, every frame covers it.) Everything else
//! about the page (loading, scripts, popups, downloads, profiles) is still Tauri's.
//!
//! The calls run on the main thread and are waited for, so none may run on it.

use std::{
    cell::{Cell, RefCell},
    io,
    process::{Command, ExitStatus},
    sync::{Mutex, PoisonError, mpsc},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use gtk::prelude::*;
use tauri::{AppHandle, Runtime, Webview};
use url::Url;
use webkit2gtk::{
    URIRequestExt, WebViewExt, WebsiteData, WebsiteDataManager, WebsiteDataManagerExt,
    WebsiteDataManagerExtManual, WebsiteDataTypes, gio::Cancellable, glib::TimeSpan,
};

use super::Clearance;
use crate::header::{SharedHeaderPolicy, header_for};
use crate::{
    Error, Rect, Result,
    clear::{ClearPlan, DataKind, record_belongs_to},
    desktop::{
        layout,
        page_keys::{self, KeyPress, SharedPageKeys},
    },
};

/// How long to wait for the main thread. It only has to answer between two events.
const MAIN_THREAD_WAIT: Duration = Duration::from_secs(3);
/// How long a clear may take: WebKitGTK does the disk work before it reports back.
const CLEAR_DATA_WAIT: Duration = Duration::from_secs(15);

/// Runs `work` on the main thread with the session's WebKitGTK widget and returns its result.
fn with_view<R, T>(
    webview: &Webview<R>,
    work: impl FnOnce(&webkit2gtk::WebView) -> T + Send + 'static,
) -> Result<T>
where
    R: Runtime,
    T: Send + 'static,
{
    let (sender, receiver) = mpsc::channel();
    webview.with_webview(move |platform| {
        let _ = sender.send(work(&platform.inner()));
    })?;
    receiver
        .recv_timeout(MAIN_THREAD_WAIT)
        .map_err(|_| Error::PageTimeout)
}

/// Whether the page's history has an entry before and after the one showing.
pub fn history<R: Runtime>(webview: &Webview<R>) -> Result<(bool, bool)> {
    with_view(webview, |view| (view.can_go_back(), view.can_go_forward()))
}

/// WebKitGTK's native estimate of the current main-frame load.
pub fn estimated_progress<R: Runtime>(webview: &Webview<R>) -> Result<f64> {
    with_view(webview, |view| view.estimated_load_progress())
}

/// Runs the app's shortcuts while the page has the keyboard, before the page gets the key. It only
/// dispatches to the main thread and does not wait there.
pub fn watch_keys<R: Runtime>(webview: &Webview<R>, keys: SharedPageKeys) -> Result<()> {
    webview.with_webview(move |platform| {
        platform.inner().connect_key_press_event(move |_, event| {
            if key_press(event).is_some_and(|press| page_keys::run(&keys, press)) {
                gtk::glib::Propagation::Stop
            } else {
                gtk::glib::Propagation::Proceed
            }
        });
    })?;
    Ok(())
}

/// The key of `event` with its modifiers. None for a key no shortcut can name, and while AltGr is
/// held, which types a character.
fn key_press(event: &gtk::gdk::EventKey) -> Option<KeyPress> {
    use gtk::gdk::ModifierType;
    let held = event.state();
    if held.intersects(ModifierType::MOD5_MASK | ModifierType::SUPER_MASK) {
        return None;
    }
    let keymap = gtk::gdk::Keymap::for_display(&event.window()?.display())?;
    let entries: Vec<_> = keymap
        .entries_for_keycode(u32::from(event.hardware_keycode()))
        .iter()
        .map(|(key, value)| (key.group(), key.level(), *value))
        .collect();
    Some(KeyPress {
        ctrl: held.contains(ModifierType::CONTROL_MASK),
        alt: held.contains(ModifierType::MOD1_MASK),
        shift: held.contains(ModifierType::SHIFT_MASK),
        key: key_of(i32::from(event.group()), &entries)?,
    })
}

/// The virtual key among what one key of the keyboard types, as (layout, level, key symbol). The
/// layout in use comes first and its plain level before the shifted one; the others follow for a
/// layout without Latin letters or, as in France, with its digits behind Shift.
fn key_of(layout: i32, entries: &[(i32, i32, u32)]) -> Option<u32> {
    let mut entries = entries.to_vec();
    entries.sort_by_key(|(group, level, _)| (*group != layout, *group, *level));
    entries
        .iter()
        .find_map(|(_, _, symbol)| page_keys::virtual_key(&key_name(*symbol)?))
}

/// The name menu accelerators use for an X11 key symbol.
fn key_name(symbol: u32) -> Option<String> {
    let name = match symbol {
        0x20 => "Space",
        0x21..=0x7E => return Some(char::from_u32(symbol)?.to_ascii_uppercase().to_string()),
        0xFF08 => "Backspace",
        // Shift+Tab has a symbol of its own.
        0xFF09 | 0xFE20 => "Tab",
        0xFF0D => "Enter",
        0xFF1B => "Escape",
        0xFF50 => "Home",
        0xFF51 => "Left",
        0xFF52 => "Up",
        0xFF53 => "Right",
        0xFF54 => "Down",
        0xFF55 => "PageUp",
        0xFF56 => "PageDown",
        0xFF57 => "End",
        0xFF63 => "Insert",
        0xFFFF => "Delete",
        0xFFBE..=0xFFC9 => return Some(format!("F{}", symbol - 0xFFBD)),
        _ => return None,
    };
    Some(name.to_owned())
}

/// Adds the header the policy names to each request the page makes. The signal runs on the main
/// thread and is connected without waiting, so a popup built there can call this too.
pub fn attach_request_headers<R: Runtime>(
    webview: &Webview<R>,
    policy: SharedHeaderPolicy,
) -> Result<()> {
    webview.with_webview(move |platform| {
        platform
            .inner()
            .connect_resource_load_started(move |view, _resource, request| {
                let (Some(page), Some(target)) = (view.uri(), request.uri()) else {
                    return;
                };
                let (Ok(page), Ok(target)) = (Url::parse(&page), Url::parse(&target)) else {
                    return;
                };
                if let (Some((name, value)), Some(headers)) =
                    (header_for(&policy, &page, &target), request.http_headers())
                {
                    headers.replace(name, value);
                }
            });
    })?;
    Ok(())
}

/// Clears `plan` from the session's website data: every site, or only the records of one site.
/// A time range clears what changed within it. Waits until WebKitGTK reports the removal done.
pub fn clear_browsing<R: Runtime>(webview: &Webview<R>, plan: &ClearPlan) -> Result<()> {
    let types = data_types(&plan.kinds);
    let span = time_span(plan.since);
    let site = plan.site.clone();
    let (done, finished) = mpsc::channel();
    with_view(webview, move |view| {
        let Some(manager) = view.website_data_manager() else {
            let _ = done.send(Err(Error::Native(
                "the web view has no website data".into(),
            )));
            return;
        };
        match site {
            Some(site) => remove_site(&manager, types, site, done),
            None => clear_all(&manager, types, span, done),
        }
    })?;
    finished
        .recv_timeout(CLEAR_DATA_WAIT)
        .map_err(|_| Error::PageTimeout)?
}

/// The WebKitGTK data types behind the kinds the user picked.
fn data_types(kinds: &[DataKind]) -> WebsiteDataTypes {
    kinds.iter().fold(WebsiteDataTypes::empty(), |types, kind| {
        types
            | match kind {
                DataKind::Cache => WebsiteDataTypes::DISK_CACHE | WebsiteDataTypes::MEMORY_CACHE,
                DataKind::Cookies => WebsiteDataTypes::COOKIES,
                DataKind::Storage => {
                    WebsiteDataTypes::LOCAL_STORAGE
                        | WebsiteDataTypes::SESSION_STORAGE
                        | WebsiteDataTypes::INDEXEDDB_DATABASES
                        | WebsiteDataTypes::WEBSQL_DATABASES
                        | WebsiteDataTypes::SERVICE_WORKER_REGISTRATIONS
                        | WebsiteDataTypes::DOM_CACHE
                }
            }
    })
}

/// The WebKitGTK time span that reaches back to `since` (seconds since the epoch), or a span of 0,
/// which WebKitGTK reads as all data.
fn time_span(since: Option<u64>) -> TimeSpan {
    let Some(since) = since else {
        return TimeSpan(0);
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let micros = now.saturating_sub(since).max(1).saturating_mul(1_000_000);
    TimeSpan(i64::try_from(micros).unwrap_or(i64::MAX))
}

fn native(error: webkit2gtk::glib::Error) -> Error {
    Error::Native(error.to_string())
}

/// Clears the records of `types` changed within `span`, for every site.
fn clear_all(
    manager: &WebsiteDataManager,
    types: WebsiteDataTypes,
    span: TimeSpan,
    done: mpsc::Sender<Result<()>>,
) {
    manager.clear(types, span, None::<&Cancellable>, move |outcome| {
        let _ = done.send(outcome.map_err(native));
    });
}

/// Clears the records of `types` that belong to `site`, leaving every other site's records alone.
fn remove_site(
    manager: &WebsiteDataManager,
    types: WebsiteDataTypes,
    site: String,
    done: mpsc::Sender<Result<()>>,
) {
    let remover = manager.clone();
    manager.fetch(types, None::<&Cancellable>, move |fetched| match fetched {
        Err(error) => {
            let _ = done.send(Err(native(error)));
        }
        Ok(records) => {
            let matching: Vec<&WebsiteData> = records
                .iter()
                .filter(|data| {
                    data.name()
                        .is_some_and(|name| record_belongs_to(&name, &site))
                })
                .collect();
            remover.remove(types, &matching, None::<&Cancellable>, move |outcome| {
                let _ = done.send(outcome.map_err(native));
            });
        }
    });
}

pub fn go_back<R: Runtime>(webview: &Webview<R>) -> Result<()> {
    with_view(webview, |view| view.go_back())
}

pub fn go_forward<R: Runtime>(webview: &Webview<R>) -> Result<()> {
    with_view(webview, |view| view.go_forward())
}

type Shape = Option<Vec<(Rect, f64)>>;
/// WebKitGTK scales CSS pixels using screen DPI even when GTK's scale factor remains 1.
/// Native view placement, shapes, and pointer events need the same conversion.
fn scale_from_resolution(resolution: f64) -> f64 {
    if resolution.is_finite() && resolution > 0.0 {
        resolution / 96.0
    } else {
        1.0
    }
}

fn native_scale(widget: &gtk::Widget) -> f64 {
    widget
        .screen()
        .map_or(1.0, |screen| scale_from_resolution(screen.resolution()))
}

fn scale_rect(rect: Rect, scale: f64) -> Rect {
    Rect {
        x: rect.x * scale,
        y: rect.y * scale,
        width: rect.width * scale,
        height: rect.height * scale,
    }
}

fn native_point(widget: &gtk::Widget, point: (f64, f64)) -> (f64, f64) {
    let scale = native_scale(widget);
    (point.0 / scale, point.1 / scale)
}

/// What the shell is shaped to (`None`: nothing, it shows whole), kept for a shell whose window
/// does not exist yet, or is made again.
static SHELL_SHAPE: Mutex<Option<Shape>> = Mutex::new(None);

static DRAG_REGION: Mutex<Option<Rect>> = Mutex::new(None);

#[derive(Clone, Copy)]
struct PointerDrag {
    start: (f64, f64),
    current: (f64, f64),
    moved: bool,
}

impl PointerDrag {
    fn advance(&mut self, x: f64, y: f64) -> bool {
        self.current = (x, y);
        self.moved |= (x - self.start.0).hypot(y - self.start.1) > 8.0;
        self.moved
    }

    fn place(self, rect: &mut Rect) {
        rect.x = self.current.0 - rect.width / 2.0;
        rect.y = self.current.1 - rect.height / 2.0;
    }
}

thread_local! {
    static POINTER_DRAG: RefCell<Option<PointerDrag>> = const { RefCell::new(None) };
    /// The mouse button the shell saw go down and not come up again.
    static HELD_BUTTON: Cell<Option<u32>> = const { Cell::new(None) };
}

pub fn set_drag_region(region: Option<Rect>) {
    *DRAG_REGION.lock().unwrap_or_else(PoisonError::into_inner) = region;
}

/// What the shell's window was last given, which is not what it was last told when it had no window
/// to give it to. Only the main thread touches the window, and this.
static SHELL_SHAPED: Mutex<Option<Option<Vec<gtk::cairo::RectangleInt>>>> = Mutex::new(None);

/// The side of a rectangle that is certainly larger than a window.
const WHOLE: i32 = 1 << 15;

/// Moves the shell's web view into an overlay above a layer for the pages. Safe to repeat: a shell
/// that is already in its overlay is left alone, and put above the pages again (showing a page
/// raises its window over the shell's).
pub fn prepare_shell<R: Runtime>(shell: &Webview<R>) -> Result<()> {
    with_view(shell, |view| {
        let widget: &gtk::Widget = view.upcast_ref();
        let parent = widget.parent();
        if parent
            .as_ref()
            .is_some_and(|parent| parent.is::<gtk::Overlay>())
        {
            raise_shell(widget);
            apply_stored_shape(widget, false);
            return Ok(());
        }
        let pages = parent
            .and_then(|parent| parent.downcast::<gtk::Fixed>().ok())
            .ok_or_else(|| unexpected("the shell is not in Tauri's GtkFixed"))?;
        let container = pages
            .parent()
            .and_then(|parent| parent.downcast::<gtk::Box>().ok())
            .ok_or_else(|| unexpected("Tauri's GtkFixed is not in the window's box"))?;
        let position = container
            .children()
            .iter()
            .position(|child| child == pages.upcast_ref::<gtk::Widget>())
            .and_then(|at| i32::try_from(at).ok())
            .unwrap_or(0);
        let overlay = gtk::Overlay::new();
        pages.remove(view);
        container.remove(&pages);
        // Tauri sized the shell with a request; in the overlay it fills the window instead.
        view.set_size_request(-1, -1);
        overlay.add(&pages);
        overlay.add_overlay(view);
        overlay.set_overlay_pass_through(view, true);
        view.set_background_color(&gtk::gdk::RGBA::new(0.0, 0.0, 0.0, 0.0));
        let behind = pages.clone();
        view.connect_draw(move |view, context| {
            paint_behind(view.upcast_ref(), &behind, context);
            gtk::glib::Propagation::Proceed
        });
        // The shell shows a copy of the page, so it follows each frame of it.
        let shell = view.downgrade();
        pages.connect_draw(move |pages, _| {
            if let Some(shell) = shell.upgrade() {
                for part in seen_through(shell.upcast_ref(), pages) {
                    shell.queue_draw_area(part.x(), part.y(), part.width(), part.height());
                }
            }
            gtk::glib::Propagation::Proceed
        });
        view.connect_size_allocate(|view, _| apply_stored_shape(view.upcast_ref(), true));
        view.connect_map(|view| apply_stored_shape(view.upcast_ref(), true));
        view.connect_button_press_event(|view, event| {
            release_lost_press(view.upcast_ref(), event);
            POINTER_DRAG.with(|drag| *drag.borrow_mut() = None);
            let (x, y) = native_point(view.upcast_ref(), event.position());
            let region = *DRAG_REGION.lock().unwrap_or_else(PoisonError::into_inner);
            if event.button() == 1
                && region.is_some_and(|r| {
                    x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height
                })
            {
                POINTER_DRAG.with(|drag| {
                    *drag.borrow_mut() = Some(PointerDrag {
                        start: (x, y),
                        current: (x, y),
                        moved: false,
                    });
                });
            }
            gtk::glib::Propagation::Proceed
        });
        view.connect_motion_notify_event(|view, event| {
            let (x, y) = native_point(view.upcast_ref(), event.position());
            let moved = POINTER_DRAG.with(|drag| {
                let mut drag = drag.borrow_mut();
                if let Some(drag) = drag.as_mut() {
                    drag.advance(x, y)
                } else {
                    false
                }
            });
            if moved {
                apply_stored_shape(view.upcast_ref(), false);
            }
            gtk::glib::Propagation::Proceed
        });

        view.connect_button_release_event(|view, _| {
            HELD_BUTTON.set(None);
            POINTER_DRAG.with(|drag| *drag.borrow_mut() = None);
            apply_stored_shape(view.upcast_ref(), false);
            gtk::glib::Propagation::Proceed
        });
        view.connect_grab_broken_event(|view, _| {
            POINTER_DRAG.with(|drag| *drag.borrow_mut() = None);
            apply_stored_shape(view.upcast_ref(), false);
            gtk::glib::Propagation::Proceed
        });
        container.pack_start(&overlay, true, true, 0);
        container.reorder_child(&overlay, position);
        overlay.show();
        view.show();
        apply_stored_shape(widget, true);
        Ok(())
    })?
}

/// Sends the shell the release it never got before the same button goes down again. Moving the
/// window by the title bar hands the mouse to the window manager, which keeps the release; WebKitGTK
/// then takes the next press for one still held, and the floating button ignored it.
fn release_lost_press(shell: &gtk::Widget, press: &gtk::gdk::EventButton) {
    if press.event_type() != gtk::gdk::EventType::ButtonPress {
        return;
    }
    if HELD_BUTTON.take() == Some(press.button()) {
        let mut release = press.clone();
        release.as_mut().type_ = gtk::gdk::ffi::GDK_BUTTON_RELEASE;
        shell.event(&release);
    }
    HELD_BUTTON.set(Some(press.button()));
}

/// The window is not laid out the way this file rearranges it (a Tauri update changed it).
fn unexpected(what: &str) -> Error {
    Error::Native(what.to_owned())
}

/// The parts of the shell's controls that lie over a shown page, in GTK's pixels. None while the
/// shell shows whole: the pages are hidden then.
fn seen_through(shell: &gtk::Widget, pages: &gtk::Fixed) -> Vec<gtk::gdk::Rectangle> {
    let shape = SHELL_SHAPE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .flatten()
        .unwrap_or_default();
    let scale = native_scale(shell);
    let controls: Vec<_> = shape
        .iter()
        .map(|(rect, _)| outward(&scale_rect(*rect, scale)))
        .collect();
    shown_pages(pages)
        .iter()
        .flat_map(|(_, page)| {
            controls
                .iter()
                .filter_map(|control| control.intersect(page))
        })
        .collect()
}

/// The page views on screen, each with its place in the pages' layer.
fn shown_pages(pages: &gtk::Fixed) -> Vec<(gtk::Widget, gtk::gdk::Rectangle)> {
    pages
        .children()
        .into_iter()
        .filter(WidgetExt::is_visible)
        .map(|page| {
            let (width, height) = page.size_request();
            let (x, y) = (pages.child_x(&page), pages.child_y(&page));
            (page, gtk::gdk::Rectangle::new(x, y, width, height))
        })
        .collect()
}

/// The whole pixels `rect` touches.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a window is far smaller than i32"
)]
fn outward(rect: &Rect) -> gtk::gdk::Rectangle {
    let (left, top) = (rect.x.floor(), rect.y.floor());
    let (right, bottom) = (rect.x + rect.width, rect.y + rect.height);
    gtk::gdk::Rectangle::new(
        left as i32,
        top as i32,
        (right.ceil() - left) as i32,
        (bottom.ceil() - top) as i32,
    )
}

/// Paints the page under the shell's controls before the shell draws them. The shell's window is
/// opaque and WebKitGTK draws a transparent page over what the window held before, so the glass and
/// the shadow of the floating button showed its earlier frames instead of the page.
fn paint_behind(shell: &gtk::Widget, pages: &gtk::Fixed, context: &gtk::cairo::Context) {
    let shown = shown_pages(pages);
    for part in seen_through(shell, pages) {
        for (page, place) in &shown {
            if place.intersect(&part).is_some() {
                // A control without its page behind it is only less pretty.
                let _ = paint_page(page, place, &part, context);
            }
        }
    }
}

/// Copies `part` of `page` to `context`. The page is drawn on a surface of its own: GTK draws a
/// widget into a context it handed out only if the context is for that widget's window.
fn paint_page(
    page: &gtk::Widget,
    place: &gtk::gdk::Rectangle,
    part: &gtk::gdk::Rectangle,
    context: &gtk::cairo::Context,
) -> std::result::Result<(), gtk::cairo::Error> {
    let scale = page.scale_factor();
    let copy = gtk::cairo::ImageSurface::create(
        gtk::cairo::Format::Rgb24,
        part.width() * scale,
        part.height() * scale,
    )?;
    copy.set_device_scale(f64::from(scale), f64::from(scale));
    let on_copy = gtk::cairo::Context::new(&copy)?;
    on_copy.translate(
        f64::from(place.x() - part.x()),
        f64::from(place.y() - part.y()),
    );
    page.draw(&on_copy);
    context.save()?;
    context.set_source_surface(&copy, f64::from(part.x()), f64::from(part.y()))?;
    context.rectangle(
        f64::from(part.x()),
        f64::from(part.y()),
        f64::from(part.width()),
        f64::from(part.height()),
    );
    context.fill()?;
    context.restore()
}

/// Puts the shell's windows above the page views'.
fn raise_shell(shell: &gtk::Widget) {
    if let Some(window) = shell.window() {
        if let Some(parent) = window
            .parent()
            .filter(|parent| parent.window_type() != gtk::gdk::WindowType::Toplevel)
        {
            parent.raise();
        }
        window.raise();
    }
}

/// Shapes the shell to `shape` (rounded rectangles, in the shell's logical pixels), or leaves it
/// whole with `None`: the page under it shows, and takes the clicks, wherever the shell has no
/// shape. Called for every change of the shell's controls.
pub fn shape_shell<R: Runtime>(shell: &Webview<R>, shape: Option<&[(Rect, f64)]>) -> Result<()> {
    *SHELL_SHAPE.lock().unwrap_or_else(PoisonError::into_inner) =
        Some(shape.map(<[(Rect, f64)]>::to_vec));
    with_view(shell, |view| apply_stored_shape(view.upcast_ref(), false))
}

/// Shapes the shell again with what it was last told: a shell prepared before its window existed
/// (or one whose window was made again) had none to shape.
fn apply_stored_shape(shell: &gtk::Widget, force: bool) {
    let stored = SHELL_SHAPE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let Some(mut shape) = stored else {
        return;
    };
    let region = *DRAG_REGION.lock().unwrap_or_else(PoisonError::into_inner);
    let pointer = POINTER_DRAG.with(|drag| *drag.borrow());
    if let (Some(shapes), Some(region), Some(pointer)) = (&mut shape, region, pointer)
        && pointer.moved
        && let Some((rect, radius)) = shapes.iter().find(|(rect, _)| *rect == region).copied()
    {
        // Keep the last painted location until WebKit catches up with the native pointer.
        let mut predicted = rect;
        pointer.place(&mut predicted);
        shapes.push((predicted, radius));
    }
    let scale = native_scale(shell);
    let shape = shape.map(|shapes| {
        shapes
            .iter()
            .flat_map(|(rect, radius)| {
                let rect = scale_rect(*rect, scale);
                layout::rounded_rows(&rect, radius * scale)
            })
            .map(|(x, y, width, height)| gtk::cairo::RectangleInt::new(x, y, width, height))
            .collect::<Vec<_>>()
    });

    let mut shaped = SHELL_SHAPED.lock().unwrap_or_else(PoisonError::into_inner);
    if !force && shaped.as_ref() == Some(&shape) {
        return;
    }
    if apply_shape(shell, shape.as_deref()) {
        *shaped = Some(shape);
    }
}

/// Gives the window the shell draws into its shape, for what is drawn and for where clicks land,
/// if the shell is in its overlay.
fn apply_shape(shell: &gtk::Widget, shape: Option<&[gtk::cairo::RectangleInt]>) -> bool {
    let in_overlay = shell
        .parent()
        .is_some_and(|parent| parent.is::<gtk::Overlay>());
    let window = shell
        .window()
        .and_then(|window| window.parent())
        .filter(|window| window.window_type() != gtk::gdk::WindowType::Toplevel);
    let (true, Some(window)) = (in_overlay, window) else {
        return false;
    };
    // The webview's client-side window only shapes input; its native parent clips painting too.
    if !window.ensure_native() {
        return false;
    }
    match shape {
        Some(rectangles) => {
            let region = gtk::cairo::Region::create_rectangles(rectangles);
            window.shape_combine_region(Some(&region), 0, 0);
            window.input_shape_combine_region(&region, 0, 0);
        }
        None => {
            let whole = gtk::cairo::Region::create_rectangle(&gtk::cairo::RectangleInt::new(
                0, 0, WHOLE, WHOLE,
            ));
            window.shape_combine_region(None, 0, 0);
            window.input_shape_combine_region(&whole, 0, 0);
        }
    }
    if let Some(layers) = shell.parent() {
        layers.queue_draw();
    }
    true
}

/// The page keeps its full size under a shell shaped to the controls (`shape_shell`).
pub const CLEARANCE: Clearance = Clearance::Cut;

/// A picture of the page is taken when a control is pressed, so the overlay it opens finds one
/// ready: taking it then took long enough for the overlay's dimming to show over an empty page.
pub const PRECAPTURE: bool = true;

/// The shell is shaped to the controls instead (`shape_shell`), so the page needs no holes.
pub fn cut_holes<R: Runtime>(_page: &Webview<R>, _holes: &[Rect]) -> Result<()> {
    Ok(())
}

/// How long to wait for the web view to hand over a picture.
const CAPTURE_WAIT: Duration = Duration::from_secs(2);

/// A JPEG of what the page shows now. Waits for the main thread, so it must not run on it.
pub fn capture<R: Runtime>(page: &Webview<R>, _holes: &[Rect]) -> Result<Vec<u8>> {
    let (sender, receiver) = mpsc::channel();
    page.with_webview(move |platform| {
        platform.inner().snapshot(
            webkit2gtk::SnapshotRegion::Visible,
            webkit2gtk::SnapshotOptions::NONE,
            gtk::gio::Cancellable::NONE,
            move |snapshot| {
                let _ = sender.send(
                    snapshot
                        .map_err(|error| error.to_string())
                        .and_then(|surface| jpeg(&surface)),
                );
            },
        );
    })?;
    receiver
        .recv_timeout(CAPTURE_WAIT)
        .map_err(|_| Error::PageTimeout)?
        .map_err(Error::Native)
}

/// The surface as a JPEG. The page is opaque, so the alpha is dropped. The pixels are read with
/// `with_data`, which, unlike `data`, does not refuse a surface that something else also holds.
fn jpeg(surface: &gtk::cairo::Surface) -> std::result::Result<Vec<u8>, String> {
    let image = gtk::cairo::ImageSurface::try_from(surface.clone())
        .map_err(|_| "the snapshot is not an image".to_owned())?;
    let (width, height, stride) = (
        usize::try_from(image.width()).map_err(|error| error.to_string())?,
        usize::try_from(image.height()).map_err(|error| error.to_string())?,
        usize::try_from(image.stride()).map_err(|error| error.to_string())?,
    );
    let mut rgb = Vec::with_capacity(width * height * 3);
    image
        .with_data(|data| {
            for row in data.chunks(stride).take(height) {
                for pixel in row.as_chunks::<4>().0.iter().take(width) {
                    // Cairo's ARgb32 is one native-endian u32; the bytes are B, G, R, A here.
                    rgb.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
                }
            }
        })
        .map_err(|error| error.to_string())?;
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut out)
        .encode(
            &rgb,
            u32::try_from(width).map_err(|error| error.to_string())?,
            u32::try_from(height).map_err(|error| error.to_string())?,
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|error| error.to_string())?;
    Ok(out)
}

/// The page's visible viewport now, as PNG bytes.
pub fn capture_visible<R: Runtime>(page: &Webview<R>) -> Result<Vec<u8>> {
    capture(page, &[]).and_then(|jpeg| crate::capture::png_from_jpeg(&jpeg))
}

/// Puts the page view at `bounds` (the shell's coordinates, logical pixels).
pub fn place<R: Runtime>(shell: &Webview<R>, page: &Webview<R>, bounds: Rect) -> Result<()> {
    prepare_shell(shell)?;
    with_view(page, move |view| {
        let bounds = scale_rect(bounds, native_scale(view.upcast_ref()));
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a window is far smaller than i32"
        )]
        let (x, y, width, height) = (
            bounds.x.round() as i32,
            bounds.y.round() as i32,
            bounds.width.round() as i32,
            bounds.height.round() as i32,
        );
        let pages = view
            .parent()
            .and_then(|parent| parent.downcast::<gtk::Fixed>().ok())
            .ok_or_else(|| unexpected("the page is not in Tauri's GtkFixed"))?;
        pages.move_(view, x, y);
        view.set_size_request(width, height);
        // The part the page left must repaint, or the old page shows beside the new one.
        pages.queue_draw();
        Ok(())
    })?
}

/// Asks the person at the keyboard to prove they are present. The `.deb` ships a PolicyKit action
/// (`src-tauri/linux/org.openmedia.owner-check.policy`) whose message is OpenMedia's own; without
/// it (the AppImage) PolicyKit shows its generic administrator prompt. Either way it is the
/// person's password, in whatever agent the desktop runs. `Ok(false)` means they cancelled or
/// failed; a system without PolicyKit is an error, so the check fails closed. Waits for the
/// person, so it must not run on the main thread.
pub fn authenticate<R: Runtime>(_app: &AppHandle<R>, _reason: &str) -> Result<bool> {
    owner_check_outcome(owner_check_command().status())
}

/// The program the owner check asks PolicyKit to run as the person. The policy file annotates this
/// path, and pkexec picks the action by it, so it must match the file exactly.
const OWNER_CHECK_PROGRAM: &str = "/usr/bin/true";

fn owner_check_command() -> Command {
    let mut command = Command::new("/usr/bin/pkexec");
    command.arg(OWNER_CHECK_PROGRAM);
    command
}

fn owner_check_outcome(status: io::Result<ExitStatus>) -> Result<bool> {
    match status {
        Ok(status) => Ok(status.success()),
        Err(_) => Err(Error::OwnerCheckUnavailable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gtk::cairo::{Context, Format, ImageSurface};

    const OWNER_CHECK_POLICY: &str =
        include_str!("../../../../../linux/org.openmedia.owner-check.policy");

    #[derive(serde::Deserialize)]
    struct PolicyConfig {
        action: Vec<PolicyAction>,
    }

    #[derive(serde::Deserialize)]
    struct PolicyAction {
        #[serde(rename = "@id")]
        id: String,
        defaults: PolicyDefaults,
        annotate: Vec<PolicyAnnotation>,
    }

    #[derive(serde::Deserialize)]
    struct PolicyDefaults {
        allow_any: String,
        allow_inactive: String,
        allow_active: String,
    }

    #[derive(serde::Deserialize)]
    struct PolicyAnnotation {
        #[serde(rename = "@key")]
        key: String,
        #[serde(rename = "$text")]
        value: String,
    }

    /// The parts of a real window this file relies on, which a Tauri update can change: without
    /// them the shell stays whole above the pages and takes every click meant for them.
    fn layer_a_real_window(shell: &Webview<tauri::Wry>, page: &Webview<tauri::Wry>) -> Result<()> {
        let bounds = Rect {
            x: 40.0,
            y: 30.0,
            width: 300.0,
            height: 200.0,
        };
        place(shell, page, bounds)?;
        shape_shell(shell, Some(&[]))?;
        let above = with_view(shell, |view| {
            view.parent()
                .is_some_and(|parent| parent.is::<gtk::Overlay>())
        })?;
        assert!(above, "the shell is above the pages");
        let shaped = SHELL_SHAPED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        assert_eq!(shaped, Some(Some(Vec::new())), "clicks pass the shell");
        let (position, size) = with_view(page, |view| {
            let pages = view.parent().and_then(|parent| parent.downcast().ok());
            let position =
                pages.map(|pages: gtk::Fixed| (pages.child_x(view), pages.child_y(view)));
            (position, view.size_request())
        })?;
        assert_eq!((position, size), (Some((40, 30)), (300, 200)));
        Ok(())
    }

    #[test]
    #[ignore = "needs a display: xvfb-run cargo test -p tauri-plugin-siteview -- --ignored"]
    fn a_real_window_gives_the_page_the_clicks_the_shell_does_not_want() {
        let (sender, receiver) = mpsc::channel();
        let app = tauri::Builder::<tauri::Wry>::new()
            .any_thread()
            .setup(move |app| {
                let blank = || tauri::WebviewUrl::External("about:blank".parse().unwrap());
                let shell = tauri::WebviewWindowBuilder::new(app, "main", blank())
                    .inner_size(800.0, 600.0)
                    .build()?;
                let page = shell.as_ref().window().add_child(
                    tauri::webview::WebviewBuilder::new("page", blank()),
                    tauri::LogicalPosition::new(0.0, 0.0),
                    tauri::LogicalSize::new(800.0, 600.0),
                )?;
                let (app, shell) = (app.handle().clone(), shell.as_ref().clone());
                std::thread::spawn(move || {
                    let check = std::panic::AssertUnwindSafe(|| layer_a_real_window(&shell, &page));
                    let _ = sender.send(std::panic::catch_unwind(check));
                    app.exit(0);
                });
                Ok(())
            })
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        app.run_return(|_, _| {});
        match receiver.recv().unwrap() {
            Ok(result) => result.unwrap(),
            Err(panic) => std::panic::resume_unwind(panic),
        }
    }

    #[test]
    fn the_owner_check_runs_true_through_pkexec_by_its_absolute_path() {
        let command = owner_check_command();
        assert_eq!(command.get_program(), "/usr/bin/pkexec");
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            [OWNER_CHECK_PROGRAM]
        );
    }

    #[test]
    fn a_missing_pkexec_fails_closed_and_a_refused_prompt_is_not_an_error() {
        use std::os::unix::process::ExitStatusExt;
        assert!(matches!(
            owner_check_outcome(Ok(ExitStatus::from_raw(0))),
            Ok(true)
        ));
        assert!(matches!(
            owner_check_outcome(Ok(ExitStatus::from_raw(1 << 8))),
            Ok(false)
        ));
        assert!(matches!(
            owner_check_outcome(Err(io::ErrorKind::NotFound.into())),
            Err(Error::OwnerCheckUnavailable)
        ));
    }

    #[test]
    fn the_policy_file_names_the_program_pkexec_runs_and_lets_only_the_owner_confirm() {
        let policy: PolicyConfig =
            quick_xml::de::from_str(OWNER_CHECK_POLICY).expect("a well-formed policy");
        let [action] = policy.action.as_slice() else {
            panic!("the policy defines one action");
        };
        assert_eq!(action.id, "org.openmedia.owner-check");
        assert_eq!(action.defaults.allow_any, "no");
        assert_eq!(action.defaults.allow_inactive, "no");
        assert_eq!(action.defaults.allow_active, "auth_self");
        assert!(action.annotate.iter().any(|note| {
            note.key == "org.freedesktop.policykit.exec.path" && note.value == OWNER_CHECK_PROGRAM
        }));
    }

    #[test]
    fn a_key_is_named_by_the_layout_in_use_then_by_what_else_it_types() {
        let letter = u32::from('T');
        assert_eq!(key_of(0, &[(0, 1, 0x54), (0, 0, 0x74)]), Some(letter));
        let russian_over_latin = [(0, 0, 0x74), (1, 0, 0x6C5), (1, 1, 0x6E5)];
        assert_eq!(key_of(1, &russian_over_latin), Some(letter));
        let french_one = [(0, 0, 0x26), (0, 1, 0x31)];
        assert_eq!(key_of(0, &french_one), Some(u32::from('1')));
        let german_then_us = [(0, 0, 0x7A), (1, 0, 0x79)];
        assert_eq!(key_of(0, &german_then_us), Some(u32::from('Z')));
        assert_eq!(key_of(1, &german_then_us), Some(u32::from('Y')));
        assert_eq!(key_of(0, &[(0, 0, 0xFF09), (0, 1, 0xFE20)]), Some(0x09));
        assert_eq!(key_of(0, &[(0, 0, 0xFFC2)]), Some(0x74));
        assert_eq!(key_of(0, &[(0, 0, 0xFFE3)]), None);
    }

    #[test]
    fn native_coordinates_follow_webkit_screen_dpi() {
        assert_eq!(scale_from_resolution(96.0), 1.0);
        assert_eq!(scale_from_resolution(144.0), 1.5);
        assert_eq!(scale_from_resolution(-1.0), 1.0);
        assert_eq!(
            scale_rect(
                Rect {
                    x: 10.0,
                    y: 20.0,
                    width: 300.0,
                    height: 200.0,
                },
                1.5,
            ),
            Rect {
                x: 15.0,
                y: 30.0,
                width: 450.0,
                height: 300.0,
            }
        );
    }

    #[test]
    fn dragging_keeps_the_visible_button_centered_under_the_pointer() {
        let mut drag = PointerDrag {
            start: (100.0, 100.0),
            current: (100.0, 100.0),
            moved: false,
        };
        assert!(!drag.advance(108.0, 100.0));
        assert!(drag.advance(109.0, 100.0));
        let mut rect = Rect {
            x: 60.0,
            y: 60.0,
            width: 80.0,
            height: 80.0,
        };
        drag.place(&mut rect);
        assert_eq!((rect.x, rect.y), (69.0, 60.0));
    }

    #[test]
    fn a_snapshot_that_is_still_held_elsewhere_becomes_a_jpeg_of_its_pixels() {
        let surface = ImageSurface::create(Format::ARgb32, 8, 6).expect("surface");
        let context = Context::new(&surface).expect("context");
        context.set_source_rgb(1.0, 0.0, 0.0);
        context.paint().expect("paint");
        drop(context);
        let held: &gtk::cairo::Surface = &surface;
        let bytes = jpeg(held).expect("a jpeg");
        assert_eq!(&bytes[..2], &[0xFF, 0xD8]);
        let decoded = image::load_from_memory(&bytes).expect("decodes").to_rgb8();
        assert_eq!(decoded.dimensions(), (8, 6));
        let pixel = decoded.get_pixel(4, 3);
        assert!(
            pixel[0] > 200 && pixel[1] < 60 && pixel[2] < 60,
            "{pixel:?}"
        );
    }
}
