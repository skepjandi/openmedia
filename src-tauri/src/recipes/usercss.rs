//! Converts a Stylus UserCSS style (`.user.css`) into a personal recipe.
//!
//! Text in, recipe JSON and a report out: no fetch, no disk, no network. Every converted rule is
//! checked by the same validator as every other recipe (`Recipe::parse`), one rule at a time, so
//! a rule the validator refuses is reported with its reason and the rest still convert. Anything
//! the recipe model cannot express is reported, never dropped silently.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Value, json};

use super::matcher::Matcher;
use super::schema::{MAX_CHOICES, Recipe, SCHEMA_VERSION, current_platform_tag};
use super::selector::{CSS_PROPERTIES, declaration_fault};

const MAX_SOURCE_BYTES: usize = 256 * 1024;
const LABEL_CHARS: usize = 60;
const CHOICE_LABEL_CHARS: usize = 24;
const DESCRIPTION_CHARS: usize = 160;
const SUMMARY_CHARS: usize = 140;
const NAME_CHARS: usize = 80;

/// What the converter did with one line of the style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Converted,
    Skipped,
    Note,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    pub status: Status,
    pub text: String,
}

/// The result of converting one style. `recipe` is `None` when nothing could be converted; the
/// report then says why. Nothing is saved here.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversion {
    pub recipe: Option<Value>,
    pub report: Vec<Line>,
}

/// Converts one style. `is_taken` tells whether a recipe id is already in use, so the new id
/// never overwrites a recipe the reader has.
pub fn convert(source: &str, is_taken: impl Fn(&str) -> bool) -> Conversion {
    let mut report = Vec::new();
    let recipe = match build(source, &is_taken, &mut report) {
        Ok(recipe) => Some(recipe),
        Err(reason) => {
            report.push(line(Status::Skipped, reason));
            None
        }
    };
    Conversion { recipe, report }
}

fn line(status: Status, text: impl Into<String>) -> Line {
    Line {
        status,
        text: text.into(),
    }
}

struct Header {
    name: String,
    version: Option<String>,
    description: Option<String>,
    vars: Vec<Var>,
}

struct Var {
    name: String,
    label: String,
    kind: Kind,
}

enum Kind {
    Checkbox(bool),
    Select {
        values: Vec<(String, String)>,
        default: usize,
    },
    /// Text, color, number or range: written into the CSS as its default, not changeable.
    Fixed(String),
    Unsupported(String),
}

/// One rule before validation. `switch` names the option it belongs to, if any.
struct Candidate {
    label: String,
    selector: String,
    declarations: BTreeMap<String, String>,
    on: Vec<String>,
    switch: Option<Switch>,
}

#[derive(Clone, Copy)]
struct Switch {
    var: usize,
    choice: Option<usize>,
}

