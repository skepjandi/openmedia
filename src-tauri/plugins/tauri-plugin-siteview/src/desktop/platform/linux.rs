//! Linux: WebKitGTK through its GTK widget, for what Tauri's webview API does not expose.
//!
//! Tauri packs every web view of a window into one vertical box, so a second web view would take
//! its share of the height instead of floating over the shell. The shell is therefore moved into a
//! `GtkOverlay` whose top layer is a `GtkFixed` (empty areas let clicks through), and each page
//! view is moved into that layer at the rectangle the shell asked for. Everything else about the
//! page (loading, scripts, popups, downloads, profiles) is still Tauri's.
//!
//! The calls run on the main thread and are waited for, so none may run on it.

use std::{process::Command, sync::mpsc, time::Duration};

use gtk::prelude::*;
use tauri::{AppHandle, Runtime, Webview};
use webkit2gtk::WebViewExt;

use super::Clearance;
use crate::{Error, Rect, Result, desktop::layout};

/// How long to wait for the main thread. It only has to answer between two events.
const MAIN_THREAD_WAIT: Duration = Duration::from_secs(3);
/// The name that marks the layer the page views live in.
const PAGES_LAYER: &str = "openmedia-pages";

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

pub fn go_back<R: Runtime>(webview: &Webview<R>) -> Result<()> {
    with_view(webview, |view| view.go_back())
}

pub fn go_forward<R: Runtime>(webview: &Webview<R>) -> Result<()> {
    with_view(webview, |view| view.go_forward())
}

/// Moves the shell's web view into an overlay with an empty layer above it for the pages. Safe to
/// repeat: a shell that is already in its overlay is left alone.
pub fn prepare_shell<R: Runtime>(shell: &Webview<R>) -> Result<()> {
    with_view(shell, |view| {
        let widget: &gtk::Widget = view.upcast_ref();
        let Some(container) = widget
            .parent()
            .and_then(|parent| parent.downcast::<gtk::Box>().ok())
        else {
            return;
        };
        let position = container
            .children()
            .iter()
            .position(|child| child == widget)
            .and_then(|at| i32::try_from(at).ok())
            .unwrap_or(0);
        let overlay = gtk::Overlay::new();
        let pages = gtk::Fixed::new();
        pages.set_widget_name(PAGES_LAYER);
        container.remove(view);
        overlay.add(view);
        overlay.add_overlay(&pages);
        overlay.set_overlay_pass_through(&pages, true);
        container.pack_start(&overlay, true, true, 0);
        container.reorder_child(&overlay, position);
        overlay.show_all();
    })
}

/// The pages layer inside the window `widget` is in.
fn pages_layer(widget: &gtk::Widget) -> Option<gtk::Fixed> {
    fn search(node: &gtk::Widget) -> Option<gtk::Fixed> {
        if node.widget_name().as_str() == PAGES_LAYER {
            return node.clone().downcast().ok();
        }
        node.clone()
            .downcast::<gtk::Container>()
            .ok()?
            .children()
            .iter()
            .find_map(search)
    }
    search(&widget.toplevel()?)
}

/// The page keeps its size with holes where the controls are, or is trimmed when this display
/// cannot shape a window (`cut_holes` says so).
pub const CLEARANCE: Clearance = Clearance::Cut;

/// The widest a hole's row of pixels is cut; a window is far smaller.
const WHOLE: i32 = 1 << 15;

/// Cuts `holes` (the page's own coordinates, logical pixels) out of the page view's window, so the
/// shell below shows and takes the clicks there. Fails where that cannot be done (a Wayland
/// session, which ignores window shapes, or a web view with no window of its own), and the caller
/// trims the page instead. No holes gives the page its whole window back.
pub fn cut_holes<R: Runtime>(page: &Webview<R>, holes: &[Rect]) -> Result<()> {
    let holes: Vec<(Rect, f64)> = holes
        .iter()
        .map(|hole| (*hole, layout::corner_radius(hole)))
        .collect();
    with_view(page, move |view| {
        let widget: &gtk::Widget = view.upcast_ref();
        let x11 = gtk::gdk::Display::default()
            .is_some_and(|display| display.type_().name() == "GdkX11Display");
        let window = widget.window().filter(|window| {
            widget.has_window()
                && widget.toplevel().and_then(|top| top.window()) != Some(window.clone())
        });
        let (true, Some(window)) = (x11, window) else {
            return Err(Error::DesktopUnsupported("cutting holes in a page"));
        };
        if holes.is_empty() {
            window.shape_combine_region(None, 0, 0);
        } else {
            window.shape_combine_region(Some(&holed(&holes)), 0, 0);
        }
        Ok(())
    })?
}

/// A region that is everything but the holes. A round hole is cut one row of pixels at a time.
fn holed(holes: &[(Rect, f64)]) -> gtk::cairo::Region {
    use gtk::cairo::{RectangleInt, Region};
    let region = Region::create_rectangle(&RectangleInt::new(0, 0, WHOLE, WHOLE));
    for (hole, radius) in holes {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a window is far smaller than i32"
        )]
        let (left, top, width, height) = (
            hole.x.round() as i32,
            hole.y.round() as i32,
            hole.width.round() as i32,
            hole.height.round() as i32,
        );
        for row in 0..height {
            let from_edge = f64::from(row.min(height - 1 - row)) + 0.5;
            let inset = if from_edge < *radius {
                radius - (radius * radius - (radius - from_edge).powi(2)).sqrt()
            } else {
                0.0
            };
            #[allow(clippy::cast_possible_truncation, reason = "an inset is a few pixels")]
            let inset = inset.round() as i32;
            let _ = region.subtract_rectangle(&RectangleInt::new(
                left + inset,
                top + row,
                (width - 2 * inset).max(0),
                1,
            ));
        }
    }
    region
}

/// How long to wait for the web view to hand over a picture.
const CAPTURE_WAIT: Duration = Duration::from_secs(2);

/// A JPEG of what the page shows now. Waits for the main thread, so it must not run on it.
pub fn capture<R: Runtime>(page: &Webview<R>) -> Result<Vec<u8>> {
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

/// Puts the page view at `bounds` (the shell's coordinates, logical pixels).
pub fn place<R: Runtime>(shell: &Webview<R>, page: &Webview<R>, bounds: Rect) -> Result<()> {
    prepare_shell(shell)?;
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
    with_view(page, move |view| {
        let widget: &gtk::Widget = view.upcast_ref();
        let Some(pages) = pages_layer(widget) else {
            return;
        };
        let in_layer = widget
            .parent()
            .is_some_and(|parent| &parent == pages.upcast_ref::<gtk::Widget>());
        if in_layer {
            pages.move_(view, x, y);
        } else {
            if let Some(parent) = widget
                .parent()
                .and_then(|parent| parent.downcast::<gtk::Container>().ok())
            {
                parent.remove(view);
            }
            pages.put(view, x, y);
        }
        view.set_size_request(width, height);
    })
}

/// Asks the person at the keyboard to prove they are present, through PolicyKit's own prompt (their
/// password, in whatever agent the desktop runs). `Ok(false)` means they cancelled or failed; a
/// system without PolicyKit is an error, so the check fails closed. Waits for the person, so it
/// must not run on the main thread.
pub fn authenticate<R: Runtime>(_app: &AppHandle<R>, _reason: &str) -> Result<bool> {
    match Command::new("pkexec").arg("true").status() {
        Ok(status) => Ok(status.success()),
        Err(_) => Err(Error::OwnerCheckUnavailable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gtk::cairo::{Context, Format, ImageSurface};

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
