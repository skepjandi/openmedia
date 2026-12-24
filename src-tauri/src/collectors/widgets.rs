//! The widget snapshot: everything a phone home-screen widget shows, precomputed here and formatted
//! as text, so the Android and iOS widgets only lay it out. Schema: `docs/wiki/collectors.md`.

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::Entry;
use super::dashboard::{self, Ctx, ItemView};
use super::fmt::{self, Tone};
use super::query::{self, Sql};
use super::schema::{
    Collector, Display, EventKind, FieldDef, GaugeStyle, LevelTone, Range, Widget, WidgetTemplate,
    WidgetTheme,
};
use super::store::{State, Store};
use super::value::Value;
use crate::error::Result;

fn route_id(id: &str) -> String {
    utf8_percent_encode(id, NON_ALPHANUMERIC).to_string()
}

fn collector_route(collector_id: &str, page_id: Option<&str>) -> String {
    match page_id {
        Some(page_id) => format!(
            "openmedia://widget/page/{}/{}",
            route_id(collector_id),
            route_id(page_id)
        ),
        None => format!("openmedia://widget/collector/{}", route_id(collector_id)),
    }
}

fn item_route(collector_id: &str, item_id: &str) -> String {
    format!(
        "openmedia://widget/item/{}/{}",
        route_id(collector_id),
        route_id(item_id)
    )
}

