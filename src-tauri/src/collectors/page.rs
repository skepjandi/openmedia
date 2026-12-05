//! Reading a `page` collector: load its page in an off-screen view in the collector's profile and
//! return one raw string per `extract` entry.

use std::time::Duration;

use serde_json::json;
use tauri::{AppHandle, Manager};
use tauri_plugin_siteview::SiteviewExt;
use tokio::time::Instant;

use super::schema::{Collector, Locate, Source};
use crate::error::{Error, Result};

const MAX_PAGE_RESULT_BYTES: usize = 16 * 1024;
const POLL_INTERVAL: Duration = Duration::from_millis(250);

fn selector_script(selector: &str) -> Result<String> {
    let selector =
        serde_json::to_string(selector).map_err(|error| Error::Collector(error.to_string()))?;
    Ok(format!("Boolean(document.querySelector({selector}))"))
}

/// Where a page collector's scripts run. The view is blocking, so each call leaves the async
/// runtime, and tests answer from a script instead of a view.
trait PageEval {
    async fn evaluate(&self, script: &str, page_world: bool) -> Result<String>;
}

struct BackgroundPage {
    app: AppHandle,
    session: String,
}

impl PageEval for BackgroundPage {
    async fn evaluate(&self, script: &str, page_world: bool) -> Result<String> {
        let app = self.app.clone();
        let session = self.session.clone();
        let request = tauri_plugin_siteview::EvaluateRequest {
            script: script.to_owned(),
            page_world,
        };
        tokio::task::spawn_blocking(move || app.siteview().evaluate_in(&session, request))
            .await
            .map_err(|error| Error::Collector(error.to_string()))?
            .map_err(|error| Error::Collector(error.to_string()))
    }
}

pub async fn read(app: &AppHandle, collector: &Collector) -> Result<Vec<Option<String>>> {
    let Source::Page {
        url: Some(url),
        wait_for,
        timeout_ms,
        ..
    } = &collector.source
    else {
        return Err(Error::Collector(
            "page collector has no concrete url".into(),
        ));
    };
    let profile = app
        .state::<crate::profiles::Profiles>()
        .active()?
        .to_string();
    let view = app.siteview();
    let open_app = app.clone();
    let request = tauri_plugin_siteview::BackgroundRequest {
        profile,
        url: url.clone(),
        timeout_ms: *timeout_ms,
    };
    let session = tokio::task::spawn_blocking(move || open_app.siteview().open_background(request))
        .await
        .map_err(|error| Error::Collector(error.to_string()))?
        .map_err(|error| Error::Collector(error.to_string()))?;
    let page = BackgroundPage {
        app: app.clone(),
        session,
    };
    let deadline = Instant::now() + Duration::from_millis(u64::from(*timeout_ms));
    let result = extract(&page, collector, wait_for.as_deref(), deadline).await;
    let closed = view.close_background(&page.session);
    match (result, closed) {
        (Ok(values), Ok(())) => Ok(values),
        (Err(error), _) => Err(error),
        (Ok(_), Err(error)) => Err(Error::Collector(error.to_string())),
    }
}

async fn extract(
    page: &impl PageEval,
    collector: &Collector,
    wait_for: Option<&str>,
    deadline: Instant,
) -> Result<Vec<Option<String>>> {
    poll_until(
        page,
        "document.readyState",
        deadline,
        "page load timed out",
        |state| {
            let ready: String = serde_json::from_str(state)
                .map_err(|_| Error::Collector("page ready state was invalid".into()))?;
            Ok(ready == "complete")
        },
    )
    .await?;
    if let Some(selector) = wait_for {
        let check = selector_script(selector)?;
        poll_until(page, &check, deadline, "page wait_for timed out", |found| {
            Ok(found == "true")
        })
        .await?;
    }
    let raw_json = evaluate_by(
        page,
        &extractor_script(collector)?,
        true,
        deadline,
        "page extraction timed out",
    )
    .await?;
    let raw: String = serde_json::from_str(&raw_json)
        .map_err(|_| Error::Collector("page extraction returned invalid JSON".into()))?;
    decode_result(&raw)
}

/// Polls `script` until `done` accepts its value. Every poll shares the caller's deadline.
async fn poll_until(
    page: &impl PageEval,
    script: &str,
    deadline: Instant,
    timeout_message: &str,
    done: impl Fn(&str) -> Result<bool>,
) -> Result<()> {
    loop {
        let value = evaluate_by(page, script, false, deadline, timeout_message).await?;
        if done(&value)? {
            return Ok(());
        }
        tokio::time::sleep_until(deadline.min(Instant::now() + POLL_INTERVAL)).await;
    }
}

