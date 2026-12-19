//! The per-favorite "require unlock" lock. A locked favorite covers its site until the device
//! owner proves it is them: on a cold open, on a session restored at launch, and when the app
//! comes back after it was away for a while. While the app is away every locked session is
//! covered natively, so the app switcher shows no page.
//!
//! The unlock is kept in memory, per site: a restart needs it again, and unlocking one favorite
//! does not unlock a favorite on another site. It is a convenience lock on a device the user
//! owns, not a boundary against someone who already has the device unlocked.
//!
//! Sessions do not know their favorite, so a session is matched to a locked site by the page it
//! opens. Every page on a locked site is covered, not only the favorite's own address.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use tauri_plugin_siteview::{site::site_of_host, validate::parse_web_url};

use crate::library::{Favorite, FavoriteInput};

/// How long the app may be away before a locked site asks for the owner again. A glance at the
/// app switcher and back does not ask; a few minutes away does.
pub const RESUME_IDLE_SECONDS: u64 = 60;

/// Seconds since the Unix epoch; a clock set before 1970 reads as 0.
pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// The registrable domain a favorite's address belongs to; the key a lock is kept under.
pub fn favorite_site(url: &str) -> Option<String> {
    let url = parse_web_url(url).ok()?;
    Some(site_of_host(url.host_str().unwrap_or_default()))
}

/// The sites whose lock would be lost by saving `next` over `current`: a locked favorite that
/// is removed, or saved without its lock, and no favorite left on that site with a lock.
pub fn dropped_locks(current: &[Favorite], next: &[FavoriteInput]) -> Vec<String> {
    let kept: HashSet<String> = next
        .iter()
        .filter(|input| input.lock)
        .filter_map(|input| favorite_site(&input.url))
        .collect();
    let mut dropped: Vec<String> = current
        .iter()
        .filter(|favorite| favorite.lock)
        .filter_map(|favorite| favorite_site(&favorite.url))
        .filter(|site| !kept.contains(site))
        .collect();
    dropped.sort();
    dropped.dedup();
    dropped
}

/// Whether a site whose owner check last passed at `unlocked_at` must ask again now. The app
/// was left at `left_at`: a check passed before that is spent once the idle period has run.
pub fn needs_unlock(unlocked_at: Option<u64>, left_at: Option<u64>, now: u64) -> bool {
    let Some(unlocked_at) = unlocked_at else {
        return true;
    };
    match left_at {
        Some(left_at) if left_at >= unlocked_at => {
            now.saturating_sub(left_at) >= RESUME_IDLE_SECONDS
        }
        _ => false,
    }
}

/// The lock state: which sessions show a locked site, which sites the owner unlocked and when,
/// and whether the app is away. The usage limit's closed sessions share the native cover, so
/// they are tracked here too; see [`FavoriteLocks::shielded`].
#[derive(Default)]
pub struct FavoriteLocks {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// The locked site each session shows.
    sessions: HashMap<String, String>,
    /// The sessions the usage limit has closed for the day.
    usage_closed: HashSet<String>,
    /// When each locked site's owner check last passed.
    unlocked_at: HashMap<String, u64>,
    /// When the app was last left.
    left_at: Option<u64>,
    /// Whether the app is away now: every locked session stays covered until it is back.
    away: bool,
}

impl FavoriteLocks {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records the locked site a session shows, or that it shows an unlocked page.
    pub fn register(&self, session: &str, locked_site: Option<String>) {
        let mut state = self.state();
        match locked_site {
            Some(site) => {
                state.sessions.insert(session.to_owned(), site);
            }
            None => {
                state.sessions.remove(session);
            }
        }
    }

    pub fn set_usage_closed(&self, session: &str, closed: bool) {
        let mut state = self.state();
        if closed {
            state.usage_closed.insert(session.to_owned());
        } else {
            state.usage_closed.remove(session);
        }
    }

    /// Whether the session's native view must stay covered: the usage limit closed it, or its
    /// locked site needs the owner.
    pub fn shielded(&self, session: &str, now: u64) -> bool {
        let state = self.state();
        state.usage_closed.contains(session) || state.needs_unlock(session, now)
    }

    /// Whether a session shows a locked site the owner has not unlocked for this visit.
    pub fn cover_needed(&self, session: &str, now: u64) -> bool {
        self.state().needs_unlock(session, now)
    }

    pub fn site_of(&self, session: &str) -> Option<String> {
        self.state().sessions.get(session).cloned()
    }

    pub fn sessions_of(&self, site: &str) -> Vec<String> {
        self.state()
            .sessions
            .iter()
            .filter(|(_, locked)| locked.as_str() == site)
            .map(|(session, _)| session.clone())
            .collect()
    }

    pub fn locked_sessions(&self) -> Vec<String> {
        self.state().sessions.keys().cloned().collect()
    }

