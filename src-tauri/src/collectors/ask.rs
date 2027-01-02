//! Read-only questions about one collector's stored data: the skills of the data assistant
//! (`ai/data_agent.rs`). Each skill takes the model's arguments as JSON, checks them against the
//! collector, reads `collectors.db` and answers with compact JSON, or with a plain sentence the
//! model can act on. Nothing is written here and nothing leaves; the caller decides what reaches the
//! provider.
//!
//! A field flagged `sensitive` is never read: it is not returned, filtered on, grouped by, ranked,
//! aggregated or counted in a metric, so a question cannot probe its values.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value as Json, json};

use super::dashboard::{Ctx, is_stale, show_value};
use super::query::{self, Sql};
use super::schema::{
    Agg, Collector, Direction, EventKind, FieldDef, FieldType, Predicate, Rank, SortDir, Window,
};
use super::store::runs_on;
use super::value::Value;

/// A skill's answer, or a sentence telling the model what to change in its call.
pub type Answer = std::result::Result<Json, String>;

const MAX_ROWS: u32 = 25;
const DEFAULT_ROWS: u32 = 10;
const MAX_POINTS: usize = 40;
const MAX_GROUPS: usize = 8;
const GROUP_ROWS: u32 = 20;
const MAX_TEXT_CHARS: usize = 120;
const MAX_VALUES: i64 = 100_000;
const MAX_FIELDS: usize = 8;
const BINS: usize = 8;

/// The names of the skills, in the order the model is told about them.
pub const SKILLS: [&str; 10] = [
    "describe_collector",
    "search_items",
    "aggregate",
    "field_stats",
    "movers",
    "events",
    "item_history",
    "metric_history",
    "runs",
    "calculate",
];

/// Runs one skill. Unknown names are answered, not panicked on: the model chose the name.
pub fn run(ctx: &Ctx<'_>, skill: &str, args: &Json) -> Answer {
    match skill {
        "describe_collector" => describe(ctx),
        "search_items" => search_items(ctx, args),
        "aggregate" => aggregate(ctx, args),
        "field_stats" => field_stats(ctx, args),
        "movers" => movers(ctx, args),
        "events" => events(ctx, args),
        "item_history" => item_history(ctx, args),
        "metric_history" => metric_history(ctx, args),
        "runs" => runs(ctx, args),
        "calculate" => calculate(args),
        _ => Err(format!("there is no skill named `{skill}`")),
    }
}

fn parse<T: DeserializeOwned>(args: &Json) -> std::result::Result<T, String> {
    let args = if args.is_null() { &json!({}) } else { args };
    serde_json::from_value(args.clone()).map_err(|error| format!("bad arguments: {error}"))
}

fn db<T>(result: crate::error::Result<T>) -> std::result::Result<T, String> {
    result.map_err(|error| error.to_string())
}

// ---- time and numbers ---------------------------------------------------------------------

/// `2026-12-08 14:30Z`: the time as the model reads it, always UTC.
pub fn iso(at: i64) -> String {
    let days = at.div_euclid(86_400);
    let seconds = at.rem_euclid(86_400);
    let (year, month, day) = civil(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}Z",
        seconds / 3_600,
        seconds % 3_600 / 60
    )
}

/// The calendar date of a day count since 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn civil(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn round(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

fn number(value: f64) -> Json {
    serde_json::Number::from_f64(round(value)).map_or(Json::Null, Json::Number)
}

fn quantile(sorted: &[f64], fraction: f64) -> f64 {
    let position = fraction * (sorted.len() - 1) as f64;
    let (below, above) = (position.floor() as usize, position.ceil() as usize);
    sorted[below] + (sorted[above] - sorted[below]) * (position - below as f64)
}

/// At most `max` points, evenly spread, always keeping the first and the last.
fn sample<T: Clone>(points: &[T], max: usize) -> Vec<T> {
    if points.len() <= max || max < 2 {
        return points.to_vec();
    }
    let last = points.len() - 1;
    (0..max)
        .map(|index| points[index * last / (max - 1)].clone())
        .collect()
}

fn clip(text: &str) -> String {
    let mut shown: String = text.chars().take(MAX_TEXT_CHARS).collect();
    if text.chars().count() > MAX_TEXT_CHARS {
        shown.push('…');
    }
    shown
}

// ---- the collector as the model may see it --------------------------------------------------