pub const SNAPSHOT_SCHEMA: u32 = 3;
const DEFAULT_ROWS: u32 = 5;
const DEFAULT_SPARK_DAYS: i64 = 30;
pub const DEFAULT_META: &str = "widget_default";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetRef {
    pub collector_id: String,
    pub widget_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub text: String,
    pub tone: Tone,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Headline {
    pub label: String,
    pub value: String,
    pub unit: Option<String>,
    pub delta: Option<Change>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetTile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub label: String,
    pub value: String,
    pub unit: Option<String>,
    pub delta: Option<Change>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<i64>,
    /// A counter's step, so a tap from the home screen adds what the app would.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetRow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub title: String,
    pub subtitle: Option<String>,
    pub value: String,
    pub delta: Option<Change>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_target: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Ok,
    Stale,
    Off,
    Error,
    Empty,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gauge {
    /// How full the gauge is, 0 to 1 (a value past the target stays full, a negative one empty).
    pub fraction: f64,
    /// `bar` or `ring`.
    pub style: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetEntry {
    pub collector_id: String,
    pub collector_name: String,
    pub widget_id: String,
    pub name: String,
    pub template: String,
    pub status: Status,
    pub updated_at: Option<i64>,
    pub next_run_at: Option<i64>,
    pub headline: Option<Headline>,
    pub spark: Option<Vec<f64>>,
    pub tiles: Option<Vec<WidgetTile>>,
    pub rows: Option<Vec<WidgetRow>>,
    /// `progress`: the gauge under the headline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gauge: Option<Gauge>,
    /// `status`: the colour of the headline value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<Tone>,
    /// Local counters and checklists: buttons on the home-screen widget (false is display-only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interactive: Option<bool>,
    /// Local counters and checklists: `never`, `day` or `week`, so a tap from the home screen
    /// resets state on the same boundary the app does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset_every: Option<String>,
    /// The resolved look of a collector widget: every field filled, so a renderer never has to
    /// know the defaults. Absent for local widgets and in snapshots from before themes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<WidgetTheme>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_days: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_time: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_target: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub schema: u32,
    pub generated_at: i64,
    pub default: Option<WidgetRef>,
    pub widgets: Vec<WidgetEntry>,
}

pub fn template_name(template: WidgetTemplate) -> &'static str {
    match template {
        WidgetTemplate::Stat => "stat",
        WidgetTemplate::Spark => "spark",
        WidgetTemplate::Metrics => "metrics",
        WidgetTemplate::List => "list",
        WidgetTemplate::Watchlist => "watchlist",
        WidgetTemplate::Progress => "progress",
        WidgetTemplate::Status => "status",
    }
}

pub fn snapshot(store: &Store, entries: &[Entry], now: i64) -> Result<Snapshot> {
    snapshot_with_local(
        store,
        entries,
        &[],
        &super::local_widgets::WidgetsState::default(),
        now,
    )
}

/// The snapshot for every widget of every collector the profile may use.
pub fn snapshot_with_local(
    store: &Store,
    entries: &[Entry],
    local_widgets: &[super::local_widgets::LocalWidget],
    state: &super::local_widgets::WidgetsState,
    now: i64,
) -> Result<Snapshot> {
    let mut widgets = Vec::new();
    for entry in entries {
        let collector_state = store.state(&entry.collector.id)?;
        for widget in &entry.collector.widgets {
            widgets.push(entry_for(
                store,
                &entry.collector,
                &collector_state,
                widget,
                now,
            )?);
        }
    }
    widgets.extend(
        local_widgets
            .iter()
            .map(|widget| local_widget_entry(widget, state, now)),
    );
    let chosen = store.meta(DEFAULT_META)?.and_then(|text| {
        let (collector_id, widget_id) = text.split_once('|')?;
        widgets
            .iter()
            .any(|entry| entry.collector_id == collector_id && entry.widget_id == widget_id)
            .then(|| WidgetRef {
                collector_id: collector_id.to_owned(),
                widget_id: widget_id.to_owned(),
            })
    });
    let default = chosen.or_else(|| fallback_default(&widgets));
    Ok(Snapshot {
        schema: SNAPSHOT_SCHEMA,
        generated_at: now,
        default,
        widgets,
    })
}

fn reset_every_name(reset_every: super::local_widgets::ResetEvery) -> &'static str {
    use super::local_widgets::ResetEvery;
    match reset_every {
        ResetEvery::Never => "never",
        ResetEvery::Day => "day",
        ResetEvery::Week => "week",
    }
}

/// How a local widget looks with no state yet, for a proposal's preview.
pub fn preview_local(widget: &super::local_widgets::LocalWidget, now: i64) -> WidgetEntry {
    local_widget_entry(widget, &super::local_widgets::WidgetsState::default(), now)
}

/// How `widget` of `collector` looks over the data stored now, for a proposal's preview.
pub fn preview_collector_widget(
    store: &Store,
    collector: &Collector,
    widget: &Widget,
    now: i64,
) -> Result<WidgetEntry> {
    let state = store.state(&collector.id)?;
    entry_for(store, collector, &state, widget, now)
}

/// The seconds a clock on the wall shows at `now`: a day or a week ends at local midnight, as the
/// widgets themselves count it (`localSeconds` in Swift and Kotlin).
fn local_seconds(now: i64) -> i64 {
    use chrono::{Local, Offset, TimeZone};
    now + Local
        .timestamp_opt(now, 0)
        .single()
        .map_or(0, |time| i64::from(time.offset().fix().local_minus_utc()))
}

fn local_widget_entry(
    widget: &super::local_widgets::LocalWidget,
    all_state: &super::local_widgets::WidgetsState,
    now: i64,
) -> WidgetEntry {
    use super::local_widgets::LocalWidget;

    let state = all_state.for_widget(widget, local_seconds(now));
    let (headline, tiles, rows, target, show_days, show_time) = match widget {
        LocalWidget::Countdown {
            label,
            target,
            show_days,
            show_time,
            ..
        } => (
            Some(Headline {
                label: label.clone(),
                value: target.clone(),
                unit: None,
                delta: None,
            }),
            None,
            None,
            Some(target.clone()),
            Some(*show_days),
            Some(*show_time),
        ),
        LocalWidget::Counter { counters, .. } => (
            None,
            Some(
                counters
                    .iter()
                    .map(|counter| WidgetTile {
                        id: Some(counter.id.clone()),
                        label: counter.label.clone(),
                        value: state
                            .counters
                            .get(&counter.id)
                            .copied()
                            .unwrap_or(0)
                            .to_string(),
                        unit: None,
                        delta: None,
                        goal: counter.goal,
                        step: Some(counter.step),
                    })
                    .collect(),
            ),
            None,
            None,
            None,
            None,
        ),
        LocalWidget::Checklist { items, .. } => (
            None,
            None,
            Some(
                items
                    .iter()
                    .map(|item| {
                        let checked = state.checked.contains(&item.id);
                        WidgetRow {
                            id: Some(item.id.clone()),
                            title: item.label.clone(),
                            subtitle: None,
                            value: if checked { "Done" } else { "Open" }.to_owned(),
                            delta: None,
                            checked: Some(checked),
                            open_target: None,
                        }
                    })
                    .collect(),
            ),
            None,
            None,
            None,
        ),
    };
    let (interactive, reset_every) = match widget {
        LocalWidget::Counter {
            interactive,
            reset_every,
            ..
        }
        | LocalWidget::Checklist {
            interactive,
            reset_every,
            ..
        } => (
            Some(*interactive),
            Some(reset_every_name(*reset_every).to_owned()),
        ),
        LocalWidget::Countdown { .. } => (None, None),
    };
    WidgetEntry {
        collector_id: "local".to_owned(),
        collector_name: "Local widgets".to_owned(),
        widget_id: widget.id().to_owned(),
        name: widget.name().to_owned(),
        template: widget.kind().to_owned(),
        status: Status::Ok,
        updated_at: None,
        next_run_at: None,
        headline,
        spark: None,
        tiles,
        rows,
        gauge: None,
        tone: None,
        theme: None,
        interactive,
        reset_every,
        target,
        show_days,
        show_time,
        open_target: Some(format!(
            "openmedia://widget/local/{}",
            route_id(widget.id())
        )),
    }
}

/// What a home-screen widget shows when nobody chose: the first widget with data to show, else the
/// first of a collector that is switched on, else the first of all, so a widget placed before the
/// user picked anything says something useful (even "this collector is off") instead of nothing.
fn fallback_default(widgets: &[WidgetEntry]) -> Option<WidgetRef> {
    let rank = |entry: &&WidgetEntry| match entry.status {
        Status::Ok | Status::Stale => 0,
        Status::Empty | Status::Error => 1,
        Status::Off => 2,
    };
    widgets.iter().min_by_key(rank).map(|entry| WidgetRef {
        collector_id: entry.collector_id.clone(),
        widget_id: entry.widget_id.clone(),
    })
}

fn entry_for(
    store: &Store,
    collector: &Collector,
    state: &State,
    widget: &Widget,
    now: i64,
) -> Result<WidgetEntry> {
    let ctx = Ctx {
        store,
        collector,
        state,
        now,
    };
    let connection = store.conn();
    let pages = collector.dashboard.pages.as_slice();
    let mut entry = WidgetEntry {
        collector_id: collector.id.clone(),
        collector_name: collector.name.clone(),
        widget_id: widget.id.clone(),
        name: widget.name.clone(),
        template: template_name(widget.template).to_owned(),
        status: Status::Empty,
        updated_at: state.last_run,
        next_run_at: (state.enabled && !state.paused).then_some(state.next_due.max(now)),
        headline: None,
        spark: None,
        tiles: None,
        rows: None,
        gauge: None,
        tone: None,
        theme: Some(widget.theme.unwrap_or_default()),
        interactive: None,
        reset_every: None,
        target: None,
        show_days: None,
        show_time: None,
        open_target: Some(collector_route(
            &collector.id,
            pages.first().map(|page| page.id.as_str()),
        )),
    };
    let filled = fill(&ctx, &connection, widget, &mut entry)?;
    entry.status = status_of(&ctx, filled);
    Ok(entry)
}

fn status_of(ctx: &Ctx<'_>, filled: bool) -> Status {
    let state = ctx.state;
    if !state.enabled {
        Status::Off
    } else if state.paused || state.last_status.as_deref() == Some("failed") {
        Status::Error
    } else if !filled {
        Status::Empty
    } else if dashboard::is_stale(ctx.collector, state, ctx.now) {
        Status::Stale
    } else {
        Status::Ok
    }
}

fn sensitive(collector: &Collector, field: &str) -> bool {
    collector.field(field).is_some_and(|field| field.sensitive)
}

/// Fills the part of `entry` the template uses; `false` when there is nothing to show yet.
fn fill(
    ctx: &Ctx<'_>,
    connection: &Connection,
    widget: &Widget,
    entry: &mut WidgetEntry,
) -> Result<bool> {
    match widget.template {
        WidgetTemplate::Stat | WidgetTemplate::Spark => {
            let days = widget
                .range
                .and_then(Range::seconds)
                .map_or(DEFAULT_SPARK_DAYS, |seconds| seconds / 86_400);
            let since = ctx.now - days * 86_400;
            let metric = widget.metric.as_deref().unwrap_or_default();
            let Some((headline, values)) = metric_headline(ctx, connection, metric, since)? else {
                return Ok(false);
            };
            entry.headline = Some(headline);
            if widget.template == WidgetTemplate::Spark {
                entry.spark = Some(values);
            }
            Ok(true)
        }
        WidgetTemplate::Progress => {
            let metric = widget.metric.as_deref().unwrap_or_default();
            let Some((headline, values)) = metric_headline(ctx, connection, metric, 0)? else {
                return Ok(false);
            };
            let current = values.last().copied().unwrap_or(0.0);
            let target = widget.target.unwrap_or(1.0);
            entry.gauge = Some(Gauge {
                fraction: progress_fraction(current, target),
                style: match widget.style {
                    Some(GaugeStyle::Ring) => "ring",
                    _ => "bar",
                }
                .to_owned(),
            });
            entry.headline = Some(headline);
            Ok(true)
        }
        WidgetTemplate::Status => {
            let metric = widget.metric.as_deref().unwrap_or_default();
            let Some((headline, values)) = metric_headline(ctx, connection, metric, 0)? else {
                return Ok(false);
            };
            let current = values.last().copied().unwrap_or(0.0);
            let level = status_level(&widget.levels, current);
            entry.tone = Some(match level.map_or(LevelTone::Neutral, |level| level.tone) {
                LevelTone::Good => Tone::Good,
                LevelTone::Bad => Tone::Bad,
                LevelTone::Neutral => Tone::Neutral,
            });
            entry.headline = Some(Headline {
                label: headline.label,
                value: level.map_or(headline.value, |level| level.label.clone()),
                unit: None,
                delta: None,
            });
            Ok(true)
        }
        WidgetTemplate::Metrics => {
            let mut tiles = Vec::new();
            for tile in &widget.tiles {
                if let Some((headline, _)) = metric_headline(ctx, connection, &tile.metric, 0)? {
                    tiles.push(WidgetTile {
                        id: None,
                        label: tile.label.clone().unwrap_or(headline.label),
                        value: headline.value,
                        unit: headline.unit,
                        delta: headline.delta,
                        goal: None,
                        step: None,
                    });
                }
            }
            let filled = !tiles.is_empty();
            entry.tiles = Some(tiles);
            Ok(filled)
        }
        WidgetTemplate::List => {
            let limit = widget.limit.unwrap_or(DEFAULT_ROWS);
            let rows = list_rows(ctx, connection, widget, limit)?;
            let filled = !rows.is_empty();
            entry.rows = Some(rows);
            Ok(filled)
        }
        WidgetTemplate::Watchlist => {
            let rows = watch_rows(ctx, connection, widget)?;
            let filled = !rows.is_empty();
            entry.rows = Some(rows);
            Ok(filled)
        }
    }
}

/// `value` against `target` as 0 to 1; a target that is not above zero reads as empty.
fn progress_fraction(value: f64, target: f64) -> f64 {
    if !value.is_finite() || !target.is_finite() || target <= 0.0 {
        return 0.0;
    }
    (value / target).clamp(0.0, 1.0)
}

/// The highest level whose threshold `value` has reached; below the first one, the first.
fn status_level(
    levels: &[super::schema::StatusLevel],
    value: f64,
) -> Option<&super::schema::StatusLevel> {
    levels
        .iter()
        .rev()
        .find(|level| value >= level.at)
        .or(levels.first())
}

fn metric_headline(
    ctx: &Ctx<'_>,
    connection: &Connection,
    id: &str,
    since: i64,
) -> Result<Option<(Headline, Vec<f64>)>> {
    let collector = ctx.collector;
    let metric = collector.metric(id);
    if metric.is_some_and(|metric| {
        metric
            .field
            .as_deref()
            .is_some_and(|field| sensitive(collector, field))
    }) {
        return Ok(None);
    }
    let series = query::metric_series(connection, &collector.id, id, None)?;
    let Some((_, points)) = series.first() else {
        return Ok(None);
    };
    let all: Vec<f64> = points.iter().map(|(_, value)| *value).collect();
    let Some(current) = all.last().copied() else {
        return Ok(None);
    };
    let display = metric.and_then(|metric| metric.format);
    let unit = metric.and_then(|metric| metric.unit.as_deref());
    let good_when = metric.and_then(|metric| metric.good_when);
    let delta = match all.as_slice() {
        [.., previous, last] if (last - previous).abs() > 1e-9 => {
            let change = last - previous;
            let percent_form = unit.is_some() || display == Some(Display::Money);
            Some(Change {
                text: if percent_form && *previous != 0.0 {
                    fmt::signed_percent(change * 100.0 / previous)
                } else {
                    fmt::signed(change, display, None)
                },
                tone: fmt::tone(change, good_when),
            })
        }
        _ => None,
    };
    let spark = points
        .iter()
        .filter(|(at, _)| *at >= since)
        .map(|(_, value)| *value)
        .collect::<Vec<_>>();
    let label = metric.map_or_else(
        || id.trim_start_matches('_').to_owned(),
        |metric| metric.label.clone(),
    );
    Ok(Some((
        Headline {
            label,
            value: fmt::number(current, display, None),
            unit: unit.map(str::to_owned),
            delta,
        },
        spark,
    )))
}

fn row_value(field: &FieldDef, value: f64) -> String {
    fmt::number(value, field.format, field.unit.as_deref())
}

fn list_rows(
    ctx: &Ctx<'_>,
    connection: &Connection,
    widget: &Widget,
    limit: u32,
) -> Result<Vec<WidgetRow>> {
    let collector = ctx.collector;
    let view = ItemView { collector };
    let Some(source) = &widget.source else {
        return Ok(Vec::new());
    };
    if let Some(ranking) = &source.ranking {
        let Some(field) = collector
            .field(&ranking.field)
            .filter(|field| !field.sensitive)
        else {
            return Ok(Vec::new());
        };
        let movements = query::ranking(
            connection,
            collector,
            &ranking.field,
            ranking.rank,
            ranking.window.seconds(),
            ctx.now,
            &ranking.conditions,
            limit,
        )?;
        return Ok(movements
            .iter()
            .map(|movement| {
                let row = dashboard::movement_row(ctx, &field.name, ranking.rank, movement);
                WidgetRow {
                    id: None,
                    title: row.title,
                    subtitle: row.subtitle,
                    value: row.value,
                    delta: row.delta_text.map(|text| Change {
                        text,
                        tone: row.tone,
                    }),
                    checked: None,
                    open_target: Some(item_route(&collector.id, &movement.key)),
                }
            })
            .collect());
    }
    let Some(events) = &source.events else {
        return Ok(Vec::new());
    };
    if events
        .field
        .as_deref()
        .is_some_and(|field| sensitive(collector, field))
    {
        return Ok(Vec::new());
    }
    let rising = events
        .direction
        .map(|direction| direction == super::schema::Direction::Up);
    let found = query::events(
        connection,
        collector,
        &events.kinds,
        events.field.as_deref(),
        rising,
        ctx.now - events.window.seconds(),
        &events.conditions,
        None,
        limit,
    )?;
    Ok(found
        .iter()
        .map(|event| {
            let row = dashboard::event_row(ctx, event);
            WidgetRow {
                id: None,
                subtitle: view.subtitle(&event.latest),
                title: row.title,
                value: row
                    .new
                    .or_else(|| {
                        matches!(event.kind, EventKind::New | EventKind::Back)
                            .then(|| view.headline(&event.latest))
                            .flatten()
                    })
                    .unwrap_or_else(|| kind_label(row.kind).to_owned()),
                delta: row.delta_text.map(|text| Change {
                    text,
                    tone: row.tone,
                }),
                checked: None,
                open_target: Some(item_route(&collector.id, &event.key)),
            }
        })
        .collect())
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "new" => "New",
        "gone" => "Gone",
        "back" => "Back",
        _ => "Changed",
    }
}

