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
/// The least time a ready page gets to be read out, however long the wait for it took.
const READ_GRACE: Duration = Duration::from_secs(10);
/// True once the page has left its initial blank document and is not showing a protection's own
/// waiting or challenge screen. Only the screens' fixed titles and containers count, so a real page
/// with a captcha in a form is settled.
const SETTLED: &str = r#"Boolean(location.href!=='about:blank' && !(/^(just a moment|attention required|one moment, please|checking your browser|verifying you are human|making sure you.re not a bot)/i.test(document.title) || document.querySelector('#challenge-running,#challenge-form,#cf-challenge-running,#challenge-stage,#px-captcha')))"#;
const COMPLETE: &str = r#""complete""#;
/// The page's answer to one script is capped (200,000 bytes of JSON, by the plugin and by each
/// platform), and a shop's category page is several times that. The document is stashed in the
/// page once and read out in pieces of this many UTF-16 units; the JSON of one piece stays under
/// the cap even when every fourth character needs escaping.
const CHUNK_UNITS: usize = 50_000;
/// Stashes the rendered document and reports where the view stands and how long it is.
const SNAPSHOT: &str = "(function(){window.__openmediaDocument=document.documentElement.outerHTML;return JSON.stringify({url:location.href,length:window.__openmediaDocument.length})})()";

/// Reads `CHUNK_UNITS` units of the stashed document from `start`. A piece never ends between the
/// two halves of a surrogate pair, so each one is valid text on its own.
fn chunk_script(start: usize) -> String {
    format!(
        "(function(a,n){{var s=window.__openmediaDocument;var e=Math.min(a+n,s.length);var c=s.charCodeAt(e-1);if(e<s.length&&c>=55296&&c<=56319)e-=1;return JSON.stringify({{t:s.slice(a,e),e:e}})}})({start},{CHUNK_UNITS})"
    )
}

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

async fn read_document(
    page: &impl PageEval,
    wait_for: Option<&str>,
    deadline: Instant,
) -> Result<Fetched> {
    let read_deadline = match wait_until_ready(page, wait_for, deadline).await? {
        Readiness::Ready => deadline.max(Instant::now() + READ_GRACE),
        Readiness::Check => Instant::now() + CHECK_GRACE,
        Readiness::Loading => return Err(failure("the page did not finish loading in time")),
        Readiness::Missing => return Err(missing_element(page).await),
    };
    let (url, body) = read_pieces(page, read_deadline).await?;
    let url = Url::parse(&url).map_err(|_| failure("the rendered page has no address"))?;
    Ok(Fetched { url, body })
}

#[derive(Deserialize)]
struct Snapshot {
    url: String,
    length: usize,
}

#[derive(Deserialize)]
struct Piece {
    t: String,
    e: usize,
}

/// The page's own address and its rendered document, read out piece by piece.
async fn read_pieces(page: &impl PageEval, deadline: Instant) -> Result<(String, String)> {
    let unreadable = || failure("the rendered page could not be read");
    let raw = evaluate_by(
        page,
        SNAPSHOT,
        deadline,
        "reading the rendered page timed out",
    )
    .await?;
    let snapshot: Snapshot = decode(&raw).ok_or_else(unreadable)?;
    let mut body = String::new();
    let mut next = 0;
    while next < snapshot.length {
        let raw = evaluate_by(
            page,
            &chunk_script(next),
            deadline,
            "reading the rendered page timed out",
        )
        .await?;
        let piece: Piece = decode(&raw).ok_or_else(unreadable)?;
        if piece.e <= next || piece.e > snapshot.length {
            return Err(unreadable());
        }
        body.push_str(&piece.t);
        if body.len() > MAX_DOCUMENT_BYTES {
            return Err(failure("the rendered page is too large"));
        }
        next = piece.e;
    }
    Ok((snapshot.url, body))
}

/// A script's answer is a JSON string that holds the JSON the script built.
fn decode<T: for<'de> Deserialize<'de>>(raw: &str) -> Option<T> {
    let text: String = serde_json::from_str(raw).ok()?;
    serde_json::from_str(&text).ok()
}

