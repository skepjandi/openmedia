//! Turning what a source returned into validated values. A body or a page reading is text; each
//! `extract` entry says where the value sits and how to read it. A value that does not parse or is
//! out of range is a failure, never stored.

use regex::RegexBuilder;
use serde::{Deserialize, Serialize};

use super::schema::{Collector, Decimal, Extract, HttpFormat, Locate, Parse, Source};
use crate::error::{Error, Result};

const REGEX_SIZE_LIMIT: usize = 100_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Number(f64),
    Text(String),
}

/// One named value read in a run.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reading {
    pub field: String,
    pub value: Value,
}

fn failure(message: String) -> Error {
    Error::Collector(message)
}

/// Reads every value of an `http` collector from its response body.
pub fn from_body(collector: &Collector, body: &str) -> Result<Vec<Reading>> {
    let Source::Http { format, .. } = &collector.source else {
        return Err(failure("this collector does not read a body".into()));
    };
    let json: Option<serde_json::Value> = match format {
        HttpFormat::Json => Some(
            serde_json::from_str(body)
                .map_err(|_| failure("the response is not the expected JSON".into()))?,
        ),
        HttpFormat::Text => None,
    };
    collector
        .extract
        .iter()
        .map(|extract| {
            let raw = match (&extract.from, &json) {
                (Locate::Path { path }, Some(json)) => json_text(json, path).ok_or_else(|| {
                    failure(format!("{} is missing from the response", extract.name))
                })?,
                (Locate::Body, None) => body.to_owned(),
                _ => return Err(failure(format!("{} cannot be read here", extract.name))),
            };
            reading(extract, &raw)
        })
        .collect()
}

/// Reads every value of a `page` collector from the raw strings the page runner returned, one per
/// `extract` entry in order. A missing element is a failure for that run.
pub fn from_page(collector: &Collector, raws: &[Option<String>]) -> Result<Vec<Reading>> {
    if raws.len() != collector.extract.len() {
        return Err(failure(
            "the page returned the wrong number of values".into(),
        ));
    }
    collector
        .extract
        .iter()
        .zip(raws)
        .map(|(extract, raw)| match raw {
            Some(raw) => reading(extract, raw),
            None => Err(failure(format!(
                "{} was not found on the page",
                extract.name
            ))),
        })
        .collect()
}

fn reading(extract: &Extract, raw: &str) -> Result<Reading> {
    let value = parse_value(raw, &extract.parse)
        .map_err(|why| failure(format!("{}: {why}", extract.name)))?;
    Ok(Reading {
        field: extract.name.clone(),
        value,
    })
}

