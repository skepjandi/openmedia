//! Reading a page that needs a browser: load it in an off-screen view of the active profile, wait
//! until it has finished loading (and a chosen element exists), and return the rendered document
//! for the same selectors a plain page gets. The view loads only https and opens no windows.

use std::time::Duration;

use serde::Deserialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_siteview::SiteviewExt;
use tokio::time::Instant;
use url::Url;

use super::Fetched;
use crate::error::{Error, Result};

const POLL_INTERVAL: Duration = Duration::from_millis(250);
const MAX_DOCUMENT_BYTES: usize = 4 << 20;
/// How long the page may still be read after a browser check that did not clear in time, so the
/// caller sees what is on screen and names the check instead of reporting a timeout.
const CHECK_GRACE: Duration = Duration::from_secs(3);
/// True once the page is not showing a protection's own waiting or challenge screen. Only the
/// screens' fixed titles and containers count, so a real page with a captcha in a form is settled.
const SETTLED: &str = r#"Boolean(!(/^(just a moment|attention required|one moment, please|checking your browser|verifying you are human|making sure you.re not a bot)/i.test(document.title) || document.querySelector('#challenge-running,#challenge-form,#cf-challenge-running,#challenge-stage,#px-captcha')))"#;

fn failure(message: &str) -> Error {
    Error::Collector(message.to_owned())
}

/// Where the page's scripts run. The view is blocking, so each call leaves the async runtime, and
/// tests answer from a script instead of a view.
trait PageEval {
    async fn evaluate(&self, script: &str) -> Result<String>;
}

struct BackgroundPage {
    app: AppHandle,
    session: String,
}

impl PageEval for BackgroundPage {
    async fn evaluate(&self, script: &str) -> Result<String> {
        let app = self.app.clone();
        let session = self.session.clone();
        let request = tauri_plugin_siteview::EvaluateRequest {
            script: script.to_owned(),
            page_world: false,
        };
        tokio::task::spawn_blocking(move || app.siteview().evaluate_in(&session, request))
            .await
            .map_err(|error| Error::Collector(error.to_string()))?
            .map_err(|error| Error::Collector(error.to_string()))
    }
}

/// Loads `url` in a hidden view and returns the rendered document. The work runs as its own task so
/// that a caller who stops waiting (a stopped run) cannot leave the view open: it is always closed,
/// and an open one would refuse every later rendered read.
pub async fn render(
    app: &AppHandle,
    url: &Url,
    wait_for: Option<&str>,
    timeout_ms: u32,
) -> Result<Fetched> {
    let app = app.clone();
    let url = url.clone();
    let wait_for = wait_for.map(str::to_owned);
    tokio::spawn(async move { render_view(&app, &url, wait_for.as_deref(), timeout_ms).await })
        .await
        .map_err(|error| Error::Collector(error.to_string()))?
}

async fn render_view(
    app: &AppHandle,
    url: &Url,
    wait_for: Option<&str>,
    timeout_ms: u32,
) -> Result<Fetched> {
    let profile = app
        .state::<crate::profiles::Profiles>()
        .active()?
        .to_string();
    let request = tauri_plugin_siteview::BackgroundRequest {
        profile,
        url: url.to_string(),
        timeout_ms,
    };
    let open_app = app.clone();
    let session = tokio::task::spawn_blocking(move || open_app.siteview().open_background(request))
        .await
        .map_err(|error| Error::Collector(error.to_string()))?
        .map_err(|error| Error::Collector(error.to_string()))?;
    let page = BackgroundPage {
        app: app.clone(),
        session,
    };
    let deadline = Instant::now() + Duration::from_millis(u64::from(timeout_ms));
    let result = read_document(&page, wait_for, deadline).await;
    let closed = app.siteview().close_background(&page.session);
    match (result, closed) {
        (Ok(document), Ok(())) => Ok(document),
        (Err(error), _) => Err(error),
        (Ok(_), Err(error)) => Err(Error::Collector(error.to_string())),
    }
}

#[derive(Deserialize)]
struct Document {
    url: String,
    html: String,
}

async fn read_document(
    page: &impl PageEval,
    wait_for: Option<&str>,
    deadline: Instant,
) -> Result<Fetched> {
    poll_until(
        page,
        "document.readyState",
        deadline,
        "the page did not finish loading in time",
        |state| serde_json::from_str::<String>(state).is_ok_and(|state| state == "complete"),
    )
    .await?;
    let settled = wait_until_settled(page, deadline).await;
    let read_deadline = if settled {
        poll_until(
            page,
            "document.readyState",
            deadline,
            "the page did not finish loading in time",
            |state| serde_json::from_str::<String>(state).is_ok_and(|state| state == "complete"),
        )
        .await?;
        deadline
    } else {
        Instant::now() + CHECK_GRACE
    };
    if let Some(selector) = wait_for.filter(|_| settled) {
        let check = format!(
            "Boolean(document.querySelector({}))",
            serde_json::to_string(selector)?
        );
        poll_until(
            page,
            &check,
            deadline,
            "the page never showed the element the collector waits for",
            |found| found == "true",
        )
        .await?;
    }
    let raw = evaluate_by(
        page,
        "JSON.stringify({url:location.href,html:document.documentElement.outerHTML})",
        read_deadline,
        "reading the rendered page timed out",
    )
    .await?;
    let text: String =
        serde_json::from_str(&raw).map_err(|_| failure("the rendered page could not be read"))?;
    if text.len() > MAX_DOCUMENT_BYTES {
        return Err(failure("the rendered page is too large"));
    }
    let document: Document =
        serde_json::from_str(&text).map_err(|_| failure("the rendered page could not be read"))?;
    let url = Url::parse(&document.url).map_err(|_| failure("the rendered page has no address"))?;
    Ok(Fetched {
        url,
        body: document.html,
    })
}