/// Where the page stood at the last look before the deadline.
enum Readiness {
    Ready,
    /// Still showing a protection's browser check (or still blank).
    Check,
    Loading,
    Missing,
}

/// Looks at the page until it is ready or the deadline passes. The browser check is looked for on
/// every look, not once: a page that is blank when the view opens can turn into a check a moment
/// later, and a real browser usually clears a check by itself within seconds. A script error while
/// the page navigates counts as "not yet".
async fn wait_until_ready(
    page: &impl PageEval,
    wait_for: Option<&str>,
    deadline: Instant,
) -> Result<Readiness> {
    let element = wait_for
        .map(|selector| -> Result<String> {
            Ok(format!(
                "Boolean(document.querySelector({}))",
                serde_json::to_string(selector)?
            ))
        })
        .transpose()?;
    let mut readiness = Readiness::Check;
    while Instant::now() < deadline {
        readiness = look(page, element.as_deref(), deadline).await;
        if matches!(readiness, Readiness::Ready) {
            break;
        }
        tokio::time::sleep_until(deadline.min(Instant::now() + POLL_INTERVAL)).await;
    }
    Ok(readiness)
}

async fn look(page: &impl PageEval, element: Option<&str>, deadline: Instant) -> Readiness {
    if !answers(page, SETTLED, deadline, "true").await {
        return Readiness::Check;
    }
    if !answers(page, "document.readyState", deadline, COMPLETE).await {
        return Readiness::Loading;
    }
    match element {
        Some(check) if !answers(page, check, deadline, "true").await => Readiness::Missing,
        _ => Readiness::Ready,
    }
}

async fn answers(page: &impl PageEval, script: &str, deadline: Instant, expected: &str) -> bool {
    evaluate_by(page, script, deadline, "")
        .await
        .is_ok_and(|value| value == expected)
}

