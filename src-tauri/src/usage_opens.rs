//! Opt-in controls on how often and how long a site is opened: a daily budget of opens, a longest
//! foreground session and a shortest gap between two sessions.
//!
//! Like every other usage rule they belong to the device, not to a profile, and they are off until
//! the user sets one. What counts as an open, and when a session ends, is decided by the shell
//! (`src/features/stats/opens.ts`, documented in `docs/wiki/ui-design.md`); this module only keeps
//! the numbers: which controls a site carries, how many opens each had on each local day, and when
//! each last had foreground time.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::usage_lock::{limit_relaxed, pause_relaxed};

/// The largest daily open budget the app stores.
pub const MAX_DAILY_OPENS: u32 = 1000;
/// A foreground time older than this can no longer matter to a gap, which is at most a day.
const KEEP_FOREGROUND_SECONDS: i64 = 30 * 86_400;
/// A session length or a gap is at most one day.
pub const MAX_OPEN_CONTROL_SECONDS: u32 = 86_400;

/// What the user set for one site; `None` leaves that control off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpenPolicy {
    /// How many times the site may be opened in one local day.
    #[serde(default)]
    pub daily_limit: Option<u32>,
    /// How long one foreground session may last, in seconds.
    #[serde(default)]
    pub session_seconds: Option<u32>,
    /// How long the site must have been out of the foreground before it opens again, in seconds.
    #[serde(default)]
    pub minimum_gap_seconds: Option<u32>,
}

/// The open controls of every site that has any, keyed by host.
pub type OpenPolicies = BTreeMap<String, OpenPolicy>;

impl OpenPolicy {
    /// A policy with no control set: saving it removes the site's policy.
    pub fn is_unset(&self) -> bool {
        self.daily_limit.is_none()
            && self.session_seconds.is_none()
            && self.minimum_gap_seconds.is_none()
    }

    pub fn check(&self) -> Result<()> {
        if self
            .daily_limit
            .is_some_and(|limit| limit == 0 || limit > MAX_DAILY_OPENS)
        {
            return Err(Error::InvalidUsage(
                "a daily open budget must be between 1 and 1000",
            ));
        }
        if [self.session_seconds, self.minimum_gap_seconds]
            .into_iter()
            .flatten()
            .any(|seconds| seconds == 0 || seconds > MAX_OPEN_CONTROL_SECONDS)
        {
            return Err(Error::InvalidUsage(
                "a session length or gap must be between 1 and 86400 seconds",
            ));
        }
        Ok(())
    }

