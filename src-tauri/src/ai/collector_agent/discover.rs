//! What a fetched page already holds that a collector can read without a browser: JSON in script
//! blocks and state assignments, the data addresses its own scripts and markup name, and the API
//! roots it declares. Everything here is read from the page text; nothing is requested, and no
//! knowledge of any particular site or platform lives in the code (that is the playbook's job).

use std::fmt::Write as _;
use std::sync::LazyLock;

use regex::Regex;
use scraper::{Html, Selector};
use serde_json::Value as Json;
#[cfg(test)]
use serde_json::json;
use url::Url;

use super::prune;
use crate::collectors::locate;
use crate::collectors::schema::{Embedded, host_is_public};

const MAX_BLOCKS: usize = 6;
const MAX_ADDRESSES: usize = 12;
const MAX_ASSIGNMENTS: usize = 4;
const SHAPE_CAP: usize = 900;
const MIN_BLOCK_BYTES: usize = 60;
const ANCHOR_TOKENS: usize = 3;
const ANCHOR_TOKEN_CHARS: usize = 20;

/// A piece of JSON the page carries, with the `embedded` locator that reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub label: String,
    pub bytes: usize,
    pub locator: Json,
    pub shape: String,
}

#[derive(Debug, Default, PartialEq)]
pub struct Findings {
    pub blocks: Vec<Block>,
    pub addresses: Vec<String>,
    pub roots: Vec<String>,
    pub facts: Vec<String>,
}

impl Findings {
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
            && self.addresses.is_empty()
            && self.roots.is_empty()
            && self.facts.is_empty()
    }
}

static ASSIGNMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"window(?:\.[A-Za-z_$][\w$]*|\[['\x22][^'\x22\]]{1,60}['\x22]\])\s*=\s*[\[{]")
        .unwrap_or_else(|_| unreachable!("static"))
});

static ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"["'`(]((?:https?:)?//[^"'`\s<>\\)]{6,200}|/[A-Za-z0-9_\-./~%:@]{2,120}(?:\?[^"'`\s<>\\)]{0,120})?)["'`)]"#)
        .unwrap_or_else(|_| unreachable!("static"))
});

const DATA_MARKERS: [&str; 10] = [
    "/api/",
    "/graphql",
    "/v1/",
    "/v2/",
    "/v3/",
    ".json",
    "/wp-json",
    "/rest/",
    "/ajax/",
    "/_next/data/",
];
const ASSET_ENDINGS: [&str; 14] = [
    ".js",
    ".css",
    ".png",
    ".jpg",
    ".jpeg",
    ".gif",
    ".svg",
    ".webp",
    ".woff",
    ".woff2",
    ".ico",
    ".map",
    ".mp4",
    ".webmanifest",
];

pub fn find(body: &str, page_url: &Url, mask: bool) -> Findings {
    let html = Html::parse_document(body);
    let mut findings = Findings::default();
    script_blocks(&html, mask, &mut findings);
    if !mask {
        // Its locator quotes the text after the JSON, which on a page read with the user's session
        // could be theirs.
        assignments(&html, body, &mut findings);
    }
    declared(&html, page_url, mask, &mut findings);
    if !mask {
        addresses(body, page_url, &mut findings);
    }
    findings
}

fn script_text(script: scraper::ElementRef<'_>) -> String {
    script.text().collect::<String>()
}

fn shape_of(value: &Json, mask: bool) -> String {
    prune::shape_json(value, SHAPE_CAP, mask)
}