async fn evaluate_by(
    page: &impl PageEval,
    script: &str,
    page_world: bool,
    deadline: Instant,
    timeout_message: &str,
) -> Result<String> {
    if Instant::now() >= deadline {
        return Err(Error::Collector(timeout_message.into()));
    }
    tokio::time::timeout_at(deadline, page.evaluate(script, page_world))
        .await
        .map_err(|_| Error::Collector(timeout_message.into()))?
}

fn extractor_script(collector: &Collector) -> Result<String> {
    if !matches!(&collector.source, Source::Page { .. }) {
        return Err(Error::Collector(
            "page extraction requires a page source".into(),
        ));
    }
    let mut entries = Vec::with_capacity(collector.extract.len());
    for extract in &collector.extract {
        let expression = match &extract.from {
            Locate::Css { css, attr } => {
                let selector = json!(css);
                match attr {
                    Some(attr) => format!(
                        "(()=>{{const e=document.querySelector({selector});return e?e.getAttribute({}):null}})()",
                        json!(attr)
                    ),
                    None => format!(
                        "(()=>{{const e=document.querySelector({selector});return e?e.textContent.trim():null}})()"
                    ),
                }
            }
            Locate::Script { code } => format!(
                "(()=>{{const f=(function(){{\"use strict\";\n{code}\n}});const v=f();return v==null?null:String(v)}})()"
            ),
            _ => {
                return Err(Error::Collector(
                    "page extraction contains an incompatible locator".into(),
                ));
            }
        };
        entries.push(expression);
    }
    let expressions = entries.join(",");
    Ok(format!(
        "JSON.stringify([{expressions}].map(v=>v==null?null:String(v)))"
    ))
}

