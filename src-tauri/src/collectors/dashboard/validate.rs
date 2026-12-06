use std::collections::{HashMap, HashSet};

use crate::error::{Error, Result};

use super::schema::{Dashboard, MAX_CSS_BYTES, MAX_HTML_BYTES, SCHEMA_VERSION};

const TAGS: &[&str] = &[
    "main",
    "section",
    "article",
    "header",
    "footer",
    "nav",
    "div",
    "span",
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "ul",
    "ol",
    "li",
    "table",
    "thead",
    "tbody",
    "tr",
    "th",
    "td",
    "strong",
    "em",
    "small",
    "b",
    "i",
    "br",
    "hr",
    "figure",
    "figcaption",
];
const VOID: &[&str] = &["br", "hr"];
fn safe_id(id: &str) -> bool {
    let rest = id
        .strip_prefix("market.")
        .or_else(|| id.strip_prefix("local."))
        .unwrap_or_default();
    id.len() <= 80
        && !rest.is_empty()
        && rest
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '.' | '-'))
}

fn safe_field(field: &str) -> bool {
    !field.is_empty()
        && field.len() <= 40
        && field.as_bytes()[0].is_ascii_lowercase()
        && field.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-')
        })
}

fn parse_binding(binding: &str) -> Option<(&str, Option<&str>, Option<usize>)> {
    let inner = binding.strip_prefix("{{")?.strip_suffix("}}")?;
    if let Some(id) = inner.strip_prefix("age:") {
        return safe_id(id).then_some((id, None, None));
    }
    let (target, count) = if let Some((kind, target)) = inner.split_once(':') {
        if !matches!(kind, "spark" | "chart" | "table") {
            return None;
        }
        let (target, count) = target.rsplit_once(':')?;
        let count = count.parse::<usize>().ok()?;
        if !(1..=500).contains(&count) {
            return None;
        }
        (target, Some(count))
    } else {
        (inner, None)
    };
    let (id, field) = target.rsplit_once('.')?;
    (safe_id(id) && safe_field(field)).then_some((id, Some(field), count))
}

fn invalid(message: impl Into<String>) -> Error {
    Error::Collector(format!("invalid dashboard: {}", message.into()))
}

fn controls(text: &str) -> bool {
    text.chars().any(|ch| {
        (ch.is_control() && !matches!(ch, '\n' | '\r' | '\t'))
            || matches!(ch as u32, 0x061c | 0x200e..=0x200f | 0x202a..=0x202e | 0x2066..=0x2069 | 0xfeff)
    })
}

pub fn validate(dashboard: &Dashboard) -> Result<()> {
    validate_inner(dashboard, None)
}

pub fn validate_with_fields(
    dashboard: &Dashboard,
    fields: &HashMap<String, HashMap<String, bool>>,
) -> Result<()> {
    validate_inner(dashboard, Some(fields))
}

fn validate_inner(
    dashboard: &Dashboard,
    fields: Option<&HashMap<String, HashMap<String, bool>>>,
) -> Result<()> {
    if dashboard.schema != SCHEMA_VERSION {
        return Err(invalid("unsupported schema"));
    }
    if !safe_id(&dashboard.id) {
        return Err(invalid("invalid id"));
    }
    if dashboard.name.trim().is_empty()
        || dashboard.name.chars().count() > 80
        || controls(&dashboard.name)
    {
        return Err(invalid("invalid name"));
    }
    if dashboard.version.is_empty()
        || dashboard.version.chars().count() > 32
        || controls(&dashboard.version)
    {
        return Err(invalid("invalid version"));
    }
    let version = dashboard.version.split('.').collect::<Vec<_>>();
    if version.len() != 3 || version.iter().any(|part| part.parse::<u32>().is_err()) {
        return Err(invalid("version must contain three numbers"));
    }
    if !(1..=8).contains(&dashboard.collectors.len()) {
        return Err(invalid("collectors must contain 1 to 8 ids"));
    }
    let listed: HashSet<&str> = dashboard.collectors.iter().map(String::as_str).collect();
    if listed.len() != dashboard.collectors.len()
        || dashboard.collectors.iter().any(|id| !safe_id(id))
    {
        return Err(invalid("invalid or duplicate collector id"));
    }
    if dashboard.html.len() > MAX_HTML_BYTES || dashboard.css.len() > MAX_CSS_BYTES {
        return Err(invalid("content exceeds size limit"));
    }
    if controls(&dashboard.html) || controls(&dashboard.css) {
        return Err(invalid("control or bidi character"));
    }
    let lower_html = decode_html_entities(&dashboard.html).to_ascii_lowercase();
    if ["http:", "https:", "data:", "//", "javascript:"]
        .iter()
        .any(|address| lower_html.contains(address))
    {
        return Err(invalid("external or javascript addresses are forbidden"));
    }
    if controls(&lower_html) {
        return Err(invalid("encoded control or bidi character"));
    }
    validate_html(&dashboard.html, &listed, fields)?;
    validate_css(&dashboard.css)?;
    if dashboard.meta.summary.chars().count() > 140 || controls(&dashboard.meta.summary) {
        return Err(invalid("invalid summary"));
    }
    if let Some(homepage) = &dashboard.meta.homepage
        && (!homepage.starts_with("https://") || controls(homepage) || homepage.contains('@'))
    {
        return Err(invalid("homepage must be a public https address"));
    }
    Ok(())
}