    /// True when `new` allows more than `old` did: a bigger or dropped budget or session length,
    /// a shorter or dropped gap, or a policy removed outright. The settings lock refuses these.
    pub fn relaxed_by(old: Option<&OpenPolicy>, new: &OpenPolicy) -> bool {
        old.is_some_and(|old| {
            limit_relaxed(old.daily_limit, new.daily_limit)
                || limit_relaxed(old.session_seconds, new.session_seconds)
                || pause_relaxed(old.minimum_gap_seconds, new.minimum_gap_seconds)
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OpenBlock {
    /// Today's budget of opens is used up.
    DailyLimit,
    /// The site was in the foreground too recently.
    MinimumGap,
}

/// Whether one open may go ahead, and what the user should be told when it may not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenDecision {
    pub allowed: bool,
    /// Opens counted today for the site, this one included when it was allowed.
    pub opens_today: u32,
    pub blocked_by: Option<OpenBlock>,
    /// Seconds until a `MinimumGap` block ends; 0 otherwise.
    pub wait_seconds: u32,
}

/// What has happened so far: opens per local day and policy key, and the Unix second of the last
/// foreground time of each site that has a gap. Only sites that carry a policy are kept.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OpenLog {
    #[serde(default)]
    opens: BTreeMap<String, BTreeMap<String, u32>>,
    #[serde(default)]
    foreground_ends: BTreeMap<String, i64>,
}

impl OpenLog {
    /// Opens counted on `day` for each policy key, for the settings screen.
    pub fn opens_on(&self, day: &str) -> BTreeMap<String, u32> {
        self.opens.get(day).cloned().unwrap_or_default()
    }

    /// Judges one open of `host` at Unix second `now` without counting it. The policies that
    /// apply are the site's own and those of the domains around it, so a subdomain never
    /// escapes a budget set on its parent.
    pub fn decide(
        &self,
        policies: &OpenPolicies,
        same_site: impl Fn(&str, &str) -> bool,
        day: &str,
        host: &str,
        now: i64,
    ) -> OpenDecision {
        let mut decision = OpenDecision {
            allowed: true,
            opens_today: 0,
            blocked_by: None,
            wait_seconds: 0,
        };
        for (key, policy) in policies.iter().filter(|(key, _)| same_site(host, key)) {
            let opens = self.count(day, key);
            decision.opens_today = decision.opens_today.max(opens);
            if policy.daily_limit.is_some_and(|limit| opens >= limit) {
                decision.allowed = false;
                decision.blocked_by = Some(OpenBlock::DailyLimit);
                decision.wait_seconds = 0;
            } else if decision.blocked_by != Some(OpenBlock::DailyLimit) {
                let wait = self.wait_for(key, policy, now);
                if wait > 0 {
                    decision.allowed = false;
                    decision.blocked_by = Some(OpenBlock::MinimumGap);
                    decision.wait_seconds = decision.wait_seconds.max(wait);
                }
            }
        }
        decision
    }

    /// Counts one allowed open of `host` against every policy that applies and returns the
    /// highest count today. Days older than `retained_days` before the newest are dropped.
    pub fn count_open(
        &mut self,
        policies: &OpenPolicies,
        same_site: impl Fn(&str, &str) -> bool,
        day: &str,
        host: &str,
        keep: impl Fn(&str) -> bool,
    ) -> u32 {
        let mut highest = 0;
        for key in policies.keys().filter(|key| same_site(host, key)) {
            let opens = self
                .opens
                .entry(day.to_owned())
                .or_default()
                .entry(key.clone())
                .or_default();
            *opens = opens.saturating_add(1);
            highest = highest.max(*opens);
        }
        self.opens.retain(|stored, _| keep(stored));
        highest
    }

    /// Notes foreground time for `host` at Unix second `now`, for every gap that applies.
    pub fn note_foreground(
        &mut self,
        policies: &OpenPolicies,
        same_site: impl Fn(&str, &str) -> bool,
        host: &str,
        now: i64,
    ) -> bool {
        let mut changed = false;
        let before = self.foreground_ends.len();
        self.foreground_ends
            .retain(|_, ended| now.saturating_sub(*ended) <= KEEP_FOREGROUND_SECONDS);
        changed |= before != self.foreground_ends.len();
        for (key, policy) in policies.iter().filter(|(key, _)| same_site(host, key)) {
            if policy.minimum_gap_seconds.is_some()
                && self.foreground_ends.insert(key.clone(), now) != Some(now)
            {
                changed = true;
            }
        }
        changed
    }

    /// Forgets every count and every foreground time, as clearing the usage numbers does.
    pub fn clear(&mut self) {
        self.opens.clear();
        self.foreground_ends.clear();
    }

    fn count(&self, day: &str, key: &str) -> u32 {
        self.opens
            .get(day)
            .and_then(|keys| keys.get(key))
            .copied()
            .unwrap_or(0)
    }

    fn wait_for(&self, key: &str, policy: &OpenPolicy, now: i64) -> u32 {
        let (Some(gap), Some(ended)) = (
            policy.minimum_gap_seconds,
            self.foreground_ends.get(key).copied(),
        ) else {
            return 0;
        };
        let elapsed = now.saturating_sub(ended).max(0);
        u32::try_from((i64::from(gap) - elapsed).max(0)).unwrap_or(gap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(host: &str, key: &str) -> bool {
        host == key || host.ends_with(&format!(".{key}"))
    }

    fn budget(opens: u32) -> OpenPolicy {
        OpenPolicy {
            daily_limit: Some(opens),
            ..OpenPolicy::default()
        }
    }

    fn gap(seconds: u32) -> OpenPolicy {
        OpenPolicy {
            minimum_gap_seconds: Some(seconds),
            ..OpenPolicy::default()
        }
    }

    fn policies(entries: &[(&str, OpenPolicy)]) -> OpenPolicies {
        entries
            .iter()
            .map(|(host, policy)| ((*host).to_owned(), policy.clone()))
            .collect()
    }

    #[test]
    fn a_site_without_a_policy_is_always_allowed_and_never_counted() {
        let mut log = OpenLog::default();
        let none = OpenPolicies::new();
        let decision = log.decide(&none, same, "2026-12-15", "a.com", 100);
        assert!(decision.allowed);
        assert_eq!(decision.opens_today, 0);
        assert_eq!(
            log.count_open(&none, same, "2026-12-15", "a.com", |_| true),
            0
        );
        assert!(log.opens_on("2026-12-15").is_empty());
    }

    #[test]
    fn the_budget_blocks_the_open_after_the_last_allowed_one() {
        let mut log = OpenLog::default();
        let rules = policies(&[("a.com", budget(2))]);
        for expected in 1..=2 {
            assert!(log.decide(&rules, same, "2026-12-15", "a.com", 0).allowed);
            assert_eq!(
                log.count_open(&rules, same, "2026-12-15", "a.com", |_| true),
                expected
            );
        }
        let blocked = log.decide(&rules, same, "2026-12-15", "a.com", 0);
        assert!(!blocked.allowed);
        assert_eq!(blocked.blocked_by, Some(OpenBlock::DailyLimit));
        assert_eq!(blocked.opens_today, 2);
        assert!(log.decide(&rules, same, "2026-12-16", "a.com", 0).allowed);
    }

    #[test]
    fn a_subdomain_shares_the_budget_of_its_parent() {
        let mut log = OpenLog::default();
        let rules = policies(&[("a.com", budget(1))]);
        log.count_open(&rules, same, "2026-12-15", "m.a.com", |_| true);
        assert!(!log.decide(&rules, same, "2026-12-15", "a.com", 0).allowed);
    }

    #[test]
    fn the_gap_counts_from_the_last_foreground_time() {
        let mut log = OpenLog::default();
        let rules = policies(&[("a.com", gap(300))]);
        assert!(
            log.decide(&rules, same, "2026-12-15", "a.com", 1000)
                .allowed
        );
        assert!(log.note_foreground(&rules, same, "a.com", 1000));
        let early = log.decide(&rules, same, "2026-12-15", "a.com", 1100);
        assert_eq!(early.blocked_by, Some(OpenBlock::MinimumGap));
        assert_eq!(early.wait_seconds, 200);
        assert!(
            log.decide(&rules, same, "2026-12-15", "a.com", 1300)
                .allowed
        );
        assert!(
            log.decide(&rules, same, "2026-12-15", "b.com", 1100)
                .allowed
        );
    }

    #[test]
    fn a_clock_set_back_waits_at_most_the_gap() {
        let mut log = OpenLog::default();
        let rules = policies(&[("a.com", gap(300))]);
        log.note_foreground(&rules, same, "a.com", 10_000);
        let decision = log.decide(&rules, same, "2026-12-15", "a.com", 0);
        assert_eq!(decision.wait_seconds, 300);
    }

    #[test]
    fn the_budget_outranks_the_gap() {
        let mut log = OpenLog::default();
        let both = OpenPolicy {
            daily_limit: Some(1),
            minimum_gap_seconds: Some(60),
            ..OpenPolicy::default()
        };
        let rules = policies(&[("a.com", both)]);
        log.count_open(&rules, same, "2026-12-15", "a.com", |_| true);
        log.note_foreground(&rules, same, "a.com", 10);
        let decision = log.decide(&rules, same, "2026-12-15", "a.com", 20);
        assert_eq!(decision.blocked_by, Some(OpenBlock::DailyLimit));
        assert_eq!(decision.wait_seconds, 0);
    }

    #[test]
    fn foreground_time_is_kept_only_for_sites_with_a_gap() {
        let mut log = OpenLog::default();
        let rules = policies(&[("a.com", budget(3))]);
        assert!(!log.note_foreground(&rules, same, "a.com", 10));
        assert!(log.foreground_ends.is_empty());
    }

    #[test]
    fn old_foreground_times_are_dropped() {
        let mut log = OpenLog::default();
        let rules = policies(&[("a.com", gap(60)), ("b.com", gap(60))]);
        log.note_foreground(&rules, same, "a.com", 0);
        log.note_foreground(&rules, same, "b.com", KEEP_FOREGROUND_SECONDS + 1);
        assert_eq!(log.foreground_ends.len(), 1);
    }

    #[test]
    fn controls_are_validated() {
        assert!(budget(1).check().is_ok());
        assert!(budget(MAX_DAILY_OPENS).check().is_ok());
        assert!(budget(0).check().is_err());
        assert!(budget(MAX_DAILY_OPENS + 1).check().is_err());
        assert!(gap(0).check().is_err());
        assert!(gap(MAX_OPEN_CONTROL_SECONDS + 1).check().is_err());
        assert!(OpenPolicy::default().check().is_ok());
    }

    #[test]
    fn only_looser_controls_count_as_relaxing() {
        let old = OpenPolicy {
            daily_limit: Some(5),
            session_seconds: Some(600),
            minimum_gap_seconds: Some(300),
        };
        assert!(!OpenPolicy::relaxed_by(None, &budget(50)));
        assert!(!OpenPolicy::relaxed_by(Some(&old), &old));
        let stricter = OpenPolicy {
            daily_limit: Some(4),
            session_seconds: Some(500),
            minimum_gap_seconds: Some(900),
        };
        assert!(!OpenPolicy::relaxed_by(Some(&old), &stricter));
        for looser in [
            OpenPolicy {
                daily_limit: Some(6),
                ..stricter.clone()
            },
            OpenPolicy {
                daily_limit: None,
                ..stricter.clone()
            },
            OpenPolicy {
                session_seconds: Some(601),
                ..stricter.clone()
            },
            OpenPolicy {
                session_seconds: None,
                ..stricter.clone()
            },
            OpenPolicy {
                minimum_gap_seconds: Some(299),
                ..stricter.clone()
            },
            OpenPolicy {
                minimum_gap_seconds: None,
                ..stricter.clone()
            },
            OpenPolicy::default(),
        ] {
            assert!(OpenPolicy::relaxed_by(Some(&old), &looser), "{looser:?}");
        }
    }
}
