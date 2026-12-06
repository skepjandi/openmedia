//! Reading one fetched page: the links it offers, the records it holds and the address of its next
//! page. Synchronous and free of `.await` on purpose: a parsed HTML tree is not `Send`, so it
//! never lives across a suspension point.

use std::collections::BTreeMap;

use scraper::{ElementRef, Html, Selector};
use serde_json::Value as Json;
use url::Url;

use super::locate::{self, Seg};
use super::schema::{Collector, Extract, FieldType, Format, Step, StepRecords};
use super::value::{self, Value};
use crate::error::{Error, Result};

/// One item read from a page: its key and every field that was found.
#[derive(Debug, Clone, PartialEq)]
pub struct Rec {
    pub key: String,
    pub values: BTreeMap<String, Value>,
}

#[derive(Debug, Default)]
pub struct PageRead {
    pub links: Vec<Url>,
    pub records: Vec<Rec>,
    /// Elements that matched `records` but lacked the key or a required field.
    pub skipped: u32,
    pub next: Option<Url>,
}

pub fn read_page(
    collector: &Collector,
    step: &Step,
    page_url: &Url,
    body: &str,
) -> Result<PageRead> {
    match step.format {
        Format::Html => read_html(collector, step, page_url, body),
        Format::Json => read_json(collector, step, page_url, body),
    }
}

/// The address `raw` points to, relative to `base`: https only, without a fragment.
fn resolve(base: &Url, raw: &str) -> Option<Url> {
    let mut url = base.join(raw.trim()).ok()?;
    if url.scheme() != "https" {
        return None;
    }
    url.set_fragment(None);
    Some(url)
}

enum Scope<'a> {
    Document(&'a Html),
    Element(ElementRef<'a>),
}

impl<'a> Scope<'a> {
    fn first(&self, selector: &Selector) -> Option<ElementRef<'a>> {
        match self {
            Self::Document(html) => html.select(selector).next(),
            Self::Element(element) => element.select(selector).next(),
        }
    }
}

fn element_text(element: ElementRef<'_>) -> String {
    value::collapse(&element.text().collect::<Vec<_>>().join(" "))
}

fn html_raw(
    extract: &Extract,
    scope: &Scope<'_>,
    page_url: &Url,
    context: &BTreeMap<String, Value>,
) -> Option<Value> {
    if let Some(css) = &extract.css {
        let selector = locate::css_selector(css).ok()?;
        let element = scope.first(&selector)?;
        return Some(Value::Text(match &extract.attr {
            Some(attr) => element.value().attr(attr)?.to_owned(),
            None => element_text(element),
        }));
    }
    if let Some(attr) = &extract.attr {
        return match scope {
            Scope::Element(element) => element
                .value()
                .attr(attr)
                .map(|text| Value::Text(text.to_owned())),
            Scope::Document(_) => None,
        };
    }
    shared_raw(extract, page_url, context)
}

fn shared_raw(
    extract: &Extract,
    page_url: &Url,
    context: &BTreeMap<String, Value>,
) -> Option<Value> {
    if let Some(name) = &extract.context {
        return context.get(name).cloned();
    }
    if extract.page_url == Some(true) {
        return Some(Value::Text(page_url.to_string()));
    }
    extract.constant.as_ref().and_then(Value::from_json)
}

fn json_raw(
    extract: &Extract,
    node: &Json,
    page_url: &Url,
    context: &BTreeMap<String, Value>,
) -> Option<Value> {
    match &extract.path {
        Some(path) => {
            let segments = locate::parse_path(path, false).ok()?;
            locate::select(node, &segments)
                .first()
                .and_then(|found| Value::from_json(found))
        }
        None => shared_raw(extract, page_url, context),
    }
}

/// Parse operations, the declared default and the field's type, in that order.
fn finish(extract: &Extract, raw: Option<Value>, kind: FieldType, page_url: &Url) -> Option<Value> {
    let raw = raw.or_else(|| extract.default.as_ref().and_then(Value::from_json))?;
    let shaped = value::apply(raw, &extract.parse)?;
    let typed = value::coerce(shaped, kind)?;
    match (&typed, kind) {
        (Value::Text(text), FieldType::Url | FieldType::Image) => {
            let url = page_url.join(text).ok()?;
            matches!(url.scheme(), "http" | "https").then(|| Value::Text(url.to_string()))
        }
        _ => Some(typed),
    }
}

fn read_context(
    step: &Step,
    page_url: &Url,
    mut raw: impl FnMut(&Extract, &BTreeMap<String, Value>) -> Option<Value>,
) -> BTreeMap<String, Value> {
    let mut context = BTreeMap::new();
    for (name, extract) in &step.context {
        let found = raw(extract, &context);
        if let Some(value) = finish(extract, found, FieldType::Text, page_url) {
            context.insert(name.clone(), value);
        }
    }
    context
}