fn readable<'a>(collector: &'a Collector, name: &str) -> std::result::Result<&'a FieldDef, String> {
    match collector.field(name) {
        Some(field) if !field.sensitive => Ok(field),
        _ => Err(format!(
            "there is no field named `{name}`; call describe_collector for the fields"
        )),
    }
}

fn numeric<'a>(collector: &'a Collector, name: &str) -> std::result::Result<&'a FieldDef, String> {
    let field = readable(collector, name)?;
    if field.is_numeric() {
        Ok(field)
    } else {
        Err(format!("`{name}` is not a number field"))
    }
}

fn tracked<'a>(collector: &'a Collector, name: &str) -> std::result::Result<&'a FieldDef, String> {
    let field = numeric(collector, name)?;
    if field.track {
        Ok(field)
    } else {
        Err(format!(
            "`{name}` is not tracked: only its current value is stored, so it has no history"
        ))
    }
}

fn check_predicates(
    collector: &Collector,
    predicates: &[Predicate],
) -> std::result::Result<(), String> {
    predicates
        .iter()
        .try_for_each(|predicate| readable(collector, &predicate.field).map(|_| ()))
}

/// Item skills name items by key; a collector whose key is private has nothing to name them by.
fn keyed(collector: &Collector) -> std::result::Result<(), String> {
    readable(collector, &collector.record.key)
        .map(|_| ())
        .map_err(|_| "this collector's items have no identifier that may be shared".to_owned())
}

fn title_of(collector: &Collector, key: &str, latest: &Json) -> String {
    let name = collector.title_field();
    collector
        .field(name)
        .filter(|field| !field.sensitive)
        .and_then(|_| latest.get(name))
        .and_then(Value::from_json)
        .map_or_else(|| key.to_owned(), |value| clip(&value.text()))
}

fn value_json(value: &Value) -> Json {
    match value {
        Value::Text(text) => Json::String(clip(text)),
        other => other.to_json(),
    }
}

/// The values of the chosen fields of one item, skipping what it has no value for.
fn values_of(latest: &Json, fields: &[&FieldDef]) -> Json {
    let mut out = Map::new();
    for field in fields {
        if let Some(value) = latest.get(&field.name).and_then(Value::from_json) {
            let value = match value {
                Value::Num(_) if field.kind == FieldType::Date => {
                    Json::String(show_value(field, &value))
                }
                _ => value_json(&value),
            };
            out.insert(field.name.clone(), value);
        }
    }
    Json::Object(out)
}

fn units_of(fields: &[&FieldDef]) -> Json {
    let units: Map<String, Json> = fields
        .iter()
        .filter_map(|field| Some((field.name.clone(), json!(field.unit.as_deref()?))))
        .collect();
    Json::Object(units)
}

/// What a row shows when the model did not choose: the readable fields except pictures, addresses
/// and the title, which the row already carries.
fn default_fields(collector: &Collector) -> Vec<&FieldDef> {
    collector
        .record
        .fields
        .iter()
        .filter(|field| {
            !field.sensitive
                && !matches!(field.kind, FieldType::Image | FieldType::Url)
                && field.name != collector.title_field()
        })
        .take(MAX_FIELDS)
        .collect()
}

fn chosen_fields<'a>(
    collector: &'a Collector,
    names: Option<&[String]>,
) -> std::result::Result<Vec<&'a FieldDef>, String> {
    let Some(names) = names else {
        return Ok(default_fields(collector));
    };
    names
        .iter()
        .take(MAX_FIELDS)
        .map(|name| {
            readable(collector, name).and_then(|field| {
                if field.kind == FieldType::Image {
                    Err(format!("`{name}` is a picture and cannot be read"))
                } else {
                    Ok(field)
                }
            })
        })
        .collect()
}

fn limit_of(requested: Option<u32>) -> u32 {
    requested.unwrap_or(DEFAULT_ROWS).clamp(1, MAX_ROWS)
}

// ---- describe_collector ---------------------------------------------------------------------

