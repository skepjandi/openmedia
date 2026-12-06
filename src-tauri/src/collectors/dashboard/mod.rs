pub mod bundled;
pub mod render;
pub mod schema;
pub mod validate;

use render::CollectorView;
use schema::{Dashboard, Origin};

use crate::collectors::Collectors;
use crate::error::{Error, Result};

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryItem {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub origin: &'static str,
    pub collectors: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderResult {
    pub html: String,
    pub collectors: Vec<String>,
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResult {
    pub html: String,
    pub errors: Vec<String>,
    pub collectors: Vec<String>,
    pub missing: Vec<String>,
}

pub fn list(collectors: &Collectors) -> Result<Vec<LibraryItem>> {
    let mut items: Vec<LibraryItem> = bundled::all()
        .iter()
        .map(|item| LibraryItem {
            id: item.dashboard.id.clone(),
            name: item.dashboard.name.clone(),
            summary: item.dashboard.meta.summary.clone(),
            origin: match item.origin {
                Origin::Official => "official",
                Origin::Community => "community",
                Origin::Local => "local",
            },
            collectors: item.dashboard.collectors.clone(),
        })
        .collect();
    for dashboard in collectors.dashboard_locals()? {
        items.push(LibraryItem {
            id: dashboard.id,
            name: dashboard.name,
            summary: dashboard.meta.summary,
            origin: "local",
            collectors: dashboard.collectors,
        });
    }
    Ok(items)
}

pub fn get(collectors: &Collectors, id: &str) -> Result<Dashboard> {
    find(collectors, id)?.ok_or_else(|| Error::Collector("no such dashboard".into()))
}

pub fn render(collectors: &Collectors, id: &str, now: i64) -> Result<RenderResult> {
    let dashboard =
        find(collectors, id)?.ok_or_else(|| Error::Collector("no such dashboard".into()))?;
    render_draft(collectors, &dashboard, now)
}

pub fn preview(collectors: &Collectors, dashboard: Dashboard, now: i64) -> PreviewResult {
    if let Err(error) = validate::validate(&dashboard) {
        return PreviewResult {
            html: String::new(),
            errors: vec![error.to_string()],
            collectors: dashboard.collectors,
            missing: Vec::new(),
        };
    }
    match render_draft(collectors, &dashboard, now) {
        Ok(result) => PreviewResult {
            html: result.html,
            errors: Vec::new(),
            collectors: result.collectors,
            missing: result.missing,
        },
        Err(error) => PreviewResult {
            html: String::new(),
            errors: vec![error.to_string()],
            collectors: dashboard.collectors,
            missing: Vec::new(),
        },
    }
}

fn render_draft(collectors: &Collectors, dashboard: &Dashboard, now: i64) -> Result<RenderResult> {
    let mut missing = Vec::new();
    let mut view = Vec::new();
    for collector_id in &dashboard.collectors {
        match collectors.dashboard_view(collector_id)? {
            Some((item, _origin, enabled, failed, samples)) => {
                view.push(CollectorView {
                    collector: item,
                    enabled,
                    failed,
                    samples,
                });
                if !enabled {
                    missing.push(collector_id.clone());
                }
            }
            None => missing.push(collector_id.clone()),
        }
    }
    Ok(RenderResult {
        html: render::render(dashboard, &view, now).html,
        collectors: dashboard.collectors.clone(),
        missing,
    })
}

pub fn save_local(collectors: &Collectors, dashboard: Dashboard, pro: bool) -> Result<()> {
    if !pro {
        return Err(Error::Collector("local dashboards require Pro".into()));
    }
    validate::validate(&dashboard)?;
    if !dashboard.id.starts_with("local.") {
        return Err(Error::Collector("local dashboard id required".into()));
    }
    let json = serde_json::to_string(&dashboard)?;
    collectors.dashboard_save_local(&dashboard.id, &json)
}

pub fn delete_local(collectors: &Collectors, id: &str) -> Result<()> {
    collectors.dashboard_delete_local(id)
}

pub fn duplicate(collectors: &Collectors, id: &str, pro: bool) -> Result<Dashboard> {
    if !pro {
        return Err(Error::Collector("local dashboards require Pro".into()));
    }
    let mut dashboard =
        find(collectors, id)?.ok_or_else(|| Error::Collector("no such dashboard".into()))?;
    let slug = dashboard
        .id
        .rsplit('.')
        .next()
        .unwrap_or("dashboard")
        .to_owned();
    dashboard.id = format!("local.{slug}");
    dashboard.name = format!("{} copy", dashboard.name);
    if collectors.dashboard_local(&dashboard.id)?.is_some() {
        let mut suffix = 2;
        loop {
            let candidate = format!("local.{slug}-{suffix}");
            if collectors.dashboard_local(&candidate)?.is_none() {
                dashboard.id = candidate;
                break;
            }
            suffix += 1;
        }
    }
    save_local(collectors, dashboard.clone(), true)?;
    Ok(dashboard)
}

fn find(collectors: &Collectors, id: &str) -> Result<Option<Dashboard>> {
    if let Some(item) = bundled::find(id) {
        return Ok(Some(item.dashboard.clone()));
    }
    collectors.dashboard_local(id)
}