    /// Forgets the sessions whose site no longer has a locked favorite; returns them.
    pub fn forget_sites_not_in(&self, locked_sites: &[String]) -> Vec<String> {
        let mut released = Vec::new();
        self.state().sessions.retain(|session, site| {
            let keep = locked_sites.contains(site);
            if !keep {
                released.push(session.clone());
            }
            keep
        });
        released
    }

    pub fn unlock(&self, site: &str, now: u64) {
        self.state().unlocked_at.insert(site.to_owned(), now);
    }

    pub fn leave(&self, now: u64) {
        let mut state = self.state();
        state.away = true;
        state.left_at = Some(now);
    }

    pub fn resume(&self) {
        self.state().away = false;
    }
}

impl State {
    fn needs_unlock(&self, session: &str, now: u64) -> bool {
        let Some(site) = self.sessions.get(session) else {
            return false;
        };
        self.away || needs_unlock(self.unlocked_at.get(site).copied(), self.left_at, now)
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn favorite(url: &str, lock: bool) -> Favorite {
        Favorite {
            id: Uuid::new_v4(),
            name: "Name".to_owned(),
            url: url.to_owned(),
            icon: None,
            notify: true,
            landing: None,
            folder: None,
            store_id: None,
            separate_sign_in: false,
            lock,
        }
    }

    fn input(url: &str, lock: bool) -> FavoriteInput {
        FavoriteInput {
            id: None,
            name: "Name".to_owned(),
            url: url.to_owned(),
            notify: true,
            landing: None,
            folder: None,
            separate_sign_in: false,
            lock,
        }
    }

    #[test]
    fn a_cold_open_always_asks() {
        assert!(needs_unlock(None, None, 100));
        assert!(needs_unlock(None, Some(50), 100));
    }

    #[test]
    fn an_unlock_holds_while_the_app_stays_in_front() {
        assert!(!needs_unlock(Some(100), None, 10_000));
    }

    #[test]
    fn a_short_absence_does_not_ask_again() {
        assert!(!needs_unlock(
            Some(100),
            Some(200),
            200 + RESUME_IDLE_SECONDS - 1
        ));
    }

    #[test]
    fn an_absence_of_the_idle_period_asks_again() {
        assert!(needs_unlock(
            Some(100),
            Some(200),
            200 + RESUME_IDLE_SECONDS
        ));
    }

    #[test]
    fn leaving_before_the_unlock_does_not_spend_it() {
        assert!(!needs_unlock(Some(300), Some(200), 10_000));
    }

    #[test]
    fn a_session_is_covered_only_while_its_site_needs_the_owner() {
        let locks = FavoriteLocks::default();
        locks.register("a", Some("bank.example".to_owned()));
        locks.register("b", Some("news.example".to_owned()));
        locks.unlock("bank.example", 100);
        assert!(!locks.shielded("a", 110));
        assert!(locks.shielded("b", 110));
    }

    #[test]
    fn a_closed_session_stays_covered_after_an_unlock() {
        let locks = FavoriteLocks::default();
        locks.register("a", Some("bank.example".to_owned()));
        locks.unlock("bank.example", 100);
        locks.set_usage_closed("a", true);
        assert!(locks.shielded("a", 110));
        locks.set_usage_closed("a", false);
        assert!(!locks.shielded("a", 110));
    }

    #[test]
    fn leaving_covers_every_locked_session_until_the_app_is_back() {
        let locks = FavoriteLocks::default();
        locks.register("a", Some("bank.example".to_owned()));
        locks.unlock("bank.example", 100);
        locks.leave(200);
        assert!(locks.shielded("a", 201));
        locks.resume();
        assert!(!locks.shielded("a", 201));
    }

    #[test]
    fn an_unlocked_page_is_never_covered() {
        let locks = FavoriteLocks::default();
        locks.register("a", None);
        locks.leave(200);
        assert!(!locks.shielded("a", 201));
    }

    #[test]
    fn dropping_a_lock_on_one_site_names_only_that_site() {
        let current = [
            favorite("https://bank.example/", true),
            favorite("https://news.example/", true),
        ];
        let next = [input("https://news.example/", true)];
        assert_eq!(dropped_locks(&current, &next), ["bank.example"]);
    }

    #[test]
    fn a_site_with_another_locked_favorite_keeps_its_lock() {
        let current = [
            favorite("https://bank.example/", true),
            favorite("https://bank.example/cards", true),
        ];
        let next = [input("https://bank.example/cards", true)];
        assert!(dropped_locks(&current, &next).is_empty());
    }

    #[test]
    fn removing_an_unlocked_favorite_drops_nothing() {
        let current = [favorite("https://news.example/", false)];
        assert!(dropped_locks(&current, &[]).is_empty());
    }

    #[test]
    fn removing_a_locked_favorite_is_a_dropped_lock() {
        let current = [favorite("https://bank.example/", true)];
        assert_eq!(dropped_locks(&current, &[]), ["bank.example"]);
    }
}
