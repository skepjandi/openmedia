//! Reading a `page` collector: load its page in an off-screen view in the collector's profile and
//! return one raw string per `extract` entry.

use serde_json::json;
use tauri::{AppHandle, Manager};
use tauri_plugin_siteview::SiteviewExt;

use super::schema::{Collector, Locate, Source};
use crate::error::{Error, Result};

const MAX_PAGE_RESULT_BYTES: usize = 16 * 1024;

fn selector_script(selector: &str) -> Result<String> {
    let selector =
        serde_json::to_string(selector).map_err(|error| Error::Collector(error.to_string()))?;
    Ok(format!("Boolean(document.querySelector({selector}))"))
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
    let profiles = app.state::<crate::profiles::Profiles>();
    let profile = profiles.active()?.to_string();
    let view = app.siteview();
    let session = view
        .open_background(tauri_plugin_siteview::BackgroundRequest {
            profile,
            url: url.clone(),
            timeout_ms: *timeout_ms,
        })
        .map_err(|error| Error::Collector(error.to_string()))?;
    let result = async {
        let deadline =
            tokio::time::Instant::now() + std::time::Duration::from_millis(*timeout_ms as u64);
        loop {
            if tokio::time::Instant::now() >= deadline {
                return Err(Error::Collector("page load timed out".into()));
            }
            let ready_json = view
                .evaluate_in(
                    &session,
                    tauri_plugin_siteview::EvaluateRequest {
                        script: "document.readyState".into(),
                        page_world: false,
                    },
                )
                .map_err(|error| Error::Collector(error.to_string()))?;
            let ready: String = serde_json::from_str(&ready_json)
                .map_err(|_| Error::Collector("page ready state was invalid".into()))?;
            if ready == "complete" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
        if let Some(selector) = wait_for {
            let wait_deadline =
                tokio::time::Instant::now() + std::time::Duration::from_millis(*timeout_ms as u64);
            let check = selector_script(selector)?;
            loop {
                if tokio::time::Instant::now() >= wait_deadline {
                    return Err(Error::Collector("page wait_for timed out".into()));
                }
                let found = view
                    .evaluate_in(
                        &session,
                        tauri_plugin_siteview::EvaluateRequest {
                            script: check.clone(),
                            page_world: false,
                        },
                    )
                    .map_err(|error| Error::Collector(error.to_string()))?;
                if found == "true" {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }
        }
        let raw_json = view
            .evaluate_in(
                &session,
                tauri_plugin_siteview::EvaluateRequest {
                    script: extractor_script(collector)?,
                    page_world: true,
                },
            )
            .map_err(|error| Error::Collector(error.to_string()))?;
        let raw: String = serde_json::from_str(&raw_json)
            .map_err(|_| Error::Collector("page extraction returned invalid JSON".into()))?;
        decode_result(&raw)
    }
    .await;
    let closed = view.close_background(&session);
    match (result, closed) {
        (Ok(values), Ok(())) => Ok(values),
        (Err(error), _) => Err(error),
        (Ok(_), Err(error)) => Err(Error::Collector(error.to_string())),
    }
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
}
