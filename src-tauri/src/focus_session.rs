//! Focus sessions: a timed window in which only the chosen sites open.
//!
//! A session only ever tightens what the browser allows. It is stored device-wide in the usage
//! file and enforced by the siteview navigation gate, so it holds across relaunches. Ending it
//! early goes through the settings lock: when the lock is on, ending early is a relaxing change
//! and needs the same cooling-off as any other.

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use tauri_plugin_siteview::site::site_of_host;
use url::Url;

use crate::error::{Error, Result};

/// Shortest session the timer accepts.
pub const MIN_SECONDS: u32 = 60;
/// Longest session the timer accepts: a day.
pub const MAX_SECONDS: u32 = 24 * 60 * 60;
/// Most sites one session can allow.
pub const MAX_SITES: usize = 50;

/// A running session. `ends_at` is wall-clock Unix seconds, so a relaunch resumes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusSession {
    pub ends_at: i64,
    pub no_early_exit: bool,
    /// Registrable domains (`bbc.co.uk`), so a site's subdomains are allowed with it.
    pub allowed_sites: Vec<String>,
}

/// What the person asked for when starting a session.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusRequest {
    pub duration_seconds: u32,
    /// Hosts or addresses as typed, such as `news.bbc.co.uk` or `https://example.com/page`.
    pub allowed_sites: Vec<String>,
    pub no_early_exit: bool,
}

/// The session as the shell shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusStatus {
    pub active: bool,
    pub remaining_seconds: u64,
    pub no_early_exit: bool,
    pub allowed_sites: Vec<String>,
}

/// Builds a session that starts at `now`, or says which part of the request is invalid.
pub fn start(now: i64, request: FocusRequest) -> Result<FocusSession> {
    if !(MIN_SECONDS..=MAX_SECONDS).contains(&request.duration_seconds) {
        return Err(Error::InvalidFocusSession("duration out of range"));
    }
    let mut allowed_sites: Vec<String> = Vec::new();
    for entry in &request.allowed_sites {
        let site = normalize_site(entry)?;
        if !allowed_sites.contains(&site) {
            allowed_sites.push(site);
        }
    }
    if allowed_sites.is_empty() {
        return Err(Error::InvalidFocusSession("no sites allowed"));
    }
    if allowed_sites.len() > MAX_SITES {
        return Err(Error::InvalidFocusSession("too many sites"));
    }
    Ok(FocusSession {
        ends_at: now.saturating_add(i64::from(request.duration_seconds)),
        no_early_exit: request.no_early_exit,
        allowed_sites,
    })
}

/// True while the session still has time left.
pub fn is_active(session: &FocusSession, now: i64) -> bool {
    now < session.ends_at
}

/// The status of the stored session, or of none.
pub fn status(session: Option<&FocusSession>, now: i64) -> FocusStatus {
    match session.filter(|session| is_active(session, now)) {
        Some(session) => FocusStatus {
            active: true,
            remaining_seconds: u64::try_from(session.ends_at - now).unwrap_or(0),
            no_early_exit: session.no_early_exit,
            allowed_sites: session.allowed_sites.clone(),
        },
        None => FocusStatus {
            active: false,
            remaining_seconds: 0,
            no_early_exit: false,
            allowed_sites: Vec::new(),
        },
    }
}

/// Whether a page on `host` may open. Outside a session every host may.
pub fn permits(session: Option<&FocusSession>, now: i64, host: &str) -> bool {
    match session.filter(|session| is_active(session, now)) {
        None => true,
        Some(session) => {
            let site = site_of_host(host);
            session.allowed_sites.contains(&site)
        }
    }
}
/// The compact policy snapshot sent to native mobile navigation delegates.
pub fn gate_snapshot(
    session: Option<&FocusSession>,
    now_unix_ms: i64,
) -> tauri_plugin_siteview::FocusGateSnapshot {
    let active = session.is_some_and(|session| session.ends_at.saturating_mul(1000) > now_unix_ms);
    tauri_plugin_siteview::FocusGateSnapshot {
        allowed_sites: if active {
            session
                .map(|session| session.allowed_sites.clone())
                .unwrap_or_default()
        } else {
            Vec::new()
        },
        expires_at_unix_ms: session.map_or(0, |session| session.ends_at.saturating_mul(1000)),
        active,
    }
}

/// Shared pure decision used by the desktop navigation closure and native snapshot tests.
pub fn snapshot_permits(
    snapshot: &tauri_plugin_siteview::FocusGateSnapshot,
    now_unix_ms: i64,
    host: &str,
) -> bool {
    !snapshot.active
        || now_unix_ms >= snapshot.expires_at_unix_ms
        || snapshot.allowed_sites.contains(&site_of_host(host))
}

#[cfg(test)]
mod gate_snapshot_tests {
    use super::*;

    #[test]
    fn snapshot_gate_matches_registrable_domains_and_expires_fail_open() {
        let session = start(
            1_000,
            FocusRequest {
                duration_seconds: MIN_SECONDS,
                allowed_sites: vec!["example.co.uk".into()],
                no_early_exit: false,
            },
        )
        .expect("valid focus session");
        let snapshot = gate_snapshot(Some(&session), 1_000_000);
        assert!(snapshot_permits(&snapshot, 1_000_001, "news.example.co.uk"));
        assert!(!snapshot_permits(&snapshot, 1_000_001, "other.test"));
        assert!(snapshot_permits(&snapshot, 1_060_000, "other.test"));
        assert!(snapshot_permits(&gate_snapshot(None, 1), 1, "other.test"));
    }
}

