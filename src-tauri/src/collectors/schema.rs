//! The collector format: a small validated file that says what to read, from where, how often and
//! how long to keep it. It is data, parsed and checked in Rust before anything runs.

use std::collections::HashSet;

use regex::RegexBuilder;
use serde::{Deserialize, Serialize};
use url::{Host, Url};

use crate::error::{Error, Result};
use crate::recipes::matcher::Matcher;
use crate::recipes::script_policy::{self, MAX_CODE_BYTES};
use crate::recipes::{is_plain_text, is_script_text, validate_selector};

pub const SCHEMA_VERSION: u32 = 1;
/// The shortest time between two runs. Not overridable by a collector.
pub const MIN_INTERVAL_MINUTES: u32 = 15;
pub const MAX_INTERVAL_MINUTES: u32 = 7 * 24 * 60;
pub const MAX_EXTRACTS: usize = 8;
pub const MAX_PATTERNS: usize = 10;
pub const MAX_URL_CHARS: usize = 300;
const MAX_ID_CHARS: usize = 80;
const MAX_NAME_CHARS: usize = 60;
const MAX_LABEL_CHARS: usize = 40;
const MAX_UNIT_CHARS: usize = 8;
const MAX_PATH_CHARS: usize = 120;
const MAX_PATTERN_CHARS: usize = 120;
const MAX_ATTR_CHARS: usize = 40;
pub const MAX_SUMMARY_CHARS: usize = 140;
const MIN_TIMEOUT_MS: u32 = 1_000;
const MAX_TIMEOUT_MS: u32 = 30_000;
const DEFAULT_TIMEOUT_MS: u32 = 10_000;
const MAX_TEXT_CHARS: usize = 500;
const DEFAULT_TEXT_CHARS: usize = 200;
const MAX_RETENTION_DAYS: u32 = 3650;
const MAX_RETENTION_SAMPLES: u32 = 100_000;
const REGEX_SIZE_LIMIT: usize = 100_000;

