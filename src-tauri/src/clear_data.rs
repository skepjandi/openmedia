//! Idle auto-clear. After the chosen time with no input in the shell, with no site playing media
//! and no download running, the active profile's cache is cleared once per quiet spell. The
//! timing is pure and tested; the desktop watcher only reads state and calls the plugin.

use std::sync::{Mutex, MutexGuard, PoisonError};
#[cfg(desktop)]
use std::thread;
use std::time::{Duration, Instant};

#[cfg(desktop)]
use tauri::{AppHandle, Manager};
#[cfg(desktop)]
use tauri_plugin_siteview::{ClearBrowsingRequest, DataKind, SiteviewExt};

#[cfg(desktop)]
use crate::{downloads, library::Library};

/// The idle durations the setting offers, in minutes. 0 means off.
pub const AUTO_CLEAR_IDLE_MINUTES: [u32; 5] = [5, 15, 30, 60, 240];

/// How often the watcher checks the schedule.
#[cfg(desktop)]
const CHECK_EVERY: Duration = Duration::from_secs(15);

/// The shell's idle clock: when it last saw input, whether a site is playing media, and whether
/// the quiet spell already had its clear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Idle {
    last_activity: Instant,
    playing: bool,
    cleared_since_activity: bool,
}

impl Idle {
    pub fn new(now: Instant) -> Self {
        Self {
            last_activity: now,
            playing: false,
            cleared_since_activity: false,
        }
    }

    pub fn activity(&mut self, now: Instant) {
        self.last_activity = now;
        self.cleared_since_activity = false;
    }

    /// A site starting or stopping media counts as activity, so a finished video does not
    /// trigger a clear at once. Repeating the same state changes nothing.
    pub fn set_playing(&mut self, playing: bool, now: Instant) {
        if self.playing != playing {
            self.playing = playing;
            self.activity(now);
        }
    }

    #[cfg(desktop)]
    pub fn is_due(&self, now: Instant, idle_for: Duration, downloading: bool) -> bool {
        !self.playing
            && !downloading
            && !self.cleared_since_activity
            && now.saturating_duration_since(self.last_activity) >= idle_for
    }

    #[cfg(desktop)]
    pub fn cleared(&mut self) {
        self.cleared_since_activity = true;
    }
}

/// The shared idle clock. Command handlers record input and playback; the watcher reads it.
pub struct AutoClear(Mutex<Idle>);

impl Default for AutoClear {
    fn default() -> Self {
        Self(Mutex::new(Idle::new(Instant::now())))
    }
}

impl AutoClear {
    fn idle(&self) -> MutexGuard<'_, Idle> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn activity(&self) {
        self.idle().activity(Instant::now());
    }

    pub fn set_playing(&self, playing: bool) {
        self.idle().set_playing(playing, Instant::now());
    }

    #[cfg(desktop)]
    fn is_due(&self, idle_for: Duration, downloading: bool) -> bool {
        self.idle().is_due(Instant::now(), idle_for, downloading)
    }

    #[cfg(desktop)]
    fn cleared(&self) {
        self.idle().cleared();
    }
}

/// Starts the thread that checks the schedule. Desktop only: the shell's own clock runs there.
#[cfg(desktop)]
pub fn spawn_watcher(app: AppHandle) {
    thread::spawn(move || {
        loop {
            thread::sleep(CHECK_EVERY);
            clear_if_due(&app);
        }
    });
}

/// Runs on the watcher thread, never the main thread: the plugin's clear waits for the main
/// thread to finish the WebKit or WebView2 work.
#[cfg(desktop)]
fn clear_if_due(app: &AppHandle) {
    let Ok(minutes) = app.state::<Library>().auto_clear_idle_minutes() else {
        return;
    };
    if minutes == 0 {
        return;
    }
    let downloading = app
        .state::<downloads::Manager>()
        .list()
        .iter()
        .any(|download| {
            matches!(
                download.status,
                downloads::Status::Queued | downloads::Status::Downloading
            )
        });
    let auto_clear = app.state::<AutoClear>();
    if !auto_clear.is_due(Duration::from_secs(u64::from(minutes) * 60), downloading) {
        return;
    }
    let request = ClearBrowsingRequest {
        site: None,
        kinds: vec![DataKind::Cache],
        since: None,
    };
    if app.siteview().clear_browsing(request).is_ok() {
        auto_clear.cleared();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    #[test]
    fn clear_is_due_only_after_the_chosen_quiet_time() {
        let start = Instant::now();
        let idle = Idle::new(start);
        assert!(!idle.is_due(
            start + 5 * MINUTE - Duration::from_secs(1),
            5 * MINUTE,
            false
        ));
        assert!(idle.is_due(start + 5 * MINUTE, 5 * MINUTE, false));
    }

    #[test]
    fn playing_site_holds_the_clear_until_it_stops_and_then_restarts_the_quiet_time() {
        let start = Instant::now();
        let mut idle = Idle::new(start);
        idle.set_playing(true, start + MINUTE);
        assert!(!idle.is_due(start + 30 * MINUTE, 5 * MINUTE, false));
        idle.set_playing(false, start + 30 * MINUTE);
        assert!(!idle.is_due(start + 32 * MINUTE, 5 * MINUTE, false));
        assert!(idle.is_due(start + 35 * MINUTE, 5 * MINUTE, false));
    }

    #[test]
    fn running_download_holds_the_clear() {
        let start = Instant::now();
        let idle = Idle::new(start);
        assert!(!idle.is_due(start + 10 * MINUTE, 5 * MINUTE, true));
        assert!(idle.is_due(start + 10 * MINUTE, 5 * MINUTE, false));
    }

    #[test]
    fn one_clear_per_quiet_spell_until_input_returns() {
        let start = Instant::now();
        let mut idle = Idle::new(start);
        idle.cleared();
        assert!(!idle.is_due(start + 60 * MINUTE, 5 * MINUTE, false));
        idle.activity(start + 60 * MINUTE);
        assert!(idle.is_due(start + 65 * MINUTE, 5 * MINUTE, false));
    }

    #[test]
    fn repeating_the_same_playing_state_is_not_activity() {
        let start = Instant::now();
        let mut idle = Idle::new(start);
        idle.set_playing(false, start + 4 * MINUTE);
        assert!(idle.is_due(start + 5 * MINUTE, 5 * MINUTE, false));
    }
}
