//! Pro export: the current items or the whole change history as CSV or JSON. Sensitive fields are
//! left out unless the user asks for them, and cells that a spreadsheet would run as a formula are
//! neutralised.

use std::fmt::Write as _;

use serde::Deserialize;
use serde_json::{Map, Value as Json};

use super::schema::Collector;
use super::store::Store;
use crate::error::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportScope {
    Items,
    History,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportFormat {
    Csv,
    Json,
}

fn csv_cell(text: &str) -> String {
    let safe = if text.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{text}")
    } else {
        text.to_owned()
    };
    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

fn csv(header: &[String], rows: &[Vec<String>]) -> String {
    let mut out = header
        .iter()
        .map(|cell| csv_cell(cell))
        .collect::<Vec<_>>()
        .join(",");
    out.push('\n');
    for row in rows {
        let _ = writeln!(
            out,
            "{}",
            row.iter()
                .map(|cell| csv_cell(cell))
                .collect::<Vec<_>>()
                .join(",")
        );
    }
    out
}

pub fn export(
    store: &Store,
    collector: &Collector,
    scope: ExportScope,
    format: ExportFormat,
    include_sensitive: bool,
) -> Result<String> {
    let allowed = |field: &str| {
        include_sensitive || collector.field(field).is_none_or(|field| !field.sensitive)
    };
    match scope {
        ExportScope::Items => {
            let fields: Vec<&str> = collector
                .record
                .fields
                .iter()
                .map(|field| field.name.as_str())
                .filter(|field| allowed(field))
                .collect();
            let items = store.current_items(&collector.id)?;
            match format {
                ExportFormat::Csv => {
                    let mut header = vec!["key".to_owned()];
                    header.extend(fields.iter().map(|field| (*field).to_owned()));
                    header.extend(["first_seen".to_owned(), "last_seen".to_owned()]);
                    let rows: Vec<Vec<String>> = items
                        .iter()
                        .map(|(key, values, first, last)| {
                            let mut row = vec![key.clone()];
                            row.extend(fields.iter().map(|field| {
                                values
                                    .get(*field)
                                    .map(super::value::Value::text)
                                    .unwrap_or_default()
                            }));
                            row.extend([first.to_string(), last.to_string()]);
                            row
                        })
                        .collect();
                    Ok(csv(&header, &rows))
                }
                ExportFormat::Json => {
                    let rows: Vec<Json> = items
                        .iter()
                        .map(|(key, values, first, last)| {
                            let mut object = Map::new();
                            object.insert("key".into(), Json::String(key.clone()));
                            for field in &fields {
                                if let Some(value) = values.get(*field) {
                                    object.insert((*field).to_owned(), value.to_json());
                                }
                            }
                            object.insert("firstSeen".into(), Json::from(*first));
                            object.insert("lastSeen".into(), Json::from(*last));
                            Json::Object(object)
                        })
                        .collect();
                    Ok(serde_json::to_string_pretty(&rows)?)
                }
            }
        }
        ExportScope::History => {
            let observations: Vec<_> = store
                .observations(&collector.id)?
                .into_iter()
                .filter(|observation| allowed(&observation.field))
                .collect();
            match format {
                ExportFormat::Csv => {
                    let header = ["key", "field", "at", "value"].map(str::to_owned);
                    let rows: Vec<Vec<String>> = observations
                        .iter()
                        .map(|observation| {
                            vec![
                                observation.key.clone(),
                                observation.field.clone(),
                                observation.at.to_string(),
                                observation.value.text(),
                            ]
                        })
                        .collect();
                    Ok(csv(&header, &rows))
                }
                ExportFormat::Json => {
                    let rows: Vec<Json> = observations
                        .iter()
                        .map(|observation| {
                            serde_json::json!({
                                "key": observation.key,
                                "field": observation.field,
                                "at": observation.at,
                                "value": observation.value.to_json(),
                            })
                        })
                        .collect();
                    Ok(serde_json::to_string_pretty(&rows)?)
                }
            }
        }
    }
}