/// The collector's shape: what it reads, which fields and metrics it has, how fresh it is.
pub fn describe(ctx: &Ctx<'_>) -> Answer {
    let collector = ctx.collector;
    let connection = ctx.store.conn();
    let items = db(super::store::item_count_on(&connection, &collector.id))?;
    let runs = db(super::store::run_count_on(&connection, &collector.id))?;
    drop(connection);
    let hidden = collector
        .record
        .fields
        .iter()
        .filter(|field| field.sensitive)
        .count();
    let fields: Vec<Json> = collector
        .record
        .fields
        .iter()
        .filter(|field| !field.sensitive)
        .map(|field| {
            json!({
                "name": field.name,
                "label": field.label(),
                "type": match field.kind {
                    FieldType::Text => "text",
                    FieldType::Number => "number",
                    FieldType::Bool => "bool",
                    FieldType::Url => "url",
                    FieldType::Image => "image",
                    FieldType::Date => "date",
                },
                "unit": field.unit,
                "tracked": field.track,
                "goodWhen": field.good_when.map(|direction| match direction {
                    Direction::Up => "up",
                    Direction::Down => "down",
                }),
            })
        })
        .collect();
    let metrics: Vec<Json> = collector
        .metrics
        .iter()
        .filter(|metric| metric_is_readable(collector, metric))
        .map(|metric| {
            json!({
                "id": metric.id,
                "label": metric.label,
                "agg": metric.agg,
                "field": metric.field,
                "groupBy": metric.group_by,
                "unit": metric.unit,
            })
        })
        .collect();
    Ok(json!({
        "name": collector.name,
        "summary": collector.meta.summary,
        "hosts": collector.source.hosts,
        "itemKey": collector.record.key,
        "itemTitle": collector.title_field(),
        "fields": fields,
        "hiddenFields": hidden,
        "metrics": metrics,
        "builtInMetrics": ["_items", "_new", "_changed", "_gone", "_requests", "_durationMs"],
        "currentItems": items,
        "successfulRuns": runs,
        "watchedItems": db(ctx.store.watch_count(&collector.id))?,
        "now": iso(ctx.now),
        "firstRun": db(ctx.store.first_run(&collector.id))?.map(iso),
        "lastRun": ctx.state.last_run.map(iso),
        "lastStatus": ctx.state.last_status,
        "lastError": ctx.state.last_error.as_deref().map(clip),
        "paused": ctx.state.paused,
        "enabled": ctx.state.enabled,
        "stale": is_stale(collector, ctx.state, ctx.now),
        "limits": "History starts at the first run. The first run is the baseline: nothing is reported as new then. Only fields marked tracked keep a history.",
    }))
}

fn metric_is_readable(collector: &Collector, metric: &super::schema::Metric) -> bool {
    let ok = |name: &str| collector.field(name).is_some_and(|field| !field.sensitive);
    metric.field.as_deref().is_none_or(ok)
        && metric.group_by.as_deref().is_none_or(ok)
        && metric
            .conditions
            .iter()
            .all(|predicate| ok(&predicate.field))
}

// ---- search_items ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SortArg {
    field: String,
    #[serde(default)]
    dir: Option<SortDir>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SearchArgs {
    #[serde(default, rename = "where")]
    conditions: Vec<Predicate>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    sort: Option<SortArg>,
    #[serde(default)]
    fields: Option<Vec<String>>,
    #[serde(default)]
    limit: Option<u32>,
    #[serde(default)]
    watched_only: bool,
    #[serde(default)]
    include_gone: bool,
}

fn items_from(
    collector: &Collector,
    conditions: &[Predicate],
    watched_only: bool,
    include_gone: bool,
) -> Sql {
    let mut from = Sql::new(" FROM items i WHERE i.collector =");
    from.bind(collector.id.clone());
    if !include_gone {
        from.push(" AND i.gone = 0");
    }
    if watched_only {
        from.push(
            " AND EXISTS (SELECT 1 FROM watch w WHERE w.collector = i.collector AND w.key = i.key)",
        );
    }
    from.append(query::conditions(collector, conditions, "i"));
    from
}

struct ItemRow {
    key: String,
    latest: Json,
    first_seen: i64,
    last_seen: i64,
    gone: bool,
    watched: bool,
}

const ITEM_COLUMNS: &str = "SELECT i.key, i.latest, i.first_seen, i.last_seen, i.gone, EXISTS(SELECT 1 FROM watch w WHERE w.collector = i.collector AND w.key = i.key)";