fn build_record(
    collector: &Collector,
    records: &StepRecords,
    page_url: &Url,
    mut raw: impl FnMut(&Extract) -> Option<Value>,
) -> Option<Rec> {
    let mut values = BTreeMap::new();
    for (name, extract) in &records.extract {
        let kind = collector.field(name)?.kind;
        match finish(extract, raw(extract), kind, page_url) {
            Some(value) => {
                values.insert(name.clone(), value);
            }
            None if extract.optional => {}
            None => return None,
        }
    }
    let key = values.get(&collector.record.key)?.text();
    let key = key.trim();
    if key.is_empty() {
        return None;
    }
    Some(Rec {
        key: key.to_owned(),
        values,
    })
}

fn read_html(collector: &Collector, step: &Step, page_url: &Url, body: &str) -> Result<PageRead> {
    let html = Html::parse_document(body);
    let document = Scope::Document(&html);
    let context = read_context(step, page_url, |extract, context| {
        html_raw(extract, &document, page_url, context)
    });
    let mut read = PageRead::default();
    if let Some(links) = &step.links {
        let selector = locate::css_selector(links.css.as_deref().unwrap_or_default())
            .map_err(Error::Collector)?;
        let attr = links.attr.as_deref().unwrap_or("href");
        let pattern = match &links.pattern {
            Some(pattern) => Some(locate::check_regex(pattern, "links.match")?),
            None => None,
        };
        for element in html.select(&selector) {
            let Some(url) = element
                .value()
                .attr(attr)
                .and_then(|raw| resolve(page_url, raw))
            else {
                continue;
            };
            if pattern
                .as_ref()
                .is_none_or(|pattern| pattern.is_match(url.as_str()))
            {
                read.links.push(url);
            }
        }
    }
    if let Some(records) = &step.records {
        let selector = locate::css_selector(records.css.as_deref().unwrap_or_default())
            .map_err(Error::Collector)?;
        for element in html.select(&selector) {
            let scope = Scope::Element(element);
            let record = build_record(collector, records, page_url, |extract| {
                html_raw(extract, &scope, page_url, &context)
            });
            match record {
                Some(record) => read.records.push(record),
                None => read.skipped += 1,
            }
        }
    }
    if let Some(next) = step
        .paginate
        .as_ref()
        .and_then(|paginate| paginate.next.as_ref())
    {
        let selector = locate::css_selector(next.css.as_deref().unwrap_or_default())
            .map_err(Error::Collector)?;
        read.next = html
            .select(&selector)
            .next()
            .and_then(|element| element.value().attr(next.attr.as_deref().unwrap_or("href")))
            .and_then(|raw| resolve(page_url, raw));
    }
    Ok(read)
}

fn json_strings<'a>(root: &'a Json, path: &str) -> Vec<&'a str> {
    let Ok(segments) = locate::parse_path(path, true) else {
        return Vec::new();
    };
    locate::select(root, &segments)
        .into_iter()
        .filter_map(Json::as_str)
        .collect()
}

fn json_nodes<'a>(root: &'a Json, segments: &[Seg]) -> Vec<&'a Json> {
    let nodes = locate::select(root, segments);
    match nodes.as_slice() {
        [Json::Array(items)] if !locate::has_wildcard(segments) => items.iter().collect(),
        _ => nodes,
    }
}

fn read_json(collector: &Collector, step: &Step, page_url: &Url, body: &str) -> Result<PageRead> {
    let root: Json = serde_json::from_str(body)
        .map_err(|_| Error::Collector("the answer is not valid JSON".into()))?;
    let context = read_context(step, page_url, |extract, context| {
        json_raw(extract, &root, page_url, context)
    });
    let mut read = PageRead::default();
    if let Some(links) = &step.links {
        let pattern = match &links.pattern {
            Some(pattern) => Some(locate::check_regex(pattern, "links.match")?),
            None => None,
        };
        for raw in json_strings(&root, links.path.as_deref().unwrap_or_default()) {
            if let Some(url) = resolve(page_url, raw)
                && pattern
                    .as_ref()
                    .is_none_or(|pattern| pattern.is_match(url.as_str()))
            {
                read.links.push(url);
            }
        }
    }
    if let Some(records) = &step.records {
        let segments = locate::parse_path(records.path.as_deref().unwrap_or_default(), true)?;
        for node in json_nodes(&root, &segments) {
            let record = build_record(collector, records, page_url, |extract| {
                json_raw(extract, node, page_url, &context)
            });
            match record {
                Some(record) => read.records.push(record),
                None => read.skipped += 1,
            }
        }
    }
    if let Some(next) = step
        .paginate
        .as_ref()
        .and_then(|paginate| paginate.next.as_ref())
    {
        read.next = json_strings(&root, next.path.as_deref().unwrap_or_default())
            .first()
            .and_then(|raw| resolve(page_url, raw));
    }
    Ok(read)
}