/// Waits while the page shows a protection's browser check, which a real browser usually clears
/// by itself within seconds. A script error while the page navigates counts as "not yet".
async fn wait_until_settled(page: &impl PageEval, deadline: Instant) -> bool {
    while Instant::now() < deadline {
        if evaluate_by(page, SETTLED, deadline, "")
            .await
            .is_ok_and(|value| value == "true")
        {
            return true;
        }
        tokio::time::sleep_until(deadline.min(Instant::now() + POLL_INTERVAL)).await;
    }
    false
}

async fn poll_until(
    page: &impl PageEval,
    script: &str,
    deadline: Instant,
    timeout_message: &str,
    done: impl Fn(&str) -> bool,
) -> Result<()> {
    loop {
        let value = evaluate_by(page, script, deadline, timeout_message).await?;
        if done(&value) {
            return Ok(());
        }
        tokio::time::sleep_until(deadline.min(Instant::now() + POLL_INTERVAL)).await;
    }
}

async fn evaluate_by(
    page: &impl PageEval,
    script: &str,
    deadline: Instant,
    timeout_message: &str,
) -> Result<String> {
    if Instant::now() >= deadline {
        return Err(failure(timeout_message));
    }
    tokio::time::timeout_at(deadline, page.evaluate(script))
        .await
        .map_err(|_| failure(timeout_message))?
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    struct Scripted(Mutex<Vec<&'static str>>);

    impl PageEval for Scripted {
        async fn evaluate(&self, script: &str) -> Result<String> {
            let mut answers = self.0.lock().unwrap();
            let answer = if script == "document.readyState" {
                if answers.len() > 1 {
                    answers.remove(0)
                } else {
                    answers[0]
                }
            } else if script.starts_with("Boolean") {
                "true"
            } else {
                return Ok(serde_json::to_string(
                    r#"{"url":"https://example.com/a","html":"<p>ok</p>"}"#,
                )
                .unwrap());
            };
            Ok(answer.to_owned())
        }
    }

    #[tokio::test]
    async fn a_page_is_read_once_it_is_complete_and_its_element_exists() {
        let page = Scripted(Mutex::new(vec![r#""loading""#, r#""complete""#]));
        let deadline = Instant::now() + Duration::from_secs(5);
        let fetched = read_document(&page, Some(".item"), deadline).await.unwrap();
        assert_eq!(fetched.url.as_str(), "https://example.com/a");
        assert_eq!(fetched.body, "<p>ok</p>");
    }

    #[tokio::test]
    async fn a_page_that_never_finishes_times_out_with_a_reason() {
        let page = Scripted(Mutex::new(vec![r#""loading""#]));
        let deadline = Instant::now() + Duration::from_millis(300);
        let error = read_document(&page, None, deadline).await.unwrap_err();
        assert!(error.to_string().contains("did not finish loading"));
    }

    struct Checked {
        waits: Mutex<u32>,
    }

    impl PageEval for Checked {
        async fn evaluate(&self, script: &str) -> Result<String> {
            if script == "document.readyState" {
                Ok(r#""complete""#.to_owned())
            } else if script == SETTLED {
                let mut waits = self.waits.lock().unwrap();
                *waits += 1;
                Ok((*waits > 2).to_string())
            } else {
                Ok(
                    serde_json::to_string(r#"{"url":"https://example.com/a","html":"<p>ok</p>"}"#)
                        .unwrap(),
                )
            }
        }
    }

    #[tokio::test]
    async fn a_browser_check_is_waited_out_before_the_page_is_read() {
        let page = Checked {
            waits: Mutex::new(0),
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        let fetched = read_document(&page, None, deadline).await.unwrap();
        assert_eq!(fetched.body, "<p>ok</p>");
        assert_eq!(*page.waits.lock().unwrap(), 3);
    }

    #[tokio::test]
    async fn a_browser_check_that_never_clears_still_returns_what_is_on_screen() {
        let deadline = Instant::now() + Duration::from_millis(400);
        let fetched = read_document(&Never, Some(".item"), deadline)
            .await
            .unwrap();
        assert_eq!(fetched.body, "<p>ok</p>");
    }

    struct Never;

    impl PageEval for Never {
        async fn evaluate(&self, script: &str) -> Result<String> {
            if script == "document.readyState" {
                Ok(r#""complete""#.to_owned())
            } else if script == SETTLED {
                Ok("false".to_owned())
            } else {
                Ok(
                    serde_json::to_string(r#"{"url":"https://example.com/a","html":"<p>ok</p>"}"#)
                        .unwrap(),
                )
            }
        }
    }
}