fn item_rows(
    ctx: &Ctx<'_>,
    conditions: &[Predicate],
    watched_only: bool,
    include_gone: bool,
    order: impl FnOnce(&mut Sql),
    limit: u32,
) -> std::result::Result<(i64, Vec<ItemRow>), String> {
    let connection = ctx.store.conn();
    let mut count = Sql::new("SELECT COUNT(*)");
    count.append(items_from(
        ctx.collector,
        conditions,
        watched_only,
        include_gone,
    ));
    let total: i64 = db(count.scalar(&connection))?;
    let mut select = Sql::new(ITEM_COLUMNS);
    select.append(items_from(
        ctx.collector,
        conditions,
        watched_only,
        include_gone,
    ));
    order(&mut select);
    select.push(" LIMIT").bind(i64::from(limit));
    let rows = db(select.rows(&connection, |row| {
        Ok(ItemRow {
            key: row.get(0)?,
            latest: serde_json::from_str(&row.get::<_, String>(1)?).unwrap_or(Json::Null),
            first_seen: row.get(2)?,
            last_seen: row.get(3)?,
            gone: row.get(4)?,
            watched: row.get(5)?,
        })
    }))?;
    Ok((total, rows))
}

fn title_predicate(collector: &Collector, text: &str) -> std::result::Result<Predicate, String> {
    readable(collector, collector.title_field())
        .map_err(|_| "this collector's item names may not be searched".to_owned())?;
    Ok(Predicate {
        field: collector.title_field().to_owned(),
        op: super::schema::PredOp::Contains,
        value: Some(Json::String(text.to_owned())),
    })
}

fn search_items(ctx: &Ctx<'_>, args: &Json) -> Answer {
    let args: SearchArgs = parse(args)?;
    let collector = ctx.collector;
    keyed(collector)?;
    let mut conditions = args.conditions;
    check_predicates(collector, &conditions)?;
    if let Some(text) = args
        .text
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        conditions.push(title_predicate(collector, text)?);
    }
    let fields = chosen_fields(collector, args.fields.as_deref())?;
    let (sort_field, dir, text_sort) = match &args.sort {
        Some(sort) => {
            let virtual_column = matches!(sort.field.as_str(), "firstSeen" | "lastSeen");
            let text = if virtual_column {
                false
            } else {
                readable(collector, &sort.field)?.kind == FieldType::Text
            };
            (sort.field.as_str(), sort.dir.unwrap_or(SortDir::Desc), text)
        }
        None => ("firstSeen", SortDir::Desc, false),
    };
    let limit = limit_of(args.limit);
    let (total, rows) = item_rows(
        ctx,
        &conditions,
        args.watched_only,
        args.include_gone,
        |select| query::order_by(select, sort_field, dir, text_sort),
        limit,
    )?;
    let items: Vec<Json> = rows
        .iter()
        .map(|row| {
            let mut item = json!({
                "key": row.key,
                "title": title_of(collector, &row.key, &row.latest),
                "firstSeen": iso(row.first_seen),
                "lastSeen": iso(row.last_seen),
                "values": values_of(&row.latest, &fields),
            });
            if row.gone {
                item["gone"] = json!(true);
            }
            if row.watched {
                item["watched"] = json!(true);
            }
            item
        })
        .collect();
    Ok(json!({
        "matching": total,
        "shown": items.len(),
        "items": items,
        "units": units_of(&fields),
    }))
}

// ---- aggregate ------------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AggregateArgs {
    agg: Agg,
    #[serde(default)]
    field: Option<String>,
    #[serde(default)]
    group_by: Option<String>,
    #[serde(default, rename = "where")]
    conditions: Vec<Predicate>,
    #[serde(default)]
    limit: Option<u32>,
}

fn aggregate(ctx: &Ctx<'_>, args: &Json) -> Answer {
    let args: AggregateArgs = parse(args)?;
    let collector = ctx.collector;
    check_predicates(collector, &args.conditions)?;
    let field = match (args.agg, args.field.as_deref()) {
        (Agg::Count, _) => None,
        (Agg::Distinct, Some(name)) => Some(readable(collector, name)?),
        (_, Some(name)) => Some(numeric(collector, name)?),
        (agg, None) => {
            return Err(format!("{agg:?} needs a `field`").to_lowercase());
        }
    };
    let group = match args.group_by.as_deref() {
        Some(name) => Some(readable(collector, name)?),
        None => None,
    };
    let connection = ctx.store.conn();
    let groups = db(query::aggregate(
        &connection,
        collector,
        args.agg,
        field.map(|field| field.name.as_str()),
        group.map(|field| field.name.as_str()),
        &args.conditions,
        Some(limit_of(args.limit.or(Some(GROUP_ROWS)))),
    ))?;
    let unit = field.and_then(|field| field.unit.clone());
    if group.is_some() {
        let rows: Vec<Json> = groups
            .iter()
            .map(|(name, value)| json!({ "group": name, "value": number(*value) }))
            .collect();
        Ok(
            json!({ "agg": args.agg, "field": args.field, "groupBy": args.group_by, "unit": unit, "groups": rows }),
        )
    } else {
        let value = groups.first().map(|(_, value)| number(*value));
        Ok(json!({ "agg": args.agg, "field": args.field, "unit": unit, "value": value }))
    }
}