fn decode_result(raw: &str) -> Result<Vec<Option<String>>> {
    if raw.len() > MAX_PAGE_RESULT_BYTES {
        return Err(Error::Collector(
            "page collector result exceeds its limit".into(),
        ));
    }
    serde_json::from_str(raw)
        .map_err(|_| Error::Collector("page collector returned an invalid result".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collectors::schema::{Parse, Schedule, Source};
    use std::cell::RefCell;
    use std::collections::VecDeque;

    fn collector(extract: Vec<Locate>, wait_for: Option<&str>) -> Collector {
        Collector {
            schema: 1,
            id: "local.test".into(),
            name: "Test".into(),
            version: "1.0.0".into(),
            source: Source::Page {
                matches: vec!["https://example.com/*".into()],
                url: Some("https://example.com/".into()),
                wait_for: wait_for.map(str::to_owned),
                timeout_ms: 1_000,
            },
            extract: extract
                .into_iter()
                .enumerate()
                .map(|(i, from)| super::super::schema::Extract {
                    name: format!("v{i}"),
                    from,
                    parse: Parse::Text { max_chars: 200 },
                    label: None,
                    unit: None,
                    sensitive: false,
                })
                .collect(),
            schedule: Schedule { every_minutes: 15 },
            retention: Default::default(),
            meta: Default::default(),
            widget: None,
        }
    }

    #[test]
    fn extractor_uses_first_css_match_text_attribute_and_safe_literal_arguments() {
        let script = extractor_script(&collector(
            vec![
                Locate::Css {
                    css: ".price\"".into(),
                    attr: None,
                },
                Locate::Css {
                    css: "meta[name=price]".into(),
                    attr: Some("content".into()),
                },
            ],
            Some(".ready"),
        ))
        .unwrap();
        assert!(script.contains(&json!(".price\"").to_string()));
        assert!(script.contains("e.textContent.trim()"));
        assert!(script.contains("e.getAttribute(\"content\")"));
    }

    #[test]
    fn scripts_are_function_bodies_and_values_are_stringified() {
        let script = extractor_script(&collector(
            vec![Locate::Script {
                code: "return 42;".into(),
            }],
            None,
        ))
        .unwrap();
        assert!(script.contains("(function(){\"use strict\";\nreturn 42;\n})"));
        assert!(script.contains("v==null?null:String(v)"));
    }

    #[test]
    fn css_reading_matches_fixture_selector_semantics() {
        let html = include_str!("../../../collectors/fixtures/page-reading.html");
        let document = scraper::Html::parse_document(html);
        let text_selector = scraper::Selector::parse(".price").unwrap();
        let first = document.select(&text_selector).next().unwrap();
        assert_eq!(first.text().collect::<String>().trim(), "12.50");
        let attr_selector = scraper::Selector::parse("meta[name=price]").unwrap();
        assert_eq!(
            document
                .select(&attr_selector)
                .next()
                .unwrap()
                .value()
                .attr("content"),
            Some("12.50")
        );
        let missing_selector = scraper::Selector::parse(".missing").unwrap();
        assert!(document.select(&missing_selector).next().is_none());
        let empty_selector = scraper::Selector::parse(".empty").unwrap();
        assert_eq!(
            document
                .select(&empty_selector)
                .next()
                .unwrap()
                .text()
                .collect::<String>()
                .trim(),
            ""
        );
    }
    #[test]
    fn wait_selector_is_quoted_as_data() {
        assert_eq!(
            selector_script(".price'\\").unwrap(),
            r#"Boolean(document.querySelector(".price'\\"))"#
        );
    }

    #[test]
    fn result_decoder_preserves_missing_values_and_rejects_bad_or_large_data() {
        assert_eq!(
            decode_result(r#"[null," 10.2 "]"#).unwrap(),
            vec![None, Some(" 10.2 ".into())]
        );
        assert!(decode_result("not json").is_err());
        assert!(decode_result(&"x".repeat(MAX_PAGE_RESULT_BYTES + 1)).is_err());
    }

    enum Answer {
        Value(String),
        Hang,
    }

    struct FakePage {
        answers: RefCell<VecDeque<Answer>>,
        calls: RefCell<Vec<(String, bool)>>,
    }

    impl FakePage {
        fn answering(answers: impl IntoIterator<Item = Answer>) -> Self {
            Self {
                answers: RefCell::new(answers.into_iter().collect()),
                calls: RefCell::default(),
            }
        }
    }

    impl PageEval for FakePage {
        async fn evaluate(&self, script: &str, page_world: bool) -> Result<String> {
            self.calls
                .borrow_mut()
                .push((script.to_owned(), page_world));
            let next = self.answers.borrow_mut().pop_front();
            match next {
                Some(Answer::Value(value)) => Ok(value),
                // Unscripted calls hang, so a test that asks for more than it scripted fails at its deadline.
                Some(Answer::Hang) | None => std::future::pending().await,
            }
        }
    }

    fn extraction(values: &str) -> Answer {
        Answer::Value(serde_json::to_string(values).unwrap())
    }

    fn message(error: Error) -> String {
        match error {
            Error::Collector(message) => message,
            _ => panic!("expected a collector error"),
        }
    }

    #[tokio::test]
    async fn reads_ready_state_then_selector_then_extraction_in_order() {
        let page_collector = collector(
            vec![Locate::Css {
                css: "h1".into(),
                attr: None,
            }],
            Some(".ready"),
        );
        let page = FakePage::answering([
            Answer::Value("\"complete\"".into()),
            Answer::Value("true".into()),
            extraction(r#"["Ada",null]"#),
        ]);
        let deadline = Instant::now() + Duration::from_secs(5);
        let values = extract(&page, &page_collector, Some(".ready"), deadline)
            .await
            .unwrap();
        assert_eq!(values, vec![Some("Ada".to_owned()), None]);
        let expected = vec![
            ("document.readyState".to_owned(), false),
            (selector_script(".ready").unwrap(), false),
            (extractor_script(&page_collector).unwrap(), true),
        ];
        assert_eq!(*page.calls.borrow(), expected);
    }

    #[tokio::test]
    async fn a_page_that_never_completes_times_out_at_the_deadline() {
        let page = FakePage::answering([Answer::Value("\"loading\"".into())]);
        let error = extract(
            &page,
            &collector(vec![], None),
            None,
            Instant::now() + Duration::from_millis(100),
        )
        .await
        .unwrap_err();
        assert_eq!(message(error), "page load timed out");
    }

    #[tokio::test]
    async fn one_deadline_covers_the_ready_state_and_the_selector_wait() {
        let page = FakePage::answering([
            Answer::Value("\"loading\"".into()),
            Answer::Value("\"complete\"".into()),
            Answer::Value("false".into()),
        ]);
        let started = Instant::now();
        let error = extract(
            &page,
            &collector(vec![], Some(".late")),
            Some(".late"),
            started + Duration::from_millis(300),
        )
        .await
        .unwrap_err();
        assert_eq!(message(error), "page wait_for timed out");
        assert!(started.elapsed() < Duration::from_millis(500));
        assert_eq!(page.calls.borrow().len(), 3);
    }

    #[tokio::test]
    async fn a_hung_evaluation_is_cut_off_at_the_deadline() {
        let page = FakePage::answering([Answer::Hang]);
        let started = Instant::now();
        let error = extract(
            &page,
            &collector(vec![], None),
            None,
            started + Duration::from_millis(100),
        )
        .await
        .unwrap_err();
        assert_eq!(message(error), "page load timed out");
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test]
    async fn a_hung_extraction_reports_the_extraction_timeout() {
        let page = FakePage::answering([Answer::Value("\"complete\"".into()), Answer::Hang]);
        let error = extract(
            &page,
            &collector(vec![], None),
            None,
            Instant::now() + Duration::from_millis(100),
        )
        .await
        .unwrap_err();
        assert_eq!(message(error), "page extraction timed out");
    }
}
