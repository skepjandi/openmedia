//! Evaluating a collector's dashboard against its store: every panel becomes a typed result the
//! shell draws natively. A collector can never put markup on screen; text that came from a site is
//! text. A panel that fails shows its own message and leaves the page standing.

use std::collections::BTreeMap;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use super::fmt::{self, Tone};
use super::query::{self, Sql};
use super::schema::{
    Agg, Collector, ColumnDef, ColumnKind, Display, EventKind, FieldDef, FieldType, Panel,
    PanelType, Rank, Scale, SortDir, Window,
};
use super::store::{State, Store};
use super::value::Value;
use crate::error::{Error, Result};

const SPARK_POINTS: usize = 30;
const TREND_POINTS: u32 = 12;
const DEFAULT_PAGE_SIZE: u32 = 25;

pub struct Ctx<'a> {
    pub store: &'a Store,
    pub collector: &'a Collector,
    pub state: &'a State,
    pub now: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageRef {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardPage {
    pub collector_id: String,
    pub page: PageRef,
    pub pages: Vec<PageRef>,
    pub generated_at: i64,
    pub stale: bool,
    pub panels: Vec<PanelOut>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelOut {
    pub id: String,
    pub span: u8,
    pub hint: Option<String>,
    pub result: PanelResult,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Delta {
    pub text: String,
    pub tone: Tone,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Series {
    pub label: String,
    pub points: Vec<(i64, f64)>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BarRow {
    pub label: String,
    pub value: f64,
    pub text: String,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bin {
    pub from: f64,
    pub to: f64,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub field: Option<String>,
    pub label: String,
    pub kind: &'static str,
    pub align: &'static str,
    pub sortable: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum Cell {
    Null,
    Text(String),
    Num(f64),
    Series(Vec<f64>),
    Change {
        abs: String,
        pct: Option<String>,
        tone: Tone,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableRow {
    pub key: String,
    pub cells: Vec<Cell>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FacetOption {
    pub value: String,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Facet {
    pub field: String,
    pub label: String,
    pub options: Vec<FacetOption>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RankRow {
    pub key: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub image: Option<String>,
    pub value: String,
    pub from: Option<String>,
    pub delta_text: Option<String>,
    pub tone: Tone,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventRow {
    pub key: String,
    pub title: String,
    pub kind: &'static str,
    pub field: Option<String>,
    pub old: Option<String>,
    pub new: Option<String>,
    /// `old` and `new` are RFC 3339 moments, for the shell to show in the reader's format.
    pub date: bool,
    pub delta_text: Option<String>,
    pub tone: Tone,
    pub at: i64,
    pub image: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunOut {
    pub at: i64,
    pub duration_ms: i64,
    pub status: String,
    pub requests: u32,
    pub records: u32,
    pub new: u32,
    pub changed: u32,
    pub gone: u32,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InfoRow {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PanelResult {
    Stat {
        title: String,
        value: Option<String>,
        label: Option<String>,
        delta: Option<Delta>,
        spark: Vec<f64>,
    },
    Chart {
        title: String,
        kind: &'static str,
        unit: Option<String>,
        format: &'static str,
        series: Vec<Series>,
    },
    Bars {
        title: String,
        unit: Option<String>,
        format: &'static str,
        rows: Vec<BarRow>,
    },
    Histogram {
        title: String,
        unit: Option<String>,
        format: &'static str,
        bins: Vec<Bin>,
    },
    Table {
        title: String,
        columns: Vec<Column>,
        rows: Vec<TableRow>,
        total: u32,
        offset: u32,
        page_size: u32,
        facets: Vec<Facet>,
        searchable: bool,
        sort: SortOut,
    },
    Ranking {
        title: String,
        rows: Vec<RankRow>,
    },
    Events {
        title: String,
        rows: Vec<EventRow>,
    },
    Runs {
        title: String,
        rows: Vec<RunOut>,
    },
    Info {
        title: String,
        rows: Vec<InfoRow>,
    },
    Text {
        title: String,
        body: String,
    },
    Error {
        title: String,
        message: String,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct SortOut {
    pub field: String,
    pub dir: SortDir,
}

/// What the shell may change about a table: its search text, sort, facet choices and page.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableCtx {
    pub search: Option<String>,
    pub sort: Option<super::schema::Sort>,
    #[serde(default)]
    pub facets: BTreeMap<String, String>,
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    pub label: String,
    pub value: String,
    /// `value` is an RFC 3339 moment, for the shell to show in the reader's format.
    pub date: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSeries {
    pub field: String,
    pub label: String,
    pub unit: Option<String>,
    pub format: &'static str,
    pub points: Vec<(i64, f64)>,
    pub first: String,
    pub latest: String,
    pub min: String,
    pub max: String,
    pub changes: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemDetail {
    pub collector_id: String,
    pub key: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub image: Option<String>,
    pub link: Option<String>,
    pub watched: bool,
    pub first_seen: i64,
    pub last_seen: i64,
    pub gone: bool,
    pub facts: Vec<Fact>,
    pub series: Vec<ItemSeries>,
    pub events: Vec<EventRow>,
}

pub fn format_name(display: Option<Display>) -> &'static str {
    match display.unwrap_or(Display::Plain) {
        Display::Plain => "plain",
        Display::Money => "money",
        Display::Percent => "percent",
        Display::Compact => "compact",
    }
}

/// How an item looks in lists: its title, a subtitle, a picture and a link.
pub struct ItemView<'a> {
    pub collector: &'a Collector,
}

impl ItemView<'_> {
    fn text_of(latest: &Json, name: &str) -> Option<String> {
        latest
            .get(name)
            .and_then(Value::from_json)
            .map(|value| value.text())
            .filter(|text| !text.is_empty())
    }

    pub fn title(&self, latest: &Json, key: &str) -> String {
        Self::text_of(latest, self.collector.title_field()).unwrap_or_else(|| key.to_owned())
    }

    pub fn subtitle(&self, latest: &Json) -> Option<String> {
        self.collector
            .record
            .fields
            .iter()
            .filter(|field| {
                field.kind == FieldType::Text
                    && !field.sensitive
                    && field.name != self.collector.record.key
                    && field.name != self.collector.title_field()
            })
            .find_map(|field| Self::text_of(latest, &field.name))
    }

    /// The number an item is best known by: its first tracked number field (a price, a magnitude).
    pub fn headline(&self, latest: &Json) -> Option<String> {
        let field = self
            .collector
            .record
            .fields
            .iter()
            .find(|field| field.kind == FieldType::Number && field.track && !field.sensitive)?;
        let value = latest.get(&field.name).and_then(Value::from_json)?;
        Some(show_value(field, &value))
    }

    pub fn image(&self, latest: &Json) -> Option<String> {
        self.first_of(latest, FieldType::Image)
    }

    pub fn link(&self, latest: &Json) -> Option<String> {
        self.first_of(latest, FieldType::Url)
    }

    fn first_of(&self, latest: &Json, kind: FieldType) -> Option<String> {
        self.collector
            .record
            .fields
            .iter()
            .filter(|field| field.kind == kind && !field.sensitive)
            .find_map(|field| Self::text_of(latest, &field.name))
    }
}

pub fn show_value(field: &FieldDef, value: &Value) -> String {
    match value {
        Value::Num(number) if field.kind == FieldType::Date => fmt::date(*number),
        Value::Num(number) => fmt::number(*number, field.format, field.unit.as_deref()),
        Value::Bool(flag) => if *flag { "Yes" } else { "No" }.to_owned(),
        Value::Text(text) => text.clone(),
    }
}

fn unix_since(range: Option<i64>, now: i64) -> Option<i64> {
    range.map(|seconds| now - seconds)
}

/// A collector is stale when its last successful run is older than three intervals.
pub fn is_stale(collector: &Collector, state: &State, now: i64) -> bool {
    let interval = i64::from(
        state
            .interval_minutes
            .unwrap_or(collector.schedule.every_minutes),
    ) * 60;
    state.last_run.is_none_or(|last| now - last > interval * 3)
}

/// The number the collector's first metric stat panel shows, with its sparkline, for list cards.
pub fn headline(ctx: &Ctx<'_>) -> Result<(Option<super::Headline>, Vec<f64>)> {
    let panel = ctx
        .collector
        .dashboard
        .pages
        .iter()
        .flat_map(|page| &page.panels)
        .find(|panel| panel.panel == PanelType::Stat && panel.metric.is_some());
    let Some(panel) = panel else {
        return Ok((None, Vec::new()));
    };
    let connection = ctx.store.conn();
    let result = stat(ctx, &connection, panel, panel.title.clone())?;
    Ok(match result {
        PanelResult::Stat {
            value: Some(value),
            label,
            delta,
            spark,
            ..
        } => (
            Some(super::Headline {
                label: label.unwrap_or_else(|| panel.title.clone()),
                value,
                delta,
            }),
            spark,
        ),
        _ => (None, Vec::new()),
    })
}

pub fn page(ctx: &Ctx<'_>, page_id: Option<&str>) -> Result<DashboardPage> {
    let pages = &ctx.collector.dashboard.pages;
    let selected = match page_id {
        Some(id) => pages
            .iter()
            .find(|page| page.id == id)
            .ok_or_else(|| Error::Collector("no such dashboard page".into()))?,
        None => pages
            .first()
            .ok_or_else(|| Error::Collector("the dashboard has no pages".into()))?,
    };
    let connection = ctx.store.conn();
    let panels = selected
        .panels
        .iter()
        .map(|panel| render_panel(ctx, &connection, panel, &TableCtx::default()))
        .collect();
    Ok(DashboardPage {
        collector_id: ctx.collector.id.clone(),
        page: PageRef {
            id: selected.id.clone(),
            title: selected.title.clone(),
        },
        pages: pages
            .iter()
            .map(|page| PageRef {
                id: page.id.clone(),
                title: page.title.clone(),
            })
            .collect(),
        generated_at: ctx.now,
        stale: is_stale(ctx.collector, ctx.state, ctx.now),
        panels,
    })
}

pub fn panel(ctx: &Ctx<'_>, panel_id: &str, table: &TableCtx) -> Result<PanelOut> {
    let found = ctx
        .collector
        .dashboard
        .pages
        .iter()
        .flat_map(|page| &page.panels)
        .find(|panel| panel.id == panel_id)
        .ok_or_else(|| Error::Collector("no such panel".into()))?;
    let connection = ctx.store.conn();
    Ok(render_panel(ctx, &connection, found, table))
}

fn render_panel(
    ctx: &Ctx<'_>,
    connection: &Connection,
    panel: &Panel,
    table: &TableCtx,
) -> PanelOut {
    let result = evaluate(ctx, connection, panel, table).unwrap_or_else(|error| {
        let message = error.to_string();
        PanelResult::Error {
            title: panel.title.clone(),
            message,
        }
    });
    PanelOut {
        id: panel.id.clone(),
        span: panel.span.unwrap_or(12),
        hint: panel.hint.clone(),
        result,
    }
}

fn evaluate(
    ctx: &Ctx<'_>,
    connection: &Connection,
    panel: &Panel,
    table: &TableCtx,
) -> Result<PanelResult> {
    let title = panel.title.clone();
    match panel.panel {
        PanelType::Stat => stat(ctx, connection, panel, title),
        PanelType::Chart => chart(ctx, connection, panel, title),
        PanelType::Bars => bars(ctx, connection, panel, title),
        PanelType::Histogram => histogram(ctx, connection, panel, title),
        PanelType::Table => self::table(ctx, connection, panel, table, title),
        PanelType::Ranking => ranking_panel(ctx, connection, panel, title),
        PanelType::Events => events_panel(ctx, connection, panel, title),
        PanelType::Runs => runs_panel(ctx, connection, panel, title),
        PanelType::Info => info_panel(ctx, connection, title),
        PanelType::Text => Ok(PanelResult::Text {
            title,
            body: panel.body.clone().unwrap_or_default(),
        }),
    }
}

fn series_delta(
    values: &[f64],
    display: Option<Display>,
    unit: Option<&str>,
    good_when: Option<super::schema::Direction>,
) -> Option<Delta> {
    let [.., previous, current] = values else {
        return None;
    };
    let delta = current - previous;
    if delta.abs() < 1e-9 {
        return None;
    }
    let text = if display == Some(Display::Percent) || *previous == 0.0 {
        fmt::signed(delta, display, unit)
    } else {
        format!(
            "{} ({})",
            fmt::signed(delta, display, unit),
            fmt::signed_percent(delta * 100.0 / previous.abs())
        )
    };
    Some(Delta {
        text,
        tone: fmt::tone(delta, good_when),
    })
}

fn stat(
    ctx: &Ctx<'_>,
    connection: &Connection,
    panel: &Panel,
    title: String,
) -> Result<PanelResult> {
    if let Some(id) = &panel.metric {
        let metric = ctx.collector.metric(id);
        let series = query::metric_series(connection, &ctx.collector.id, id, None)?;
        let values: Vec<f64> = series
            .first()
            .map(|(_, points)| points.iter().map(|(_, value)| *value).collect())
            .unwrap_or_default();
        let display = panel
            .format
            .or_else(|| metric.and_then(|metric| metric.format));
        let unit = metric.and_then(|metric| metric.unit.as_deref());
        let good_when = panel
            .good_when
            .or_else(|| metric.and_then(|metric| metric.good_when));
        return Ok(PanelResult::Stat {
            title,
            value: values
                .last()
                .map(|value| fmt::number(*value, display, unit)),
            label: metric.map(|metric| metric.label.clone()),
            delta: if panel.compare.unwrap_or(true) {
                series_delta(&values, display, unit, good_when)
            } else {
                None
            },
            spark: values
                .iter()
                .rev()
                .take(SPARK_POINTS)
                .rev()
                .copied()
                .collect(),
        });
    }
    let agg = panel.agg.unwrap_or(Agg::Count);
    let field = panel.field.as_deref();
    let rows = query::aggregate(
        connection,
        ctx.collector,
        agg,
        field,
        None,
        &panel.conditions,
        None,
    )?;
    let def = field.and_then(|name| ctx.collector.field(name));
    Ok(PanelResult::Stat {
        title,
        value: rows.first().map(|(_, value)| {
            fmt::number(
                *value,
                panel.format.or_else(|| def.and_then(|def| def.format)),
                def.and_then(|def| def.unit.as_deref()),
            )
        }),
        label: None,
        delta: None,
        spark: Vec::new(),
    })
}

fn chart(
    ctx: &Ctx<'_>,
    connection: &Connection,
    panel: &Panel,
    title: String,
) -> Result<PanelResult> {
    let since = unix_since(
        panel
            .range
            .map_or(Some(30 * 86_400), |range| range.seconds()),
        ctx.now,
    );
    let group_limit = panel.group_limit.unwrap_or(6) as usize;
    let mut series = Vec::new();
    let mut first_metric = None;
    for id in &panel.metrics {
        let metric = ctx.collector.metric(id);
        first_metric = first_metric.or(metric);
        let mut groups = query::metric_series(connection, &ctx.collector.id, id, since)?;
        groups.sort_by(|left, right| {
            let last = |points: &[(i64, f64)]| points.last().map_or(0.0, |point| point.1);
            last(&right.1).total_cmp(&last(&left.1))
        });
        groups.truncate(group_limit);
        let label = metric.map_or_else(
            || builtin_label(id).to_owned(),
            |metric| metric.label.clone(),
        );
        for (group, points) in groups {
            series.push(Series {
                label: if group.is_empty() {
                    label.clone()
                } else {
                    format!("{label} · {group}")
                },
                points,
            });
        }
    }
    Ok(PanelResult::Chart {
        title,
        kind: match panel.kind.unwrap_or(super::schema::ChartKind::Line) {
            super::schema::ChartKind::Line => "line",
            super::schema::ChartKind::Area => "area",
            super::schema::ChartKind::Bar => "bar",
        },
        unit: first_metric.and_then(|metric| metric.unit.clone()),
        format: format_name(first_metric.and_then(|metric| metric.format)),
        series,
    })
}

fn builtin_label(id: &str) -> &'static str {
    match id {
        "_items" => "Items",
        "_new" => "New items",
        "_changed" => "Changes",
        "_gone" => "Gone items",
        "_requests" => "Requests",
        "_durationMs" => "Run time (ms)",
        _ => "Value",
    }
}

fn bars(
    ctx: &Ctx<'_>,
    connection: &Connection,
    panel: &Panel,
    title: String,
) -> Result<PanelResult> {
    let agg = panel.agg.unwrap_or(Agg::Count);
    let group = panel.group_by.as_deref();
    let limit = panel.limit.unwrap_or(12);
    let field = panel.field.as_deref();
    let mut rows = query::aggregate(
        connection,
        ctx.collector,
        agg,
        field,
        group,
        &panel.conditions,
        Some(500),
    )?;
    let counts: BTreeMap<String, f64> = query::aggregate(
        connection,
        ctx.collector,
        Agg::Count,
        None,
        group,
        &panel.conditions,
        Some(500),
    )?
    .into_iter()
    .collect();
    let (ascending, by_label) = (
        panel.dir == Some(SortDir::Asc),
        panel.order == Some(super::schema::Order::Label),
    );
    rows.sort_by(|left, right| {
        let order = if by_label {
            left.0.to_lowercase().cmp(&right.0.to_lowercase())
        } else {
            right.1.total_cmp(&left.1)
        };
        if ascending { order.reverse() } else { order }
    });
    rows.truncate(limit as usize);
    let def = field.and_then(|name| ctx.collector.field(name));
    let display = panel.format.or_else(|| def.and_then(|def| def.format));
    let unit = def.and_then(|def| def.unit.clone());
    Ok(PanelResult::Bars {
        title,
        unit: unit.clone(),
        format: format_name(display),
        rows: rows
            .into_iter()
            .map(|(label, value)| BarRow {
                count: counts.get(&label).map_or(0, |count| *count as u32),
                text: fmt::number(value, display, unit.as_deref()),
                label,
                value,
            })
            .collect(),
    })
}

fn histogram(
    ctx: &Ctx<'_>,
    connection: &Connection,
    panel: &Panel,
    title: String,
) -> Result<PanelResult> {
    let field = panel.field.as_deref().unwrap_or_default();
    let log = panel.scale == Some(Scale::Log);
    let mut select = Sql::new("SELECT CAST(");
    query::field_expr("i", field, &mut select);
    select
        .push(" AS REAL) FROM items i WHERE i.collector =")
        .bind(ctx.collector.id.clone());
    select.push(" AND i.gone = 0 AND ");
    query::field_expr("i", field, &mut select);
    select.push(" IS NOT NULL");
    if log {
        select.push(" AND ");
        query::field_expr("i", field, &mut select);
        select.push(" > 0");
    }
    select.append(query::conditions(ctx.collector, &panel.conditions, "i"));
    let values: Vec<f64> = select.rows(connection, |row| row.get(0))?;
    let def = ctx.collector.field(field);
    Ok(PanelResult::Histogram {
        title,
        unit: def.and_then(|def| def.unit.clone()),
        format: format_name(def.and_then(|def| def.format)),
        bins: bin(&values, panel.bins.unwrap_or(10) as usize, log),
    })
}

/// Equal-width bins over the values, or over their logarithms (the edges are shown as values).
fn bin(values: &[f64], bins: usize, log: bool) -> Vec<Bin> {
    if values.is_empty() {
        return Vec::new();
    }
    let place = |value: f64| if log { value.ln() } else { value };
    let back = |edge: f64| if log { edge.exp() } else { edge };
    let (minimum, maximum) = values
        .iter()
        .fold((f64::MAX, f64::MIN), |(low, high), value| {
            (low.min(place(*value)), high.max(place(*value)))
        });
    let width = ((maximum - minimum) / bins as f64).max(f64::EPSILON);
    let mut counts = vec![0_u32; bins];
    for value in values {
        let index = (((place(*value) - minimum) / width) as usize).min(bins - 1);
        counts[index] += 1;
    }
    counts
        .into_iter()
        .enumerate()
        .map(|(index, count)| Bin {
            from: back(minimum + width * index as f64),
            to: back(minimum + width * (index + 1) as f64),
            count,
        })
        .collect()
}

fn column_for(collector: &Collector, def: &ColumnDef) -> Column {
    let field = def.field.as_deref().and_then(|name| collector.field(name));
    let numeric_kind = |field: Option<&FieldDef>| match field.and_then(|field| field.format) {
        Some(Display::Money) => "money",
        Some(Display::Percent) => "percent",
        _ => "number",
    };
    let (kind, sortable) = match (def.kind, field) {
        (Some(ColumnKind::Trend), _) => ("trend", false),
        (Some(ColumnKind::Change), _) => ("change", false),
        (Some(ColumnKind::Min | ColumnKind::Max), field) => (numeric_kind(field), false),
        (Some(ColumnKind::Changes), _) => ("number", false),
        (Some(ColumnKind::FirstSeen | ColumnKind::LastSeen), _) => ("date", true),
        (None, Some(field)) => (
            match field.kind {
                FieldType::Text => "text",
                FieldType::Number => numeric_kind(Some(field)),
                FieldType::Bool => "badge",
                FieldType::Url => "link",
                FieldType::Image => "image",
                FieldType::Date => "date",
            },
            !matches!(field.kind, FieldType::Image),
        ),
        (None, None) => ("text", false),
    };
    let label = def
        .label
        .clone()
        .unwrap_or_else(|| match (def.kind, field) {
            (Some(ColumnKind::FirstSeen), _) => "First seen".to_owned(),
            (Some(ColumnKind::LastSeen), _) => "Last seen".to_owned(),
            (Some(ColumnKind::Trend), Some(field)) => format!("{} trend", field.label()),
            (Some(ColumnKind::Change), Some(field)) => format!("{} change", field.label()),
            (Some(ColumnKind::Min), Some(field)) => {
                format!("Lowest {}", field.label().to_lowercase())
            }
            (Some(ColumnKind::Max), Some(field)) => {
                format!("Highest {}", field.label().to_lowercase())
            }
            (Some(ColumnKind::Changes), Some(field)) => format!("{} changes", field.label()),
            (None, Some(field)) => field.label().to_owned(),
            _ => String::new(),
        });
    Column {
        field: def.field.clone().filter(|_| def.kind.is_none()),
        label,
        kind,
        align: if matches!(kind, "text" | "link" | "image" | "badge") {
            "start"
        } else {
            "end"
        },
        sortable,
    }
}

fn table(
    ctx: &Ctx<'_>,
    connection: &Connection,
    panel: &Panel,
    table: &TableCtx,
    title: String,
) -> Result<PanelResult> {
    let collector = ctx.collector;
    let defs: Vec<ColumnDef> = panel
        .columns
        .iter()
        .map(super::schema::ColumnSpec::def)
        .collect();
    let columns: Vec<Column> = defs.iter().map(|def| column_for(collector, def)).collect();
    let sort = table
        .sort
        .clone()
        .filter(|sort| {
            matches!(sort.field.as_str(), "firstSeen" | "lastSeen")
                || collector.field(&sort.field).is_some()
        })
        .or_else(|| panel.sort.clone())
        .unwrap_or_else(|| super::schema::Sort {
            field: collector.title_field().to_owned(),
            dir: SortDir::Asc,
        });
    let searchable = panel.search.unwrap_or(true);
    let base = table_filter(ctx, panel, table, searchable, None);
    let mut count = Sql::new("SELECT COUNT(*) FROM items i WHERE i.collector =");
    count.bind(collector.id.clone()).push(" AND i.gone = 0");
    count.append(base);
    let total: u32 = count.scalar(connection)?;
    let size = panel.page_size.unwrap_or(DEFAULT_PAGE_SIZE);
    let offset = table
        .offset
        .unwrap_or(0)
        .min(total.saturating_sub(1) / size * size);
    let mut select = Sql::new(
        "SELECT i.key, i.latest, i.first_seen, i.last_seen FROM items i WHERE i.collector =",
    );
    select.bind(collector.id.clone()).push(" AND i.gone = 0");
    select.append(table_filter(ctx, panel, table, searchable, None));
    let sort_is_text = collector
        .field(&sort.field)
        .is_some_and(|field| field.kind == FieldType::Text);
    query::order_by(&mut select, &sort.field, sort.dir, sort_is_text);
    select
        .push(" LIMIT")
        .bind(i64::from(size))
        .push(" OFFSET")
        .bind(i64::from(offset));
    let items = select.rows(connection, |row| {
        Ok((
            row.get::<_, String>(0)?,
            serde_json::from_str::<Json>(&row.get::<_, String>(1)?).unwrap_or(Json::Null),
            row.get::<_, i64>(2)?,
            row.get::<_, i64>(3)?,
        ))
    })?;
    let rows = items
        .iter()
        .map(|(key, latest, first, last)| TableRow {
            key: key.clone(),
            cells: defs
                .iter()
                .map(|def| cell(ctx, connection, def, key, latest, *first, *last))
                .collect(),
        })
        .collect();
    let facets = panel
        .facets
        .iter()
        .filter_map(|name| facet(ctx, connection, panel, table, searchable, name).ok())
        .collect();
    Ok(PanelResult::Table {
        title,
        columns,
        rows,
        total,
        offset,
        page_size: size,
        facets,
        searchable,
        sort: SortOut {
            field: sort.field,
            dir: sort.dir,
        },
    })
}

/// The panel's own conditions, the search words and the chosen facets, as ` AND ...` clauses.
fn table_filter(
    ctx: &Ctx<'_>,
    panel: &Panel,
    table: &TableCtx,
    searchable: bool,
    skip_facet: Option<&str>,
) -> Sql {
    let collector = ctx.collector;
    let mut out = query::conditions(collector, &panel.conditions, "i");
    if searchable && let Some(search) = table.search.as_deref() {
        let fields: Vec<&str> = collector
            .record
            .fields
            .iter()
            .filter(|field| field.kind == FieldType::Text && !field.sensitive)
            .map(|field| field.name.as_str())
            .take(6)
            .collect();
        for word in search.split_whitespace().take(5) {
            if fields.is_empty() {
                break;
            }
            out.push(" AND (");
            for (index, field) in fields.iter().enumerate() {
                if index > 0 {
                    out.push(" OR ");
                }
                out.push("lower(");
                query::field_expr("i", field, &mut out);
                out.push(") LIKE").bind(format!(
                    "%{}%",
                    word.to_lowercase()
                        .replace('\\', "\\\\")
                        .replace('%', "\\%")
                        .replace('_', "\\_")
                ));
                out.push(" ESCAPE '\\'");
            }
            out.push(")");
        }
    }
    for (field, value) in &table.facets {
        if skip_facet == Some(field.as_str()) || !panel.facets.contains(field) {
            continue;
        }
        out.push(" AND ");
        query::field_expr("i", field, &mut out);
        out.push(" =").bind(value.clone());
    }
    out
}

fn facet(
    ctx: &Ctx<'_>,
    connection: &Connection,
    panel: &Panel,
    table: &TableCtx,
    searchable: bool,
    name: &str,
) -> Result<Facet> {
    let mut select = Sql::new("SELECT ");
    query::field_expr("i", name, &mut select);
    select
        .push(" AS v, COUNT(*) FROM items i WHERE i.collector =")
        .bind(ctx.collector.id.clone());
    select.push(" AND i.gone = 0");
    select.append(table_filter(ctx, panel, table, searchable, Some(name)));
    select.push(" AND ");
    query::field_expr("i", name, &mut select);
    select.push(" IS NOT NULL GROUP BY v ORDER BY 2 DESC, v LIMIT 30");
    let options = select.rows(connection, |row| {
        Ok(FacetOption {
            value: row.get::<_, String>(0)?,
            count: row.get(1)?,
        })
    })?;
    Ok(Facet {
        field: name.to_owned(),
        label: ctx
            .collector
            .field(name)
            .map_or_else(|| name.to_owned(), |field| field.label().to_owned()),
        options,
    })
}

fn history(
    connection: &Connection,
    collector_id: &str,
    key: &str,
    field: &str,
    newest: u32,
) -> Vec<f64> {
    let mut select = Sql::new("SELECT num FROM obs WHERE num IS NOT NULL AND collector =");
    select
        .bind(collector_id.to_owned())
        .push(" AND key =")
        .bind(key.to_owned());
    select.push(" AND field =").bind(field.to_owned());
    select
        .push(" ORDER BY at DESC, rowid DESC LIMIT")
        .bind(i64::from(newest));
    let mut values: Vec<f64> = select
        .rows(connection, |row| row.get(0))
        .unwrap_or_default();
    values.reverse();
    values
}

fn cell(
    ctx: &Ctx<'_>,
    connection: &Connection,
    def: &ColumnDef,
    key: &str,
    latest: &Json,
    first: i64,
    last: i64,
) -> Cell {
    let collector = ctx.collector;
    let field = def.field.as_deref().and_then(|name| collector.field(name));
    match (def.kind, field) {
        (Some(ColumnKind::FirstSeen), _) => Cell::Num(first as f64),
        (Some(ColumnKind::LastSeen), _) => Cell::Num(last as f64),
        (Some(ColumnKind::Trend), Some(field)) => Cell::Series(history(
            connection,
            &collector.id,
            key,
            &field.name,
            TREND_POINTS,
        )),
        (Some(ColumnKind::Change), Some(field)) => {
            let values = history(connection, &collector.id, key, &field.name, 2);
            match values.as_slice() {
                [previous, current] => {
                    let delta = current - previous;
                    Cell::Change {
                        abs: fmt::signed(delta, field.format, field.unit.as_deref()),
                        pct: (*previous != 0.0)
                            .then(|| fmt::signed_percent(delta * 100.0 / previous)),
                        tone: fmt::tone(delta, field.good_when),
                    }
                }
                _ => Cell::Null,
            }
        }
        (Some(kind @ (ColumnKind::Min | ColumnKind::Max | ColumnKind::Changes)), Some(field)) => {
            let values = history(connection, &collector.id, key, &field.name, 100_000);
            match (
                kind,
                values.iter().copied().reduce(f64::min),
                values.iter().copied().reduce(f64::max),
            ) {
                (ColumnKind::Min, Some(minimum), _) => {
                    Cell::Text(fmt::number(minimum, field.format, field.unit.as_deref()))
                }
                (ColumnKind::Max, _, Some(maximum)) => {
                    Cell::Text(fmt::number(maximum, field.format, field.unit.as_deref()))
                }
                (ColumnKind::Changes, ..) => Cell::Num(values.len().saturating_sub(1) as f64),
                _ => Cell::Null,
            }
        }
        (None, Some(field)) => {
            latest
                .get(&field.name)
                .and_then(Value::from_json)
                .map_or(Cell::Null, |value| match value {
                    // A date column's cell is Unix seconds, like `firstSeen`.
                    Value::Num(millis) if field.kind == FieldType::Date => {
                        Cell::Num(millis / 1000.0)
                    }
                    value => Cell::Text(show_value(field, &value)),
                })
        }
        _ => Cell::Null,
    }
}

pub fn movement_row(
    ctx: &Ctx<'_>,
    panel_field: &str,
    rank: Rank,
    movement: &query::Movement,
) -> RankRow {
    let view = ItemView {
        collector: ctx.collector,
    };
    let field = ctx.collector.field(panel_field);
    let (display, unit, good_when) = field.map_or((None, None, None), |field| {
        (field.format, field.unit.as_deref(), field.good_when)
    });
    let delta_text = match rank {
        Rank::DropPct | Rank::RisePct | Rank::AtLow | Rank::AtHigh => {
            movement.percent.map(fmt::signed_percent)
        }
        Rank::DropAbs | Rank::RiseAbs => Some(fmt::signed(movement.delta, display, unit)),
        Rank::MostChanges => Some(format!("{} changes", movement.delta as u32)),
        Rank::Highest | Rank::Lowest => None,
    };
    let steady = matches!(rank, Rank::MostChanges | Rank::Highest | Rank::Lowest);
    RankRow {
        key: movement.key.clone(),
        title: view.title(&movement.latest, &movement.key),
        subtitle: view.subtitle(&movement.latest),
        image: view.image(&movement.latest),
        value: fmt::number(movement.current, display, unit),
        from: (!steady).then(|| fmt::number(movement.from, display, unit)),
        delta_text,
        tone: if steady {
            Tone::Neutral
        } else {
            fmt::tone(movement.delta, good_when)
        },
    }
}

fn ranking_panel(
    ctx: &Ctx<'_>,
    connection: &Connection,
    panel: &Panel,
    title: String,
) -> Result<PanelResult> {
    let field = panel.field.as_deref().unwrap_or_default();
    let rank = panel.rank.unwrap_or(Rank::DropPct);
    let window = panel.window.unwrap_or(Window::Week);
    let movements = query::ranking(
        connection,
        ctx.collector,
        field,
        rank,
        window.seconds(),
        ctx.now,
        &panel.conditions,
        panel.limit.unwrap_or(10),
    )?;
    Ok(PanelResult::Ranking {
        title,
        rows: movements
            .iter()
            .map(|movement| movement_row(ctx, field, rank, movement))
            .collect(),
    })
}

pub fn event_row(ctx: &Ctx<'_>, event: &query::EventRecord) -> EventRow {
    let view = ItemView {
        collector: ctx.collector,
    };
    let field = event
        .field
        .as_deref()
        .and_then(|name| ctx.collector.field(name));
    let show = |value: &Option<Value>| match (value, field) {
        (Some(value), Some(field)) => Some(show_value(field, value)),
        (Some(value), None) => Some(value.text()),
        _ => None,
    };
    let date = field.is_some_and(|field| field.kind == FieldType::Date);
    let (delta_text, tone) = match (event.kind, &event.old, &event.new) {
        (EventKind::Changed, Some(Value::Num(old)), Some(Value::Num(new))) if !date => {
            let delta = new - old;
            (
                Some(if *old == 0.0 {
                    fmt::signed(delta, None, None)
                } else {
                    fmt::signed_percent(delta * 100.0 / old)
                }),
                fmt::tone(delta, field.and_then(|field| field.good_when)),
            )
        }
        _ => (None, Tone::Neutral),
    };
    EventRow {
        key: event.key.clone(),
        title: view.title(&event.latest, &event.key),
        kind: query::kind_text(event.kind),
        field: event.field.clone(),
        old: show(&event.old),
        new: show(&event.new),
        date,
        delta_text,
        tone,
        at: event.at,
        image: view.image(&event.latest),
    }
}

fn events_panel(
    ctx: &Ctx<'_>,
    connection: &Connection,
    panel: &Panel,
    title: String,
) -> Result<PanelResult> {
    let window = panel.window.unwrap_or(Window::Week);
    let rising = panel
        .direction
        .map(|direction| direction == super::schema::Direction::Up);
    let events = query::events(
        connection,
        ctx.collector,
        &panel.kinds,
        panel.field.as_deref(),
        rising,
        ctx.now - window.seconds(),
        &panel.conditions,
        None,
        panel.limit.unwrap_or(20),
    )?;
    Ok(PanelResult::Events {
        title,
        rows: events.iter().map(|event| event_row(ctx, event)).collect(),
    })
}

fn runs_panel(
    ctx: &Ctx<'_>,
    connection: &Connection,
    panel: &Panel,
    title: String,
) -> Result<PanelResult> {
    let rows = super::store::runs_on(connection, &ctx.collector.id, panel.limit.unwrap_or(10))?
        .into_iter()
        .map(|run| RunOut {
            at: run.finished,
            duration_ms: (run.finished - run.started) * 1000,
            status: run.status,
            requests: run.requests,
            records: run.records,
            new: run.new,
            changed: run.changed,
            gone: run.gone,
            error: run.error,
        })
        .collect();
    Ok(PanelResult::Runs { title, rows })
}

fn info_panel(ctx: &Ctx<'_>, connection: &Connection, title: String) -> Result<PanelResult> {
    let collector = ctx.collector;
    let interval = ctx
        .state
        .interval_minutes
        .unwrap_or(collector.schedule.every_minutes);
    let mut rows = vec![
        InfoRow {
            label: "Reads".into(),
            value: collector.source.hosts.join(", "),
        },
        InfoRow {
            label: "Every".into(),
            value: interval_text(interval),
        },
        InfoRow {
            label: "Items".into(),
            value: fmt::plain(f64::from(super::store::item_count_on(
                connection,
                &collector.id,
            )?)),
        },
        InfoRow {
            label: "Runs".into(),
            value: fmt::plain(f64::from(super::store::run_count_on(
                connection,
                &collector.id,
            )?)),
        },
    ];
    if let Some(last) = ctx.state.last_run {
        rows.push(InfoRow {
            label: "Last run".into(),
            value: fmt::utc(last),
        });
    }
    if ctx.state.enabled && !ctx.state.paused {
        rows.push(InfoRow {
            label: "Next run".into(),
            value: fmt::utc(ctx.state.next_due.max(ctx.now)),
        });
    }
    Ok(PanelResult::Info { title, rows })
}

pub fn interval_text(minutes: u32) -> String {
    match minutes {
        minutes if minutes % 1_440 == 0 => format!("{} d", minutes / 1_440),
        minutes if minutes % 60 == 0 => format!("{} h", minutes / 60),
        minutes => format!("{minutes} min"),
    }
}

pub fn item_detail(ctx: &Ctx<'_>, key: &str) -> Result<ItemDetail> {
    let collector = ctx.collector;
    let connection = ctx.store.conn();
    let mut select = Sql::new(
        "SELECT i.latest, i.first_seen, i.last_seen, i.gone, EXISTS(SELECT 1 FROM watch w WHERE w.collector = i.collector AND w.key = i.key) FROM items i WHERE i.collector =",
    );
    select
        .bind(collector.id.clone())
        .push(" AND i.key =")
        .bind(key.to_owned());
    let found = select
        .rows(&connection, |row| {
            Ok((
                serde_json::from_str::<Json>(&row.get::<_, String>(0)?).unwrap_or(Json::Null),
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, bool>(3)?,
                row.get::<_, bool>(4)?,
            ))
        })?
        .into_iter()
        .next()
        .ok_or_else(|| Error::Collector("no such item".into()))?;
    let (latest, first_seen, last_seen, gone, watched) = found;
    let view = ItemView { collector };
    let layout = collector.dashboard.item.clone().unwrap_or_default();
    let chart_fields: Vec<&FieldDef> = if layout.chart.is_empty() {
        collector
            .tracked()
            .filter(|field| field.is_numeric())
            .collect()
    } else {
        layout
            .chart
            .iter()
            .filter_map(|name| collector.field(name))
            .collect()
    };
    let mut series = Vec::new();
    for field in chart_fields {
        if let Some(item) = item_series(&connection, collector, key, field, last_seen, gone) {
            series.push(item);
        }
    }
    let fact_fields: Vec<&FieldDef> = if layout.facts.is_empty() {
        collector
            .record
            .fields
            .iter()
            .filter(|field| !field.sensitive && field.kind != FieldType::Image)
            .collect()
    } else {
        layout
            .facts
            .iter()
            .filter_map(|name| collector.field(name))
            .collect()
    };
    let facts = fact_fields
        .into_iter()
        .filter(|field| field.name != collector.title_field())
        .filter_map(|field| {
            let value = latest.get(&field.name).and_then(Value::from_json)?;
            Some(Fact {
                label: field.label().to_owned(),
                value: show_value(field, &value),
                date: field.kind == FieldType::Date,
            })
        })
        .collect();
    let events = query::events(
        &connection,
        collector,
        &[],
        None,
        None,
        0,
        &[],
        Some(key),
        50,
    )?
    .iter()
    .map(|event| event_row(ctx, event))
    .collect();
    Ok(ItemDetail {
        collector_id: collector.id.clone(),
        key: key.to_owned(),
        title: view.title(&latest, key),
        subtitle: view.subtitle(&latest),
        image: view.image(&latest),
        link: view.link(&latest),
        watched,
        first_seen,
        last_seen,
        gone,
        facts,
        series,
        events,
    })
}

fn item_series(
    connection: &Connection,
    collector: &Collector,
    key: &str,
    field: &FieldDef,
    last_seen: i64,
    gone: bool,
) -> Option<ItemSeries> {
    let mut select = Sql::new("SELECT at, num FROM obs WHERE num IS NOT NULL AND collector =");
    select
        .bind(collector.id.clone())
        .push(" AND key =")
        .bind(key.to_owned());
    select.push(" AND field =").bind(field.name.clone());
    select.push(" ORDER BY at, rowid");
    let mut points: Vec<(i64, f64)> = select
        .rows(connection, |row| Ok((row.get(0)?, row.get(1)?)))
        .ok()?;
    let (first, latest) = (points.first()?.1, points.last()?.1);
    let changes = u32::try_from(points.len().saturating_sub(1)).unwrap_or(u32::MAX);
    let (minimum, maximum) = points
        .iter()
        .fold((f64::MAX, f64::MIN), |(low, high), (_, value)| {
            (low.min(*value), high.max(*value))
        });
    if !gone && points.last().is_some_and(|(at, _)| *at < last_seen) {
        points.push((last_seen, latest));
    }
    let show = |value: f64| fmt::number(value, field.format, field.unit.as_deref());
    Some(ItemSeries {
        field: field.name.clone(),
        label: field.label().to_owned(),
        unit: field.unit.clone(),
        format: format_name(field.format),
        points,
        first: show(first),
        latest: show(latest),
        min: show(minimum),
        max: show(maximum),
        changes,
    })
}