// ---- field_stats ----------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StatsArgs {
    field: String,
    #[serde(default, rename = "where")]
    conditions: Vec<Predicate>,
}

fn field_stats(ctx: &Ctx<'_>, args: &Json) -> Answer {
    let args: StatsArgs = parse(args)?;
    let collector = ctx.collector;
    let field = numeric(collector, &args.field)?;
    check_predicates(collector, &args.conditions)?;
    let mut select = Sql::new("SELECT ");
    query::field_expr("i", &field.name, &mut select);
    select.append(items_from(collector, &args.conditions, false, false));
    select.push(" LIMIT").bind(MAX_VALUES);
    let connection = ctx.store.conn();
    let values: Vec<Option<f64>> = db(select.rows(&connection, |row| row.get(0)))?;
    drop(connection);
    let mut values: Vec<f64> = values.into_iter().flatten().collect();
    if values.is_empty() {
        return Ok(json!({ "field": field.name, "count": 0 }));
    }
    values.sort_by(f64::total_cmp);
    let count = values.len() as f64;
    let sum: f64 = values.iter().sum();
    let mean = sum / count;
    let variance = values
        .iter()
        .map(|value| (value - mean).powi(2))
        .sum::<f64>()
        / count;
    let (low, high) = (values[0], values[values.len() - 1]);
    let width = (high - low) / BINS as f64;
    let mut bins = [0_usize; BINS];
    for value in &values {
        let index = if width > 0.0 {
            (((value - low) / width) as usize).min(BINS - 1)
        } else {
            0
        };
        bins[index] += 1;
    }
    let histogram: Vec<Json> = bins
        .iter()
        .enumerate()
        .map(|(index, count)| {
            json!({
                "from": number(low + width * index as f64),
                "to": number(low + width * (index + 1) as f64),
                "count": count,
            })
        })
        .collect();
    Ok(json!({
        "field": field.name,
        "unit": field.unit,
        "count": values.len(),
        "min": number(low),
        "p10": number(quantile(&values, 0.1)),
        "p25": number(quantile(&values, 0.25)),
        "median": number(quantile(&values, 0.5)),
        "p75": number(quantile(&values, 0.75)),
        "p90": number(quantile(&values, 0.9)),
        "max": number(high),
        "mean": number(mean),
        "stdDev": number(variance.sqrt()),
        "sum": number(sum),
        "histogram": histogram,
    }))
}

// ---- movers ---------------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MoversArgs {
    field: String,
    rank: Rank,
    #[serde(default)]
    window: Option<Window>,
    #[serde(default, rename = "where")]
    conditions: Vec<Predicate>,
    #[serde(default)]
    limit: Option<u32>,
}

fn movers(ctx: &Ctx<'_>, args: &Json) -> Answer {
    let args: MoversArgs = parse(args)?;
    let collector = ctx.collector;
    keyed(collector)?;
    let field = tracked(collector, &args.field)?;
    check_predicates(collector, &args.conditions)?;
    let window = args.window.unwrap_or(Window::Week);
    let connection = ctx.store.conn();
    let movements = db(query::ranking(
        &connection,
        collector,
        &field.name,
        args.rank,
        window.seconds(),
        ctx.now,
        &args.conditions,
        limit_of(args.limit),
    ))?;
    drop(connection);
    let rows: Vec<Json> = movements
        .iter()
        .map(|movement| {
            let mut row = json!({
                "key": movement.key,
                "title": title_of(collector, &movement.key, &movement.latest),
                "current": number(movement.current),
            });
            if args.rank == Rank::MostChanges {
                row["changes"] = json!(movement.delta as u32);
            } else if !matches!(args.rank, Rank::Highest | Rank::Lowest) {
                row["before"] = number(movement.from);
                row["change"] = number(movement.delta);
                row["changePercent"] = movement.percent.map_or(Json::Null, number);
            }
            row
        })
        .collect();
    Ok(json!({
        "field": field.name,
        "unit": field.unit,
        "rank": args.rank,
        "window": window,
        "rows": rows,
    }))
}