pub const MARKET_ID_PREFIX: &str = "market.";
pub const LOCAL_ID_PREFIX: &str = "local.";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Collector {
    pub schema: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub source: Source,
    pub extract: Vec<Extract>,
    pub schedule: Schedule,
    #[serde(default)]
    pub retention: Retention,
    #[serde(default)]
    pub meta: Meta,
    #[serde(default)]
    pub widget: Option<Widget>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Widget {
    pub field: String,
    pub label: String,
    pub placement: WidgetPlacement,
    #[serde(default)]
    pub selector: Option<String>,
    #[serde(rename = "on")]
    pub on: Vec<String>,
    #[serde(default)]
    pub cross_host: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WidgetPlacement {
    Badge,
    Corner,
    InlineAfter,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Source {
    /// A public address read from Rust: HTTPS GET, no cookies, no referrer.
    #[serde(rename_all = "camelCase")]
    Http { url: String, format: HttpFormat },
    /// A page loaded in the collector's profile, read in an off-screen view.
    #[serde(rename_all = "camelCase")]
    Page {
        #[serde(rename = "match")]
        matches: Vec<String>,
        /// A concrete address to load. Required because patterns may contain wildcards.
        #[serde(default)]
        url: Option<String>,
        #[serde(default)]
        wait_for: Option<String>,
        #[serde(default = "default_timeout")]
        timeout_ms: u32,
    },
}

fn default_timeout() -> u32 {
    DEFAULT_TIMEOUT_MS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HttpFormat {
    Json,
    Text,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Extract {
    pub name: String,
    #[serde(default)]
    pub label: Option<String>,
    pub from: Locate,
    pub parse: Parse,
    #[serde(default)]
    pub unit: Option<String>,
    /// Account or logged-in data: never shown inside a page and never sent by a sink unless the
    /// user ticks it.
    #[serde(default)]
    pub sensitive: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Locate {
    /// A dotted path into a JSON body: `data.items[0].price`.
    Path { path: String },
    /// The whole text body.
    Body,
    /// The text or an attribute of the first element a selector matches in a page.
    Css {
        css: String,
        #[serde(default)]
        attr: Option<String>,
    },
    /// A function body run in the page that returns a string or a number. Only bundled collectors
    /// and ones the user's assistant wrote and the user accepted may carry one.
    Script { code: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Parse {
    #[serde(rename_all = "camelCase")]
    Number {
        #[serde(default)]
        min: Option<f64>,
        #[serde(default)]
        max: Option<f64>,
        #[serde(default)]
        decimal: Decimal,
    },
    #[serde(rename_all = "camelCase")]
    Text {
        #[serde(default = "default_text_chars")]
        max_chars: usize,
    },
    #[serde(rename_all = "camelCase")]
    Regex {
        pattern: String,
        #[serde(default = "default_group")]
        group: usize,
        #[serde(default)]
        number: bool,
    },
}

fn default_text_chars() -> usize {
    DEFAULT_TEXT_CHARS
}

fn default_group() -> usize {
    1
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Decimal {
    #[default]
    Dot,
    Comma,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Schedule {
    pub every_minutes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Retention {
    #[serde(default = "default_days")]
    pub days: u32,
    #[serde(default = "default_samples")]
    pub max_samples: u32,
}

fn default_days() -> u32 {
    365
}

fn default_samples() -> u32 {
    20_000
}

impl Default for Retention {
    fn default() -> Self {
        Self {
            days: default_days(),
            max_samples: default_samples(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Meta {
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
}

/// Whether a collector may carry `script` extraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trust {
    /// Shared or about to be shared: declarative extraction only.
    Untrusted,
    /// Bundled (reviewed in a pull request) or written by the user's assistant and accepted.
    Reviewed,
}

impl Collector {
    pub fn parse(text: &str, trust: Trust) -> Result<Self> {
        let collector: Self = serde_json::from_str(text).map_err(|e| invalid(e.to_string()))?;
        collector.validate(trust)?;
        Ok(collector)
    }

    pub fn validate(&self, trust: Trust) -> Result<()> {
        if self.schema != SCHEMA_VERSION {
            return Err(invalid(format!(
                "collector {} uses unsupported schema {}",
                self.id, self.schema
            )));
        }
        self.validate_identity()?;
        if trust == Trust::Untrusted && self.id.starts_with("market.official.") {
            return Err(invalid(
                "an untrusted collector may not use an official id".into(),
            ));
        }
        self.validate_source()?;
        self.validate_extracts(trust)?;
        if !(MIN_INTERVAL_MINUTES..=MAX_INTERVAL_MINUTES).contains(&self.schedule.every_minutes) {
            return Err(invalid(format!(
                "a collector runs every {MIN_INTERVAL_MINUTES} to {MAX_INTERVAL_MINUTES} minutes"
            )));
        }
        let retention = &self.retention;
        if !(1..=MAX_RETENTION_DAYS).contains(&retention.days)
            || !(100..=MAX_RETENTION_SAMPLES).contains(&retention.max_samples)
        {
            return Err(invalid("retention is outside its limits".into()));
        }
        self.validate_meta()?;
        self.validate_widget()
    }

    fn validate_widget(&self) -> Result<()> {
        let Some(widget) = &self.widget else {
            return Ok(());
        };
        let field_exists = self.extract.iter().any(|field| field.name == widget.field);
        if !field_exists || !is_plain_text(&widget.label, 24) || widget.on.is_empty() {
            return Err(invalid(
                "the widget needs a known field, short label and page patterns".into(),
            ));
        }
        match (widget.placement, widget.selector.as_deref()) {
            (WidgetPlacement::InlineAfter, Some(selector)) => validate_selector(selector)?,
            (WidgetPlacement::InlineAfter, None) => {
                return Err(invalid("an inline-after widget needs a selector".into()));
            }
            (_, Some(_)) => {
                return Err(invalid("only inline-after widgets have a selector".into()));
            }
            (_, None) => {}
        }
        let source_hosts: Vec<String> = match &self.source {
            Source::Http { url, .. } => Url::parse(url)
                .ok()
                .and_then(|url| url.host_str().map(str::to_owned))
                .into_iter()
                .collect(),
            Source::Page { matches, .. } => {
                matches.iter().filter_map(|p| Self::host_of(p)).collect()
            }
        };
        for pattern in &widget.on {
            if !pattern.starts_with("https://") || pattern.len() > MAX_PATTERN_CHARS {
                return Err(invalid(format!(
                    "widget page pattern is not HTTPS: {pattern}"
                )));
            }
            Matcher::parse(pattern)?;
            let host = Self::host_of(pattern)
                .ok_or_else(|| invalid("widget page pattern has no host".into()))?;
            if !widget.cross_host
                && !source_hosts
                    .iter()
                    .any(|source| Self::host_pattern_covers(source, &host))
            {
                return Err(invalid(
                    "cross-host widgets must be explicitly enabled".into(),
                ));
            }
        }
        Ok(())
    }

    fn validate_identity(&self) -> Result<()> {
        let rest = self
            .id
            .strip_prefix(MARKET_ID_PREFIX)
            .or_else(|| self.id.strip_prefix(LOCAL_ID_PREFIX))
            .unwrap_or_default();
        let id_ok = self.id.len() <= MAX_ID_CHARS
            && !rest.is_empty()
            && rest
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-');
        if !id_ok {
            return Err(invalid(
                "a collector id is market. or local. then lowercase letters, digits, '.' and '-'"
                    .into(),
            ));
        }
        if !is_plain_text(&self.name, MAX_NAME_CHARS) {
            return Err(invalid("a collector needs a plain name".into()));
        }
        let parts: Vec<&str> = self.version.split('.').collect();
        if parts.len() != 3 || parts.iter().any(|p| p.parse::<u32>().is_err()) {
            return Err(invalid("a version is three numbers".into()));
        }
        Ok(())
    }

    fn validate_source(&self) -> Result<()> {
        match &self.source {
            Source::Http { url, .. } => validate_public_url(url),
            Source::Page {
                matches,
                url,
                wait_for,
                timeout_ms,
            } => {
                if matches.is_empty() || matches.len() > MAX_PATTERNS {
                    return Err(invalid(format!(
                        "a page collector matches 1 to {MAX_PATTERNS} addresses"
                    )));
                }
                for pattern in matches {
                    if !pattern.starts_with("https://") || pattern.len() > MAX_PATTERN_CHARS {
                        return Err(invalid(format!("match pattern is not HTTPS: {pattern}")));
                    }
                    Matcher::parse(pattern)?;
                }
                let url = url
                    .as_deref()
                    .ok_or_else(|| invalid("a page collector needs a concrete HTTPS url".into()))?;
                validate_public_url(url)?;
                let parsed_url = Url::parse(url)
                    .map_err(|_| invalid("page collector url is not a URL".into()))?;
                if !matches.iter().any(|pattern| {
                    Matcher::parse(pattern).is_ok_and(|matcher| matcher.matches(&parsed_url))
                }) {
                    return Err(invalid(
                        "the page collector url must be covered by a match pattern".into(),
                    ));
                }
                if let Some(selector) = wait_for {
                    validate_selector(selector)?;
                }
                if !(MIN_TIMEOUT_MS..=MAX_TIMEOUT_MS).contains(timeout_ms) {
                    return Err(invalid("the wait is 1 to 30 seconds".into()));
                }
                Ok(())
            }
        }
    }

    fn validate_extracts(&self, trust: Trust) -> Result<()> {
        if self.extract.is_empty() || self.extract.len() > MAX_EXTRACTS {
            return Err(invalid(format!(
                "a collector reads 1 to {MAX_EXTRACTS} values"
            )));
        }
        let mut seen = HashSet::new();
        for extract in &self.extract {
            let name_ok = extract.name.len() <= 24
                && extract
                    .name
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_lowercase())
                && extract
                    .name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
            if !name_ok || !seen.insert(extract.name.as_str()) {
                return Err(invalid(format!("value name {} is invalid", extract.name)));
            }
            if extract
                .label
                .as_deref()
                .is_some_and(|label| !is_plain_text(label, MAX_LABEL_CHARS))
                || extract
                    .unit
                    .as_deref()
                    .is_some_and(|unit| !is_plain_text(unit, MAX_UNIT_CHARS))
            {
                return Err(invalid(format!("value {} has unsafe text", extract.name)));
            }
            self.validate_locate(extract, trust)?;
            validate_parse(&extract.parse)?;
        }
        Ok(())
    }

    fn validate_locate(&self, extract: &Extract, trust: Trust) -> Result<()> {
        let wrong = || {
            invalid(format!(
                "value {} cannot be read this way from this source",
                extract.name
            ))
        };
        match (&self.source, &extract.from) {
            (
                Source::Http {
                    format: HttpFormat::Json,
                    ..
                },
                Locate::Path { path },
            ) => validate_path(path),
            (
                Source::Http {
                    format: HttpFormat::Text,
                    ..
                },
                Locate::Body,
            ) => Ok(()),
            (Source::Page { .. }, Locate::Css { css, attr }) => {
                validate_selector(css)?;
                match attr {
                    Some(attr) if !valid_attribute(attr) => {
                        Err(invalid(format!("attribute {attr} is not readable")))
                    }
                    _ => Ok(()),
                }
            }
            (Source::Page { .. }, Locate::Script { code }) => {
                if trust != Trust::Reviewed {
                    return Err(invalid(format!(
                        "value {} runs a script, which only a reviewed collector may",
                        extract.name
                    )));
                }
                validate_script(&extract.name, code)
            }
            _ => Err(wrong()),
        }
    }

    fn validate_meta(&self) -> Result<()> {
        let meta = &self.meta;
        if meta.summary.as_deref().is_some_and(|summary| {
            summary.trim().is_empty() || !is_plain_text(summary, MAX_SUMMARY_CHARS)
        }) || meta
            .author
            .as_deref()
            .is_some_and(|author| !is_plain_text(author, MAX_NAME_CHARS))
        {
            return Err(invalid("the summary or author has unsafe text".into()));
        }
        if let Some(homepage) = &meta.homepage {
            let parsed =
                Url::parse(homepage).map_err(|_| invalid("homepage is not a URL".into()))?;
            if parsed.scheme() != "https" || homepage.len() > MAX_URL_CHARS {
                return Err(invalid("the homepage is an HTTPS address".into()));
            }
        }
        Ok(())
    }

    /// The hosts the collector contacts, for the disclosure shown before it is enabled.
    pub fn hosts(&self) -> Vec<String> {
        match &self.source {
            Source::Http { url, .. } => Url::parse(url)
                .ok()
                .and_then(|url| url.host_str().map(str::to_owned))
                .into_iter()
                .collect(),
            Source::Page { matches, .. } => {
                let mut hosts: Vec<String> = matches
                    .iter()
                    .filter_map(|pattern| Matcher::parse(pattern).ok())
                    .map(|matcher| matcher.host)
                    .collect();
                hosts.sort();
                hosts.dedup();
                hosts
            }
        }
    }

    pub(crate) fn host_of(pattern: &str) -> Option<String> {
        pattern
            .strip_prefix("https://")?
            .split('/')
            .next()
            .map(str::to_ascii_lowercase)
    }

    fn host_pattern_covers(source: &str, page: &str) -> bool {
        match source.strip_prefix("*.") {
            Some(suffix) => {
                page == suffix
                    || page
                        .strip_suffix(suffix)
                        .is_some_and(|prefix| prefix.ends_with('.'))
            }
            None => source == "*" || source == page,
        }
    }
    pub fn has_script(&self) -> bool {
        self.extract
            .iter()
            .any(|extract| matches!(extract.from, Locate::Script { .. }))
    }
}

fn invalid(message: String) -> Error {
    Error::Collector(message)
}

/// A literal HTTPS address on a public name: no credentials, no IP address, no private name, no
/// placeholder. The address never changes with what was collected.
fn validate_public_url(raw: &str) -> Result<()> {
    if raw.len() > MAX_URL_CHARS || raw.contains(['{', '}']) || raw.chars().any(char::is_control) {
        return Err(invalid("the address is not a plain literal".into()));
    }
    let url = Url::parse(raw).map_err(|_| invalid("the address is not a URL".into()))?;
    let public_name = match url.host() {
        Some(Host::Domain(name)) => {
            let name = name.to_ascii_lowercase();
            name.contains('.')
                && !name.ends_with(".local")
                && !name.ends_with(".internal")
                && !name.ends_with(".localhost")
                && name != "localhost"
        }
        _ => false,
    };
    if url.scheme() != "https"
        || !public_name
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.port().is_some()
    {
        return Err(invalid(
            "an address is HTTPS on a public name, with no login, port or fragment".into(),
        ));
    }
    Ok(())
}

fn validate_path(path: &str) -> Result<()> {
    let mut segments = 0;
    let ok = path.len() <= MAX_PATH_CHARS
        && !path.is_empty()
        && path.split('.').all(|segment| {
            segments += 1;
            let (key, mut indexes) = match segment.find('[') {
                Some(at) => segment.split_at(at),
                None => (segment, ""),
            };
            let key_ok = !key.is_empty()
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            let mut index_ok = true;
            while let Some(rest) = indexes.strip_prefix('[') {
                match rest.split_once(']') {
                    Some((digits, after))
                        if !digits.is_empty()
                            && digits.len() <= 4
                            && digits.chars().all(|c| c.is_ascii_digit()) =>
                    {
                        indexes = after;
                    }
                    _ => {
                        index_ok = false;
                        break;
                    }
                }
            }
            key_ok && index_ok && indexes.is_empty()
        });
    if ok {
        Ok(())
    } else {
        Err(invalid(format!("path {path} is malformed")))
    }
}

fn valid_attribute(attr: &str) -> bool {
    attr.len() <= MAX_ATTR_CHARS
        && attr.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && attr
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ':')
}

fn validate_script(name: &str, code: &str) -> Result<()> {
    let refuse = |reason: &str| invalid(format!("script for {name} {reason}"));
    if code.trim().is_empty() {
        return Err(refuse("has no code"));
    }
    if code.len() > MAX_CODE_BYTES {
        return Err(refuse("is too long"));
    }
    if !is_script_text(code) {
        return Err(refuse("has characters that cannot be shown safely"));
    }
    match script_policy::check_shape(code) {
        None => Ok(()),
        Some(finding) => Err(refuse(&format!("is refused: {}", finding.message))),
    }
}

fn validate_parse(parse: &Parse) -> Result<()> {
    match parse {
        Parse::Number { min, max, .. } => {
            let finite = |value: &Option<f64>| value.is_none_or(|v| v.is_finite());
            if !finite(min) || !finite(max) {
                return Err(invalid("a number limit is not finite".into()));
            }
            if let (Some(min), Some(max)) = (min, max)
                && min > max
            {
                return Err(invalid("a number minimum is above its maximum".into()));
            }
            Ok(())
        }
        Parse::Text { max_chars } => {
            if (1..=MAX_TEXT_CHARS).contains(max_chars) {
                Ok(())
            } else {
                Err(invalid("text is 1 to 500 characters".into()))
            }
        }
        Parse::Regex { pattern, group, .. } => {
            if pattern.len() > MAX_PATTERN_CHARS || pattern.chars().any(char::is_control) {
                return Err(invalid("a pattern is up to 120 plain characters".into()));
            }
            let compiled = RegexBuilder::new(pattern)
                .size_limit(REGEX_SIZE_LIMIT)
                .build()
                .map_err(|_| invalid(format!("pattern {pattern} does not compile")))?;
            if *group >= compiled.captures_len() {
                return Err(invalid("a pattern has no such group".into()));
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HTTP: &str = r#"{
        "schema": 1, "id": "local.btc", "name": "Bitcoin", "version": "1.0.0",
        "source": {"kind": "http", "url": "https://api.example.com/v1/price", "format": "json"},
        "extract": [{"name": "price", "from": {"kind": "path", "path": "data.items[0].price"},
                     "parse": {"kind": "number", "min": 0}, "unit": "LKR"}],
        "schedule": {"everyMinutes": 30}
    }"#;

    fn page(code: &str) -> String {
        format!(
            r#"{{
            "schema": 1, "id": "local.shop", "name": "Shop", "version": "1.0.0",
            "source": {{"kind": "page", "match": ["https://shop.example.com/item/*"], "url": "https://shop.example.com/item/widget", "waitFor": ".price"}},
            "extract": [{{"name": "price", "from": {code}, "parse": {{"kind": "number"}}}}],
            "schedule": {{"everyMinutes": 60}}
        }}"#
        )
    }

    fn refused(text: &str) -> String {
        Collector::parse(text, Trust::Reviewed)
            .unwrap_err()
            .to_string()
    }

    #[test]
    fn a_plain_http_collector_is_accepted() {
        let collector = Collector::parse(HTTP, Trust::Untrusted).unwrap();
        assert_eq!(collector.hosts(), ["api.example.com"]);
        assert_eq!(collector.retention, Retention::default());
    }

    #[test]
    fn an_interval_below_the_floor_is_refused() {
        let text = HTTP.replace("30", "5");
        assert!(refused(&text).contains("every 15"), "{}", refused(&text));
    }

    #[test]
    fn an_address_that_is_not_a_literal_public_https_name_is_refused() {
        for url in [
            "http://api.example.com/x",
            "https://127.0.0.1/x",
            "https://localhost/x",
            "https://printer.local/x",
            "https://user:pw@api.example.com/x",
            "https://api.example.com:8443/x",
            "https://api.example.com/{{price}}",
            "https://api.example.com/x#frag",
        ] {
            let text = HTTP.replace("https://api.example.com/v1/price", url);
            assert!(Collector::parse(&text, Trust::Reviewed).is_err(), "{url}");
        }
    }

    #[test]
    fn unknown_fields_and_a_wrong_source_for_the_locator_are_refused() {
        let text = HTTP.replace("\"unit\"", "\"surprise\": 1, \"unit\"");
        assert!(Collector::parse(&text, Trust::Reviewed).is_err());
        let text = HTTP.replace(
            r#"{"kind": "path", "path": "data.items[0].price"}"#,
            r#"{"kind": "css", "css": ".x"}"#,
        );
        assert!(Collector::parse(&text, Trust::Reviewed).is_err());
    }

    #[test]
    fn a_malformed_path_is_refused() {
        for path in ["", "a..b", "a[x]", "a[1", "a.b[1]c", "a b"] {
            let text = HTTP.replace("data.items[0].price", path);
            assert!(Collector::parse(&text, Trust::Reviewed).is_err(), "{path}");
        }
    }

    #[test]
    fn a_script_needs_a_reviewed_collector_and_keeps_the_shape_check() {
        let script = r#"{"kind": "script", "code": "return document.title;"}"#;
        assert!(Collector::parse(&page(script), Trust::Reviewed).is_ok());
        assert!(Collector::parse(&page(script), Trust::Untrusted).is_err());
        let escaping = r#"{"kind": "script", "code": "}); evil(); (function(){"}"#;
        assert!(Collector::parse(&page(escaping), Trust::Reviewed).is_err());
    }

    #[test]
    fn page_url_is_required_public_https_and_covered_by_a_match() {
        let valid = page(r#"{"kind": "css", "css": ".price"}"#);
        assert!(Collector::parse(&valid, Trust::Untrusted).is_ok());
        for url in [
            "http://shop.example.com/item/widget",
            "https://127.0.0.1/item/widget",
            "https://other.example.com/item/widget",
        ] {
            let invalid = valid.replace("https://shop.example.com/item/widget", url);
            assert!(
                Collector::parse(&invalid, Trust::Untrusted).is_err(),
                "{url}"
            );
        }
        let missing = valid.replace(r#", "url": "https://shop.example.com/item/widget""#, "");
        assert!(Collector::parse(&missing, Trust::Untrusted).is_err());
    }
    #[test]
    fn a_page_collector_reads_with_a_selector_and_an_attribute() {
        let css = r#"{"kind": "css", "css": ".price", "attr": "content"}"#;
        assert!(Collector::parse(&page(css), Trust::Untrusted).is_ok());
        let bad = r#"{"kind": "css", "css": ".price", "attr": "on click"}"#;
        assert!(Collector::parse(&page(bad), Trust::Untrusted).is_err());
    }

    #[test]
    fn a_pattern_that_does_not_compile_or_has_no_such_group_is_refused() {
        for pattern in ["(", "a(b)", "x{1000}{1000}"] {
            let text = HTTP.replace(
                r#"{"kind": "number", "min": 0}"#,
                &format!(r#"{{"kind": "regex", "pattern": {pattern:?}, "group": 2}}"#),
            );
            assert!(
                Collector::parse(&text, Trust::Reviewed).is_err(),
                "{pattern}"
            );
        }
    }

    #[test]
    fn inline_widget_placement_requires_a_valid_selector() {
        let widget = r#""widget":{"field":"price","label":"Price","placement":"inline-after","selector":".price","on":["https://api.example.com/*"]}"#;
        let text = HTTP.replace(
            r#""schedule": {"everyMinutes": 30}"#,
            &format!(r#""schedule": {{"everyMinutes": 30}}, {widget}"#),
        );
        assert!(Collector::parse(&text, Trust::Untrusted).is_ok());
        let invalid = text.replace(r#""selector":".price""#, r#""selector":"[""#);
        assert!(Collector::parse(&invalid, Trust::Untrusted).is_err());
    }

    #[test]
    fn shared_collector_vectors_match_untrusted_validation() {
        #[derive(Deserialize)]
        struct Vector {
            name: String,
            accept: bool,
            collector: serde_json::Value,
        }

        let vectors: Vec<Vector> =
            serde_json::from_str(include_str!("../../../shared/collector-vectors.json"))
                .expect("collector vectors are valid JSON");
        for vector in vectors {
            let result = Collector::parse(&vector.collector.to_string(), Trust::Untrusted);
            assert_eq!(result.is_ok(), vector.accept, "{}", vector.name);
        }
    }
}