fn build(
    source: &str,
    is_taken: &dyn Fn(&str) -> bool,
    report: &mut Vec<Line>,
) -> Result<Value, String> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err("the file is larger than 256 KB".into());
    }
    let (header_text, body) = split_header(source)?;
    let header = read_header(&header_text)?;
    let name = clip(header.name.trim(), NAME_CHARS);
    if name.is_empty() {
        return Err("the style has no @name".into());
    }
    let (version, version_note) = version_of(header.version.as_deref());
    if let Some(note) = version_note {
        report.push(line(Status::Note, note));
    }
    let summary = header
        .description
        .as_deref()
        .map(|text| clip(text.trim(), SUMMARY_CHARS))
        .filter(|text| !text.is_empty());
    let meta = summary.map(|summary| json!({ "summary": summary }));

    let candidates = collect(&body, &header.vars, report);

    let mut id = format!("custom.{}", slug(&name, "style"));
    let mut suffix = 2;
    while is_taken(&id) {
        id = format!("custom.{}-{suffix}", slug(&name, "style"));
        suffix += 1;
    }

    let mut taken_options = BTreeSet::new();
    let mut option_ids: BTreeMap<usize, String> = BTreeMap::new();
    let mut committed: BTreeMap<usize, Value> = BTreeMap::new();
    let mut rules: Vec<Value> = Vec::new();
    let mut matches: Vec<String> = Vec::new();
    for candidate in candidates {
        let mut rule = json!({
            "type": "css",
            "id": format!("usercss-{}", rules.len() + 1),
            "label": candidate.label,
            "target": { "css": candidate.selector },
            "declarations": candidate.declarations,
            "on": candidate.on,
        });
        let mut option = None;
        if let Some(switch) = candidate.switch {
            let option_id = option_ids
                .entry(switch.var)
                .or_insert_with(|| {
                    let base = format!("usercss-{}", slug(&header.vars[switch.var].name, "option"));
                    unique(&base, &mut taken_options)
                })
                .clone();
            rule["option"] = json!(option_id);
            if let Some(choice) = switch.choice {
                rule["choice"] = json!([format!("v{}", choice + 1)]);
            }
            option =
                option_json(&header.vars[switch.var], &option_id).map(|json| (switch.var, json));
        }
        let trial_options: Vec<Value> = option.iter().map(|(_, json)| json.clone()).collect();
        let trial = skeleton(
            &id,
            &name,
            &version,
            &candidate.on,
            trial_options,
            vec![rule.clone()],
            None,
        );
        match Recipe::parse(&trial.to_string()) {
            Ok(_) => {
                if let Some((var, json)) = option {
                    committed.entry(var).or_insert(json);
                }
                for pattern in &candidate.on {
                    if !matches.contains(pattern) {
                        matches.push(pattern.clone());
                    }
                }
                let suffix = match candidate.switch {
                    Some(switch) => format!(" [{}]", header.vars[switch.var].label),
                    None => String::new(),
                };
                report.push(line(
                    Status::Converted,
                    format!("{}{suffix}", candidate.label),
                ));
                rules.push(rule);
            }
            Err(error) => report.push(line(
                Status::Skipped,
                format!("{}: {error}", candidate.label),
            )),
        }
    }
    if rules.is_empty() {
        return Err("no rule could be converted".into());
    }

    let options: Vec<Value> = committed.into_values().collect();
    let rule_count = rules.len();
    let option_count = options.len();
    let recipe = skeleton(
        &id,
        &name,
        &version,
        &matches,
        options,
        rules,
        meta.as_ref(),
    );
    Recipe::parse(&recipe.to_string()).map_err(|error| error.to_string())?;
    report.push(line(
        Status::Note,
        format!(
            "Tagged for {} only: the selectors were not checked against any site.",
            current_platform_tag()
        ),
    ));
    report.push(line(
        Status::Converted,
        format!("{name}: {rule_count} rule(s), {option_count} option(s)"),
    ));
    Ok(recipe)
}

fn skeleton(
    id: &str,
    name: &str,
    version: &str,
    matches: &[String],
    options: Vec<Value>,
    rules: Vec<Value>,
    meta: Option<&Value>,
) -> Value {
    let mut recipe = json!({
        "schema": SCHEMA_VERSION,
        "id": id,
        "name": name,
        "version": version,
        "origin": "user",
        "tags": [current_platform_tag()],
        "match": matches,
        "options": options,
        "rules": rules,
    });
    if let Some(meta) = meta {
        recipe["meta"] = meta.clone();
    }
    recipe
}

fn option_json(var: &Var, id: &str) -> Option<Value> {
    let label = clip(&var.label, LABEL_CHARS);
    let description = clip(
        &format!("From the UserCSS variable \"{}\".", var.label),
        DESCRIPTION_CHARS,
    );
    match &var.kind {
        Kind::Checkbox(on) => Some(json!({
            "id": id,
            "label": label,
            "description": description,
            "group": "content",
            "default": on,
        })),
        Kind::Select { values, default } => {
            let mut choices = vec![json!({ "id": "unchanged", "label": "Unchanged" })];
            choices.extend(values.iter().enumerate().map(|(index, (_, value_label))| {
                json!({
                    "id": format!("v{}", index + 1),
                    "label": clip(value_label, CHOICE_LABEL_CHARS),
                })
            }));
            Some(json!({
                "id": id,
                "label": label,
                "description": description,
                "group": "content",
                "choices": choices,
                "default": format!("v{}", default + 1),
            }))
        }
        Kind::Fixed(_) | Kind::Unsupported(_) => None,
    }
}

/// Splits the `==UserStyle==` header from the CSS body and strips the body's comments.
fn split_header(source: &str) -> Result<(String, String), String> {
    let source = source.trim_start_matches('\u{feff}');
    let open = source
        .find("==UserStyle==")
        .ok_or("no ==UserStyle== header: this is not a UserCSS style")?;
    let close = source
        .find("==/UserStyle==")
        .filter(|close| *close > open)
        .ok_or("the ==UserStyle== header is not closed")?;
    let marker_end = close + "==/UserStyle==".len();
    let body_start = source[marker_end..]
        .find("*/")
        .map_or(marker_end, |end| marker_end + end + 2);
    Ok((
        source[open..close].to_owned(),
        strip_comments(&source[body_start..]),
    ))
}

