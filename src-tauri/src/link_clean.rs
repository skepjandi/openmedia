//! The cleaner for links the user follows, copies, shares or types: tracking query parameters are
//! removed and redirect-tracker addresses are replaced by their destination.
//!
//! The data is Brave's (MPL-2.0): `query-filter` strips parameters everywhere, `clean-urls` only on
//! the sites it lists, `debounce` unwraps redirect trackers. Two readers apply it. On a click, the
//! page script `openmedia-link-cleaner.js` rewrites the link; `clean` applies the same rules to an
//! address the shell copies, shares or opens. Nothing is downloaded at runtime.

use std::collections::HashSet;
use std::sync::LazyLock;

use base64::{Engine, prelude::BASE64_STANDARD_NO_PAD};
use percent_encoding::percent_decode_str;
use regex::Regex;
use serde::Deserialize;
use serde_json::{Value, json};
use url::Url;

use crate::error::{Error, Result};

const QUERY_FILTER: &str = include_str!("../../blocklists/brave-query-filter.json");
const CLEAN_URLS: &str = include_str!("../../blocklists/brave-clean-urls.json");
const DEBOUNCE: &str = include_str!("../../blocklists/brave-debounce.json");
const CLEANER: &str = include_str!("../../blocklists/openmedia-link-cleaner.js");

/// Three hops end every real chain of redirect trackers and bound a loop.
const MAX_HOPS: usize = 3;

static SCRIPT: LazyLock<std::result::Result<String, String>> =
    LazyLock::new(|| build().map_err(|error| error.to_string()));

static CLEANING: LazyLock<std::result::Result<Cleaning, String>> =
    LazyLock::new(|| Cleaning::load().map_err(|error| error.to_string()));

/// The script that installs the cleaner, built once.
pub fn script() -> Result<&'static str> {
    SCRIPT
        .as_deref()
        .map_err(|message| Error::AdBlock(message.clone()))
}

/// The address with tracking parameters removed and redirect trackers replaced by their
/// destination. Whether cleaning is on for the address's site is the caller's decision.
pub fn clean(href: &str) -> Result<String> {
    CLEANING
        .as_ref()
        .map(|cleaning| cleaning.clean(href))
        .map_err(|message| Error::AdBlock(message.clone()))
}

fn build() -> Result<String> {
    let mut strip = rules(QUERY_FILTER, "query-filter")?;
    strip.extend(rules(CLEAN_URLS, "clean-urls")?);
    let data = json!({ "strip": strip, "debounce": rules(DEBOUNCE, "debounce")? });
    Ok(format!("window.__openmediaLinkRules={data};\n{CLEANER}"))
}

fn rules(text: &str, name: &str) -> Result<Vec<Value>> {
    let parsed: Value = serde_json::from_str(text)
        .map_err(|error| Error::AdBlock(format!("invalid {name} data: {error}")))?;
    match parsed {
        Value::Array(rules) if !rules.is_empty() => Ok(rules),
        _ => Err(Error::AdBlock(format!("{name} data holds no rules"))),
    }
}

#[derive(Deserialize)]
struct RawRule {
    include: Vec<String>,
    #[serde(default)]
    exclude: Vec<String>,
    #[serde(default)]
    params: Vec<String>,
    #[serde(default)]
    action: String,
    #[serde(default)]
    param: String,
    #[serde(default)]
    prepend_scheme: Option<String>,
    #[serde(default)]
    pref: Option<Value>,
}

fn parse_rules(values: Vec<Value>, name: &str) -> Result<Vec<RawRule>> {
    values
        .into_iter()
        .map(|value| {
            serde_json::from_value(value)
                .map_err(|error| Error::AdBlock(format!("invalid {name} rule: {error}")))
        })
        .collect()
}

/// The rules as the page script applies them, compiled once.
struct Cleaning {
    strip: Vec<StripRule>,
    unwrap: Vec<UnwrapRule>,
}

impl Cleaning {
    fn load() -> Result<Self> {
        let mut strip = parse_rules(rules(QUERY_FILTER, "query-filter")?, "query-filter")?;
        strip.extend(parse_rules(rules(CLEAN_URLS, "clean-urls")?, "clean-urls")?);
        let unwrap = parse_rules(rules(DEBOUNCE, "debounce")?, "debounce")?
            .into_iter()
            .filter_map(UnwrapRule::from_raw)
            .collect();
        Ok(Self {
            strip: strip
                .into_iter()
                .map(|rule| StripRule {
                    matcher: Matcher::new(&rule.include, &rule.exclude),
                    params: rule.params,
                })
                .collect(),
            unwrap,
        })
    }

