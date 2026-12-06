use std::sync::LazyLock;

use super::schema::{Dashboard, Origin};

pub struct File {
    origin: Origin,
    name: &'static str,
    text: &'static str,
}
include!(concat!(env!("OUT_DIR"), "/bundled_dashboards.rs"));

#[derive(Debug, Clone)]
pub struct Bundled {
    pub dashboard: Dashboard,
    pub origin: Origin,
}

pub fn all() -> &'static [Bundled] {
    static DASHBOARDS: LazyLock<Vec<Bundled>> = LazyLock::new(|| {
        FILES
            .iter()
            .filter_map(|file| {
                let _ = file.name;
                let parsed = serde_json::from_str::<Dashboard>(file.text).ok()?;
                let validation = if file.origin == Origin::Community {
                    super::validate::validate_community(&parsed)
                } else {
                    super::validate::validate(&parsed)
                };
                validation.ok()?;
                Some(Bundled {
                    dashboard: parsed,
                    origin: file.origin,
                })
            })
            .collect()
    });
    &DASHBOARDS
}

pub fn find(id: &str) -> Option<&'static Bundled> {
    all().iter().find(|item| item.dashboard.id == id)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_template_renders_against_fake_store_data() {
        use std::collections::HashMap;

        use super::super::render::{CollectorView, render};
        use crate::collectors::{extract::Value, schema::Collector, store::Sample};

        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../../../../dashboards/fixtures/store.json"))
                .unwrap();
        let mut views = HashMap::new();
        for id in [
            "market.official.bitcoin",
            "market.official.ethereum",
            "market.official.eur-usd",
        ] {
            let source = match id {
                "market.official.bitcoin" => {
                    include_str!("../../../../collectors/official/bitcoin.json")
                }
                "market.official.ethereum" => {
                    include_str!("../../../../collectors/official/ethereum.json")
                }
                _ => include_str!("../../../../collectors/official/eur-usd.json"),
            };
            let collector: Collector = serde_json::from_str(source).unwrap();
            let key = id.strip_prefix("market.official.").unwrap();
            let fields = collector
                .extract
                .iter()
                .map(|field| {
                    let samples = fixture[key][field.name.as_str()]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|entry| {
                            let value = &entry["value"];
                            let value = value
                                .as_f64()
                                .map(Value::Number)
                                .or_else(|| value.as_str().map(|text| Value::Text(text.to_owned())))
                                .unwrap();
                            Sample {
                                at: entry["at"].as_i64().unwrap(),
                                value,
                            }
                        })
                        .collect();
                    (field.name.clone(), samples)
                })
                .collect();
            views.insert(
                id.to_owned(),
                CollectorView {
                    collector,
                    enabled: true,
                    failed: false,
                    samples: fields,
                },
            );
        }
        let now = fixture["now"].as_i64().unwrap();
        for template in all() {
            let view = template
                .dashboard
                .collectors
                .iter()
                .filter_map(|id| views.get(id))
                .cloned()
                .collect::<Vec<_>>();
            let output = render(&template.dashboard, &view, now).html;
            assert!(output.contains("<body>"), "{}", template.dashboard.id);
            assert!(output.contains("</html>"), "{}", template.dashboard.id);
            assert!(!output.contains("{{"), "{}", template.dashboard.id);
        }
    }
    use super::*;
    #[test]
    fn every_bundled_dashboard_is_valid_and_unique() {
        let dashboards = all();
        assert!(dashboards.len() >= 4);
        for (index, item) in dashboards.iter().enumerate() {
            assert!(
                dashboards[..index]
                    .iter()
                    .all(|previous| previous.dashboard.id != item.dashboard.id)
            );
        }
    }
    #[test]
    fn every_community_dashboard_has_a_non_official_id_summary_and_homepage() {
        for file in FILES.iter().filter(|file| file.origin == Origin::Community) {
            let dashboard: Dashboard = serde_json::from_str(file.text).unwrap();
            assert!(
                crate::collectors::dashboard::validate::validate_community(&dashboard).is_ok(),
                "{}",
                file.name
            );
        }
    }
}
