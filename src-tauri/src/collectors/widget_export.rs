#[cfg(not(mobile))]
use std::path::Path;

use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Manager};

use super::{
    Collectors, Origin,
    schema::{Locate, Source},
};
use crate::{entitlement::Entitlement, error::Result};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WidgetField<'a> {
    name: &'a str,
    label: &'a str,
    unit: &'a Option<String>,
    parse: &'a super::schema::Parse,
    latest: Option<super::store::Latest>,
    history: Vec<super::store::Sample>,
}

pub fn snapshot(collectors: &Collectors, pro: bool) -> Result<String> {
    let items = collectors.items(pro)?;
    let mut exported = Vec::new();
    for item in items {
        let Some((collector, origin)) = collectors.collector(&item.id)? else {
            continue;
        };
        if origin == Origin::Local && !pro {
            continue;
        }
        let source = match &collector.source {
            Source::Http { url, format } => json!({"kind":"http", "url":url, "format":format}),
            Source::Page { .. } => json!({"kind":"page"}),
        };
        let latest = item
            .latest
            .into_iter()
            .map(|sample| (sample.field.clone(), sample))
            .collect::<std::collections::HashMap<_, _>>();
        let mut fields = Vec::new();
        for extract in collector
            .extract
            .iter()
            .filter(|extract| !extract.sensitive)
        {
            let latest = latest.get(&extract.name).cloned();
            let history = collectors.history(&collector.id, &extract.name, 30)?;
            fields.push(WidgetField {
                name: &extract.name,
                label: extract.label.as_deref().unwrap_or(&extract.name),
                unit: &extract.unit,
                parse: &extract.parse,
                latest,
                history,
            });
        }
        let safe_extract = collector
            .extract
            .iter()
            .filter(|extract| {
                !extract.sensitive && matches!(&extract.from, Locate::Path { .. } | Locate::Body)
            })
            .collect::<Vec<_>>();
        exported.push(json!({
            "id": collector.id,
            "name": collector.name,
            "enabled": item.enabled,
            "available": item.available,
            "source": source,
            "extract": safe_extract,
            "fields": fields,
        }));
    }
    Ok(serde_json::to_string(
        &json!({"schema":1,"generatedAt":super::now(),"collectors":exported}),
    )?)
}

/// Writes the app-private widget data file; on mobile the plugin also places it in the iOS app group.
pub fn write_widget_snapshot(app: &AppHandle, json: &str) -> Result<()> {
    #[cfg(mobile)]
    {
        use tauri_plugin_siteview::SiteviewExt;
        app.siteview().write_widget_snapshot(json.to_owned())?;
    }
    #[cfg(not(mobile))]
    {
        let path = app
            .path()
            .app_data_dir()
            .map_err(|_| {
                crate::error::Error::Collector("widget snapshot location is unavailable".into())
            })?
            .join("collectors-widget.json");
        atomic_write(&path, json.as_bytes())?;
    }
    Ok(())
}

#[cfg(not(mobile))]
fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or_else(|| {
        crate::error::Error::Collector("widget snapshot path has no parent".into())
    })?;
    std::fs::create_dir_all(parent)?;
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, data)?;
    std::fs::rename(temp, path)?;
    Ok(())
}

pub fn refresh(app: &AppHandle) -> Result<()> {
    let collectors = app.state::<Collectors>();
    let pro = app.state::<Entitlement>().require_pro().is_ok();
    let json = snapshot(&collectors, pro)?;
    write_widget_snapshot(app, &json)
}