fn watch_rows(ctx: &Ctx<'_>, connection: &Connection, widget: &Widget) -> Result<Vec<WidgetRow>> {
    let collector = ctx.collector;
    let Some(field) = widget
        .field
        .as_deref()
        .and_then(|name| collector.field(name))
        .filter(|field| !field.sensitive)
    else {
        return Ok(Vec::new());
    };
    let view = ItemView { collector };
    let mut select = Sql::new(
        "SELECT i.key, i.latest FROM watch w JOIN items i ON i.collector = w.collector AND i.key = w.key WHERE w.collector =",
    );
    select.bind(collector.id.clone());
    select
        .push(" ORDER BY w.added, w.key LIMIT")
        .bind(i64::from(widget.limit.unwrap_or(DEFAULT_ROWS)));
    let items = select.rows(connection, |row| {
        Ok((
            row.get::<_, String>(0)?,
            serde_json::from_str::<serde_json::Value>(&row.get::<_, String>(1)?)
                .unwrap_or_default(),
        ))
    })?;
    let mut rows = Vec::new();
    for (key, latest) in items {
        let Some(current) = latest
            .get(&field.name)
            .and_then(Value::from_json)
            .and_then(|value| value.as_f64())
        else {
            continue;
        };
        let history = query::events(
            connection,
            collector,
            &[super::schema::EventKind::Changed],
            Some(&field.name),
            None,
            0,
            &[],
            Some(&key),
            1,
        )?;
        let delta = history
            .first()
            .and_then(|event| match (&event.old, &event.new) {
                (Some(Value::Num(old)), Some(Value::Num(new))) if *old != 0.0 => {
                    let change = new - old;
                    Some(Change {
                        text: fmt::signed_percent(change * 100.0 / old),
                        tone: fmt::tone(change, field.good_when),
                    })
                }
                _ => None,
            });
        rows.push(WidgetRow {
            id: None,
            title: view.title(&latest, &key),
            subtitle: view.subtitle(&latest),
            value: row_value(field, current),
            delta,
            checked: None,
            open_target: Some(item_route(&collector.id, &key)),
        });
    }
    Ok(rows)
}

#[cfg(test)]
mod progress_tests {
    use super::progress_fraction;

    #[test]
    fn a_fraction_is_clamped_and_never_not_a_number() {
        assert!((progress_fraction(5.0, 10.0) - 0.5).abs() < 1e-9);
        assert_eq!(progress_fraction(50.0, 10.0), 1.0);
        assert_eq!(progress_fraction(-3.0, 10.0), 0.0);
        assert_eq!(progress_fraction(0.0, 10.0), 0.0);
        assert_eq!(progress_fraction(f64::NAN, 10.0), 0.0);
        assert_eq!(progress_fraction(5.0, 0.0), 0.0);
    }
}