fn script_blocks(html: &Html, mask: bool, out: &mut Findings) {
    let Ok(selector) = Selector::parse("script[type]") else {
        return;
    };
    for script in html.select(&selector) {
        let kind = script.value().attr("type").unwrap_or_default();
        if !(kind.contains("json")) || out.blocks.len() >= MAX_BLOCKS {
            continue;
        }
        let text = script_text(script);
        let Ok(value) = serde_json::from_str::<Json>(text.trim()) else {
            continue;
        };
        if text.trim().len() < MIN_BLOCK_BYTES {
            continue;
        }
        // On a page read with the user's session an id or type is the page's own text: only a
        // fixed selector is offered.
        let css = match script.value().attr("id") {
            _ if mask => "script[type*='json']".to_owned(),
            Some(id)
                if id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') =>
            {
                format!("script#{id}")
            }
            _ => format!("script[type='{kind}']"),
        };
        let kind = if mask { "json" } else { kind };
        let several =
            Selector::parse(&css).is_ok_and(|same| html.select(&same).take(2).count() > 1);
        let (locator, label) = if several {
            (
                serde_json::json!({ "css": css, "all": true }),
                format!("<script type=\"{kind}\"> {css}, several blocks, read as a list"),
            )
        } else {
            (
                serde_json::json!({ "css": css }),
                format!("<script type=\"{kind}\"> {css}"),
            )
        };
        if out.blocks.iter().any(|block| block.locator == locator) {
            continue;
        }
        out.blocks.push(Block {
            label,
            bytes: text.trim().len(),
            locator,
            shape: shape_of(&value, mask),
        });
    }
}

/// The end of the balanced JSON value that starts at `start`, honouring strings and escapes.
fn balanced_end(text: &str, start: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (offset, char) in text[start..].char_indices() {
        if in_string {
            match (escaped, char) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match char {
            '"' => in_string = true,
            '{' | '[' => depth += 1,
            '}' | ']' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(start + offset + char.len_utf8());
                }
            }
            _ => {}
        }
    }
    None
}

fn assignments(html: &Html, body: &str, out: &mut Findings) {
    let Ok(selector) = Selector::parse("script:not([src])") else {
        return;
    };
    let mut found = 0;
    for script in html.select(&selector) {
        if script
            .value()
            .attr("type")
            .is_some_and(|kind| kind.contains("json"))
        {
            continue;
        }
        let text = script_text(script);
        for hit in ASSIGNMENT.find_iter(&text) {
            if found >= MAX_ASSIGNMENTS {
                return;
            }
            let opener = hit.end() - 1;
            let Some(end) = balanced_end(&text, opener) else {
                continue;
            };
            let json_text = &text[opener..end];
            let Ok(value) = serde_json::from_str::<Json>(json_text) else {
                continue;
            };
            if json_text.len() < MIN_BLOCK_BYTES {
                continue;
            }
            let name = text[hit.start()..opener]
                .trim_end_matches(['=', ' ', '\t', '\n'])
                .to_owned();
            if let Some(locator) = pattern_for(body, &name, json_text, &value) {
                found += 1;
                out.blocks.push(Block {
                    label: format!("{name} = … assigned in a script"),
                    bytes: json_text.len(),
                    locator,
                    shape: shape_of(&value, false),
                });
            }
        }
    }
}

/// A pattern that reads exactly this assignment, proven by running it on the page: the text the
/// JSON is followed by anchors where the lazy match ends.
fn pattern_for(body: &str, name: &str, json_text: &str, value: &Json) -> Option<Json> {
    let at = body.find(json_text)? + json_text.len();
    let anchor = body[at..]
        .split_whitespace()
        .take(ANCHOR_TOKENS)
        .map(|token| regex::escape(&token.chars().take(ANCHOR_TOKEN_CHARS).collect::<String>()))
        .collect::<Vec<_>>()
        .join(r"\s*");
    if anchor.is_empty() {
        return None;
    }
    let opener = &json_text[..1];
    let closer = &json_text[json_text.len() - 1..];
    let pattern = format!(
        "(?s){}\\s*=\\s*({}.*?{})\\s*{}",
        regex::escape(name),
        regex::escape(opener),
        regex::escape(closer),
        anchor
    );
    if pattern.len() > 200 {
        return None;
    }
    let locator = serde_json::json!({ "regex": pattern });
    let embedded: Embedded = serde_json::from_value(locator.clone()).ok()?;
    let read = locate::embedded_json(body, &embedded).ok()?;
    (read == *value).then_some(locator)
}

