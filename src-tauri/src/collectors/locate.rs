//! Finding values: CSS selectors, JSON paths and the safe regular expressions a collector uses.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use regex::{Regex, RegexBuilder};
use scraper::{Html, Selector};
use serde_json::Value as Json;

use super::schema::Embedded;
use crate::error::{Error, Result};

const MAX_PATTERN_LEN: usize = 200;
const MAX_SELECTOR_LEN: usize = 300;
const REGEX_CACHE_CAP: usize = 256;

fn invalid(path: &str, message: impl AsRef<str>) -> Error {
    Error::Collector(format!("{path}: {}", message.as_ref()))
}

pub fn check_css(css: &str, path: &str) -> Result<()> {
    css_selector(css)
        .map(|_| ())
        .map_err(|message| invalid(path, message))
}

pub fn css_selector(css: &str) -> std::result::Result<Selector, String> {
    if css.is_empty() || css.len() > MAX_SELECTOR_LEN {
        return Err(format!(
            "a selector must be 1 to {MAX_SELECTOR_LEN} characters"
        ));
    }
    Selector::parse(css).map_err(|_| format!("`{css}` is not a valid CSS selector"))
}

static REGEXES: LazyLock<Mutex<HashMap<String, Arc<Regex>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Compiles a collector's regular expression. The `regex` crate runs in linear time, and the
/// pattern and the compiled size are capped, so a hostile pattern cannot stall a run.
pub fn check_regex(pattern: &str, path: &str) -> Result<Arc<Regex>> {
    if pattern.is_empty() || pattern.len() > MAX_PATTERN_LEN {
        return Err(invalid(
            path,
            format!("a pattern must be 1 to {MAX_PATTERN_LEN} characters"),
        ));
    }
    let mut cache = REGEXES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(regex) = cache.get(pattern) {
        return Ok(Arc::clone(regex));
    }
    let regex = RegexBuilder::new(pattern)
        .size_limit(200_000)
        .build()
        .map_err(|error| invalid(path, format!("`{pattern}` is not a valid pattern: {error}")))?;
    if cache.len() >= REGEX_CACHE_CAP {
        cache.clear();
    }
    let regex = Arc::new(regex);
    cache.insert(pattern.to_owned(), Arc::clone(&regex));
    Ok(regex)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seg {
    Key(String),
    Index(usize),
    Wildcard,
}

/// Parses `a.b[0].c`, `["odd key"]` and `[*]`. A wildcard is only allowed where `allow_wildcard`.
pub fn parse_path(path: &str, allow_wildcard: bool) -> Result<Vec<Seg>> {
    let bad = |message: &str| Error::Collector(format!("`{path}`: {message}"));
    if path.len() > 200 {
        return Err(bad("is too long"));
    }
    let chars: Vec<char> = path.chars().collect();
    let mut segments = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        match chars[at] {
            '.' => at += 1,
            '[' => {
                let close = chars[at..]
                    .iter()
                    .position(|char| *char == ']')
                    .map(|offset| at + offset)
                    .ok_or_else(|| bad("has an unclosed ["))?;
                let inside: String = chars[at + 1..close].iter().collect();
                segments.push(if inside == "*" {
                    if !allow_wildcard {
                        return Err(bad(
                            "a wildcard is only allowed in records.path, links.path, empty.path and an extract with join",
                        ));
                    }
                    Seg::Wildcard
                } else if let Ok(index) = inside.parse::<usize>() {
                    Seg::Index(index)
                } else if inside.len() >= 2 && inside.starts_with('"') && inside.ends_with('"') {
                    Seg::Key(inside[1..inside.len() - 1].to_owned())
                } else {
                    return Err(bad("brackets hold a number, * or a quoted key"));
                });
                at = close + 1;
            }
            _ => {
                let start = at;
                while at < chars.len() && chars[at] != '.' && chars[at] != '[' {
                    at += 1;
                }
                let key: String = chars[start..at].iter().collect();
                if key.is_empty() {
                    return Err(bad("has an empty key"));
                }
                segments.push(Seg::Key(key));
            }
        }
    }
    if segments
        .iter()
        .filter(|segment| **segment == Seg::Wildcard)
        .count()
        > 1
    {
        return Err(bad("at most one wildcard"));
    }
    Ok(segments)
}

/// Every node the path reaches. Missing keys and out-of-range indexes just yield nothing.
pub fn select<'a>(root: &'a Json, segments: &[Seg]) -> Vec<&'a Json> {
    let mut nodes = vec![root];
    for segment in segments {
        let mut next = Vec::new();
        for node in nodes {
            match (segment, node) {
                (Seg::Key(key), Json::Object(map)) => next.extend(map.get(key)),
                (Seg::Index(index), Json::Array(items)) => next.extend(items.get(*index)),
                (Seg::Wildcard, Json::Array(items)) => next.extend(items.iter()),
                (Seg::Wildcard, Json::Object(map)) => next.extend(map.values()),
                _ => {}
            }
        }
        nodes = next;
    }
    nodes
}

pub fn has_wildcard(segments: &[Seg]) -> bool {
    segments.contains(&Seg::Wildcard)
}

/// The JSON a page carries inside its markup: a `<script>`'s text (`__NEXT_DATA__`, JSON-LD, an
/// `application/json` state block) or the first capture group of a pattern (`window.__STATE__ =
/// {...};`). With `all`, every matching element that holds JSON, as one array.
pub fn embedded_json(body: &str, embedded: &Embedded) -> Result<Json> {
    let unreadable = || Error::Collector("the embedded data is not valid JSON".into());
    if let Some(css) = &embedded.css {
        let selector = css_selector(css).map_err(Error::Collector)?;
        let html = Html::parse_document(body);
        let mut parsed = html
            .select(&selector)
            .map(|element| serde_json::from_str::<Json>(element.text().collect::<String>().trim()));
        if embedded.all {
            let found: Vec<Json> = parsed.filter_map(std::result::Result::ok).collect();
            return if found.is_empty() {
                Err(Error::Collector(format!(
                    "no element matching `{css}` holds JSON"
                )))
            } else {
                Ok(Json::Array(found))
            };
        }
        return match parsed.next() {
            None => Err(Error::Collector(format!(
                "nothing on the page matches the embedded data selector `{css}`"
            ))),
            Some(first) => first.map_err(|_| unreadable()),
        };
    }
    let pattern = embedded.regex.as_deref().unwrap_or_default();
    let regex = check_regex(pattern, "embedded.regex")?;
    let group = embedded.group.unwrap_or(1) as usize;
    let captured = regex
        .captures(body)
        .and_then(|captures| captures.get(group))
        .ok_or_else(|| {
            Error::Collector("the embedded data pattern matches nothing on the page".into())
        })?;
    serde_json::from_str(captured.as_str().trim()).map_err(|_| unreadable())
}
