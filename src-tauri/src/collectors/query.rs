//! Reading what was collected: predicates, aggregates, metrics, rankings, feeds and item history,
//! all built from the closed grammar in `schema.rs`. Field names come from a validated collector
//! and are passed to SQLite as bound JSON paths, never spliced into the statement.

use std::collections::BTreeMap;

use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, params_from_iter};
use serde_json::Value as Json;

use super::schema::{Agg, Collector, EventKind, FieldType, PredOp, Predicate, Rank, SortDir};
use super::store::{sql, value_of};
use super::value::Value;
use crate::error::Result;

/// A statement under construction: text with `?` placeholders and the values bound to them, in order.
#[derive(Default)]
pub struct Sql {
    pub text: String,
    pub params: Vec<SqlValue>,
}

impl Sql {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            params: Vec::new(),
        }
    }

    pub fn push(&mut self, text: &str) -> &mut Self {
        self.text.push_str(text);
        self
    }

    pub fn bind(&mut self, value: impl Into<SqlValue>) -> &mut Self {
        self.text.push_str(" ?");
        self.params.push(value.into());
        self
    }

    pub fn append(&mut self, other: Sql) -> &mut Self {
        self.text.push_str(&other.text);
        self.params.extend(other.params);
        self
    }

    pub fn rows<T>(
        &self,
        connection: &Connection,
        map: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Vec<T>> {
        let mut statement = connection.prepare_cached(&self.text).map_err(sql)?;
        statement
            .query_map(params_from_iter(self.params.iter()), map)
            .map_err(sql)?
            .collect::<std::result::Result<_, _>>()
            .map_err(sql)
    }

    pub fn scalar<T: rusqlite::types::FromSql>(&self, connection: &Connection) -> Result<T> {
        connection
            .prepare_cached(&self.text)
            .map_err(sql)?
            .query_row(params_from_iter(self.params.iter()), |row| row.get(0))
            .map_err(sql)
    }
}

pub fn path(field: &str) -> SqlValue {
    SqlValue::Text(format!("$.{field}"))
}

/// `json_extract(<alias>.latest, '$.field')`, with the path bound.
pub fn field_expr(alias: &str, field: &str, out: &mut Sql) {
    out.push(&format!("json_extract({alias}.latest,"));
    out.bind(path(field));
    out.push(")");
}

fn like_escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn json_param(value: &Json, kind: FieldType) -> SqlValue {
    match (value, kind) {
        (Json::Number(number), _) => SqlValue::Real(number.as_f64().unwrap_or(0.0)),
        (Json::Bool(flag), _) => SqlValue::Integer(i64::from(*flag)),
        (Json::String(text), _) => SqlValue::Text(text.clone()),
        _ => SqlValue::Null,
    }
}

/// ` AND (...)` clauses for the predicates, over items aliased `alias`.
pub fn conditions(collector: &Collector, predicates: &[Predicate], alias: &str) -> Sql {
    let mut out = Sql::default();
    for predicate in predicates {
        let kind = collector
            .field(&predicate.field)
            .map_or(FieldType::Text, |field| field.kind);
        out.push(" AND (");
        match (predicate.op, &predicate.value) {
            (PredOp::Exists, _) => {
                field_expr(alias, &predicate.field, &mut out);
                out.push(" IS NOT NULL");
            }
            (PredOp::Missing, _) => {
                field_expr(alias, &predicate.field, &mut out);
                out.push(" IS NULL");
            }
            (PredOp::In, Some(Json::Array(values))) => {
                field_expr(alias, &predicate.field, &mut out);
                out.push(" IN (");
                for (index, value) in values.iter().enumerate() {
                    if index > 0 {
                        out.push(",");
                    }
                    out.bind(json_param(value, kind));
                }
                out.push(")");
            }
            (PredOp::Contains, Some(Json::String(text))) => {
                out.push("lower(");
                field_expr(alias, &predicate.field, &mut out);
                out.push(") LIKE");
                out.bind(format!("%{}%", like_escape(&text.to_lowercase())));
                out.push(" ESCAPE '\\'");
            }
            (PredOp::StartsWith, Some(Json::String(text))) => {
                out.push("lower(");
                field_expr(alias, &predicate.field, &mut out);
                out.push(") LIKE");
                out.bind(format!("{}%", like_escape(&text.to_lowercase())));
                out.push(" ESCAPE '\\'");
            }
            (op, Some(value)) => {
                field_expr(alias, &predicate.field, &mut out);
                out.push(match op {
                    PredOp::Ne => " !=",
                    PredOp::Gt => " >",
                    PredOp::Gte => " >=",
                    PredOp::Lt => " <",
                    PredOp::Lte => " <=",
                    _ => " =",
                });
                out.bind(json_param(value, kind));
            }
            (_, None) => {
                out.push("0");
            }
        }
        out.push(")");
    }
    out
}