/// What the page says about itself: API roots, alternate feeds, preloaded data requests, and the
/// generator the site names.
fn declared(html: &Html, page_url: &Url, mask: bool, out: &mut Findings) {
    if let Ok(selector) = Selector::parse("meta[name=generator]")
        && let Some(content) = html
            .select(&selector)
            .next()
            .and_then(|meta| meta.value().attr("content"))
    {
        out.facts.push(format!(
            "generator: {}",
            prune::shape_or_text(content, 80, mask)
        ));
    }
    if mask {
        return;
    }
    let Ok(selector) = Selector::parse("link[rel][href]") else {
        return;
    };
    for link in html.select(&selector) {
        let rel = link.value().attr("rel").unwrap_or_default().to_lowercase();
        let kind = link.value().attr("type").unwrap_or_default().to_lowercase();
        let Some(url) = link
            .value()
            .attr("href")
            .and_then(|raw| page_url.join(raw).ok())
            .filter(|url| url.scheme() == "https" && url.host_str().is_some_and(host_is_public))
        else {
            continue;
        };
        let entry = url.to_string();
        let target = if rel.contains("api.w.org") {
            &mut out.roots
        } else if (rel.contains("alternate") && (kind.contains("json") || kind.contains("xml")))
            || (rel.contains("preload") && link.value().attr("as") == Some("fetch"))
        {
            &mut out.addresses
        } else {
            continue;
        };
        if target.len() < MAX_ADDRESSES && !target.contains(&entry) {
            target.push(entry);
        }
    }
}

fn addresses(body: &str, page_url: &Url, out: &mut Findings) {
    for capture in ADDRESS.captures_iter(body) {
        if out.addresses.len() >= MAX_ADDRESSES {
            return;
        }
        let raw = &capture[1];
        let lower = raw.to_lowercase();
        let path = lower.split('?').next().unwrap_or_default();
        if !DATA_MARKERS.iter().any(|marker| lower.contains(marker))
            || ASSET_ENDINGS.iter().any(|ending| path.ends_with(ending))
        {
            continue;
        }
        let absolute = if raw.starts_with("//") {
            format!("https:{raw}")
        } else {
            raw.to_owned()
        };
        let Ok(url) = page_url.join(&absolute) else {
            continue;
        };
        if url.scheme() != "https" || !url.host_str().is_some_and(host_is_public) {
            continue;
        }
        let entry = url.to_string();
        if !out.addresses.contains(&entry) {
            out.addresses.push(entry);
        }
    }
}