pub fn validate_community(dashboard: &Dashboard) -> Result<()> {
    validate(dashboard)?;
    if !dashboard.id.starts_with("market.") || dashboard.id.starts_with("market.official.") {
        return Err(invalid(
            "community dashboard id must be a non-official market id",
        ));
    }
    if dashboard.meta.summary.trim().is_empty() {
        return Err(invalid("community dashboard summary is required"));
    }
    if dashboard.meta.homepage.as_deref().is_none_or(str::is_empty) {
        return Err(invalid("community dashboard homepage is required"));
    }
    Ok(())
}

fn validate_html(
    html: &str,
    listed: &HashSet<&str>,
    fields: Option<&HashMap<String, HashMap<String, bool>>>,
) -> Result<()> {
    let decoded = decode_html_entities(html);
    if ["javascript:", "http:", "https:", "data:", "//"]
        .iter()
        .any(|address| decoded.contains(address))
    {
        return Err(invalid("external addresses are forbidden"));
    }
    let mut stack: Vec<String> = Vec::new();
    let mut cursor = 0;
    while cursor < html.len() {
        let remaining = &html[cursor..];
        if !remaining.starts_with('<') {
            let end = remaining.find('<').unwrap_or(remaining.len());
            validate_bindings(&remaining[..end], listed, fields)?;
            cursor += end;
            continue;
        }
        if remaining.starts_with("<!--") {
            let end = remaining
                .find("-->")
                .ok_or_else(|| invalid("unclosed comment"))?;
            cursor += end + 3;
            continue;
        }
        let end = find_tag_end(remaining).ok_or_else(|| invalid("unclosed tag"))?;
        let raw_token = &remaining[1..end];
        let closing = raw_token.starts_with('/');
        let token = raw_token.strip_prefix('/').unwrap_or(raw_token);
        let self_closing = !closing && token.trim_end().ends_with('/');
        let token = if self_closing {
            token.trim_end().strip_suffix('/').unwrap_or(token)
        } else {
            token
        };
        let name_end = token.find(char::is_whitespace).unwrap_or(token.len());
        let name = token[..name_end].to_ascii_lowercase();
        if !TAGS.contains(&name.as_str()) {
            return Err(invalid(format!("tag {name} is not allowed")));
        }
        if closing {
            if !token[name_end..].trim().is_empty()
                || VOID.contains(&name.as_str())
                || stack.pop().as_deref() != Some(name.as_str())
            {
                return Err(invalid("malformed closing tag"));
            }
        } else {
            validate_attributes(&token[name_end..])?;
            if !VOID.contains(&name.as_str()) {
                if self_closing {
                    return Err(invalid("self-closing structural tag"));
                }
                stack.push(name);
            }
        }
        cursor += end + 1;
    }
    if !stack.is_empty() {
        return Err(invalid("unclosed tag"));
    }
    Ok(())
}

fn find_tag_end(tag: &str) -> Option<usize> {
    let mut quote = None;
    for (index, ch) in tag.char_indices().skip(1) {
        if quote == Some(ch) {
            quote = None;
        } else if quote.is_none() && (ch == '\'' || ch == '"') {
            quote = Some(ch);
        } else if quote.is_none() && ch == '>' {
            return Some(index);
        }
    }
    None
}

fn decode_html_entities(text: &str) -> String {
    let lower = text.to_ascii_lowercase().replace("&colon;", ":");
    let mut decoded = String::with_capacity(lower.len());
    let mut rest = lower.as_str();
    while let Some(start) = rest.find("&#") {
        decoded.push_str(&rest[..start]);
        let tail = &rest[start + 2..];
        let (radix, digits) = if let Some(hex) = tail.strip_prefix('x') {
            (16, hex)
        } else {
            (10, tail)
        };
        let count = digits
            .bytes()
            .take_while(|byte| {
                if radix == 16 {
                    byte.is_ascii_hexdigit()
                } else {
                    byte.is_ascii_digit()
                }
            })
            .count();
        if count == 0 {
            decoded.push_str("&#");
            rest = tail;
            continue;
        }
        if let Ok(code) = u32::from_str_radix(&digits[..count], radix)
            && let Some(ch) = char::from_u32(code)
        {
            decoded.push(ch);
        }
        let consumed = count + usize::from(digits.as_bytes().get(count) == Some(&b';'));
        rest = &digits[consumed..];
    }
    decoded.push_str(rest);
    decoded
}