/// Refuses an early end when the session forbids it. A session that has run out needs no end.
pub fn check_end_allowed(session: Option<&FocusSession>, now: i64) -> Result<()> {
    match session.filter(|session| is_active(session, now)) {
        Some(session) if session.no_early_exit => Err(Error::FocusSessionLocked),
        _ => Ok(()),
    }
}

/// Turns what the person typed into the registrable domain it names.
pub fn normalize_site(input: &str) -> Result<String> {
    let text = input.trim().to_ascii_lowercase();
    if text.is_empty() {
        return Err(Error::InvalidFocusSession("empty site"));
    }
    let with_scheme = if text.contains("://") {
        text
    } else {
        format!("https://{text}")
    };
    let url =
        Url::parse(&with_scheme).map_err(|_| Error::InvalidFocusSession("unreadable site"))?;
    let host = url
        .host_str()
        .ok_or(Error::InvalidFocusSession("unreadable site"))?;
    if host.parse::<IpAddr>().is_err() && !host.contains('.') {
        return Err(Error::InvalidFocusSession("site needs a domain"));
    }
    Ok(site_of_host(host))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000_000;

    fn request(seconds: u32, sites: &[&str], no_early_exit: bool) -> FocusRequest {
        FocusRequest {
            duration_seconds: seconds,
            allowed_sites: sites.iter().map(|site| (*site).to_owned()).collect(),
            no_early_exit,
        }
    }

    fn session(sites: &[&str], no_early_exit: bool) -> FocusSession {
        start(NOW, request(MIN_SECONDS, sites, no_early_exit)).expect("valid session")
    }

    #[test]
    fn normalizes_hosts_urls_and_subdomains_to_registrable_domains() {
        assert_eq!(
            normalize_site("  News.BBC.co.uk ").ok().as_deref(),
            Some("bbc.co.uk")
        );
        assert_eq!(
            normalize_site("https://m.youtube.com/watch?v=1")
                .ok()
                .as_deref(),
            Some("youtube.com")
        );
        assert_eq!(
            normalize_site("example.com:8443/path").ok().as_deref(),
            Some("example.com")
        );
    }

    #[test]
    fn rejects_empty_and_domainless_sites() {
        assert!(normalize_site("   ").is_err());
        assert!(normalize_site("localhost").is_err());
        assert!(normalize_site("not a host").is_err());
    }

    #[test]
    fn accepts_an_ip_address_as_its_own_site() {
        assert_eq!(
            normalize_site("http://192.168.1.10/").ok().as_deref(),
            Some("192.168.1.10")
        );
    }

    #[test]
    fn start_deduplicates_sites_and_sets_the_end_time() {
        let built = start(NOW, request(300, &["bbc.co.uk", "news.bbc.co.uk"], false))
            .expect("valid session");
        assert_eq!(built.allowed_sites, vec!["bbc.co.uk".to_owned()]);
        assert_eq!(built.ends_at, NOW + 300);
    }

    #[test]
    fn start_refuses_durations_outside_the_bounds() {
        assert!(start(NOW, request(MIN_SECONDS - 1, &["a.com"], false)).is_err());
        assert!(start(NOW, request(MAX_SECONDS + 1, &["a.com"], false)).is_err());
        assert!(start(NOW, request(MAX_SECONDS, &["a.com"], false)).is_ok());
    }

    #[test]
    fn start_refuses_empty_and_oversized_site_lists() {
        assert!(start(NOW, request(300, &[], false)).is_err());
        let many: Vec<String> = (0..=MAX_SITES)
            .map(|index| format!("site{index}.com"))
            .collect();
        let refs: Vec<&str> = many.iter().map(String::as_str).collect();
        assert!(start(NOW, request(300, &refs, false)).is_err());
    }

    #[test]
    fn permits_only_listed_sites_while_active() {
        let active = session(&["bbc.co.uk"], false);
        assert!(permits(Some(&active), NOW, "www.bbc.co.uk"));
        assert!(permits(Some(&active), NOW, "bbc.co.uk"));
        assert!(!permits(Some(&active), NOW, "example.com"));
        assert!(!permits(Some(&active), NOW, "bbc.co.uk.evil.com"));
    }

    #[test]
    fn permits_everything_without_a_session_or_after_it_ends() {
        let active = session(&["bbc.co.uk"], false);
        assert!(permits(None, NOW, "example.com"));
        assert!(permits(Some(&active), active.ends_at, "example.com"));
    }

    #[test]
    fn status_reports_remaining_time_and_clears_when_over() {
        let active = session(&["bbc.co.uk"], true);
        let running = status(Some(&active), NOW + 10);
        assert!(running.active);
        assert_eq!(running.remaining_seconds, u64::from(MIN_SECONDS) - 10);
        assert!(running.no_early_exit);
        let over = status(Some(&active), active.ends_at);
        assert!(!over.active);
        assert_eq!(over.remaining_seconds, 0);
        assert!(over.allowed_sites.is_empty());
    }

    #[test]
    fn early_end_is_refused_only_for_no_early_exit_sessions_that_are_running() {
        let strict = session(&["bbc.co.uk"], true);
        let relaxed = session(&["bbc.co.uk"], false);
        assert!(matches!(
            check_end_allowed(Some(&strict), NOW),
            Err(Error::FocusSessionLocked)
        ));
        assert!(check_end_allowed(Some(&relaxed), NOW).is_ok());
        assert!(check_end_allowed(Some(&strict), strict.ends_at).is_ok());
        assert!(check_end_allowed(None, NOW).is_ok());
    }
}