/// The findings as the text the model reads.
pub fn report(findings: &Findings, page_url: &Url, masked: bool) -> String {
    if findings.is_empty() {
        return "nothing machine-readable found: no JSON script blocks, no assigned state, no data addresses or API roots. Read the HTML itself, or look for the site's own JSON address (a documented API, a `.json` form of this page) with fetch_page.".into();
    }
    let mut out = String::new();
    if masked {
        out.push_str("masked: this page was read with the user's own session, so values are shapes and addresses are not listed\n");
    }
    if !findings.blocks.is_empty() {
        out.push_str("JSON the page already holds (set a json step's `embedded` to the locator; its `path`s then read this JSON, with no browser):\n");
        for (index, block) in findings.blocks.iter().enumerate() {
            let _ = writeln!(
                out,
                "{}. {} ({} bytes)\n   \"embedded\": {}\n   shape: {}",
                index + 1,
                block.label,
                block.bytes,
                block.locator,
                block.shape
            );
        }
    }
    if !findings.roots.is_empty() {
        out.push_str("API roots the page declares (fetch them to see what they offer):\n");
        for root in &findings.roots {
            let _ = writeln!(out, "- {root}");
        }
    }
    if !findings.addresses.is_empty() {
        out.push_str("data addresses the page names (candidates: fetch one with fetch_page to see whether a plain GET answers; only GET works in a collector):\n");
        for address in &findings.addresses {
            let same = Url::parse(address)
                .ok()
                .is_some_and(|url| url.host_str() == page_url.host_str());
            let _ = writeln!(
                out,
                "- {address}{}",
                if same {
                    ""
                } else {
                    "  (another host: it would need its own entry in source.hosts)"
                }
            );
        }
    }
    for fact in &findings.facts {
        let _ = writeln!(out, "{fact}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Url {
        Url::parse("https://shop.example.com/list").unwrap()
    }

    fn read(body: &str, locator: &Json) -> Json {
        let embedded: Embedded = serde_json::from_value(locator.clone()).unwrap();
        locate::embedded_json(body, &embedded).unwrap()
    }

    const NEXT: &str = r#"<html><head>
<script id="__NEXT_DATA__" type="application/json">{"buildId":"abc123","props":{"pageProps":{"items":[{"id":1,"name":"One"},{"id":2,"name":"Two"}]}}}</script>
</head><body></body></html>"#;

    #[test]
    fn a_json_script_block_is_listed_with_the_locator_that_reads_it() {
        let found = find(NEXT, &page(), false);
        assert_eq!(found.blocks.len(), 1);
        assert_eq!(
            found.blocks[0].locator,
            json!({"css": "script#__NEXT_DATA__"})
        );
        assert!(found.blocks[0].shape.contains("pageProps"));
        let text = report(&found, &page(), false);
        assert!(
            text.contains(r#""embedded": {"css":"script#__NEXT_DATA__"}"#),
            "{text}"
        );
        assert_eq!(read(NEXT, &found.blocks[0].locator)["buildId"], "abc123");
    }

    #[test]
    fn several_blocks_of_one_kind_are_offered_as_a_list() {
        let body = r#"<script type="application/ld+json">{"@type":"Product","name":"Alpha product, the first of two","sku":"a-1"}</script>
<script type="application/ld+json">{"@type":"Product","name":"Beta product, the second of two","sku":"b-2"}</script>"#;
        let found = find(body, &page(), false);
        assert_eq!(found.blocks.len(), 1);
        let first = &found.blocks[0];
        assert_eq!(first.locator["all"], true);
        assert_eq!(read(body, &first.locator).as_array().unwrap().len(), 2);
    }

    #[test]
    fn state_assigned_in_a_script_gets_a_pattern_proven_on_the_page() {
        let body = r#"<script>window.__STATE__ = {"list":[{"id":"a","label":"has } and \" inside, with more text"}],"n":1};
window.__OTHER__ = {"list":[{"id":"zzz","label":"another assignment in the same script"}]};
track();</script>"#;
        let found = find(body, &page(), false);
        let names: Vec<&str> = found
            .blocks
            .iter()
            .map(|block| block.label.as_str())
            .collect();
        assert_eq!(found.blocks.len(), 2, "{names:?}");
        let state = &found.blocks[0];
        assert!(
            state.label.starts_with("window.__STATE__"),
            "{}",
            state.label
        );
        let value = read(body, &state.locator);
        assert_eq!(
            value["list"][0]["label"],
            "has } and \" inside, with more text"
        );
        assert_eq!(read(body, &found.blocks[1].locator)["list"][0]["id"], "zzz");
    }

    #[test]
    fn an_assignment_that_is_not_plain_json_is_not_offered() {
        let body =
            r#"<script>window.__STATE__ = {list: [1, 2, undefined], when: new Date()};</script>"#;
        assert!(find(body, &page(), false).blocks.is_empty());
    }

    #[test]
    fn data_addresses_come_from_scripts_and_markup_and_skip_assets() {
        let body = r#"<html><head>
<link rel="alternate" type="application/json" href="/feed.json">
<link rel="alternate" type="application/rss+xml" href="https://shop.example.com/rss">
<link rel="stylesheet" href="/app.css">
<link rel='https://api.w.org/' href='https://shop.example.com/wp-json/'>
<meta name="generator" content="WordPress 6.4">
<script>
fetch("/api/items?page=1"); load('/static/app.js'); img("https://cdn.example.com/a.png");
const next = `/_next/data/abc123/en/list.json`; call("https://localhost/api/private");
call("//api.partner.example.net/v2/prices");
</script></head></html>"#;
        let found = find(body, &page(), false);
        assert!(
            found
                .addresses
                .contains(&"https://shop.example.com/api/items?page=1".to_owned()),
            "{:?}",
            found.addresses
        );
        assert!(
            found
                .addresses
                .contains(&"https://shop.example.com/_next/data/abc123/en/list.json".to_owned())
        );
        assert!(
            found
                .addresses
                .contains(&"https://api.partner.example.net/v2/prices".to_owned())
        );
        assert!(
            found
                .addresses
                .contains(&"https://shop.example.com/feed.json".to_owned())
        );
        assert!(
            found
                .addresses
                .contains(&"https://shop.example.com/rss".to_owned())
        );
        assert!(
            !found
                .addresses
                .iter()
                .any(|address| address.contains("app.js")
                    || address.contains("a.png")
                    || address.contains("localhost")),
            "{:?}",
            found.addresses
        );
        assert_eq!(found.roots, ["https://shop.example.com/wp-json/"]);
        assert_eq!(found.facts, ["generator: WordPress 6.4"]);
        let text = report(&found, &page(), false);
        assert!(
            text.contains("api.partner.example.net/v2/prices  (another host"),
            "{text}"
        );
    }

    #[test]
    fn a_page_read_with_the_users_session_shows_only_shapes_and_no_addresses() {
        let body = format!(r#"{NEXT}<script>fetch("/api/account/12345/orders")</script>"#);
        let found = find(&body, &page(), true);
        assert!(found.addresses.is_empty());
        let shape = &found.blocks[0].shape;
        assert!(
            !shape.contains("One") && !shape.contains("abc123"),
            "{shape}"
        );
        assert!(
            shape.contains("aaa999") && shape.contains("pageProps"),
            "{shape}"
        );
    }

    #[test]
    fn a_rendered_page_never_reveals_text_that_follows_assigned_state() {
        let body = r#"<script>window.__STATE__ = {"list":[{"id":"a","label":"a label long enough to count as data"}]};
window.__SESSION__ = "secret-token-9f8e7d";</script>"#;
        let unmasked = find(body, &page(), false);
        assert_eq!(unmasked.blocks.len(), 1);
        let masked = find(body, &page(), true);
        let text = report(&masked, &page(), true);
        assert!(masked.blocks.is_empty());
        assert!(
            !text.contains("secret") && !text.contains("__STATE__"),
            "{text}"
        );
    }

    #[test]
    fn a_rendered_page_never_reveals_a_script_id_or_type() {
        let body = r#"<script type="application/vnd.SECRET-type+json" id="SECRET123">{"props":{"items":[{"id":1,"name":"a long enough name to be data"}]}}</script>"#;
        let found = find(body, &page(), true);
        assert_eq!(found.blocks.len(), 1);
        let text = report(&found, &page(), true);
        assert!(!text.contains("SECRET"), "{text}");
        assert!(text.contains("script[type*='json']"), "{text}");
        let plain = report(&find(body, &page(), false), &page(), false);
        assert!(plain.contains("script#SECRET123"), "{plain}");
    }

    #[test]
    fn a_plain_page_says_so_instead_of_staying_silent() {
        let found = find(
            "<html><body><ul><li>x</li></ul></body></html>",
            &page(),
            false,
        );
        assert!(found.is_empty());
        assert!(report(&found, &page(), false).contains("nothing machine-readable"));
    }
}
