//! The page half of whole-page translation: the in-page script that reads visible text and writes
//! translations in, and the strict parsers for its answers. Requests reach the script as JSON data,
//! never as code, and every answer is validated before the page is trusted with it.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::ai::page_translation::{Mode, PageUnit};
use crate::error::{Error, Result};

const SCRIPT: &str = include_str!("page_translate.js");
const MSG_UNREADABLE: &str = "The page could not be read.";

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ScanReply {
    pub url: String,
    pub units: Vec<PageUnit>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ApplyReply {
    pub applied: usize,
    pub moved: bool,
}

/// What one step of a page translation did. `done` tells the shell to stop asking for more.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub applied: usize,
    pub done: bool,
}

/// Collects visible text the page has not translated yet. `dirty_only` skips the walk when the
/// page reports no change since the last scan.
pub fn scan_script(dirty_only: bool) -> String {
    wrap(json!({ "op": "scan", "dirtyOnly": dirty_only }))
}

/// Writes each translation next to (or over) its original. The page refuses to apply when its URL
/// is no longer `url`, so a navigated tab never receives text meant for another page.
pub fn apply_script(url: &str, mode: Mode, pairs: &[(String, String)]) -> String {
    let items: Vec<_> = pairs
        .iter()
        .map(|(text, translation)| json!({ "text": text, "translation": translation }))
        .collect();
    wrap(json!({ "op": "apply", "url": url, "mode": mode, "items": items }))
}

/// Puts every original back and forgets the page state.
pub fn restore_script() -> String {
    wrap(json!({ "op": "restore" }))
}

pub fn parse_scan(json: &str) -> Result<ScanReply> {
    serde_json::from_str(json).map_err(|_| unreadable())
}

pub fn parse_apply(json: &str) -> Result<ApplyReply> {
    serde_json::from_str(json).map_err(|_| unreadable())
}

fn wrap(request: serde_json::Value) -> String {
    format!("({SCRIPT})({request})")
}

fn unreadable() -> Error {
    Error::Connection(MSG_UNREADABLE.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_script_carries_text_as_escaped_data() {
        let pairs = [("Hello \"); alert(1); //".to_owned(), "Bonjour".to_owned())];
        let script = apply_script("https://example.com/", Mode::Bilingual, &pairs);
        assert!(script.starts_with("((function"));
        assert!(script.contains(r#""text":"Hello \"); alert(1); //""#));
        assert!(script.contains(r#""mode":"bilingual""#));
    }

    #[test]
    fn scan_and_restore_scripts_send_only_their_operation() {
        let script = scan_script(true);
        assert!(script.contains(r#""op":"scan""#));
        assert!(script.contains(r#""dirtyOnly":true"#));
        assert!(restore_script().ends_with(r#"({"op":"restore"})"#));
    }

    #[test]
    fn parse_scan_reads_units_and_rejects_extra_fields() {
        let reply =
            parse_scan(r#"{"url":"https://a.test/","units":[{"text":"Hi","tag":"p"}]}"#).unwrap();
        assert_eq!(reply.units.len(), 1);
        assert_eq!(reply.units[0].text, "Hi");
        assert!(parse_scan(r#"{"url":"https://a.test/","units":[],"extra":1}"#).is_err());
        assert!(parse_scan("not json").is_err());
        let stringified = serde_json::to_string(r#"{"url":"https://a.test/","units":[]}"#).unwrap();
        assert!(parse_scan(&stringified).is_err());
    }

    #[test]
    fn parse_apply_requires_both_fields() {
        assert_eq!(
            parse_apply(r#"{"applied":2,"moved":false}"#).unwrap(),
            ApplyReply {
                applied: 2,
                moved: false
            }
        );
        assert!(parse_apply(r#"{"applied":2}"#).is_err());
    }
}
