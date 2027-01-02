//! Values a collector reads, and the closed list of operations that turn the text of a page into
//! them. Everything here is pure.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use super::locate;
use super::schema::{Case, Decimal, FieldType, Op};

pub const MAX_TEXT_CHARS: usize = 500;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Num(f64),
    Bool(bool),
    Text(String),
}

impl Value {
    pub fn from_json(json: &Json) -> Option<Self> {
        match json {
            Json::String(text) => Some(Self::Text(text.clone())),
            Json::Number(number) => number.as_f64().map(Self::Num),
            Json::Bool(flag) => Some(Self::Bool(*flag)),
            _ => None,
        }
    }

    pub fn to_json(&self) -> Json {
        match self {
            Self::Num(number) => {
                serde_json::Number::from_f64(*number).map_or(Json::Null, Json::Number)
            }
            Self::Bool(flag) => Json::Bool(*flag),
            Self::Text(text) => Json::String(text.clone()),
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Num(number) => Some(*number),
            _ => None,
        }
    }

    /// The text form: numbers without a trailing `.0`, booleans as `true`/`false`.
    pub fn text(&self) -> String {
        match self {
            Self::Num(number) => number_text(*number),
            Self::Bool(flag) => flag.to_string(),
            Self::Text(text) => text.clone(),
        }
    }
}

pub fn number_text(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 1e15 {
        format!("{number:.0}")
    } else {
        format!("{number}")
    }
}

/// Collapses runs of whitespace (including non-breaking spaces) to single spaces and trims.
pub fn collapse(text: &str) -> String {
    text.split(|char: char| char.is_whitespace() || char == '\u{a0}' || char == '\u{200b}')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

static NUMBER_TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"-?\d[\d.,\u{a0}\u{202f}'\u{2019}]*").unwrap_or_else(|_| unreachable!("static"))
});

/// The first number in `text`, tolerating currency symbols, units and thousands separators:
/// `"Rs. 199,000.00 LKR"` is `199000.0` with `Decimal::Dot`, `"1.234,56 €"` is `1234.56` with
/// `Decimal::Comma`.
pub fn parse_number(text: &str, decimal: Decimal) -> Option<f64> {
    let token = NUMBER_TOKEN.find(text)?.as_str();
    let cleaned: String = token
        .trim_end_matches(['.', ','])
        .chars()
        .filter(|char| !matches!(char, '\u{a0}' | '\u{202f}' | '\'' | '\u{2019}'))
        .collect();
    let normalized = match decimal {
        Decimal::Dot => {
            if cleaned.matches('.').count() > 1 {
                return None;
            }
            cleaned.replace(',', "")
        }
        Decimal::Comma => {
            if cleaned.matches(',').count() > 1 {
                return None;
            }
            cleaned.replace('.', "").replace(',', ".")
        }
    };
    normalized
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
}

fn case_matches(case: &Case, text: &str) -> bool {
    let lower = text.to_lowercase();
    if let Some(needle) = &case.contains {
        lower.contains(&needle.to_lowercase())
    } else if let Some(exact) = &case.equals {
        lower == exact.to_lowercase()
    } else if let Some(prefix) = &case.starts_with {
        lower.starts_with(&prefix.to_lowercase())
    } else {
        false
    }
}

/// Applies the operations in order. `None` means the value is empty (a pattern that did not match,
/// a number that could not be read).
pub fn apply(value: Value, ops: &[Op]) -> Option<Value> {
    let mut current = value;
    for op in ops {
        current = match op {
            Op::Trim => Value::Text(current.text().trim().to_owned()),
            Op::Collapse => Value::Text(collapse(&current.text())),
            Op::Lower => Value::Text(current.text().to_lowercase()),
            Op::Upper => Value::Text(current.text().to_uppercase()),
            Op::Number { decimal, min, max } => {
                let number = match &current {
                    Value::Num(number) => *number,
                    other => parse_number(&other.text(), decimal.unwrap_or(Decimal::Dot))?,
                };
                if min.is_some_and(|min| number < min) || max.is_some_and(|max| number > max) {
                    return None;
                }
                Value::Num(number)
            }
            Op::Regex { pattern, group } => {
                let regex = locate::check_regex(pattern, "regex").ok()?;
                let text = current.text();
                let captures = regex.captures(&text)?;
                let index = group.map_or(usize::from(regex.captures_len() > 1), |group| {
                    group as usize
                });
                Value::Text(captures.get(index)?.as_str().to_owned())
            }
            Op::Replace { from, to } => Value::Text(current.text().replace(from.as_str(), to)),
            Op::Map { cases, default } => {
                let text = current.text();
                match cases.iter().find(|case| case_matches(case, &text)) {
                    Some(case) => Value::from_json(&case.to)?,
                    None => match default {
                        Some(default) => Value::from_json(default)?,
                        None => current,
                    },
                }
            }
        };
    }
    Some(current)
}

/// Fits a value to the declared field type; `None` when it cannot.
pub fn coerce(value: Value, kind: FieldType) -> Option<Value> {
    match kind {
        FieldType::Number | FieldType::Date => match value {
            Value::Num(number) => number.is_finite().then_some(Value::Num(number)),
            Value::Text(text) => parse_number(&text, Decimal::Dot).map(Value::Num),
            Value::Bool(_) => None,
        },
        FieldType::Bool => match value {
            Value::Bool(flag) => Some(Value::Bool(flag)),
            Value::Num(number) => Some(Value::Bool(number != 0.0)),
            Value::Text(text) => match text.trim().to_lowercase().as_str() {
                "true" | "yes" | "1" | "y" => Some(Value::Bool(true)),
                "false" | "no" | "0" | "n" => Some(Value::Bool(false)),
                _ => None,
            },
        },
        FieldType::Text | FieldType::Url | FieldType::Image => {
            let text = collapse_keep_case(&value.text());
            if text.is_empty() {
                None
            } else {
                Some(Value::Text(text.chars().take(MAX_TEXT_CHARS).collect()))
            }
        }
    }
}

fn collapse_keep_case(text: &str) -> String {
    collapse(text)
}
