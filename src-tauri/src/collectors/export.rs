//! Pro export: the current items or the whole change history as CSV or JSON. Sensitive fields are
//! left out unless the user asks for them, and cells that a spreadsheet would run as a formula are
//! neutralised.

use std::fmt::Write as _;

use serde::Deserialize;
use serde_json::{Map, Value as Json};

use super::schema::Collector;
use super::store::Store;
use super::value::Value;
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

enum Cell {
    Text(String),
    Plain(String),
}

impl Cell {
    fn from_value(value: &Value) -> Self {
        match value {
            Value::Text(text) => Self::Text(text.clone()),
            Value::Num(_) | Value::Bool(_) => Self::Plain(value.text()),
        }
    }
}

fn csv_cell(cell: &Cell) -> String {
    let safe = match cell {
        Cell::Text(text) if text.starts_with(['=', '+', '-', '@', '\t', '\r']) => {
            format!("'{text}")
        }
        Cell::Text(text) | Cell::Plain(text) => text.clone(),
    };
    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

fn csv(header: &[Cell], rows: &[Vec<Cell>]) -> String {
    let mut out = header.iter().map(csv_cell).collect::<Vec<_>>().join(",");
    out.push('\n');
    for row in rows {
        let _ = writeln!(
            out,
            "{}",
            row.iter().map(csv_cell).collect::<Vec<_>>().join(",")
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
                    let mut header = vec![Cell::Text("key".to_owned())];
                    header.extend(fields.iter().map(|field| Cell::Text((*field).to_owned())));
                    header.extend([
                        Cell::Text("first_seen".to_owned()),
                        Cell::Text("last_seen".to_owned()),
                    ]);
                    let rows: Vec<Vec<Cell>> = items
                        .iter()
                        .map(|(key, values, first, last)| {
                            let mut row = vec![Cell::Text(key.clone())];
                            row.extend(fields.iter().map(|field| {
                                values
                                    .get(*field)
                                    .map_or(Cell::Plain(String::new()), Cell::from_value)
                            }));
                            row.extend([
                                Cell::Plain(first.to_string()),
                                Cell::Plain(last.to_string()),
                            ]);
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
                    let header =
                        ["key", "field", "at", "value"].map(|name| Cell::Text(name.to_owned()));
                    let rows: Vec<Vec<Cell>> = observations
                        .iter()
                        .map(|observation| {
                            vec![
                                Cell::Text(observation.key.clone()),
                                Cell::Text(observation.field.clone()),
                                Cell::Plain(observation.at.to_string()),
                                Cell::from_value(&observation.value),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_neutralises_formula_text_and_leaves_numbers_alone() {
        let header = [Cell::Text("key".to_owned()), Cell::Text("value".to_owned())];
        let rows = vec![
            vec![
                Cell::Text("=1+1".to_owned()),
                Cell::from_value(&Value::Num(-12.5)),
            ],
            vec![
                Cell::Text("-12.5".to_owned()),
                Cell::from_value(&Value::Bool(false)),
            ],
        ];
        assert_eq!(
            csv(&header, &rows),
            "key,value\n'=1+1,-12.5\n'-12.5,false\n"
        );
    }
}