fn validate_attributes(mut attrs: &str) -> Result<()> {
    while !attrs.trim_start().is_empty() {
        attrs = attrs.trim_start();
        let name_end = attrs
            .find(|ch: char| ch.is_whitespace() || ch == '=' || ch == '/')
            .unwrap_or(attrs.len());
        if name_end == 0 {
            return Err(invalid("malformed attribute"));
        }
        let name = attrs[..name_end].to_ascii_lowercase();
        if !(matches!(
            name.as_str(),
            "class" | "id" | "title" | "role" | "colspan" | "rowspan"
        ) || name.starts_with("aria-")
            || name.starts_with("data-"))
        {
            return Err(invalid(format!("attribute {name} is not allowed")));
        }
        attrs = &attrs[name_end..];
        attrs = attrs.trim_start();
        if !attrs.starts_with('=') {
            return Err(invalid("attributes must have values"));
        }
        attrs = attrs[1..].trim_start();
        let quote = attrs
            .chars()
            .next()
            .ok_or_else(|| invalid("missing attribute value"))?;
        if quote != '\'' && quote != '"' {
            return Err(invalid("attribute values must be quoted"));
        }
        let tail = &attrs[1..];
        let close = tail
            .find(quote)
            .ok_or_else(|| invalid("unclosed attribute value"))?;
        let value = &tail[..close];
        if value.contains("{{") || value.contains("}}") {
            return Err(invalid("bindings are only allowed in text"));
        }
        if value.contains('<') || value.contains('>') {
            return Err(invalid("angle bracket in attribute"));
        }
        attrs = &tail[close + 1..];
    }
    Ok(())
}

fn validate_bindings(
    text: &str,
    listed: &HashSet<&str>,
    fields: Option<&HashMap<String, HashMap<String, bool>>>,
) -> Result<()> {
    let mut remaining = text;
    while let Some(start) = remaining.find("{{") {
        remaining = &remaining[start..];
        let end = remaining
            .find("}}")
            .ok_or_else(|| invalid("unclosed binding"))?;
        let binding = &remaining[..end + 2];
        let Some((id, field, _count)) = parse_binding(binding) else {
            return Err(invalid("invalid binding"));
        };
        if !listed.contains(id) {
            return Err(invalid("binding refers to an unlisted collector"));
        }
        if let Some(fields) = fields {
            let known = fields
                .get(id)
                .ok_or_else(|| invalid("binding refers to an unknown collector"))?;
            if let Some(field) = field
                && known.get(field).is_none_or(|sensitive| *sensitive)
            {
                return Err(invalid("binding refers to an unknown or sensitive field"));
            }
        }
        remaining = &remaining[end + 2..];
    }
    Ok(())
}

fn validate_css(css: &str) -> Result<()> {
    if css.contains('<') || css.contains('>') {
        return Err(invalid("HTML delimiters are forbidden in CSS"));
    }
    let mut uncommented = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        uncommented.push_str(&rest[..start]);
        let tail = &rest[start + 2..];
        let end = tail
            .find("*/")
            .ok_or_else(|| invalid("unclosed CSS comment"))?;
        rest = &tail[end + 2..];
    }
    uncommented.push_str(rest);
    let lower = decode_css_escapes(&uncommented).to_ascii_lowercase();
    for forbidden in [
        "url(",
        "@import",
        "expression(",
        "behavior",
        "javascript:",
        "http:",
        "https:",
        "//",
    ] {
        if lower.contains(forbidden) {
            return Err(invalid("external or active CSS is forbidden"));
        }
    }
    Ok(())
}