pub fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    Some(if values.len() % 2 == 1 {
        values[middle]
    } else {
        f64::midpoint(values[middle - 1], values[middle])
    })
}

/// One aggregate over the current (not gone) items, optionally grouped by a text field. Groups
/// come back largest first, at most `limit` of them; an ungrouped aggregate is one row with an
/// empty group name.
pub fn aggregate(
    connection: &Connection,
    collector: &Collector,
    agg: Agg,
    field: Option<&str>,
    group_by: Option<&str>,
    predicates: &[Predicate],
    limit: Option<u32>,
) -> Result<Vec<(String, f64)>> {
    if agg == Agg::Median {
        return median_aggregate(connection, collector, field, group_by, predicates, limit);
    }
    let mut query = Sql::new("SELECT ");
    match group_by {
        Some(group) => field_expr("i", group, &mut query),
        None => {
            query.push("''");
        }
    }
    query.push(", ");
    match (agg, field) {
        (Agg::Count, _) => {
            query.push("COUNT(*)");
        }
        (Agg::Distinct, Some(field)) => {
            query.push("COUNT(DISTINCT ");
            field_expr("i", field, &mut query);
            query.push(")");
        }
        (other, Some(field)) => {
            query.push(match other {
                Agg::Sum => "SUM(",
                Agg::Avg => "AVG(",
                Agg::Min => "MIN(",
                _ => "MAX(",
            });
            query.push("CAST(");
            field_expr("i", field, &mut query);
            query.push(" AS REAL))");
        }
        _ => return Ok(Vec::new()),
    }
    query.push(" AS v FROM items i WHERE i.collector =");
    query.bind(collector.id.clone());
    query.push(" AND i.gone = 0");
    query.append(conditions(collector, predicates, "i"));
    if let Some(group) = group_by {
        query.push(" AND ");
        field_expr("i", group, &mut query);
        query.push(" IS NOT NULL GROUP BY ");
        field_expr("i", group, &mut query);
        query.push(" ORDER BY v DESC LIMIT");
        query.bind(i64::from(limit.unwrap_or(20)));
    }
    let rows = query.rows(connection, |row| {
        Ok((row.get::<_, SqlValue>(0)?, row.get::<_, Option<f64>>(1)?))
    })?;
    Ok(rows
        .into_iter()
        .filter_map(|(group, value)| Some((sql_text(&group), value?)))
        .collect())
}

fn sql_text(value: &SqlValue) -> String {
    match value {
        SqlValue::Text(text) => text.clone(),
        SqlValue::Integer(number) => number.to_string(),
        SqlValue::Real(number) => super::value::number_text(*number),
        _ => String::new(),
    }
}