    fn clean(&self, href: &str) -> String {
        let mut current = href.to_owned();
        for _ in 0..MAX_HOPS {
            match self.unwrapped(&current) {
                Some(target) => current = target,
                None => break,
            }
        }
        self.stripped(&current)
    }

    /// The address a redirect tracker leads to, or `None`.
    fn unwrapped(&self, href: &str) -> Option<String> {
        let url = parse(href)?;
        self.unwrap.iter().find_map(|rule| {
            if !rule.matcher.applies(href) {
                return None;
            }
            let target = rule.unwrap.target(&url)?;
            let target = match &rule.prepend_scheme {
                Some(scheme) if !has_scheme(&target) => format!("{scheme}://{target}"),
                _ => target,
            };
            (target != href && parse(&target).is_some()).then_some(target)
        })
    }

    /// The address without the query parameters the rules strip from it.
    fn stripped(&self, href: &str) -> String {
        let Some(url) = parse(href) else {
            return href.to_owned();
        };
        let Some(query) = url.query().filter(|query| !query.is_empty()) else {
            return href.to_owned();
        };
        let names: HashSet<&str> = self
            .strip
            .iter()
            .filter(|rule| rule.matcher.applies(href))
            .flat_map(|rule| rule.params.iter().map(String::as_str))
            .collect();
        if names.is_empty() {
            return href.to_owned();
        }
        let pairs: Vec<&str> = query.split('&').collect();
        let kept: Vec<&str> = pairs
            .iter()
            .copied()
            .filter(|pair| {
                let name = pair.split_once('=').map_or(*pair, |(name, _)| name);
                !names.contains(name) && !names.contains(decode(name).as_str())
            })
            .collect();
        if kept.len() == pairs.len() {
            return href.to_owned();
        }
        let remaining = (!kept.is_empty()).then(|| kept.join("&"));
        let mut cleaned = url;
        cleaned.set_query(remaining.as_deref());
        cleaned.to_string()
    }
}

/// Brave's patterns and the `include`/`exclude` lists of one rule. A pattern that cannot compile
/// matches nothing.
struct Matcher {
    include: Vec<Regex>,
    exclude: Vec<Regex>,
}

impl Matcher {
    fn new(include: &[String], exclude: &[String]) -> Self {
        Self {
            include: compile(include),
            exclude: compile(exclude),
        }
    }

    fn applies(&self, href: &str) -> bool {
        self.include.iter().any(|pattern| pattern.is_match(href))
            && !self.exclude.iter().any(|pattern| pattern.is_match(href))
    }
}

fn compile(patterns: &[String]) -> Vec<Regex> {
    patterns
        .iter()
        .filter_map(|pattern| pattern_regex(pattern))
        .collect()
}

struct StripRule {
    matcher: Matcher,
    params: Vec<String>,
}

struct UnwrapRule {
    matcher: Matcher,
    unwrap: Unwrap,
    prepend_scheme: Option<String>,
}

impl UnwrapRule {
    /// Rules that depend on a browser preference (`pref`, such as leaving AMP pages) are the
    /// user's choice in Brave, so they are not applied here. Actions other than the three below
    /// (templates, for example) are left out too.
    fn from_raw(rule: RawRule) -> Option<Self> {
        if rule.pref.is_some() {
            return None;
        }
        let unwrap = match rule.action.as_str() {
            "redirect" => Unwrap::Query(rule.param),
            "base64,redirect" => Unwrap::Base64Query(rule.param),
            "regex-path" => Unwrap::Path(Regex::new(&rule.param).ok()?),
            _ => return None,
        };
        Some(Self {
            matcher: Matcher::new(&rule.include, &rule.exclude),
            unwrap,
            prepend_scheme: rule.prepend_scheme.filter(|scheme| !scheme.is_empty()),
        })
    }
}

enum Unwrap {
    /// The destination is the parameter's value.
    Query(String),
    /// The destination is the parameter's value, base64 encoded.
    Base64Query(String),
    /// The destination is the first group of the path pattern.
    Path(Regex),
}