fn decode_css_escapes(css: &str) -> String {
    let mut decoded = String::with_capacity(css.len());
    let mut chars = css.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            decoded.push(ch);
            continue;
        }
        let mut digits = String::new();
        while digits.len() < 6 && chars.peek().is_some_and(|next| next.is_ascii_hexdigit()) {
            if let Some(next) = chars.next() {
                digits.push(next);
            }
        }
        if digits.is_empty() {
            if let Some(next) = chars.next() {
                decoded.push(next);
            }
        } else {
            if let Ok(code) = u32::from_str_radix(&digits, 16)
                && let Some(value) = char::from_u32(code)
            {
                decoded.push(value);
            }
            if chars.peek().is_some_and(|next| next.is_whitespace()) {
                chars.next();
            }
        }
    }
    decoded
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collectors::dashboard::schema::Dashboard;

    fn dashboard(html: &str, css: &str) -> Dashboard {
        Dashboard {
            schema: 1,
            id: "market.official.demo".into(),
            name: "Demo".into(),
            version: "1.0.0".into(),
            collectors: vec!["market.official.prices".into()],
            html: html.into(),
            css: css.into(),
            meta: Default::default(),
        }
    }

    #[test]
    fn allows_closed_markup_and_bindings() {
        assert!(
            validate(&dashboard(
                "<main><p>{{market.official.prices.usd}}</p>{{age:market.official.prices}}</main>",
                "p{color:red}"
            ))
            .is_ok()
        );
    }

    #[test]
    fn rejects_every_active_or_external_construct() {
        for html in [
            "<SCRIPT></SCRIPT>",
            "<p onclick=\"x\">x</p>",
            "<p onload=\"x\">x</p>",
            "<iframe></iframe>",
            "<object></object>",
            "<embed></embed>",
            "<form></form>",
            "<link href=\"https://x\"></link>",
            "<meta http-equiv=\"refresh\" />",
            "<base href=\"https://x\" />",
            "<svg onload=\"x\"></svg>",
            "<use href=\"x\"></use>",
            "<img src=\"x\">",
            "<p>&#106;avascript:alert(1)</p>",
            "<p>javascript&colon;alert(1)</p>",
            "<p>https://example.com</p>",
            "<div><unknown></unknown></div>",
            "<div><section></div>",
            "<div><div><p>x</div></div>",
            "{{spark:market.official.prices.usd:999}}",
            "{{market.official.prices.usd}} {{age:market.other.nope}}",
            "{{table:market.official.prices.usd:0}}",
            "<p class=\"{{market.official.prices.usd}}\">x</p>",
        ] {
            assert!(validate(&dashboard(html, "")).is_err(), "accepted {html}");
        }
        for css in [
            "a{background:url(https://x)}",
            "@import 'x'",
            "a{color:expression(x)}",
            "a{behavior:url(x)}",
            r"a{background:u\72l(https://x)}",
            "a{content:'</style><script>'}",
        ] {
            assert!(
                validate(&dashboard("<p>ok</p>", css)).is_err(),
                "accepted {css}"
            );
        }
    }
    #[test]
    fn community_dashboards_need_a_non_official_id_summary_and_homepage() {
        let mut dashboard = dashboard("<main></main>", "");
        dashboard.id = "market.community.sample".into();
        dashboard.meta.summary = "Sample dashboard".into();
        dashboard.meta.homepage = Some("https://example.com".into());
        assert!(validate_community(&dashboard).is_ok());

        dashboard.id = "market.official.sample".into();
        assert!(validate_community(&dashboard).is_err());

        dashboard.id = "market.community.sample".into();
        dashboard.meta.summary.clear();
        assert!(validate_community(&dashboard).is_err());

        dashboard.meta.summary = "Sample dashboard".into();
        dashboard.meta.homepage = None;
        assert!(validate_community(&dashboard).is_err());
    }
    #[test]
    fn rejects_shared_vectors_and_accepts_all_valid_vectors() {
        let vectors: serde_json::Value =
            serde_json::from_str(include_str!("../../../../shared/dashboard-vectors.json"))
                .unwrap();
        for entry in vectors["accept"].as_array().unwrap() {
            let dashboard: Dashboard = serde_json::from_value(entry["dashboard"].clone()).unwrap();
            assert!(validate(&dashboard).is_ok(), "{}", entry["name"]);
        }
        for entry in vectors["reject"].as_array().unwrap() {
            let parsed: std::result::Result<Dashboard, _> =
                serde_json::from_value(entry["dashboard"].clone());
            if let Ok(dashboard) = parsed {
                assert!(validate(&dashboard).is_err(), "{}", entry["name"]);
            }
        }
    }

    #[test]
    fn bindings_require_existing_non_sensitive_fields_when_inventory_is_supplied() {
        let mut fields = HashMap::new();
        fields.insert(
            "market.official.prices".to_owned(),
            HashMap::from([("usd".to_owned(), false), ("private".to_owned(), true)]),
        );
        let good = dashboard("<main>{{market.official.prices.usd}}</main>", "");
        assert!(validate_with_fields(&good, &fields).is_ok());
        for html in [
            "<main>{{market.official.prices.unknown}}</main>",
            "<main>{{market.official.prices.private}}</main>",
            "<main>{{age:market.other.missing}}</main>",
        ] {
            assert!(validate_with_fields(&dashboard(html, ""), &fields).is_err());
        }
    }
}
