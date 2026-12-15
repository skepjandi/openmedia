//! Local extraction for the optional Reader view. The page result is hostile and never trusted as
//! HTML by the shell; the frontend rebuilds it from a small allowlist before rendering.

use serde::{Deserialize, Serialize};

pub const SCRIPT: &str = include_str!("reader_mode.js");
const MAX_TITLE_CHARS: usize = 300;
const MAX_HTML_CHARS: usize = 100_000;
pub const MAX_TEXT_CHARS: usize = 30_000;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Article {
    pub title: String,
    pub html: String,
    #[serde(default)]
    pub text: String,
}

/// Reads the page's answer as hostile data and rejects malformed or oversized payloads.
pub fn parse_result(json: &str) -> Option<Article> {
    if json.len() > MAX_HTML_CHARS * 6 + MAX_TITLE_CHARS * 6 + MAX_TEXT_CHARS * 6 + 64 {
        return None;
    }
    let mut article: Article = serde_json::from_str(json).ok()?;
    article.title = article.title.trim().chars().take(MAX_TITLE_CHARS).collect();
    if article.title.is_empty() || article.html.trim().is_empty() || article.text.trim().is_empty()
    {
        return None;
    }
    if article.html.chars().count() > MAX_HTML_CHARS {
        article.html = article.html.chars().take(MAX_HTML_CHARS).collect();
    }
    article.text = article.text.trim().chars().take(MAX_TEXT_CHARS).collect();
    Some(article)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bounded_article_text_and_keeps_old_saved_articles_readable() {
        assert_eq!(
            parse_result(r#"{"title":" Story ","html":"<p>Text</p>","text":" Story text "}"#),
            Some(Article {
                title: "Story".into(),
                html: "<p>Text</p>".into(),
                text: "Story text".into(),
            })
        );
        assert_eq!(parse_result("null"), None);
        assert_eq!(
            parse_result(r#"{"title":"","html":"<p>Text</p>","text":"Text"}"#),
            None
        );
        let old_saved_article: Article =
            serde_json::from_str(r#"{"title":"Story","html":"<p>Text</p>"}"#).unwrap();
        assert!(old_saved_article.text.is_empty());
        let oversized = format!(
            r#"{{"title":"Story","html":"<p>Text</p>","text":"{}"}}"#,
            "x".repeat(MAX_TEXT_CHARS + 1)
        );
        assert_eq!(
            parse_result(&oversized).unwrap().text.chars().count(),
            MAX_TEXT_CHARS
        );
    }
}
