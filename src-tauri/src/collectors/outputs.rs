use super::{Collectors, Row, extract::Value};
use crate::error::{Error, Result};

pub fn rows_without_sensitive(
    collectors: &Collectors,
    id: &str,
    include_sensitive: bool,
) -> Result<Vec<Row>> {
    let Some((collector, _)) = collectors.collector(id)? else {
        return Err(Error::Collector("no such collector".into()));
    };
    let sensitive: std::collections::HashSet<&str> = collector
        .extract
        .iter()
        .filter(|field| field.sensitive)
        .map(|field| field.name.as_str())
        .collect();
    Ok(filter_sensitive(
        collectors.rows(id)?,
        &sensitive,
        include_sensitive,
    ))
}

fn filter_sensitive(
    rows: Vec<Row>,
    sensitive: &std::collections::HashSet<&str>,
    include_sensitive: bool,
) -> Vec<Row> {
    rows.into_iter()
        .filter(|row| include_sensitive || !sensitive.contains(row.field.as_str()))
        .collect()
}

pub fn export(rows: &[Row], format: &str) -> Result<String> {
    match format {
        "json" => serde_json::to_string(rows).map_err(Into::into),
        "csv" => {
            let mut output = String::from("collector_id,field,at,value\n");
            for row in rows {
                let value = match &row.value {
                    Value::Number(number) => number.to_string(),
                    Value::Text(text) => {
                        let safe = if matches!(text.chars().next(), Some('=' | '+' | '-' | '@')) {
                            format!("'{text}")
                        } else {
                            text.clone()
                        };
                        csv(&safe)
                    }
                };
                output.push_str(&csv(&row.id));
                output.push(',');
                output.push_str(&csv(&row.field));
                output.push(',');
                output.push_str(&row.at.to_string());
                output.push(',');
                output.push_str(&value);
                output.push('\n');
            }
            Ok(output)
        }
        _ => Err(Error::Collector("format must be csv or json".into())),
    }
}

fn csv(value: &str) -> String {
    if value
        .bytes()
        .any(|byte| matches!(byte, b',' | b'"' | b'\r' | b'\n'))
    {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::super::extract::Value;
    use super::*;

    fn row(value: Value) -> Row {
        Row {
            id: "x".into(),
            field: "field,\"quoted\"".into(),
            at: 1,
            value,
        }
    }

    #[test]
    fn csv_escapes_and_neutralizes_text_only() {
        let rows = [
            row(Value::Text("=SUM(A1)".into())),
            row(Value::Number(-2.0)),
        ];
        assert_eq!(
            export(&rows, "csv").unwrap(),
            "collector_id,field,at,value\nx,\"field,\"\"quoted\"\"\",1,'=SUM(A1)\nx,\"field,\"\"quoted\"\"\",1,-2\n"
        );
    }
    #[test]
    fn sensitive_fields_are_omitted_by_default() {
        let rows = vec![
            row(Value::Text("private".into())),
            Row {
                field: "public".into(),
                ..row(Value::Text("ok".into()))
            },
        ];
        let sensitive = std::collections::HashSet::from(["field,\"quoted\""]);
        assert_eq!(filter_sensitive(rows.clone(), &sensitive, false).len(), 1);
        assert_eq!(filter_sensitive(rows, &sensitive, true).len(), 2);
    }
}
