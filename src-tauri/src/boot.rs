//! Starts loading the user's page while the shell is still starting.
//!
//! The shell takes a few hundred milliseconds to boot before it can ask for a page. The page does
//! not depend on the shell, so Rust opens the start page itself, at launch, and the shell adopts it
//! when it is ready. The page's network request, web process and first paint all overlap the
//! shell's own startup instead of following it.

use std::{
    net::ToSocketAddrs,
    sync::{Arc, Mutex},
};

use serde::Serialize;
use tauri::{AppHandle, EventId, Listener, async_runtime::JoinHandle};
use url::Url;
use uuid::Uuid;

use crate::commands::open_session;
use crate::error::Result;
use crate::library::{AppState, Library, Recovery};
use crate::profiles::ProfileList;
use tauri_plugin_siteview::{SESSION_ERROR_EVENT, SessionError};

/// What the shell needs to take over the page Rust already opened.
#[derive(Debug, Clone, Serialize)]
pub struct BootSession {
    pub id: String,
    pub url: String,
}

/// Everything the shell needs at startup: saved state, the opened page and any cleanup warning.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Startup {
    #[serde(flatten)]
    pub state: AppState,
    pub boot_session: Option<BootSession>,
    /// Every profile and the one in use.
    pub profiles: ProfileList,
    /// Files set aside or repaired at startup, so the shell can tell the user what happened.
    pub recovery: Vec<Recovery>,
    /// The page is a child webview beside the shell, not a native layer under it; see
    /// `tauri-plugin-siteview/src/desktop`.
    pub desktop: bool,
    /// A failed "Forget on exit" attempt. The shell can start, but the site page stays unopened.
    pub forget_warning: Option<String>,
}

/// The ad-blocking warning an open produced, if any: the page opened, but unblocked.
type Opened = Result<Option<String>>;

pub struct Boot {
    launch: Mutex<Launch>,
    startup_forget: tokio::sync::Mutex<Option<Option<String>>>,
}

/// Errors emitted before the shell has installed its event listeners.
struct EarlyError {
    listener: Option<EventId>,
    reason: Arc<Mutex<Option<tauri_plugin_siteview::FailureReason>>>,
}

fn record_first_error(
    reason: &Mutex<Option<tauri_plugin_siteview::FailureReason>>,
    error: tauri_plugin_siteview::FailureReason,
) {
    let mut recorded = reason
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    recorded.get_or_insert(error);
}

fn record_session_error(
    reason: &Mutex<Option<tauri_plugin_siteview::FailureReason>>,
    session: &str,
    error: SessionError,
) {
    if error.session == session {
        record_first_error(reason, error.reason);
    }
}

/// The start page being opened for the shell, until the shell adopts it.
struct Launch {
    session: Option<BootSession>,
    opening: Option<JoinHandle<Opened>>,
    early_error: Option<EarlyError>,
}

impl Launch {
    const IDLE: Self = Self {
        session: None,
        opening: None,
        early_error: None,
    };

    /// Begins opening the start page, if there is one.
    fn begin(app: &AppHandle, library: &Library) -> Result<Self> {
        let Some(url) = library.start_url()? else {
            return Ok(Self::IDLE);
        };
        let session = BootSession {
            id: Uuid::new_v4().to_string(),
            url,
        };
        let reason = Arc::new(Mutex::new(None));
        let captured = Arc::clone(&reason);
        let expected_session = session.id.clone();
        let listener = app.listen(SESSION_ERROR_EVENT, move |event| {
            if let Ok(error) = serde_json::from_str::<SessionError>(event.payload()) {
                record_session_error(&captured, &expected_session, error);
            }
        });
        let early_error = EarlyError {
            listener: Some(listener),
            reason,
        };
        warm_dns(&session.url);
        let opening = {
            let app = app.clone();
            let session = session.clone();
            tauri::async_runtime::spawn(async move {
                open_session(&app, session.id, session.url, None, false, None).await
            })
        };
        Ok(Self {
            session: Some(session),
            opening: Some(opening),
            early_error: Some(early_error),
        })
    }

    fn stop_listening(&mut self, app: &AppHandle) -> Option<tauri_plugin_siteview::FailureReason> {
        let early_error = self.early_error.take()?;
        if let Some(listener) = early_error.listener {
            app.unlisten(listener);
        }
        let mut reason = early_error
            .reason
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        reason.take()
    }
}

impl Boot {
    /// Runs the launch cleanup once and retains its warning across shell reloads and profile switches.
    pub async fn run_startup_forget<F>(&self, cleanup: F) -> Option<String>
    where
        F: FnOnce() -> Option<String>,
    {
        let mut outcome = self.startup_forget.lock().await;
        if let Some(warning) = outcome.as_ref() {
            return warning.clone();
        }

        let warning = cleanup();
        *outcome = Some(warning.clone());
        warning
    }

    /// Begins opening the start page, if there is one. Needs the library, recipes and ad-block
    /// state to be managed already, because the open runs at once on another thread.
    pub fn start(app: &AppHandle, library: &Library) -> Result<Self> {
        let launch = if !cfg!(desktop) && library.forget_on_exit()? {
            Launch::IDLE
        } else {
            Launch::begin(app, library)?
        };
        Ok(Self {
            launch: Mutex::new(launch),
            startup_forget: tokio::sync::Mutex::new(None),
        })
    }