// ---- events ---------------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EventsArgs {
    #[serde(default)]
    kinds: Vec<EventKind>,
    #[serde(default)]
    field: Option<String>,
    #[serde(default)]
    direction: Option<Direction>,
    #[serde(default)]
    window: Option<Window>,
    #[serde(default, rename = "where")]
    conditions: Vec<Predicate>,
    #[serde(default)]
    limit: Option<u32>,
}

fn event_json(collector: &Collector, event: &query::EventRecord) -> Json {
    json!({
        "at": iso(event.at),
        "kind": query::kind_text(event.kind),
        "key": event.key,
        "title": title_of(collector, &event.key, &event.latest),
        "field": event.field,
        "old": event.old.as_ref().map(value_json),
        "new": event.new.as_ref().map(value_json),
    })
}

fn events(ctx: &Ctx<'_>, args: &Json) -> Answer {
    let args: EventsArgs = parse(args)?;
    let collector = ctx.collector;
    keyed(collector)?;
    check_predicates(collector, &args.conditions)?;
    let field = match args.field.as_deref() {
        Some(name) => Some(readable(collector, name)?.name.as_str()),
        None => None,
    };
    let window = args.window.unwrap_or(Window::Week);
    let connection = ctx.store.conn();
    let found = db(query::events(
        &connection,
        collector,
        &args.kinds,
        field,
        args.direction.map(|direction| direction == Direction::Up),
        ctx.now - window.seconds(),
        &args.conditions,
        None,
        limit_of(args.limit),
    ))?;
    drop(connection);
    let rows: Vec<Json> = found
        .iter()
        .map(|event| event_json(collector, event))
        .collect();
    Ok(json!({ "window": window, "newestFirst": true, "events": rows }))
}

// ---- item_history ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ItemArgs {
    #[serde(default)]
    key: Option<String>,
    #[serde(default)]
    title: Option<String>,
}

/// The one item the call names: by key, or by words of its title. Several matches are returned to
/// the model to choose from, as `Err` of a ready-made answer.
fn find_item(ctx: &Ctx<'_>, args: &ItemArgs) -> std::result::Result<ItemRow, Json> {
    let collector = ctx.collector;
    let message = |text: &str| json!({ "error": text });
    let conditions = match (&args.key, &args.title) {
        (Some(key), None) => vec![Predicate {
            field: collector.record.key.clone(),
            op: super::schema::PredOp::Eq,
            value: Some(Json::String(key.clone())),
        }],
        (None, Some(title)) => {
            vec![title_predicate(collector, title.trim()).map_err(|text| message(&text))?]
        }
        _ => return Err(message("give either `key` or `title`")),
    };
    let (total, rows) = item_rows(
        ctx,
        &conditions,
        false,
        true,
        |select| query::order_by(select, "lastSeen", SortDir::Desc, false),
        6,
    )
    .map_err(|text| message(&text))?;
    let exact = args.title.as_deref().and_then(|title| {
        let mut named = rows.iter().filter(|row| {
            title_of(collector, &row.key, &row.latest).eq_ignore_ascii_case(title.trim())
        });
        let first = named.next()?;
        named.next().is_none().then_some(first.key.clone())
    });
    match (total, exact) {
        (0, _) => Err(message("no item matches")),
        (1, _) => rows
            .into_iter()
            .next()
            .ok_or_else(|| message("no item matches")),
        (_, Some(key)) => rows
            .into_iter()
            .find(|row| row.key == key)
            .ok_or_else(|| message("no item matches")),
        _ => Err(json!({
            "error": "several items match; call again with the `key` of one of them",
            "matching": total,
            "matches": rows.iter().map(|row| json!({
                "key": row.key,
                "title": title_of(collector, &row.key, &row.latest),
            })).collect::<Vec<_>>(),
        })),
    }
}

