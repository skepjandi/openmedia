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

pub async fn render(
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
    if let Some(selector) = wait_for {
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
        deadline,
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
}