impl Unwrap {
    fn target(&self, url: &Url) -> Option<String> {
        let target = match self {
            Self::Query(name) => query_value(url, name),
            Self::Base64Query(name) => query_value(url, name).and_then(|value| from_base64(&value)),
            Self::Path(pattern) => pattern
                .captures(url.path())
                .and_then(|captures| captures.get(1))
                .map(|matched| decode(matched.as_str())),
        };
        target.filter(|target| !target.is_empty())
    }
}

/// A Chrome match pattern (`scheme://host/path`) as an anchored, case-insensitive regular
/// expression. `*` as the scheme means http or https; a leading `*.` on the host means the host and
/// its subdomains; any other `*` matches anything.
fn pattern_regex(pattern: &str) -> Option<Regex> {
    let (scheme, rest) = pattern.split_once("://")?;
    let (host, path) = match rest.find('/') {
        Some(slash) => (&rest[..slash], &rest[slash..]),
        None => (rest, "/*"),
    };
    let scheme_source = if scheme == "*" {
        "https?".to_owned()
    } else {
        glob(scheme, ".*")
    };
    let host_source = if host == "*" {
        "[^/]*".to_owned()
    } else if let Some(domain) = host.strip_prefix("*.") {
        format!(r"(?:[^/]*\.)?{}", glob(domain, "[^/]*"))
    } else {
        glob(host, "[^/]*")
    };
    Regex::new(&format!(
        "(?i)^{scheme_source}://{host_source}{}$",
        glob(path, ".*")
    ))
    .ok()
}

/// The text with each `*` replaced by `wildcard` and everything else escaped.
fn glob(text: &str, wildcard: &str) -> String {
    text.split('*')
        .map(regex::escape)
        .collect::<Vec<_>>()
        .join(wildcard)
}

fn parse(href: &str) -> Option<Url> {
    Url::parse(href)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))
}

fn query_value(url: &Url, name: &str) -> Option<String> {
    url.query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
}

/// `decodeURIComponent`: a malformed escape or bytes that are not UTF-8 leave the text as it is.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let escapes_well_formed = bytes.iter().enumerate().all(|(index, byte)| {
        *byte != b'%'
            || bytes
                .get(index + 1..index + 3)
                .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit))
    });
    if !escapes_well_formed {
        return text.to_owned();
    }
    percent_decode_str(text)
        .decode_utf8()
        .map_or_else(|_| text.to_owned(), |decoded| decoded.into_owned())
}

/// `atob` on a standard or URL-safe base64 value, read as UTF-8; `None` when it is not valid.
fn from_base64(value: &str) -> Option<String> {
    let standard: String = value
        .chars()
        .map(|character| match character {
            '-' => '+',
            '_' => '/',
            other => other,
        })
        .collect();
    let bytes = BASE64_STANDARD_NO_PAD
        .decode(standard.trim_end_matches('='))
        .ok()?;
    String::from_utf8(bytes).ok()
}