fn median_aggregate(
    connection: &Connection,
    collector: &Collector,
    field: Option<&str>,
    group_by: Option<&str>,
    predicates: &[Predicate],
    limit: Option<u32>,
) -> Result<Vec<(String, f64)>> {
    let Some(field) = field else {
        return Ok(Vec::new());
    };
    let mut query = Sql::new("SELECT ");
    match group_by {
        Some(group) => field_expr("i", group, &mut query),
        None => {
            query.push("''");
        }
    }
    query.push(", CAST(");
    field_expr("i", field, &mut query);
    query.push(" AS REAL) FROM items i WHERE i.collector =");
    query.bind(collector.id.clone());
    query.push(" AND i.gone = 0 AND ");
    field_expr("i", field, &mut query);
    query.push(" IS NOT NULL");
    query.append(conditions(collector, predicates, "i"));
    let rows = query.rows(connection, |row| {
        Ok((row.get::<_, SqlValue>(0)?, row.get::<_, f64>(1)?))
    })?;
    let mut groups: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for (group, value) in rows {
        groups.entry(sql_text(&group)).or_default().push(value);
    }
    let mut out: Vec<(String, f64)> = groups
        .into_iter()
        .filter_map(|(group, mut values)| Some((group, median(&mut values)?)))
        .collect();
    out.sort_by(|left, right| right.1.total_cmp(&left.1));
    out.truncate(limit.unwrap_or(20) as usize);
    Ok(out)
}

/// Computes every declared metric over the current items and stores it for this run.
pub fn store_metrics(
    connection: &Connection,
    collector: &Collector,
    run_id: i64,
    at: i64,
) -> Result<()> {
    for metric in &collector.metrics {
        let rows = aggregate(
            connection,
            collector,
            metric.agg,
            metric.field.as_deref(),
            metric.group_by.as_deref(),
            &metric.conditions,
            metric.group_limit,
        )?;
        for (group, value) in rows {
            connection
                .execute(
                    "INSERT INTO metrics (collector, run, at, metric, grp, value) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    rusqlite::params![collector.id, run_id, at, metric.id, group, value],
                )
                .map_err(sql)?;
        }
    }
    Ok(())
}

/// One group's points, oldest first.
pub type GroupSeries = (String, Vec<(i64, f64)>);

