//! Turning a fetched page into something a model can read: the structure with the noise removed,
//! repeated siblings summarized, and real text values kept so parse operations can be written
//! against them.

use std::fmt::Write as _;

use scraper::{ElementRef, Html, Node, Selector};
use serde_json::Value as Json;

const SKIPPED: [&str; 14] = [
    "script", "style", "noscript", "svg", "path", "link", "meta", "iframe", "template", "source",
    "canvas", "head", "object", "embed",
];
const MAX_DEPTH: usize = 16;
const MAX_TEXT: usize = 140;
const SHOWN_REPEATS: usize = 2;
const MAX_JSON_LD: usize = 2;

fn clip(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push('…');
    }
    out
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The attributes worth showing: the ones a selector could use, shortened.
fn attributes(element: ElementRef<'_>) -> String {
    let mut out = String::new();
    for (name, value) in element.value().attrs() {
        let shown = match name {
            "id" | "rel" | "role" | "type" | "name" | "itemprop" | "itemtype" | "property"
            | "datetime" => clip(value, 80),
            "class" => clip(&collapse(value), 100),
            "href" => clip(value, 110),
            "src" | "data-src" => clip(value.split('?').next().unwrap_or(value), 90),
            "alt" | "title" | "aria-label" => clip(&collapse(value), 60),
            other if other.starts_with("data-") => clip(value, 40),
            _ => continue,
        };
        let _ = write!(out, " {name}=\"{}\"", shown.replace('"', "'"));
    }
    out
}

/// Tag, id and classes: two siblings with the same signature are the same kind of thing.
fn signature(element: ElementRef<'_>) -> String {
    format!(
        "{}|{}",
        element.value().name(),
        element
            .value()
            .attr("class")
            .map(collapse)
            .unwrap_or_default()
    )
}

enum Child<'a> {
    Text(String),
    Element(ElementRef<'a>),
}