/// Whether `text` starts with a URL scheme such as `https://`.
fn has_scheme(text: &str) -> bool {
    text.split_once("://").is_some_and(|(scheme, _)| {
        scheme.starts_with(|character: char| character.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "+.-".contains(character))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

    #[test]
    fn the_script_carries_every_data_set_in_front_of_the_cleaner() {
        let script = script().expect("bundled data is valid");
        assert!(script.starts_with("window.__openmediaLinkRules={"));
        assert!(script.ends_with(CLEANER));
        let data = script
            .strip_prefix("window.__openmediaLinkRules=")
            .and_then(|rest| rest.split_once(";\n"))
            .map(|(data, _)| data)
            .expect("data comes first");
        let parsed: Value = serde_json::from_str(data).expect("data is JSON");
        let strip = parsed["strip"].as_array().expect("strip rules").len();
        let debounce = parsed["debounce"].as_array().expect("debounce rules").len();
        assert!(strip > 30, "{strip} strip rules");
        assert!(debounce > 30, "{debounce} debounce rules");
    }

    #[test]
    fn malformed_or_empty_data_is_an_error() {
        assert!(matches!(rules("not json", "x"), Err(Error::AdBlock(_))));
        assert!(matches!(rules("[]", "x"), Err(Error::AdBlock(_))));
        assert!(matches!(rules("{}", "x"), Err(Error::AdBlock(_))));
    }

    fn cleaned(href: &str) -> String {
        clean(href).expect("bundled data is valid")
    }

    #[test]
    fn removes_tracking_parameters_and_keeps_the_rest() {
        assert_eq!(
            cleaned("https://example.com/a?fbclid=1&id=2"),
            "https://example.com/a?id=2"
        );
        assert_eq!(
            cleaned("https://example.com/?fbclid=1"),
            "https://example.com/"
        );
    }

    #[test]
    fn leaves_an_address_with_nothing_to_remove_alone() {
        let href = "https://example.com/path?id=2#top";
        assert_eq!(cleaned(href), href);
    }

    #[test]
    fn a_site_rule_strips_its_parameters_by_decoded_name() {
        assert_eq!(
            cleaned("https://www.facebook.com/x?__cft__%5B0%5D=1&id=2"),
            "https://www.facebook.com/x?id=2"
        );
    }

    #[test]
    fn a_site_rule_applies_to_subdomains_only_under_its_domain() {
        assert_eq!(
            cleaned("https://m.facebook.com/x?__tn__=1&id=2"),
            "https://m.facebook.com/x?id=2"
        );
        let elsewhere = "https://facebook.com.example.net/x?__tn__=1";
        assert_eq!(cleaned(elsewhere), elsewhere);
    }

    #[test]
    fn replaces_a_redirect_tracker_with_its_destination_then_cleans_that() {
        let destination = "https://store.example.net/p/1?fbclid=zz&size=m";
        let href = format!("https://r.bttn.io/go?btn_url={}", encode(destination));
        assert_eq!(cleaned(&href), "https://store.example.net/p/1?size=m");
    }

    #[test]
    fn decodes_a_url_safe_base64_destination() {
        let destination = "https://store.example.net/p/1?q=a~b";
        let encoded = BASE64_STANDARD_NO_PAD
            .encode(destination)
            .replace('+', "-")
            .replace('/', "_");
        let href = format!("https://pvn.mediamarkt.de/trck/eclick/x?url64fb={encoded}");
        assert_eq!(cleaned(&href), destination);
        assert_eq!(from_base64("aGk"), Some("hi".to_owned()));
        assert_eq!(from_base64("_w"), None, "bytes that are not UTF-8");
    }

    #[test]
    fn takes_the_destination_from_the_path_when_the_rule_says_so() {
        assert_eq!(
            cleaned("https://click.redditmail.com/CL0/https:%2F%2Fexample.com%2Fpage/1/abc"),
            "https://example.com/page"
        );
    }

    #[test]
    fn follows_a_chain_of_trackers_but_stops_after_three() {
        let wrap = |inner: &str| format!("https://r.bttn.io/go?btn_url={}", encode(inner));
        let end = "https://example.com/end";
        assert_eq!(cleaned(&wrap(&wrap(end))), end);
        assert!(cleaned(&wrap(&wrap(&wrap(&wrap(end))))).starts_with("https://r.bttn.io/"));
    }

    #[test]
    fn ignores_a_destination_that_is_not_a_web_address() {
        let href = format!(
            "https://r.bttn.io/go?btn_url={}",
            encode("javascript:alert(1)")
        );
        assert_eq!(cleaned(&href), href);
    }

    #[test]
    fn does_not_apply_rules_brave_ties_to_a_user_preference() {
        let href = "https://www-example-com.cdn.ampproject.org/c/s/www.example.com/story";
        assert_eq!(cleaned(href), href);
    }

    #[test]
    fn leaves_addresses_that_are_not_web_addresses_alone() {
        assert_eq!(cleaned("file:///tmp/a?fbclid=1"), "file:///tmp/a?fbclid=1");
        assert_eq!(cleaned("not a url"), "not a url");
    }

    #[test]
    fn a_malformed_escape_in_a_parameter_name_is_kept_as_written() {
        assert_eq!(decode("a%zzb%41"), "a%zzb%41");
        assert_eq!(decode("a%41b"), "aAb");
    }

    #[test]
    fn a_pattern_matches_scheme_host_and_path_as_written() {
        let facebook = pattern_regex("*://*.facebook.com/*").expect("compiles");
        assert!(facebook.is_match("https://www.facebook.com/x"));
        assert!(facebook.is_match("http://facebook.com/"));
        assert!(!facebook.is_match("https://facebook.com.example.net/"));
        assert!(pattern_regex("not a pattern").is_none());
    }

    fn encode(text: &str) -> String {
        utf8_percent_encode(text, NON_ALPHANUMERIC).to_string()
    }
}