fn read_header(text: &str) -> Result<Header, String> {
    let mut header = Header {
        name: String::new(),
        version: None,
        description: None,
        vars: Vec::new(),
    };
    for logical in logical_lines(text) {
        let Some(rest) = logical.strip_prefix('@') else {
            continue;
        };
        let (key, value) = split_word(rest);
        match key {
            "name" => header.name = value.to_owned(),
            "version" => header.version = Some(value.to_owned()),
            "description" => header.description = Some(value.to_owned()),
            "preprocessor" if value != "default" => {
                return Err(format!(
                    "uses the {value} preprocessor; only plain CSS (default) converts"
                ));
            }
            "var" => header.vars.push(parse_var(value)),
            _ => {}
        }
    }
    Ok(header)
}

/// Header lines with a `[` list that spans lines joined back into one logical line.
fn logical_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut depth: i32 = 0;
    for raw in text.lines() {
        let raw = raw.trim().trim_start_matches('*').trim();
        if raw.is_empty() {
            continue;
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(raw);
        depth += raw.matches('[').count() as i32 - raw.matches(']').count() as i32;
        if depth <= 0 {
            depth = 0;
            lines.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Parses the text after `@var`: `kind name "label" default [options]`.
fn parse_var(value: &str) -> Var {
    let (kind_word, rest) = split_word(value);
    let (name, rest) = split_word(rest);
    let (label, rest) = take_label(rest);
    let (head, list) = match rest.find('[') {
        Some(start) => (
            rest[..start].trim(),
            Some(rest[start + 1..].trim_end().trim_end_matches(']')),
        ),
        None => (rest.trim(), None),
    };
    let default = unquote(head);
    let label = if label.is_empty() {
        name.to_owned()
    } else {
        label
    };
    let kind = match kind_word {
        "checkbox" => Kind::Checkbox(matches!(default.as_str(), "1" | "true")),
        "select" => match list {
            Some(list) => select_kind(list, &default),
            None => Kind::Unsupported("a select without a list of options".into()),
        },
        "text" | "color" | "number" | "range" => Kind::Fixed(default),
        other => Kind::Unsupported(format!("the variable type \"{other}\" is not supported")),
    };
    Var {
        name: name.to_owned(),
        label,
        kind,
    }
}

fn select_kind(list: &str, default: &str) -> Kind {
    let values: Vec<(String, String)> = split_outside(list, ',')
        .into_iter()
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| {
            let mut parts = split_outside(item, ':').into_iter();
            let value = unquote(parts.next().unwrap_or_default());
            let label = unquote(&parts.collect::<Vec<_>>().join(":"));
            let label = if label.is_empty() {
                value.clone()
            } else {
                label
            };
            (value, label)
        })
        .collect();
    if values.is_empty() {
        return Kind::Unsupported("a select without a list of options".into());
    }
    let default = values
        .iter()
        .position(|(value, _)| value == default)
        .unwrap_or(0);
    Kind::Select { values, default }
}

/// Turns `@-moz-document` conditions into match patterns. Only `domain()` converts.
fn document_patterns(conditions: &str) -> Result<Vec<String>, String> {
    let mut patterns: Vec<String> = Vec::new();
    for condition in split_outside(conditions.trim(), ',') {
        let condition = condition.trim();
        let (kind, argument) = condition
            .split_once('(')
            .and_then(|(kind, rest)| rest.strip_suffix(')').map(|rest| (kind.trim(), rest)))
            .ok_or_else(|| format!("\"{condition}\" is not a condition this converter reads"))?;
        if kind != "domain" {
            return Err(format!("{kind}() conditions are not converted"));
        }
        let host = unquote(argument).to_ascii_lowercase();
        if !is_host(&host) {
            return Err(format!("domain \"{host}\" is not a plain host name"));
        }
        let pattern = format!("*://*.{host}/*");
        let Ok(matcher) = Matcher::parse(&pattern) else {
            return Err(format!("domain \"{host}\" is not a usable match"));
        };
        if matcher.is_broad() || matcher.is_suffix_wide() {
            return Err(format!("domain \"{host}\" is too broad"));
        }
        if !patterns.contains(&pattern) {
            patterns.push(pattern);
        }
    }
    if patterns.is_empty() {
        return Err("it has no condition".into());
    }
    Ok(patterns)
}

fn is_host(host: &str) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

/// Walks the top-level blocks of the body and collects every rule that converts.
fn collect(body: &str, vars: &[Var], report: &mut Vec<Line>) -> Vec<Candidate> {
    let used = placeholder_names(body);
    for var in vars {
        if let Kind::Fixed(value) = &var.kind {
            if used.contains(&var.name) {
                report.push(line(
                    Status::Note,
                    format!(
                        "{} is fixed to \"{value}\": the style's default is written in and cannot be changed",
                        var.label
                    ),
                ));
            }
        }
    }

    let mut candidates = Vec::new();
    for chunk in chunks(body) {
        let prelude = chunk.prelude.as_str();
        if prelude.is_empty() && chunk.body.is_none() {
            continue;
        }
        if let Some(conditions) = prelude.strip_prefix("@-moz-document") {
            match (document_patterns(conditions), chunk.body) {
                (Ok(on), Some(inner)) => {
                    for inner_chunk in chunks(&inner) {
                        let selector = collapse(&inner_chunk.prelude);
                        if selector.is_empty() {
                            continue;
                        }
                        match (inner_chunk.body, selector.starts_with('@')) {
                            (Some(block), false) => {
                                block_candidates(
                                    &selector,
                                    &block,
                                    &on,
                                    vars,
                                    report,
                                    &mut candidates,
                                );
                            }
                            (_, true) => {
                                let (status, text) = at_rule_report(&selector);
                                report.push(line(status, text));
                            }
                            (None, false) => report.push(line(
                                Status::Skipped,
                                format!("{selector}: not a rule block"),
                            )),
                        }
                    }
                }
                (Err(reason), Some(_)) => report.push(line(
                    Status::Skipped,
                    format!(
                        "@-moz-document {}: {reason}; its rules are not converted",
                        conditions.trim()
                    ),
                )),
                (_, None) => report.push(line(Status::Skipped, format!("{prelude}: has no rules"))),
            }
        } else if prelude.starts_with('@') {
            let (status, text) = at_rule_report(prelude);
            report.push(line(status, text));
        } else {
            report.push(line(
                Status::Skipped,
                format!(
                    "{}: applies to every site; a recipe only changes the sites it matches",
                    clip(&collapse(prelude), LABEL_CHARS)
                ),
            ));
        }
    }
    candidates
}

fn at_rule_report(prelude: &str) -> (Status, String) {
    let keyword = prelude
        .split(|c: char| c.is_whitespace() || c == '(' || c == '{' || c == ';')
        .next()
        .unwrap_or("");
    match keyword {
        "@charset" => (
            Status::Note,
            "@charset ignored: recipes are always UTF-8".into(),
        ),
        "@import" => (
            Status::Skipped,
            "@import loads another stylesheet; not converted (nothing is fetched)".into(),
        ),
        "@font-face" => (
            Status::Skipped,
            "@font-face loads a font; not converted".into(),
        ),
        "@keyframes" | "@-webkit-keyframes" => (
            Status::Skipped,
            "@keyframes animations are not converted".into(),
        ),
        "@media" | "@supports" => (
            Status::Skipped,
            format!("{keyword} conditions are not converted; its rules are skipped"),
        ),
        _ => (Status::Skipped, format!("{keyword} is not converted")),
    }
}

/// One selector block inside a supported `@-moz-document`: one candidate per variant of the
/// switch it uses (a checkbox has one, a select has one per value).
fn block_candidates(
    selector: &str,
    block: &str,
    on: &[String],
    vars: &[Var],
    report: &mut Vec<Line>,
    out: &mut Vec<Candidate>,
) {
    let label = clip(&collapse(selector), LABEL_CHARS);
    let mut plain = BTreeMap::new();
    let mut switches = Vec::new();
    for name in placeholder_names(&format!("{selector}\n{block}")) {
        let Some(index) = vars.iter().position(|var| var.name == name) else {
            report.push(line(
                Status::Skipped,
                format!("{label}: uses [[{name}]], which the header does not declare"),
            ));
            return;
        };
        match &vars[index].kind {
            Kind::Fixed(value) => {
                plain.insert(name, value.clone());
            }
            Kind::Checkbox(_) | Kind::Select { .. } => switches.push(index),
            Kind::Unsupported(reason) => {
                report.push(line(
                    Status::Skipped,
                    format!("{label}: variable {name} is {reason}; not converted"),
                ));
                return;
            }
        }
    }
    if switches.len() > 1 {
        report.push(line(
            Status::Skipped,
            format!("{label}: uses more than one checkbox or select variable"),
        ));
        return;
    }
    let variants: Vec<(Option<Switch>, String)> = match switches.first() {
        None => vec![(None, String::new())],
        Some(&var) => match &vars[var].kind {
            Kind::Select { values, .. } if values.len() < MAX_CHOICES => values
                .iter()
                .enumerate()
                .map(|(choice, (value, _))| {
                    (
                        Some(Switch {
                            var,
                            choice: Some(choice),
                        }),
                        value.clone(),
                    )
                })
                .collect(),
            Kind::Select { .. } => {
                report.push(line(
                    Status::Skipped,
                    format!(
                        "{label}: select \"{}\" has more than 3 values; not converted",
                        vars[var].label
                    ),
                ));
                return;
            }
            _ => vec![(Some(Switch { var, choice: None }), "1".to_owned())],
        },
    };

    for (position, (switch, value)) in variants.into_iter().enumerate() {
        let first = position == 0;
        if let Some(switch) = switch {
            plain.insert(vars[switch.var].name.clone(), value);
        }
        let selector_text = collapse(&render(selector, &plain));
        let (declarations, dropped) = declarations(&render(block, &plain));
        if first {
            for reason in dropped {
                report.push(line(Status::Skipped, format!("{label}: {reason}")));
            }
        }
        if selector_text.is_empty() {
            if first {
                report.push(line(Status::Skipped, format!("{label}: empty selector")));
            }
            continue;
        }
        if declarations.is_empty() {
            if first {
                report.push(line(
                    Status::Skipped,
                    format!("{label}: no supported declarations"),
                ));
            }
            continue;
        }
        out.push(Candidate {
            label: clip(&selector_text, LABEL_CHARS),
            selector: selector_text,
            declarations,
            on: on.to_vec(),
            switch,
        });
    }
}

/// Keeps the declarations the recipe model allows; returns the reasons for the others.
fn declarations(block: &str) -> (BTreeMap<String, String>, Vec<String>) {
    let mut kept = BTreeMap::new();
    let mut dropped = Vec::new();
    for statement in split_outside(block, ';') {
        let statement = statement.trim();
        if statement.is_empty() {
            continue;
        }
        let Some((property, value)) = statement.split_once(':') else {
            dropped.push(format!("\"{statement}\" is not a declaration"));
            continue;
        };
        let property = property.trim().to_ascii_lowercase();
        let value = strip_important(value.trim());
        let reason = if value.to_ascii_lowercase().contains("url(") {
            Some("loads a file; not converted".to_owned())
        } else if !CSS_PROPERTIES.contains(&property.as_str()) {
            Some("this property is not supported".to_owned())
        } else {
            let single = BTreeMap::from([(property.clone(), value.to_owned())]);
            declaration_fault(&single).map(|_| "this value is not allowed".to_owned())
        };
        match reason {
            Some(reason) => dropped.push(format!("{property}: {reason}")),
            None => {
                kept.insert(property, value.to_owned());
            }
        }
    }
    (kept, dropped)
}

fn strip_important(value: &str) -> &str {
    match value.rfind('!') {
        Some(index) if value[index + 1..].trim().eq_ignore_ascii_case("important") => {
            value[..index].trim_end()
        }
        _ => value,
    }
}

fn version_of(raw: Option<&str>) -> (String, Option<String>) {
    let parts: Vec<&str> = raw.unwrap_or("").split('.').collect();
    let valid = (1..=3).contains(&parts.len())
        && parts.iter().all(|part| {
            !part.is_empty() && part.len() <= 6 && part.bytes().all(|b| b.is_ascii_digit())
        });
    if valid {
        let mut version = parts.join(".");
        for _ in parts.len()..3 {
            version.push_str(".0");
        }
        (version, None)
    } else {
        (
            "1.0.0".to_owned(),
            Some(format!(
                "version \"{}\" is not x.y.z; the recipe is version 1.0.0",
                raw.unwrap_or("")
            )),
        )
    }
}

/// Names of the `[[name]]` placeholders in the text.
fn placeholder_names(text: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut rest = text;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("]]") else {
            break;
        };
        names.insert(after[..end].trim().to_owned());
        rest = &after[end + 2..];
    }
    names
}

/// Replaces each `[[name]]` with its value; unknown placeholders stay, and the validator refuses them.
fn render(text: &str, values: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("]]") else {
            break;
        };
        out.push_str(&rest[..start]);
        match values.get(after[..end].trim()) {
            Some(value) => out.push_str(value),
            None => out.push_str(&rest[start..start + 2 + end + 2]),
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out
}

/// Top-level `selector { body }` and `at-rule ...;` / `at-rule ... { body }` chunks.
struct Chunk {
    prelude: String,
    body: Option<String>,
}

fn chunks(text: &str) -> Vec<Chunk> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut start = 0;
    let mut body_start = 0;
    for (index, c) in text.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '{' => {
                if depth == 0 {
                    body_start = index + 1;
                }
                depth += 1;
            }
            '}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    out.push(Chunk {
                        prelude: text[start..body_start - 1].trim().to_owned(),
                        body: Some(text[body_start..index].to_owned()),
                    });
                    start = index + 1;
                }
            }
            ';' if depth == 0 => {
                out.push(Chunk {
                    prelude: text[start..index].trim().to_owned(),
                    body: None,
                });
                start = index + 1;
            }
            _ => {}
        }
    }
    let tail = text[start..].trim();
    if !tail.is_empty() {
        out.push(Chunk {
            prelude: tail.to_owned(),
            body: None,
        });
    }
    out
}