fn children(node: ElementRef<'_>) -> Vec<Child<'_>> {
    node.children()
        .filter_map(|child| match child.value() {
            Node::Text(text) => {
                let text = collapse(text);
                (!text.is_empty()).then(|| Child::Text(clip(&text, MAX_TEXT)))
            }
            Node::Element(element) if !SKIPPED.contains(&element.name()) => {
                ElementRef::wrap(child).map(Child::Element)
            }
            _ => None,
        })
        .collect()
}

/// How much to write, and whether to show text as shapes (for pages read with the user's own
/// session, whose content must not reach the provider).
#[derive(Clone, Copy)]
struct Budget {
    cap: usize,
    mask: bool,
}

impl Budget {
    fn spent(&self, out: &str) -> bool {
        out.len() >= self.cap
    }

    fn text(&self, text: &str) -> String {
        if self.mask {
            shape(text)
        } else {
            text.to_owned()
        }
    }
}

fn emit(out: &mut String, element: ElementRef<'_>, depth: usize, budget: &Budget) {
    if budget.spent(out) || depth > MAX_DEPTH {
        return;
    }
    let indent = "  ".repeat(depth);
    let name = element.value().name();
    let open = format!("<{name}{}>", attributes(element));
    let kids = children(element);
    let only_text = kids.iter().all(|child| matches!(child, Child::Text(_)));
    if only_text {
        let text = kids
            .iter()
            .filter_map(|child| match child {
                Child::Text(text) => Some(text.as_str()),
                Child::Element(_) => None,
            })
            .collect::<Vec<_>>()
            .join(" ");
        let _ = writeln!(
            out,
            "{indent}{open}{}</{name}>",
            budget.text(&clip(&text, MAX_TEXT))
        );
        return;
    }
    let _ = writeln!(out, "{indent}{open}");
    let mut index = 0;
    while index < kids.len() {
        if budget.spent(out) {
            return;
        }
        match &kids[index] {
            Child::Text(text) => {
                let _ = writeln!(out, "{indent}  {}", budget.text(text));
                index += 1;
            }
            Child::Element(first) => {
                let sig = signature(*first);
                let run = kids[index..]
                    .iter()
                    .take_while(
                        |child| matches!(child, Child::Element(other) if signature(*other) == sig),
                    )
                    .count();
                for child in kids[index..index + run.min(SHOWN_REPEATS)].iter() {
                    if let Child::Element(shown) = child {
                        emit(out, *shown, depth + 1, budget);
                    }
                }
                if run > SHOWN_REPEATS {
                    let _ = writeln!(
                        out,
                        "{indent}  <!-- {} more <{}> like the ones above (same tag and class) -->",
                        run - SHOWN_REPEATS,
                        first.value().name()
                    );
                }
                index += run;
            }
        }
    }
    let _ = writeln!(out, "{indent}</{name}>");
}

fn json_ld(html: &Html) -> Vec<String> {
    let Ok(selector) = Selector::parse(r#"script[type="application/ld+json"]"#) else {
        return Vec::new();
    };
    html.select(&selector)
        .take(MAX_JSON_LD)
        .map(|script| clip(&collapse(&script.text().collect::<String>()), 1_500))
        .collect()
}

/// The page's structure as indented, abbreviated HTML, at most about `cap` characters.
pub fn outline_html(body: &str, cap: usize, mask: bool) -> String {
    let html = Html::parse_document(body);
    let mut out = String::new();
    if let Ok(selector) = Selector::parse("title")
        && let Some(title) = html.select(&selector).next()
    {
        let title = clip(&collapse(&title.text().collect::<String>()), 100);
        let _ = writeln!(
            out,
            "<title>{}</title>",
            if mask { shape(&title) } else { title }
        );
    }
    for block in json_ld(&html).into_iter().filter(|_| !mask) {
        let _ = writeln!(out, "<script type=\"application/ld+json\">{block}</script>");
    }
    let root = Selector::parse("body")
        .ok()
        .and_then(|selector| html.select(&selector).next())
        .unwrap_or_else(|| html.root_element());
    emit(&mut out, root, 0, &Budget { cap, mask });
    if out.len() >= cap {
        out.push_str("<!-- outline truncated; use query_page to look closer -->\n");
    }
    out
}

fn shrink(value: &Json, depth: usize) -> Json {
    match value {
        Json::String(text) => Json::String(clip(text, 100)),
        Json::Array(items) => {
            let mut shown: Vec<Json> = items
                .iter()
                .take(3)
                .map(|item| shrink(item, depth + 1))
                .collect();
            if items.len() > 3 {
                shown.push(Json::String(format!("… {} items in all", items.len())));
            }
            Json::Array(shown)
        }
        Json::Object(map) if depth < 8 => Json::Object(
            map.iter()
                .take(40)
                .map(|(key, value)| (key.clone(), shrink(value, depth + 1)))
                .collect(),
        ),
        Json::Object(_) => Json::String("{…}".into()),
        other => other.clone(),
    }
}

/// A JSON value on one line, arrays cut to three items and long strings clipped; with `mask`
/// every string and number is only its shape.
pub fn shape_json(value: &Json, cap: usize, mask: bool) -> String {
    fn masked(value: &Json) -> Json {
        match value {
            Json::String(text) => Json::String(shape(text)),
            Json::Number(number) => Json::String(shape(&number.to_string())),
            Json::Array(items) => Json::Array(items.iter().map(masked).collect()),
            Json::Object(map) => Json::Object(
                map.iter()
                    .map(|(key, value)| (key.clone(), masked(value)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
    let shrunk = shrink(value, 0);
    let shown = if mask { masked(&shrunk) } else { shrunk };
    clip(&shown.to_string(), cap)
}

/// `text` clipped, or only its shape under `mask`.
pub fn shape_or_text(text: &str, max: usize, mask: bool) -> String {
    let clipped = clip(&collapse(text), max);
    if mask { shape(&clipped) } else { clipped }
}

/// A JSON answer, pretty-printed with arrays cut to three items and long strings clipped.
pub fn outline_json(body: &str, cap: usize, mask: bool) -> Option<String> {
    let value: Json = serde_json::from_str(body).ok()?;
    let pretty = serde_json::to_string_pretty(&shrink(&value, 0)).ok()?;
    let pretty = if mask {
        mask_json_values(&pretty)
    } else {
        pretty
    };
    Some(clip(&pretty, cap))
}

/// Keeps the structure of pretty-printed JSON and turns every value into a shape.
fn mask_json_values(pretty: &str) -> String {
    pretty
        .lines()
        .map(|line| {
            let indent = &line[..line.len() - line.trim_start().len()];
            match line.trim_start().split_once(": ") {
                Some((key, value)) => format!("{indent}{key}: {}", shape(value)),
                None => format!("{indent}{}", shape(line.trim_start())),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn looks_like_json(body: &str) -> bool {
    matches!(body.trim_start().chars().next(), Some('{' | '['))
}

/// A page that is neither JSON nor markup (robots.txt, a plain-text list): kept as written, since
/// an HTML outline would cut every text node to its first line.
pub fn looks_like_plain_text(body: &str) -> bool {
    !looks_like_json(body) && !body.trim_start().starts_with('<')
}

/// Plain text as written, at most `cap` characters.
pub fn outline_text(body: &str, cap: usize, mask: bool) -> String {
    let text = clip(body.trim(), cap);
    if mask { shape(&text) } else { text }
}

/// One selector run against a page: how many elements match and what the first few contain.
pub fn query_html(
    body: &str,
    css: &str,
    attr: Option<&str>,
    limit: usize,
    mask: bool,
) -> Result<String, String> {
    let show = |text: String| if mask { shape(&text) } else { text };
    let selector = crate::collectors::locate::css_selector(css)?;
    let html = Html::parse_document(body);
    let matches: Vec<ElementRef<'_>> = html.select(&selector).collect();
    let mut out = format!("{} matches for `{css}`\n", matches.len());
    for (index, element) in matches.iter().take(limit).enumerate() {
        let text = show(clip(
            &collapse(&element.text().collect::<Vec<_>>().join(" ")),
            120,
        ));
        match attr {
            Some(attr) => {
                let _ = writeln!(
                    out,
                    "{}. {attr} = {:?}",
                    index + 1,
                    element
                        .value()
                        .attr(attr)
                        .map(|value| show(clip(value, 160)))
                );
            }
            None => {
                let _ = writeln!(
                    out,
                    "{}. <{}{}> {text:?}",
                    index + 1,
                    element.value().name(),
                    attributes(*element)
                );
            }
        }
    }
    Ok(out)
}

/// One JSON path run against a page: the first few values it reaches.
pub fn query_json(body: &str, path: &str, limit: usize, mask: bool) -> Result<String, String> {
    let value: Json = serde_json::from_str(body).map_err(|_| "the page is not JSON".to_owned())?;
    query_value(&value, path, limit, mask)
}

/// One JSON path run against a value already parsed (the JSON embedded in a page).
pub fn query_value(value: &Json, path: &str, limit: usize, mask: bool) -> Result<String, String> {
    let segments =
        crate::collectors::locate::parse_path(path, true).map_err(|error| error.to_string())?;
    let found = crate::collectors::locate::select(value, &segments);
    let mut out = format!("{} values at `{path}`\n", found.len());
    for (index, item) in found.iter().take(limit).enumerate() {
        let text = clip(&shrink(item, 4).to_string(), 200);
        let _ = writeln!(
            out,
            "{}. {}",
            index + 1,
            if mask { shape(&text) } else { text }
        );
    }
    Ok(out)
}

/// A value's shape without its content: digits become `9`, letters `a` or `A`.
pub fn shape(text: &str) -> String {
    text.chars()
        .take(40)
        .map(|char| {
            if char.is_ascii_digit() {
                '9'
            } else if char.is_lowercase() {
                'a'
            } else if char.is_uppercase() {
                'A'
            } else {
                char
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"<html><head><title>Shop</title><script>var secret = 1;</script>
      <script type="application/ld+json">{"@type":"ItemList"}</script></head>
      <body><svg><path d="M0"/></svg><nav><a href="/a">A</a></nav>
      <ul class="list"><li class="item" data-id="1"><h2>One</h2><span class="price">1,000 LKR</span><img src="/x.png?token=abc"></li>
      <li class="item" data-id="2"><h2>Two</h2></li><li class="item" data-id="3"><h2>Three</h2></li>
      <li class="item" data-id="4"><h2>Four</h2></li><li class="other">Other</li></ul>
      <style>.x{}</style><!-- hidden --></body></html>"#;

    #[test]
    fn noise_is_removed_and_values_are_kept() {
        let outline = outline_html(PAGE, 10_000, false);
        assert!(outline.contains("<title>Shop</title>"));
        assert!(outline.contains("application/ld+json"));
        assert!(outline.contains(r#"<span class="price">1,000 LKR</span>"#));
        assert!(!outline.contains("secret"));
        assert!(!outline.contains("<svg"));
        assert!(!outline.contains("token=abc"));
        assert!(!outline.contains("hidden"));
        assert!(!outline.contains(".x{}"));
    }

    #[test]
    fn repeated_siblings_are_summarized_after_two_examples() {
        let outline = outline_html(PAGE, 10_000, false);
        assert!(outline.contains("One") && outline.contains("Two"));
        assert!(!outline.contains("Three"));
        assert!(outline.contains("2 more <li> like the ones above"));
        assert!(outline.contains("Other"));
    }

    #[test]
    fn the_outline_respects_its_cap() {
        let big = format!(
            "<body>{}</body>",
            (0..500)
                .map(|n| format!("<p class=\"c{n}\">paragraph {n}</p>"))
                .collect::<String>()
        );
        let outline = outline_html(&big, 800, false);
        assert!(outline.len() < 1_200, "{}", outline.len());
        assert!(outline.contains("truncated"));
    }

    #[test]
    fn json_is_shortened_but_keeps_real_values() {
        let body = format!(
            r#"{{"items":[{{"id":1,"name":"{}"}},{{"id":2}},{{"id":3}},{{"id":4}}],"next":"/p/2"}}"#,
            "x".repeat(300)
        );
        let outline = outline_json(&body, 5_000, false).unwrap();
        assert!(outline.contains("4 items in all"));
        assert!(outline.contains("\"next\": \"/p/2\""));
        assert!(outline.len() < 700);
        assert!(looks_like_json(&body) && !looks_like_json("<html>"));
    }

    #[test]
    fn selectors_are_verified_with_counts_and_values() {
        let result = query_html(PAGE, "li.item h2", None, 2, false).unwrap();
        assert!(result.starts_with("4 matches"));
        assert!(result.contains("\"One\"") && !result.contains("Three"));
        let attr = query_html(PAGE, "li.item", Some("data-id"), 10, false).unwrap();
        assert!(attr.contains("\"3\""));
        assert!(query_html(PAGE, "li[", None, 5, false).is_err());
        let json = query_json(r#"{"a":{"b":[1,2,3]}}"#, "a.b[*]", 2, false).unwrap();
        assert!(json.starts_with("3 values"));
        assert!(query_json("<html>", "a", 2, false).is_err());
    }

    #[test]
    fn a_masked_page_keeps_its_structure_and_hides_every_value() {
        let outline = outline_html(PAGE, 10_000, true);
        assert!(
            outline.contains(r#"<span class="price">9,999 AAA</span>"#),
            "{outline}"
        );
        assert!(
            !outline.contains("One") && !outline.contains("Shop") && !outline.contains("ItemList")
        );
        let rows = query_html(PAGE, "li.item h2", None, 2, true).unwrap();
        assert!(rows.contains("\"Aaa\"") && !rows.contains("One"));
        let json = outline_json(r#"{"name":"Secret Name","balance":1234.5}"#, 500, true).unwrap();
        assert!(
            json.contains("\"name\": \"Aaaaaa Aaaa\"") && json.contains("9999.9"),
            "{json}"
        );
        assert!(!json.contains("Secret") && !json.contains("1234"));
    }

    #[test]
    fn shapes_hide_the_content() {
        assert_eq!(shape("Rs. 1,400 Abc"), "Aa. 9,999 Aaa");
    }
}