/// A metric's history: one series per group (a single unnamed series when ungrouped), oldest first.
pub fn metric_series(
    connection: &Connection,
    collector_id: &str,
    metric: &str,
    since: Option<i64>,
) -> Result<Vec<GroupSeries>> {
    let since = since.unwrap_or(0);
    let rows: Vec<(String, i64, f64)> = if let Some(builtin) = metric.strip_prefix('_') {
        let column = match builtin {
            "items" => "records",
            "new" => "new_count",
            "changed" => "changed_count",
            "gone" => "gone_count",
            "requests" => "requests",
            "durationMs" => "(finished - started) * 1000",
            _ => return Ok(Vec::new()),
        };
        let mut query = Sql::new(&format!(
            "SELECT '', finished, CAST({column} AS REAL) FROM runs WHERE status != 'failed' AND collector ="
        ));
        query.bind(collector_id.to_owned());
        query
            .push(" AND finished >=")
            .bind(since)
            .push(" ORDER BY finished, id");
        query.rows(connection, |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?
    } else {
        let mut query = Sql::new("SELECT grp, at, value FROM metrics WHERE collector =");
        query.bind(collector_id.to_owned());
        query.push(" AND metric =").bind(metric.to_owned());
        query
            .push(" AND at >=")
            .bind(since)
            .push(" ORDER BY at, run");
        query.rows(connection, |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?
    };
    let mut groups: Vec<(String, Vec<(i64, f64)>)> = Vec::new();
    for (group, at, value) in rows {
        match groups.iter_mut().find(|(name, _)| *name == group) {
            Some((_, points)) => points.push((at, value)),
            None => groups.push((group, vec![(at, value)])),
        }
    }
    Ok(groups)
}

/// How one item's tracked field moved: from the value it had at the start of the window (or, for an
/// item first recorded inside the window, its first recorded value) to its current value.
#[derive(Debug, Clone, PartialEq)]
pub struct Movement {
    pub key: String,
    pub latest: Json,
    pub current: f64,
    pub from: f64,
    pub delta: f64,
    pub percent: Option<f64>,
}

fn latest_map(text: &str) -> Json {
    serde_json::from_str(text).unwrap_or(Json::Null)
}

/// Items ranked by how a tracked number field moved over a window or by its extremes.
#[allow(clippy::too_many_arguments)]
pub fn ranking(
    connection: &Connection,
    collector: &Collector,
    field: &str,
    rank: Rank,
    window_seconds: i64,
    now: i64,
    predicates: &[Predicate],
    limit: u32,
) -> Result<Vec<Movement>> {
    match rank {
        Rank::DropPct | Rank::RisePct | Rank::DropAbs | Rank::RiseAbs => movers(
            connection,
            collector,
            field,
            rank,
            window_seconds,
            now,
            predicates,
            limit,
        ),
        Rank::AtLow | Rank::AtHigh => {
            extremes(connection, collector, field, rank, predicates, limit)
        }
        Rank::Highest | Rank::Lowest => {
            by_value(connection, collector, field, rank, predicates, limit)
        }
        Rank::MostChanges => most_changes(
            connection,
            collector,
            field,
            window_seconds,
            now,
            predicates,
            limit,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn movers(
    connection: &Connection,
    collector: &Collector,
    field: &str,
    rank: Rank,
    window_seconds: i64,
    now: i64,
    predicates: &[Predicate],
    limit: u32,
) -> Result<Vec<Movement>> {
    let falling = matches!(rank, Rank::DropPct | Rank::DropAbs);
    let by_percent = matches!(rank, Rank::DropPct | Rank::RisePct);
    let mut query = Sql::new("WITH c AS (SELECT i.key AS key, i.latest AS latest, CAST(");
    field_expr("i", field, &mut query);
    query.push(" AS REAL) AS cur, COALESCE((SELECT o.num FROM obs o WHERE o.collector = i.collector AND o.key = i.key AND o.field =");
    query.bind(field.to_owned());
    query.push(" AND o.at <=").bind(now - window_seconds);
    query.push(" ORDER BY o.at DESC, o.rowid DESC LIMIT 1), (SELECT o.num FROM obs o WHERE o.collector = i.collector AND o.key = i.key AND o.field =");
    query.bind(field.to_owned());
    query
        .push(" ORDER BY o.at ASC, o.rowid ASC LIMIT 1)) AS base FROM items i WHERE i.collector =");
    query.bind(collector.id.clone());
    query.push(" AND i.gone = 0");
    query.append(conditions(collector, predicates, "i"));
    query.push(") SELECT key, latest, cur, base, cur - base, (cur - base) * 100.0 / ABS(base) FROM c WHERE cur IS NOT NULL AND base IS NOT NULL AND base != 0 AND cur - base ");
    query.push(if falling { "< -1e-9" } else { "> 1e-9" });
    query.push(match (by_percent, falling) {
        (true, true) => " ORDER BY 6 ASC",
        (true, false) => " ORDER BY 6 DESC",
        (false, true) => " ORDER BY 5 ASC",
        (false, false) => " ORDER BY 5 DESC",
    });
    query.push(", key LIMIT").bind(i64::from(limit));
    query.rows(connection, |row| {
        Ok(Movement {
            key: row.get(0)?,
            latest: latest_map(&row.get::<_, String>(1)?),
            current: row.get(2)?,
            from: row.get(3)?,
            delta: row.get(4)?,
            percent: row.get(5)?,
        })
    })
}

fn extremes(
    connection: &Connection,
    collector: &Collector,
    field: &str,
    rank: Rank,
    predicates: &[Predicate],
    limit: u32,
) -> Result<Vec<Movement>> {
    let low = rank == Rank::AtLow;
    let mut query = Sql::new("SELECT i.key, i.latest, CAST(");
    field_expr("i", field, &mut query);
    query.push(" AS REAL) AS cur, s.mn, s.mx FROM items i JOIN (SELECT key, MIN(num) AS mn, MAX(num) AS mx, COUNT(DISTINCT num) AS n FROM obs WHERE collector =");
    query.bind(collector.id.clone());
    query.push(" AND field =").bind(field.to_owned());
    query.push(" AND num IS NOT NULL GROUP BY key) s ON s.key = i.key WHERE i.collector =");
    query.bind(collector.id.clone());
    query.push(" AND i.gone = 0 AND s.n >= 2 AND cur IS NOT NULL AND ");
    query.push(if low {
        "cur <= s.mn + 1e-9"
    } else {
        "cur >= s.mx - 1e-9"
    });
    query.append(conditions(collector, predicates, "i"));
    // Relative, so a cheap item's halving outranks a dear one's small dip; from zero, any move is
    // the largest there is.
    query.push(if low {
        " ORDER BY (s.mx - cur) / MAX(ABS(s.mx), 1e-9) DESC, i.key LIMIT"
    } else {
        " ORDER BY (cur - s.mn) / MAX(ABS(s.mn), 1e-9) DESC, i.key LIMIT"
    });
    query.bind(i64::from(limit));
    query.rows(connection, |row| {
        let current: f64 = row.get(2)?;
        let (minimum, maximum): (f64, f64) = (row.get(3)?, row.get(4)?);
        let from = if low { maximum } else { minimum };
        let delta = current - from;
        Ok(Movement {
            key: row.get(0)?,
            latest: latest_map(&row.get::<_, String>(1)?),
            current,
            from,
            delta,
            percent: (from != 0.0).then(|| delta * 100.0 / from.abs()),
        })
    })
}

/// The items whose current value of `field` is the largest (or smallest), however often it was
/// seen: the answer a list needs on the first run, before anything has moved.
fn by_value(
    connection: &Connection,
    collector: &Collector,
    field: &str,
    rank: Rank,
    predicates: &[Predicate],
    limit: u32,
) -> Result<Vec<Movement>> {
    let mut query = Sql::new("SELECT i.key, i.latest, CAST(");
    field_expr("i", field, &mut query);
    query.push(" AS REAL) AS cur FROM items i WHERE i.collector =");
    query.bind(collector.id.clone());
    query.push(" AND i.gone = 0 AND cur IS NOT NULL");
    query.append(conditions(collector, predicates, "i"));
    query.push(if rank == Rank::Lowest {
        " ORDER BY cur ASC, i.key LIMIT"
    } else {
        " ORDER BY cur DESC, i.key LIMIT"
    });
    query.bind(i64::from(limit));
    query.rows(connection, |row| {
        let current: f64 = row.get(2)?;
        Ok(Movement {
            key: row.get(0)?,
            latest: latest_map(&row.get::<_, String>(1)?),
            current,
            from: current,
            delta: 0.0,
            percent: None,
        })
    })
}

fn most_changes(
    connection: &Connection,
    collector: &Collector,
    field: &str,
    window_seconds: i64,
    now: i64,
    predicates: &[Predicate],
    limit: u32,
) -> Result<Vec<Movement>> {
    let mut query = Sql::new("SELECT i.key, i.latest, CAST(");
    field_expr("i", field, &mut query);
    query.push(
        " AS REAL), c.n FROM items i JOIN (SELECT key, COUNT(*) AS n FROM obs WHERE collector =",
    );
    query.bind(collector.id.clone());
    query.push(" AND field =").bind(field.to_owned());
    query.push(" AND at >").bind(now - window_seconds);
    query.push(
        " AND rowid != (SELECT MIN(first.rowid) FROM obs first WHERE first.collector = obs.collector AND first.key = obs.key AND first.field = obs.field)",
    );
    query.push(" GROUP BY key HAVING n > 0) c ON c.key = i.key WHERE i.collector =");
    query.bind(collector.id.clone());
    query.push(" AND i.gone = 0");
    query.append(conditions(collector, predicates, "i"));
    query
        .push(" ORDER BY c.n DESC, i.key LIMIT")
        .bind(i64::from(limit));
    query.rows(connection, |row| {
        let count: f64 = row.get::<_, i64>(3)? as f64;
        Ok(Movement {
            key: row.get(0)?,
            latest: latest_map(&row.get::<_, String>(1)?),
            current: row.get::<_, Option<f64>>(2)?.unwrap_or(0.0),
            from: 0.0,
            delta: count,
            percent: None,
        })
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct EventRecord {
    pub key: String,
    pub kind: EventKind,
    pub field: Option<String>,
    pub at: i64,
    pub old: Option<Value>,
    pub new: Option<Value>,
    pub latest: Json,
}

pub fn parse_kind(kind: &str) -> EventKind {
    match kind {
        "new" => EventKind::New,
        "gone" => EventKind::Gone,
        "back" => EventKind::Back,
        _ => EventKind::Changed,
    }
}

pub fn kind_text(kind: EventKind) -> &'static str {
    match kind {
        EventKind::New => "new",
        EventKind::Changed => "changed",
        EventKind::Gone => "gone",
        EventKind::Back => "back",
    }
}

#[allow(clippy::too_many_arguments)]
pub fn events(
    connection: &Connection,
    collector: &Collector,
    kinds: &[EventKind],
    field: Option<&str>,
    rising: Option<bool>,
    since: i64,
    predicates: &[Predicate],
    key: Option<&str>,
    limit: u32,
) -> Result<Vec<EventRecord>> {
    let mut query = Sql::new(
        "SELECT e.key, e.kind, e.field, e.at, e.old_num, e.new_num, e.old_txt, e.new_txt, i.latest
         FROM events e JOIN items i ON i.collector = e.collector AND i.key = e.key WHERE e.collector =",
    );
    query.bind(collector.id.clone());
    query.push(" AND e.at >=").bind(since);
    if !kinds.is_empty() {
        query.push(" AND e.kind IN (");
        for (index, kind) in kinds.iter().enumerate() {
            if index > 0 {
                query.push(",");
            }
            query.bind(kind_text(*kind).to_owned());
        }
        query.push(")");
    }
    if let Some(field) = field {
        query.push(" AND e.field =").bind(field.to_owned());
    }
    match rising {
        Some(true) => {
            query.push(" AND e.new_num > e.old_num");
        }
        Some(false) => {
            query.push(" AND e.new_num < e.old_num");
        }
        None => {}
    }
    if let Some(key) = key {
        query.push(" AND e.key =").bind(key.to_owned());
    }
    query.append(conditions(collector, predicates, "i"));
    query
        .push(" ORDER BY e.at DESC, e.id DESC LIMIT")
        .bind(i64::from(limit));
    query.rows(connection, |row| {
        Ok(EventRecord {
            key: row.get(0)?,
            kind: parse_kind(&row.get::<_, String>(1)?),
            field: row.get(2)?,
            at: row.get(3)?,
            old: event_value(row.get(4)?, row.get(6)?),
            new: event_value(row.get(5)?, row.get(7)?),
            latest: latest_map(&row.get::<_, String>(8)?),
        })
    })
}

fn event_value(num: Option<f64>, txt: Option<String>) -> Option<Value> {
    match (num, txt) {
        (None, None) => None,
        (num, txt) => Some(value_of(num, txt)),
    }
}

/// Order for a table: a record field or a virtual column.
pub fn order_by(query: &mut Sql, field: &str, dir: SortDir, text: bool) {
    let direction = if dir == SortDir::Asc { "ASC" } else { "DESC" };
    match field {
        "firstSeen" => {
            query.push(&format!(" ORDER BY i.first_seen {direction}, i.key"));
        }
        "lastSeen" => {
            query.push(&format!(" ORDER BY i.last_seen {direction}, i.key"));
        }
        _ => {
            query.push(" ORDER BY (");
            field_expr("i", field, query);
            query.push(" IS NULL), ");
            field_expr("i", field, query);
            if text {
                query.push(" COLLATE NOCASE");
            }
            query.push(&format!(" {direction}, i.key"));
        }
    }
}