fn json_text(root: &serde_json::Value, path: &str) -> Option<String> {
    let mut current = root;
    for segment in path.split('.') {
        let (key, mut indexes) = match segment.find('[') {
            Some(at) => segment.split_at(at),
            None => (segment, ""),
        };
        current = current.get(key)?;
        while let Some(rest) = indexes.strip_prefix('[') {
            let (digits, after) = rest.split_once(']')?;
            current = current.get(digits.parse::<usize>().ok()?)?;
            indexes = after;
        }
    }
    match current {
        serde_json::Value::String(text) => Some(text.clone()),
        serde_json::Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

pub fn parse_value(raw: &str, parse: &Parse) -> std::result::Result<Value, String> {
    match parse {
        Parse::Number { min, max, decimal } => {
            let number = number_of(raw, *decimal)?;
            in_range(number, *min, *max).map(Value::Number)
        }
        Parse::Text { max_chars } => {
            let text = raw.split_whitespace().collect::<Vec<_>>().join(" ");
            if text.is_empty() {
                Err("the text is empty".into())
            } else if text.chars().count() > *max_chars {
                Err("the text is too long".into())
            } else {
                Ok(Value::Text(text))
            }
        }
        Parse::Regex {
            pattern,
            group,
            number,
        } => {
            let regex = RegexBuilder::new(pattern)
                .size_limit(REGEX_SIZE_LIMIT)
                .build()
                .map_err(|_| "the pattern does not compile".to_owned())?;
            let found = regex
                .captures(raw)
                .and_then(|captures| captures.get(*group))
                .map(|matched| matched.as_str().trim())
                .filter(|text| !text.is_empty())
                .ok_or_else(|| "the pattern did not match".to_owned())?;
            if *number {
                Ok(Value::Number(number_of(found, Decimal::Dot)?))
            } else {
                Ok(Value::Text(found.chars().take(500).collect()))
            }
        }
    }
}

fn in_range(number: f64, min: Option<f64>, max: Option<f64>) -> std::result::Result<f64, String> {
    if min.is_some_and(|min| number < min) || max.is_some_and(|max| number > max) {
        Err("the number is outside its limits".into())
    } else {
        Ok(number)
    }
}

/// A number written for people: currency signs, spaces and a thousands separator are dropped.
/// Text after the number is ignored; a second decimal point makes the reading ambiguous.
fn number_of(raw: &str, decimal: Decimal) -> std::result::Result<f64, String> {
    let (point, group) = match decimal {
        Decimal::Dot => ('.', ','),
        Decimal::Comma => (',', '.'),
    };
    let mut cleaned = String::new();
    let mut chars = raw.trim().chars().peekable();
    while let Some(c) = chars.next() {
        let started = cleaned.chars().any(|d| d.is_ascii_digit());
        if c.is_ascii_digit() || c == '-' && cleaned.is_empty() {
            cleaned.push(c);
        } else if c == point && started {
            if cleaned.contains('.') {
                return Err("the number has two decimal points".into());
            }
            cleaned.push('.');
        } else if c == point && chars.peek().is_some_and(char::is_ascii_digit) {
            cleaned.push_str("0.");
        } else if started && (c == group || c.is_whitespace() || c == '\'') {
            continue;
        } else if started {
            break;
        } else {
            cleaned.clear();
        }
    }
    cleaned
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
        .ok_or_else(|| "no number was found".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collectors::schema::Trust;

    fn collector(extract: &str, body_format: &str) -> Collector {
        let text = format!(
            r#"{{"schema":1,"id":"local.t","name":"T","version":"1.0.0",
            "source":{{"kind":"http","url":"https://api.example.com/x","format":"{body_format}"}},
            "extract":[{extract}],"schedule":{{"everyMinutes":30}}}}"#
        );
        Collector::parse(&text, Trust::Reviewed).unwrap()
    }

    #[test]
    fn numbers_are_read_through_currency_signs_and_separators() {
        let dot = Decimal::Dot;
        assert_eq!(number_of("Rs. 1,234.50", dot), Ok(1234.5));
        assert_eq!(number_of("$ 99", dot), Ok(99.0));
        assert_eq!(number_of("-3.25 USD", dot), Ok(-3.25));
        assert_eq!(number_of("1.234,50 €", Decimal::Comma), Ok(1234.5));
        assert_eq!(number_of(".5", dot), Ok(0.5));
        assert!(number_of("1.2.3", dot).is_err());
        assert!(number_of("sold out", dot).is_err());
        assert!(number_of("", dot).is_err());
    }

    #[test]
    fn a_json_path_reaches_nested_values_and_array_items() {
        let collector = collector(
            r#"{"name":"price","from":{"kind":"path","path":"data.items[1].price"},"parse":{"kind":"number","min":0}},
               {"name":"label","from":{"kind":"path","path":"data.items[0].name"},"parse":{"kind":"text"}}"#,
            "json",
        );
        let body = r#"{"data":{"items":[{"name":"  Widget  Pro "},{"price":"1,299.00"}]}}"#;
        let values = from_body(&collector, body).unwrap();
        assert_eq!(values[0].value, Value::Number(1299.0));
        assert_eq!(values[1].value, Value::Text("Widget Pro".into()));
    }

    #[test]
    fn a_missing_wrong_or_out_of_range_value_fails_the_run() {
        let collector = collector(
            r#"{"name":"price","from":{"kind":"path","path":"price"},"parse":{"kind":"number","min":1,"max":10}}"#,
            "json",
        );
        for body in [
            r#"{}"#,
            r#"{"price":"free"}"#,
            r#"{"price":0.5}"#,
            r#"{"price":11}"#,
            "not json",
        ] {
            assert!(from_body(&collector, body).is_err(), "{body}");
        }
        assert!(from_body(&collector, r#"{"price":5}"#).is_ok());
    }

    #[test]
    fn a_text_body_is_read_with_a_pattern() {
        let collector = collector(
            r#"{"name":"rate","from":{"kind":"body"},"parse":{"kind":"regex","pattern":"rate=([0-9.]+)","number":true}}"#,
            "text",
        );
        let values = from_body(&collector, "ok\nrate=304.25\n").unwrap();
        assert_eq!(values[0].value, Value::Number(304.25));
        assert!(from_body(&collector, "nothing here").is_err());
    }

    #[test]
    fn page_readings_need_every_value_present() {
        let text = r#"{"schema":1,"id":"local.p","name":"P","version":"1.0.0",
            "source":{"kind":"page","match":["https://shop.example.com/*"],"url":"https://shop.example.com/item"},
            "extract":[{"name":"price","from":{"kind":"css","css":".p"},"parse":{"kind":"number"}}],
            "schedule":{"everyMinutes":60}}"#;
        let collector = Collector::parse(text, Trust::Untrusted).unwrap();
        let ok = from_page(&collector, &[Some("$ 12.00".into())]).unwrap();
        assert_eq!(ok[0].value, Value::Number(12.0));
        assert!(from_page(&collector, &[None]).is_err());
        assert!(from_page(&collector, &[]).is_err());
    }

    #[test]
    fn shared_extraction_vectors_match() {
        #[derive(Deserialize)]
        struct Vector {
            name: String,
            body: String,
            from: Locate,
            parse: Parse,
            expected: Option<serde_json::Value>,
            failure: Option<bool>,
        }
        #[derive(Deserialize)]
        struct Vectors {
            cases: Vec<Vector>,
        }
        let vectors: Vectors = serde_json::from_str(include_str!(
            "../../../shared/collector-extract-vectors.json"
        ))
        .unwrap();
        for vector in vectors.cases {
            let value = match vector.from {
                Locate::Body => parse_value(&vector.body, &vector.parse),
                Locate::Path { path } => serde_json::from_str::<serde_json::Value>(&vector.body)
                    .map_err(|_| "invalid JSON".to_owned())
                    .and_then(|json| {
                        json_text(&json, &path)
                            .ok_or_else(|| "path missing".to_owned())
                            .and_then(|raw| parse_value(&raw, &vector.parse))
                    }),
                _ => panic!("unsupported vector source in {}", vector.name),
            };
            if vector.failure.unwrap_or(false) {
                assert!(value.is_err(), "{} should fail", vector.name);
                continue;
            }
            let expected = vector.expected.unwrap();
            let actual = value.unwrap_or_else(|error| panic!("{}: {error}", vector.name));
            match (actual, expected) {
                (Value::Number(actual), expected) => {
                    assert_eq!(actual, expected.as_f64().unwrap(), "{}", vector.name)
                }
                (Value::Text(actual), expected) => {
                    assert_eq!(actual, expected.as_str().unwrap(), "{}", vector.name)
                }
            }
        }
    }

}