    /// Opens the start page of the profile just switched to. The shell reloads and adopts it, as
    /// it does at launch.
    pub fn restart(&self, app: &AppHandle, library: &Library) -> Result<()> {
        let mut launch = self.lock();
        let _ = launch.stop_listening(app);
        *launch = Launch::IDLE;
        *launch = Launch::begin(app, library)?;
        Ok(())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Launch> {
        self.launch
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn session(&self) -> Option<BootSession> {
        self.lock().session.clone()
    }

    /// Waits for the start page's open and hands over its warning. `None` means there is nothing
    /// to adopt: `id` is not the start page, it was already adopted, or opening it failed.
    pub async fn adopt(&self, id: &str) -> Option<Option<String>> {
        let opening = {
            let mut launch = self.lock();
            if launch
                .session
                .as_ref()
                .is_none_or(|session| session.id != id)
            {
                return None;
            }
            launch.opening.take()?
        };
        opening.await.ok()?.ok()
    }

    /// Replays the first early site-view error after the shell has attached its listener.
    pub fn finish_adoption(&self, app: &AppHandle, id: &str) -> Option<SessionError> {
        let mut launch = self.lock();
        if launch
            .session
            .as_ref()
            .is_none_or(|session| session.id != id)
        {
            return None;
        }
        launch.stop_listening(app).map(|reason| SessionError {
            session: id.to_owned(),
            reason,
        })
    }
}

/// Resolves the start page's host now. The web view that will load the page needs a few hundred
/// milliseconds to start; the answer waits in the system's resolver cache by then, so the page's
/// first request does not spend a round trip on DNS. Only the host the user is about to open is
/// looked up.
fn warm_dns(url: &str) {
    let Ok(url) = Url::parse(url) else { return };
    let (Some(host), Some(port)) = (
        url.host_str().map(str::to_owned),
        url.port_or_known_default(),
    ) else {
        return;
    };
    tauri::async_runtime::spawn_blocking(move || {
        let _ = (host.as_str(), port).to_socket_addrs();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Error;

    fn boot_opening(result: Opened) -> Boot {
        Boot {
            launch: Mutex::new(Launch {
                session: Some(BootSession {
                    id: "boot".into(),
                    url: "https://www.instagram.com/".into(),
                }),
                opening: Some(tauri::async_runtime::spawn(async move { result })),
                early_error: None,
            }),
            startup_forget: tokio::sync::Mutex::new(None),
        }
    }

    fn adopt(boot: &Boot, id: &str) -> Option<Option<String>> {
        tauri::async_runtime::block_on(boot.adopt(id))
    }

    #[test]
    fn startup_forget_attempt_and_warning_are_cached_across_overlapping_loads() {
        use std::sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        };

        let boot = boot_opening(Ok(None));
        let runs = Arc::new(AtomicUsize::new(0));
        let first_runs = Arc::clone(&runs);
        let second_runs = Arc::clone(&runs);
        let warning = Some("Forget on exit failed; site data may remain.".into());
        let (first, second) = tauri::async_runtime::block_on(async {
            tokio::join!(
                boot.run_startup_forget(|| {
                    first_runs.fetch_add(1, Ordering::SeqCst);
                    warning
                }),
                boot.run_startup_forget(|| {
                    second_runs.fetch_add(1, Ordering::SeqCst);
                    None
                }),
            )
        });

        assert_eq!(runs.load(Ordering::SeqCst), 1);
        assert_eq!(first, second);
        assert_eq!(
            first,
            Some("Forget on exit failed; site data may remain.".into())
        );
    }

    #[test]
    fn startup_forget_success_is_also_only_attempted_once() {
        let boot = boot_opening(Ok(None));
        let first = tauri::async_runtime::block_on(boot.run_startup_forget(|| None));
        let second = tauri::async_runtime::block_on(
            boot.run_startup_forget(|| Some("must not rerun".into())),
        );

        assert_eq!(first, None);
        assert_eq!(second, None);
    }

    #[test]
    fn adopting_hands_over_the_open_result_once() {
        let boot = boot_opening(Ok(Some("lists failed".into())));
        assert_eq!(adopt(&boot, "boot"), Some(Some("lists failed".into())));
        assert_eq!(adopt(&boot, "boot"), None);
    }

    #[test]
    fn another_session_cannot_take_the_start_page() {
        let boot = boot_opening(Ok(None));
        assert_eq!(adopt(&boot, "other"), None);
        assert_eq!(adopt(&boot, "boot"), Some(None));
    }

    #[test]
    fn a_failed_open_leaves_nothing_to_adopt() {
        let boot = boot_opening(Err(Error::AdBlock("x".into())));
        assert_eq!(adopt(&boot, "boot"), None);
    }

    #[test]
    fn with_no_start_page_nothing_can_be_adopted() {
        let boot = Boot {
            launch: Mutex::new(Launch::IDLE),
            startup_forget: tokio::sync::Mutex::new(None),
        };
        assert!(boot.session().is_none());
        assert_eq!(adopt(&boot, "boot"), None);
    }

    #[test]
    fn early_site_errors_keep_only_the_first_reason_until_replay() {
        use tauri_plugin_siteview::FailureReason;

        let error = Mutex::new(None);
        record_first_error(&error, FailureReason::Offline);
        record_first_error(&error, FailureReason::TimedOut);
        assert_eq!(error.lock().unwrap().take(), Some(FailureReason::Offline));
        assert_eq!(error.lock().unwrap().take(), None);
    }

    #[test]
    fn only_errors_for_the_boot_session_are_replayed() {
        use tauri_plugin_siteview::FailureReason;

        let error = Mutex::new(None);
        record_session_error(
            &error,
            "boot",
            SessionError {
                session: "previous".into(),
                reason: FailureReason::TimedOut,
            },
        );
        assert!(error.lock().unwrap().is_none());

        record_session_error(
            &error,
            "boot",
            SessionError {
                session: "boot".into(),
                reason: FailureReason::Offline,
            },
        );
        assert_eq!(
            error.lock().unwrap().as_ref(),
            Some(&FailureReason::Offline)
        );
    }
}