/// Splits on `separator` where it is outside quotes and brackets.
fn split_outside(text: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut start = 0;
    for (index, c) in text.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ if c == separator && depth == 0 => {
                parts.push(&text[start..index]);
                start = index + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

/// Removes `/* ... */` comments outside strings.
fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut quote: Option<char> = None;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                out.push(c);
                if c == '\\' {
                    if let Some(next) = chars.next() {
                        out.push(next);
                    }
                } else if c == q {
                    quote = None;
                }
            }
            None => match c {
                '"' | '\'' => {
                    quote = Some(c);
                    out.push(c);
                }
                '/' if chars.peek() == Some(&'*') => {
                    chars.next();
                    let mut previous = ' ';
                    for next in chars.by_ref() {
                        if previous == '*' && next == '/' {
                            break;
                        }
                        previous = next;
                    }
                    out.push(' ');
                }
                _ => out.push(c),
            },
        }
    }
    out
}

/// Splits off the first whitespace-separated word.
fn split_word(text: &str) -> (&str, &str) {
    let text = text.trim_start();
    match text.find(char::is_whitespace) {
        Some(index) => (&text[..index], text[index..].trim_start()),
        None => (text, ""),
    }
}

/// Takes a quoted label from the front of `rest`; an unquoted one leaves `rest` as it is.
fn take_label(rest: &str) -> (String, &str) {
    let Some(quote) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') else {
        return (String::new(), rest);
    };
    let inner = &rest[1..];
    match inner.find(quote) {
        Some(end) => (inner[..end].to_owned(), inner[end + 1..].trim_start()),
        None => (inner.to_owned(), ""),
    }
}

fn unquote(text: &str) -> String {
    let text = text.trim();
    let quoted = text.len() >= 2
        && ((text.starts_with('"') && text.ends_with('"'))
            || (text.starts_with('\'') && text.ends_with('\'')));
    if quoted {
        text[1..text.len() - 1].to_owned()
    } else {
        text.to_owned()
    }
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn clip(text: &str, chars: usize) -> String {
    text.chars()
        .take(chars)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Lowercase ASCII words joined by `-`, at most 40 characters, or `fallback` when empty.
fn slug(text: &str, fallback: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.truncate(40);
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        fallback.to_owned()
    } else {
        out
    }
}

/// `base`, or `base-2`, `base-3`, … whichever is not yet in `taken`; records the result.
fn unique(base: &str, taken: &mut BTreeSet<String>) -> String {
    let mut candidate = base.to_owned();
    let mut suffix = 2;
    while taken.contains(&candidate) {
        candidate = format!("{base}-{suffix}");
        suffix += 1;
    }
    taken.insert(candidate.clone());
    candidate
}

#[cfg(test)]
mod tests;
