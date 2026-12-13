//! What differs between desktop systems. Each module offers the same functions; `desktop/mod.rs`
//! calls them and never asks which system it runs on.
//!
//! macOS reaches into its `WKWebView` and keeps the shell transparent above the pages. Windows and
//! Linux have no per-pixel click-through, so their pages sit above the shell and keep clear of it
//! instead (see [`Clearance`]); their remaining gaps are listed in `docs/wiki/platform-support.md`.

use std::sync::{
    Mutex, PoisonError,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(any(windows, target_os = "linux"))]
mod portable;
#[cfg(any(windows, target_os = "linux"))]
pub use portable::*;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

/// How the shell's controls stay reachable above a page.
#[allow(dead_code, reason = "each system builds only its own")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clearance {
    /// The shell is above the page, transparent, and lets clicks outside its controls through.
    ClickThrough,
    /// A control never moves the page, which keeps its full size: Windows cuts a hole in the page
    /// where each control is (`layout::holes`), and Linux shapes the shell above the page to the
    /// controls (`shape_shell`). Where a hole cannot be cut (`cut_holes` fails) the page is trimmed
    /// around the control instead (`layout::fit_page`). A sheet or backdrop that dims the page
    /// cannot be drawn over it, so the shell shows a picture of the page under it (`capture`).
    Cut,
}

/// What the web view knows about its page.
#[derive(Debug, Clone, PartialEq)]
pub struct PageSnapshot {
    pub url: Option<String>,
    pub title: Option<String>,
    pub loading: bool,
    pub can_go_back: bool,
    /// Estimated main-frame load progress between zero and one.
    pub progress: f64,
    pub can_go_forward: bool,
    /// The page plays sound or video the reader can hear.
    pub playing: bool,
    /// Whether the document reported a first contentful paint.
    pub painted: bool,
}

/// What the page's own callbacks have said so far, for the systems whose web views cannot be asked
/// for it. The callbacks run on the main thread and only write here.
#[derive(Debug, Default)]
pub struct Track {
    title: Mutex<Option<String>>,
    loading: AtomicBool,
    playing: AtomicBool,
    progress: Mutex<f64>,
    paint_generation: AtomicU64,
    painted_generation: AtomicU64,
    server_failure_reported: AtomicBool,
}

impl Track {
    pub fn set_title(&self, title: &str) {
        let title = (!title.is_empty()).then(|| title.to_owned());
        *self.title.lock().unwrap_or_else(PoisonError::into_inner) = title;
    }

    pub fn set_loading(&self, loading: bool) {
        self.loading.store(loading, Ordering::Relaxed);
    }

    pub fn set_progress(&self, progress: f64) {
        *self.progress.lock().unwrap_or_else(PoisonError::into_inner) = progress.clamp(0.0, 1.0);
    }

    #[cfg(any(windows, target_os = "linux"))]
    fn progress(&self) -> f64 {
        *self.progress.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set_playing(&self, playing: bool) {
        self.playing.store(playing, Ordering::Relaxed);
    }

    fn playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }

    pub(crate) fn begin_navigation(&self) -> u64 {
        self.paint_generation
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_add(1)
    }

    pub(crate) fn paint_generation(&self) -> u64 {
        self.paint_generation.load(Ordering::Relaxed)
    }

    pub(crate) fn set_painted(&self, generation: u64) {
        if generation != 0 && self.paint_generation() == generation {
            self.painted_generation.store(generation, Ordering::Relaxed);
        }
    }

    pub(crate) fn painted(&self) -> bool {
        let generation = self.paint_generation();
        generation != 0 && self.painted_generation.load(Ordering::Relaxed) == generation
    }
    pub fn mark_server_failure_reported(&self) -> bool {
        self.server_failure_reported
            .compare_exchange(false, true, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    }
    pub fn reset_server_failure_reported(&self) {
        self.server_failure_reported.store(false, Ordering::Relaxed);
    }

    #[cfg(any(windows, target_os = "linux"))]
    fn title(&self) -> Option<String> {
        self.title
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    #[cfg(any(windows, target_os = "linux"))]
    fn loading(&self) -> bool {
        self.loading.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_track_keeps_a_title_and_drops_an_empty_one() {
        let track = Track::default();
        track.set_title("A page");
        assert_eq!(track.title.lock().unwrap().as_deref(), Some("A page"));
        track.set_title("");
        assert_eq!(track.title.lock().unwrap().as_deref(), None);
    }
    #[test]
    fn painted_signal_is_scoped_to_navigation_and_ignores_a_late_signal() {
        let track = Track::default();
        let first = track.begin_navigation();
        track.set_painted(first);
        assert!(track.painted());

        let second = track.begin_navigation();
        assert!(!track.painted());
        track.set_painted(first);
        assert!(!track.painted());
        track.set_painted(second);
        assert!(track.painted());
    }
}