/// The error for a settled page without the awaited element, naming the page's title so a screen
/// the collector does not know (an access-denied page, a consent wall) can be told from a changed
/// layout.
async fn missing_element(page: &impl PageEval) -> Error {
    let title = evaluate_by(page, "document.title", Instant::now() + CHECK_GRACE, "")
        .await
        .ok()
        .and_then(|value| serde_json::from_str::<String>(&value).ok())
        .map(|title| title.chars().take(80).collect::<String>())
        .filter(|title| !title.trim().is_empty());
    match title {
        Some(title) => failure(&format!(
            "the page never showed the element the collector waits for (the page is titled \"{title}\")"
        )),
        None => failure("the page never showed the element the collector waits for"),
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

    /// What a page answers to the document scripts: its address, its length, then pieces of `html`.
    fn document_answer(script: &str, html: &str) -> Option<String> {
        let units: Vec<u16> = html.encode_utf16().collect();
        let answer = if script == SNAPSHOT {
            serde_json::json!({ "url": "https://example.com/a", "length": units.len() })
        } else {
            let start: usize = script
                .rsplit("})(")
                .next()?
                .split(',')
                .next()?
                .parse()
                .ok()?;
            let mut end = (start + CHUNK_UNITS).min(units.len());
            if end < units.len() && (0xD800..0xDC00).contains(&units[end - 1]) {
                end -= 1;
            }
            serde_json::json!({ "t": String::from_utf16(&units[start..end]).ok()?, "e": end })
        };
        Some(serde_json::to_string(&answer.to_string()).unwrap())
    }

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
                return Ok(document_answer(script, "<p>ok</p>").unwrap());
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
                Ok(document_answer(script, "<p>ok</p>").unwrap())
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
                Ok(document_answer(script, "<p>ok</p>").unwrap())
            }
        }
    }

    /// Blank when the view opens, a browser check from the second look on, the awaited element never.
    struct BlankThenCheck(Mutex<u32>);

    impl PageEval for BlankThenCheck {
        async fn evaluate(&self, script: &str) -> Result<String> {
            if script == "document.readyState" {
                Ok(r#""complete""#.to_owned())
            } else if script == SETTLED {
                let mut looks = self.0.lock().unwrap();
                *looks += 1;
                Ok((*looks == 1).to_string())
            } else if script.starts_with("Boolean") {
                Ok("false".to_owned())
            } else {
                Ok(document_answer(script, "<p>check</p>").unwrap())
            }
        }
    }

    #[tokio::test]
    async fn a_page_that_turns_into_a_browser_check_is_returned_for_the_check_to_be_named() {
        let page = BlankThenCheck(Mutex::new(0));
        let deadline = Instant::now() + Duration::from_millis(600);
        let fetched = read_document(&page, Some("#masthead"), deadline)
            .await
            .unwrap();
        assert_eq!(fetched.body, "<p>check</p>");
    }

    struct Unfamiliar;

    impl PageEval for Unfamiliar {
        async fn evaluate(&self, script: &str) -> Result<String> {
            Ok(match script {
                "document.readyState" => r#""complete""#.to_owned(),
                "document.title" => r#""Access denied""#.to_owned(),
                _ if script == SETTLED => "true".to_owned(),
                _ => "false".to_owned(),
            })
        }
    }

    #[tokio::test]
    async fn a_settled_page_without_the_element_names_its_title() {
        let deadline = Instant::now() + Duration::from_millis(400);
        let error = read_document(&Unfamiliar, Some("#masthead"), deadline)
            .await
            .unwrap_err();
        let message = error.to_string();
        assert!(message.contains("never showed the element"), "{message}");
        assert!(message.contains("Access denied"), "{message}");
    }

    struct Document(String);

    impl PageEval for Document {
        async fn evaluate(&self, script: &str) -> Result<String> {
            if script == "document.readyState" {
                Ok(r#""complete""#.to_owned())
            } else if script == SETTLED || script.starts_with("Boolean") {
                Ok("true".to_owned())
            } else {
                Ok(document_answer(script, &self.0).unwrap())
            }
        }
    }

    #[tokio::test]
    async fn a_page_larger_than_one_answer_is_read_in_pieces_and_put_back_together() {
        let item = r#"<li class="product" data-id="1">Zażółć gęślą jaźń 🎮</li>"#;
        let html = item.repeat(CHUNK_UNITS * 5 / item.len());
        assert!(html.len() > 4 * CHUNK_UNITS);
        let page = Document(html.clone());
        let deadline = Instant::now() + Duration::from_secs(5);
        let fetched = read_document(&page, Some("li"), deadline).await.unwrap();
        assert_eq!(fetched.body, html);
        assert_eq!(fetched.url.as_str(), "https://example.com/a");
    }

    #[tokio::test]
    async fn a_piece_never_ends_inside_a_surrogate_pair() {
        let html = format!("{}{}", "a".repeat(CHUNK_UNITS - 1), "🎮".repeat(10));
        let page = Document(html.clone());
        let deadline = Instant::now() + Duration::from_secs(5);
        assert_eq!(
            read_document(&page, None, deadline).await.unwrap().body,
            html
        );
    }

    struct Stuck;

    impl PageEval for Stuck {
        async fn evaluate(&self, script: &str) -> Result<String> {
            if script == "document.readyState" {
                Ok(r#""complete""#.to_owned())
            } else if script == SETTLED || script.starts_with("Boolean") {
                Ok("true".to_owned())
            } else if script == SNAPSHOT {
                Ok(
                    serde_json::to_string(r#"{"url":"https://example.com/a","length":10}"#)
                        .unwrap(),
                )
            } else {
                Ok(serde_json::to_string(r#"{"t":"","e":0}"#).unwrap())
            }
        }
    }

    #[tokio::test]
    async fn a_page_that_stops_answering_with_text_is_an_error_not_a_loop() {
        let deadline = Instant::now() + Duration::from_secs(5);
        let error = read_document(&Stuck, None, deadline).await.unwrap_err();
        assert!(error.to_string().contains("could not be read"));
    }
}
