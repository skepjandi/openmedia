use std::collections::HashMap;

use crate::collectors::extract::Value;
use crate::collectors::{schema::Collector, store::Sample};

use super::schema::Dashboard;

#[derive(Debug, Clone)]
pub struct CollectorView {
    pub collector: Collector,
    pub enabled: bool,
    pub failed: bool,
    pub samples: HashMap<String, Vec<Sample>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedDashboard {
    pub html: String,
}

pub fn render(dashboard: &Dashboard, view: &[CollectorView], now: i64) -> RenderedDashboard {
    let by_id: HashMap<&str, &CollectorView> = view
        .iter()
        .map(|item| (item.collector.id.as_str(), item))
        .collect();
    let mut content = String::with_capacity(dashboard.html.len() + dashboard.css.len() + 128);
    let mut rest = dashboard.html.as_str();
    while let Some(start) = rest.find("{{") {
        content.push_str(&rest[..start]);
        rest = &rest[start..];
        let Some(end) = rest.find("}}") else {
            content.push_str(rest);
            break;
        };
        let binding = &rest[2..end];
        content.push_str(&render_binding(binding, &by_id, now));
        rest = &rest[end + 2..];
    }
    content.push_str(rest);
    RenderedDashboard {
        html: format!(
            "<!doctype html><html><head><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\"><meta charset=\"utf-8\"><style>{}</style></head><body>{content}</body></html>",
            dashboard.css
        ),
    }
}

fn render_binding(binding: &str, view: &HashMap<&str, &CollectorView>, now: i64) -> String {
    if let Some(id) = binding.strip_prefix("age:") {
        return age(id, view, now);
    }
    let (kind, target, count) = match binding.split_once(':') {
        Some((kind, target)) => {
            let Some((target, raw_count)) = target.rsplit_once(':') else {
                return no_data();
            };
            let Ok(count) = raw_count.parse::<usize>() else {
                return no_data();
            };
            (kind, target, count)
        }
        None => ("value", binding, 0),
    };
    let Some((id, field)) = target.rsplit_once('.') else {
        return no_data();
    };
    let Some(item) = view.get(id) else {
        return no_data();
    };
    let Some(extract) = item
        .collector
        .extract
        .iter()
        .find(|extract| extract.name == field && !extract.sensitive)
    else {
        return no_data();
    };
    let Some(samples) = item.samples.get(field) else {
        return no_data();
    };
    let Some(latest) = samples.last() else {
        return no_data();
    };
    if !item.enabled || item.failed {
        return no_data();
    }
    match kind {
        "spark" | "chart" => svg(samples, count, stale(item, latest.at, now)),
        "table" => table(samples, count, stale(item, latest.at, now)),
        "value" => {
            let mut value = format_value(&latest.value);
            if let Some(unit) = &extract.unit {
                value.push(' ');
                value.push_str(unit);
            }
            let escaped = escape(&value);
            if stale(item, latest.at, now) {
                format!("<span class=\"stale\" title=\"stale\">{escaped}</span>")
            } else {
                escaped
            }
        }
        _ => no_data(),
    }
}

fn stale(item: &CollectorView, at: i64, now: i64) -> bool {
    now.saturating_sub(at) > i64::from(item.collector.schedule.every_minutes).saturating_mul(180)
}

fn age(id: &str, view: &HashMap<&str, &CollectorView>, now: i64) -> String {
    let Some(item) = view.get(id) else {
        return no_data();
    };
    if !item.enabled || item.failed {
        return no_data();
    }
    let Some(at) = item
        .samples
        .values()
        .filter_map(|samples| samples.last().map(|sample| sample.at))
        .max()
    else {
        return no_data();
    };
    let seconds = now.saturating_sub(at).max(0);
    let label = if seconds < 60 {
        format!("{seconds}s ago")
    } else if seconds < 3600 {
        format!("{}m ago", seconds / 60)
    } else {
        format!("{}h ago", seconds / 3600)
    };
    if stale(item, at, now) {
        format!("<span class=\"stale\">{label}</span>")
    } else {
        label
    }
}

fn format_value(value: &Value) -> String {
    match value {
        Value::Number(number) => number.to_string(),
        Value::Text(text) => text.clone(),
    }
}

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn no_data() -> String {
    "<span class=\"no-data\">no data</span>".into()
}

fn table(samples: &[Sample], count: usize, stale: bool) -> String {
    let rows = samples.iter().rev().take(count).collect::<Vec<_>>();
    if rows.is_empty() {
        return no_data();
    }
    let class = if stale { " class=\"stale\"" } else { "" };
    let mut html = format!("<table{class}><tbody>");
    for sample in rows.iter().rev() {
        html.push_str("<tr><td>");
        html.push_str(&sample.at.to_string());
        html.push_str("</td><td>");
        html.push_str(&escape(&format_value(&sample.value)));
        html.push_str("</td></tr>");
    }
    html.push_str("</tbody></table>");
    html
}

fn svg(samples: &[Sample], count: usize, stale: bool) -> String {
    let values = samples.iter().rev().take(count).collect::<Vec<_>>();
    let values = values
        .iter()
        .rev()
        .filter_map(|sample| match &sample.value {
            Value::Number(value) if value.is_finite() => Some(*value),
            _ => None,
        })
        .collect::<Vec<_>>();
    if values.is_empty() {
        return no_data();
    }
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let range = (max - min).max(1e-12);
    let points = values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let x = if values.len() == 1 {
                0.0
            } else {
                index as f64 * 100.0 / (values.len() - 1) as f64
            };
            let y = 100.0 - (value - min) * 100.0 / range;
            format!("{x:.2},{y:.2}")
        })
        .collect::<Vec<_>>()
        .join(" ");
    let class = if stale { "stale" } else { "" };
    format!(
        "<svg class=\"{class}\" role=\"img\" viewBox=\"0 0 100 100\" preserveAspectRatio=\"none\"><polyline fill=\"none\" stroke=\"currentColor\" points=\"{points}\"/></svg>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collectors::schema::Collector;

    fn collector() -> Collector {
        serde_json::from_str(include_str!("../../../../collectors/official/bitcoin.json")).unwrap()
    }

    fn dashboard() -> Dashboard {
        Dashboard {
            schema: 1,
            id: "market.official.d".into(),
            name: "D".into(),
            version: "1".into(),
            collectors: vec!["market.official.bitcoin".into()],
            html: "{{market.official.bitcoin.usd}} {{spark:market.official.bitcoin.usd:3}}".into(),
            css: String::new(),
            meta: Default::default(),
        }
    }

    #[test]
    fn escaping_missing_stale_sensitive_and_svg_edges() {
        let item = collector();
        let view = CollectorView {
            collector: item.clone(),
            enabled: true,
            failed: false,
            samples: HashMap::from([(
                "usd".into(),
                vec![
                    Sample {
                        at: 800,
                        value: Value::Number(1.0),
                    },
                    Sample {
                        at: 850,
                        value: Value::Number(2.0),
                    },
                    Sample {
                        at: 900,
                        value: Value::Text("<script>\" {{".into()),
                    },
                ],
            )]),
        };
        let output = render(&dashboard(), &[view], 901).html;
        assert!(output.contains("&lt;script&gt;&quot; {{"));
        assert!(output.contains("<svg"));
        assert!(render(&dashboard(), &[], 901).html.contains("no data"));

        let stale_view = CollectorView {
            collector: item.clone(),
            enabled: true,
            failed: false,
            samples: HashMap::from([(
                "usd".into(),
                vec![Sample {
                    at: 0,
                    value: Value::Number(1.0),
                }],
            )]),
        };
        let stale = render(&dashboard(), &[stale_view], 3000).html;
        assert!(stale.contains("class=\"stale\""));

        let mut sensitive = item;
        sensitive
            .extract
            .iter_mut()
            .find(|field| field.name == "usd")
            .unwrap()
            .sensitive = true;
        let sensitive_view = CollectorView {
            collector: sensitive,
            enabled: true,
            failed: false,
            samples: HashMap::from([(
                "usd".into(),
                vec![Sample {
                    at: 900,
                    value: Value::Number(2.0),
                }],
            )]),
        };
        let sensitive_html = render(&dashboard(), &[sensitive_view], 901).html;
        assert!(sensitive_html.contains("no data"));
        assert!(!sensitive_html.contains(">2 USD"));

        assert!(svg(&[], 5, false).contains("no data"));
        let one = [Sample {
            at: 1,
            value: Value::Number(3.0),
        }];
        assert!(svg(&one, 5, false).contains("points=\"0.00,100.00\""));
        let flat = [
            Sample {
                at: 1,
                value: Value::Number(3.0),
            },
            Sample {
                at: 2,
                value: Value::Number(3.0),
            },
        ];
        assert!(svg(&flat, 5, false).contains("points=\"0.00,100.00 100.00,100.00\""));
    }
}
