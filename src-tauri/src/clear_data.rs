//! Idle auto-clear. After the chosen time with no input in the shell, with no site playing media,
//! no site in front and no download running, the active profile's cache is cleared once per quiet
//! spell. The countdown is stored in the profile's library, so a restart neither restarts it nor
//! forgets a clear. The decision is pure and tested; the desktop watcher reads state and calls the
//! plugin.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(desktop)]
use std::thread;
#[cfg(desktop)]
use std::time::Duration;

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

/// The stored countdown: when input last arrived (unix seconds) and whether the quiet spell that
/// began then has already been cleared.
#[cfg(desktop)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Countdown {
    pub last_input: u64,
    pub cleared: bool,
}

/// What the watcher does on one tick.
#[cfg(desktop)]
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// Nothing to record and nothing due.
    Wait,
    /// Something is in use: restart the countdown at this tick.
    Input,
    /// The quiet time has passed and this spell is not cleared yet.
    Clear,
}

/// Decides one tick. `busy` covers media, downloads and a site in front; while it holds, the
/// countdown restarts, so it runs out only after the last busy tick.
#[cfg(desktop)]
pub fn step(countdown: Countdown, now: u64, idle_secs: u64, busy: bool) -> Step {
    if busy {
        Step::Input
    } else if countdown.cleared || now.saturating_sub(countdown.last_input) < idle_secs {
        Step::Wait
    } else {
        Step::Clear
    }
}

/// Unix seconds now. A clock before 1970 reads as 0, which only makes the countdown start late.
pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// Whether a site is playing media. Set by the shell from the page script's reports.
pub struct AutoClear {
    media_playing: AtomicBool,
}

impl Default for AutoClear {
    fn default() -> Self {
        Self {
            media_playing: AtomicBool::new(false),
        }
    }
}

impl AutoClear {
    pub fn set_playing(&self, playing: bool) {
        self.media_playing.store(playing, Ordering::Relaxed);
    }

    #[cfg(desktop)]
    fn playing(&self) -> bool {
        self.media_playing.load(Ordering::Relaxed)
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
    let library = app.state::<Library>();
    let Ok(minutes) = library.auto_clear_idle_minutes() else {
        return;
    };
    if minutes == 0 {
        return;
    }
    let Ok(countdown) = library.auto_clear_countdown() else {
        return;
    };
    let now = unix_now();
    let busy =
        app.state::<AutoClear>().playing() || downloading(app) || app.siteview().site_in_front();
    match step(countdown, now, u64::from(minutes) * 60, busy) {
        Step::Wait => {}
        Step::Input => {
            if let Err(error) = library.note_auto_clear_input(now) {
                eprintln!("auto-clear: could not record activity: {error}");
            }
        }
        Step::Clear => {
            let Ok(profile) = library.profile_id() else {
                return;
            };
            let Ok(favorites) = library.favorite_store_ids() else {
                return;
            };
            let mut stores = vec![profile.to_string()];
            stores.extend(favorites.into_iter().map(|store| store.to_string()));
            let request = ClearBrowsingRequest {
                site: None,
                kinds: vec![DataKind::Cache],
                since: None,
                stores,
            };
            if app.siteview().clear_browsing(request).is_err() {
                return;
            }
            if let Err(error) = library.mark_auto_clear_cleared(countdown.last_input) {
                eprintln!("auto-clear: could not record the clear: {error}");
            }
        }
    }
}

#[cfg(desktop)]
fn downloading(app: &AppHandle) -> bool {
    app.state::<downloads::Manager>()
        .list()
        .iter()
        .any(|download| {
            matches!(
                download.status,
                downloads::Status::Queued | downloads::Status::Downloading
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDLE: u64 = 5 * 60;

    fn fresh(last_input: u64) -> Countdown {
        Countdown {
            last_input,
            cleared: false,
        }
    }

    #[test]
    fn clear_is_due_only_after_the_chosen_quiet_time() {
        assert_eq!(
            step(fresh(1_000), 1_000 + IDLE - 1, IDLE, false),
            Step::Wait
        );
        assert_eq!(step(fresh(1_000), 1_000 + IDLE, IDLE, false), Step::Clear);
    }

    #[test]
    fn busy_tick_restarts_the_countdown() {
        assert_eq!(
            step(fresh(1_000), 1_000 + 3 * IDLE, IDLE, true),
            Step::Input
        );
    }

    #[test]
    fn one_clear_per_quiet_spell_until_input_returns() {
        let cleared = Countdown {
            last_input: 1_000,
            cleared: true,
        };
        assert_eq!(step(cleared, 1_000 + 10 * IDLE, IDLE, false), Step::Wait);
        assert_eq!(step(fresh(2_000), 2_000 + IDLE, IDLE, false), Step::Clear);
    }

    #[test]
    fn closed_time_counts_as_idle() {
        assert_eq!(
            step(fresh(1_000), 1_000 + 10 * IDLE, IDLE, false),
            Step::Clear
        );
    }

    #[test]
    fn a_clock_that_moved_backwards_waits_instead_of_clearing() {
        assert_eq!(step(fresh(5_000), 1_000, IDLE, false), Step::Wait);
    }
}