fn item_history(ctx: &Ctx<'_>, args: &Json) -> Answer {
    let args: ItemArgs = parse(args)?;
    let collector = ctx.collector;
    keyed(collector)?;
    let item = match find_item(ctx, &args) {
        Ok(item) => item,
        Err(answer) => return Ok(answer),
    };
    let fields = default_fields(collector);
    let connection = ctx.store.conn();
    let mut history = Vec::new();
    for field in collector
        .tracked()
        .filter(|field| !field.sensitive && field.is_numeric())
    {
        let mut select = Sql::new("SELECT at, num FROM obs WHERE num IS NOT NULL AND collector =");
        select
            .bind(collector.id.clone())
            .push(" AND key =")
            .bind(item.key.clone());
        select.push(" AND field =").bind(field.name.clone());
        select.push(" ORDER BY at, rowid");
        let points: Vec<(i64, f64)> = select
            .rows(&connection, |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(|error| error.to_string())?;
        let (Some(first), Some(latest)) = (points.first(), points.last()) else {
            continue;
        };
        let (low, high) = points
            .iter()
            .fold((f64::MAX, f64::MIN), |(low, high), (_, value)| {
                (low.min(*value), high.max(*value))
            });
        history.push(json!({
            "field": field.name,
            "unit": field.unit,
            "first": number(first.1),
            "firstAt": iso(first.0),
            "latest": number(latest.1),
            "lowest": number(low),
            "highest": number(high),
            "changes": points.len() - 1,
            "points": sample(&points, MAX_POINTS)
                .iter()
                .map(|(at, value)| json!([iso(*at), number(*value)]))
                .collect::<Vec<_>>(),
        }));
    }
    let recent = db(query::events(
        &connection,
        collector,
        &[],
        None,
        None,
        0,
        &[],
        Some(&item.key),
        20,
    ))?;
    drop(connection);
    let events: Vec<Json> = recent
        .iter()
        .filter(|event| {
            event
                .field
                .as_deref()
                .is_none_or(|name| collector.field(name).is_some_and(|field| !field.sensitive))
        })
        .map(|event| event_json(collector, event))
        .collect();
    Ok(json!({
        "key": item.key,
        "title": title_of(collector, &item.key, &item.latest),
        "firstSeen": iso(item.first_seen),
        "lastSeen": iso(item.last_seen),
        "gone": item.gone,
        "watched": item.watched,
        "values": values_of(&item.latest, &fields),
        "units": units_of(&fields),
        "history": history,
        "recentEventsNewestFirst": events,
    }))
}

// ---- metric_history -------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Deserialize, serde::Serialize)]
enum HistoryRange {
    #[serde(rename = "7d")]
    Week,
    #[serde(rename = "30d")]
    Month,
    #[serde(rename = "90d")]
    Quarter,
    #[serde(rename = "1y")]
    Year,
    #[serde(rename = "all")]
    All,
}

impl HistoryRange {
    fn seconds(self) -> Option<i64> {
        match self {
            Self::Week => Some(7 * 86_400),
            Self::Month => Some(30 * 86_400),
            Self::Quarter => Some(90 * 86_400),
            Self::Year => Some(365 * 86_400),
            Self::All => None,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MetricArgs {
    metric: String,
    #[serde(default)]
    range: Option<HistoryRange>,
}

fn metric_history(ctx: &Ctx<'_>, args: &Json) -> Answer {
    let args: MetricArgs = parse(args)?;
    let collector = ctx.collector;
    let built_in = args.metric.starts_with('_');
    let declared = collector
        .metrics
        .iter()
        .find(|metric| metric.id == args.metric);
    if !built_in && !declared.is_some_and(|metric| metric_is_readable(collector, metric)) {
        return Err(format!(
            "there is no metric named `{}`; call describe_collector for the metrics",
            args.metric
        ));
    }
    let range = args.range.unwrap_or(HistoryRange::Month);
    let since = range.seconds().map(|seconds| ctx.now - seconds);
    let connection = ctx.store.conn();
    let mut groups = db(query::metric_series(
        &connection,
        &collector.id,
        &args.metric,
        since,
    ))?;
    drop(connection);
    groups.sort_by(|left, right| {
        let last = |series: &[(i64, f64)]| series.last().map_or(f64::MIN, |point| point.1);
        last(&right.1).total_cmp(&last(&left.1))
    });
    let series: Vec<Json> = groups
        .iter()
        .take(MAX_GROUPS)
        .filter_map(|(group, points)| {
            let (first, last) = (points.first()?, points.last()?);
            let (low, high) = points.iter().fold((f64::MAX, f64::MIN), |(low, high), (_, value)| {
                (low.min(*value), high.max(*value))
            });
            Some(json!({
                "group": group,
                "first": number(first.1),
                "latest": number(last.1),
                "lowest": number(low),
                "highest": number(high),
                "changePercent": (first.1 != 0.0).then(|| number((last.1 - first.1) / first.1.abs() * 100.0)),
                "readings": points.len(),
                "points": sample(points, MAX_POINTS)
                    .iter()
                    .map(|(at, value)| json!([iso(*at), number(*value)]))
                    .collect::<Vec<_>>(),
            }))
        })
        .collect();
    Ok(json!({
        "metric": args.metric,
        "label": declared.map(|metric| metric.label.as_str()),
        "unit": declared.and_then(|metric| metric.unit.as_deref()),
        "range": range,
        "groupsTotal": groups.len(),
        "series": series,
    }))
}

// ---- runs -----------------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RunsArgs {
    #[serde(default)]
    limit: Option<u32>,
}

fn runs(ctx: &Ctx<'_>, args: &Json) -> Answer {
    let args: RunsArgs = parse(args)?;
    let connection = ctx.store.conn();
    let rows = runs_on(&connection, &ctx.collector.id, limit_of(args.limit).min(20))
        .map_err(|error| error.to_string())?;
    let runs: Vec<Json> = rows
        .iter()
        .map(|run| {
            json!({
                "at": iso(run.finished),
                "seconds": run.finished - run.started,
                "status": run.status,
                "requests": run.requests,
                "records": run.records,
                "new": run.new,
                "changed": run.changed,
                "gone": run.gone,
                "skipped": run.skipped,
                "error": run.error.as_deref().map(clip),
            })
        })
        .collect();
    Ok(json!({ "newestFirst": true, "runs": runs }))
}

// ---- calculate ------------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CalculateArgs {
    expression: String,
}

const MAX_EXPRESSION: usize = 200;
const MAX_DEPTH: usize = 24;

struct Calculator<'a> {
    text: &'a [u8],
    at: usize,
    depth: usize,
}

impl Calculator<'_> {
    fn skip(&mut self) {
        while self.text.get(self.at).is_some_and(u8::is_ascii_whitespace) {
            self.at += 1;
        }
    }

    fn eat(&mut self, byte: u8) -> bool {
        self.skip();
        let found = self.text.get(self.at) == Some(&byte);
        if found {
            self.at += 1;
        }
        found
    }

    fn sum(&mut self) -> std::result::Result<f64, String> {
        let mut total = self.product()?;
        loop {
            if self.eat(b'+') {
                total += self.product()?;
            } else if self.eat(b'-') {
                total -= self.product()?;
            } else {
                return Ok(total);
            }
        }
    }

    fn product(&mut self) -> std::result::Result<f64, String> {
        let mut total = self.power()?;
        loop {
            if self.eat(b'*') {
                total *= self.power()?;
            } else if self.eat(b'/') {
                let divisor = self.power()?;
                if divisor == 0.0 {
                    return Err("division by zero".to_owned());
                }
                total /= divisor;
            } else {
                return Ok(total);
            }
        }
    }

    fn power(&mut self) -> std::result::Result<f64, String> {
        let base = self.unary()?;
        if self.eat(b'^') {
            Ok(base.powf(self.power()?))
        } else {
            Ok(base)
        }
    }

    fn unary(&mut self) -> std::result::Result<f64, String> {
        if self.eat(b'-') {
            return Ok(-self.unary()?);
        }
        if self.eat(b'+') {
            return self.unary();
        }
        if self.eat(b'(') {
            self.depth += 1;
            if self.depth > MAX_DEPTH {
                return Err("too many nested parentheses".to_owned());
            }
            let inner = self.sum()?;
            self.depth -= 1;
            return if self.eat(b')') {
                Ok(inner)
            } else {
                Err("a parenthesis is not closed".to_owned())
            };
        }
        self.skip();
        let start = self.at;
        while self
            .text
            .get(self.at)
            .is_some_and(|byte| byte.is_ascii_digit() || *byte == b'.')
        {
            self.at += 1;
        }
        std::str::from_utf8(&self.text[start..self.at])
            .ok()
            .and_then(|digits| digits.parse().ok())
            .ok_or_else(|| "expected a number".to_owned())
    }
}

/// Arithmetic the model should not do in its head: `+ - * / ^`, parentheses, decimals.
fn calculate(args: &Json) -> Answer {
    let args: CalculateArgs = parse(args)?;
    if args.expression.len() > MAX_EXPRESSION {
        return Err("the expression is too long".to_owned());
    }
    let mut calculator = Calculator {
        text: args.expression.as_bytes(),
        at: 0,
        depth: 0,
    };
    let result = calculator.sum()?;
    calculator.skip();
    if calculator.at != calculator.text.len() {
        return Err("only numbers, + - * / ^ and parentheses are allowed".to_owned());
    }
    if !result.is_finite() {
        return Err("the result is not a finite number".to_owned());
    }
    Ok(json!({ "expression": args.expression, "result": number(result) }))
}
