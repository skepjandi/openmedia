//! The entry point for a collector refresh that no window started (an OS background task). The
//! native side (WorkManager on Android, BGAppRefreshTask on iOS) calls [`run_due`] with the app data
//! folder and the time it was granted, then draws the widgets from the snapshot it returns.
//!
//! Only the active profile is refreshed, from its own collectors database. The Pro answer is the
//! last one the store gave, kept in the app data folder; none known means the free tier. Sinks and
//! their credentials are not touched, and a collector that reads rendered pages waits for the app
//! to be open. `docs/wiki/collectors.md` has the rules.

use std::path::Path;
use std::time::Duration;

use crate::collectors::background::BackgroundRuntime;
use crate::collectors::local_widgets::WidgetsState;
use crate::collectors::{Collectors, now};
use crate::entitlement::last_known_pro;
use crate::error::{Error, Result};
use crate::profiles::Profiles;

/// What a background pass did, for the native side.
#[derive(Debug)]
pub struct Summary {
    pub ran: Vec<String>,
    /// Due collectors that refresh only while the app is open.
    pub skipped: Vec<String>,
    /// The JSON the home-screen widgets read, rewritten from what is stored now.
    pub snapshot: String,
}

/// Runs the due collectors of the active profile that need no hidden page view, for at most
/// `budget`, and returns the widget snapshot. `widget_state` is the native side's local-widget
/// state (what the siteview plugin's `widget_state_get` returns), so the snapshot keeps it.
pub async fn run_due(
    data_dir: &Path,
    budget: Duration,
    widget_state: Option<&str>,
) -> Result<Summary> {
    if !Profiles::exists_in(data_dir) {
        return Err(Error::Collector(
            "the app has not been opened yet, so there is nothing to refresh".into(),
        ));
    }
    let profiles = Profiles::load(data_dir.to_path_buf())?;
    let collectors = Collectors::load(profiles.active_collectors_file()?)?;
    let pro = last_known_pro(data_dir);
    let state = WidgetsState::parse(widget_state)?;
    let run = collectors
        .run_due_background(&BackgroundRuntime, pro, budget)
        .await?;
    let snapshot = collectors.widget_snapshot_with_state(pro, now(), &state)?;
    Ok(Summary {
        ran: run.ran,
        skipped: run.skipped,
        snapshot: serde_json::to_string(&snapshot)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Theme;
    use crate::profiles::ProfileInput;

    #[test]
    fn nothing_is_created_before_the_app_has_run_once() {
        let dir = tempfile::tempdir().unwrap();
        let outcome = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(run_due(dir.path(), Duration::from_secs(1), None));
        assert!(outcome.is_err());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_background_run_opens_only_the_active_profiles_collectors() {
        let dir = tempfile::tempdir().unwrap();
        let profiles = Profiles::load(dir.path().to_path_buf()).unwrap();
        let first = profiles.active().unwrap();
        let first_file = profiles.active_collectors_file().unwrap();
        let list = profiles
            .create(
                ProfileInput {
                    name: "Work".into(),
                    icon: None,
                },
                None,
                Theme::System,
            )
            .unwrap();
        let work = list
            .profiles
            .iter()
            .find(|profile| profile.id != first)
            .unwrap()
            .id;
        profiles.set_active(work).unwrap();
        let work_file = profiles.active_collectors_file().unwrap();
        assert_ne!(first_file, work_file);
        assert!(work_file.starts_with(dir.path().join("profile-data")));
        assert_eq!(first_file, dir.path().join("collectors.db"));
    }

    #[test]
    fn the_last_known_plan_is_free_until_the_store_has_answered() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!crate::entitlement::last_known_pro(dir.path()));
        std::fs::write(dir.path().join("entitlement.cache"), "garbage").unwrap();
        assert!(!crate::entitlement::last_known_pro(dir.path()));
        std::fs::write(dir.path().join("entitlement.cache"), "pro").unwrap();
        assert!(crate::entitlement::last_known_pro(dir.path()));
    }
}
