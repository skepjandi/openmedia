//! A profile's collected data in one SQLite file: the collectors the user's assistant wrote, what
//! each collector did, every item with the changes to its tracked fields, per-run metrics, the
//! user's watched items and the Pro sinks with their delivery queue. Design: `docs/wiki/collectors.md`.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use rusqlite::functions::FunctionFlags;
use rusqlite::types::{Value as SqlValue, ValueRef};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};

use super::query;
use super::read::Rec;
use super::schema::{Collector, EventKind};
use super::value::Value;
use crate::error::{Error, Result};

/// After this many failed runs in a row a collector pauses until the user resumes it.
pub const MAX_FAILURES: u32 = 3;
pub const SCHEMA_VERSION: i64 = 12;
/// The first version with the tables the collectors use now; older files are rebuilt.
const REBUILD_BELOW: i64 = 10;
pub const OUTBOX_CAP: i64 = 10_000;
const MAX_RUNS_KEPT: i64 = 500;
const EPSILON: f64 = 1e-9;

pub struct Store {
    connection: Mutex<Connection>,
}

pub fn sql(error: rusqlite::Error) -> Error {
    Error::Collector(format!("the collector store failed: {error}"))
}

/// What a collector did and whether it is switched on.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub id: String,
    pub enabled: bool,
    /// Shown on the My collectors page: added from the library, or switched on once.
    pub added: bool,
    pub interval_minutes: Option<u32>,
    pub last_run: Option<i64>,
    pub next_due: i64,
    pub failures: u32,
    pub paused: bool,
    pub last_error: Option<String>,
    pub last_status: Option<String>,
    /// True once a run succeeded: later runs report `new` items.
    pub baseline_done: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RunStatus {
    Ok,
    Partial,
}

impl RunStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Partial => "partial",
        }
    }
}

/// An item's key, its latest values, and when it was first and last seen.
pub type CurrentItem = (String, HashMap<String, Value>, i64, i64);

#[derive(Debug, Clone)]
pub struct RunInput {
    pub started: i64,
    pub finished: i64,
    pub status: RunStatus,
    pub requests: u32,
    pub skipped: u32,
    /// The crawl read every page, so items that were not seen are gone.
    pub complete: bool,
    pub interval_minutes: u32,
    pub retention_days: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Applied {
    pub run_id: i64,
    pub new: u32,
    pub changed: u32,
    pub gone: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunRow {
    pub id: i64,
    pub started: i64,
    pub finished: i64,
    pub status: String,
    pub requests: u32,
    pub records: u32,
    pub new: u32,
    pub changed: u32,
    pub gone: u32,
    pub skipped: u32,
    pub error: Option<String>,
}

/// One change to a tracked value, as it is kept, exported and sent to sinks.
#[derive(Debug, Clone, PartialEq)]
pub struct Observation {
    pub key: String,
    pub field: String,
    pub at: i64,
    pub value: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SinkConfig {
    pub id: uuid::Uuid,
    pub collector_id: String,
    pub kind: SinkKind,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub username: String,
    pub table: String,
    pub fields: Vec<String>,
    pub include_sensitive: bool,
    pub header_name: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SinkKind {
    Http,
    Postgres,
    Mysql,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SinkState {
    pub config: SinkConfig,
    pub enabled: bool,
    pub last_error: Option<String>,
    pub retry_at: i64,
    pub dropped_count: i64,
    #[serde(skip)]
    pub secret_id: uuid::Uuid,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutboxRow {
    pub sequence: i64,
    pub collector_id: String,
    pub key: String,
    pub field: String,
    pub at: i64,
    pub value: Value,
    pub attempts: u32,
}

const DDL: &str = "
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE defs (id TEXT PRIMARY KEY, json TEXT NOT NULL);
CREATE TABLE state (
    id TEXT PRIMARY KEY,
    enabled INTEGER NOT NULL DEFAULT 0,
    added INTEGER NOT NULL DEFAULT 0,
    interval_minutes INTEGER,
    last_run INTEGER,
    next_due INTEGER NOT NULL DEFAULT 0,
    failures INTEGER NOT NULL DEFAULT 0,
    paused INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    last_status TEXT,
    baseline_done INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    collector TEXT NOT NULL,
    started INTEGER NOT NULL,
    finished INTEGER NOT NULL,
    status TEXT NOT NULL,
    requests INTEGER NOT NULL,
    records INTEGER NOT NULL,
    new_count INTEGER NOT NULL,
    changed_count INTEGER NOT NULL,
    gone_count INTEGER NOT NULL,
    skipped INTEGER NOT NULL,
    error TEXT
);
CREATE INDEX runs_by_collector ON runs (collector, started);
CREATE TABLE items (
    collector TEXT NOT NULL,
    key TEXT NOT NULL,
    first_seen INTEGER NOT NULL,
    last_seen INTEGER NOT NULL,
    seen_run INTEGER NOT NULL,
    gone INTEGER NOT NULL DEFAULT 0,
    latest TEXT NOT NULL,
    PRIMARY KEY (collector, key)
) WITHOUT ROWID;
CREATE TABLE obs (
    collector TEXT NOT NULL,
    key TEXT NOT NULL,
    field TEXT NOT NULL,
    at INTEGER NOT NULL,
    num REAL,
    txt TEXT
);
CREATE INDEX obs_by_item ON obs (collector, key, field, at);
CREATE INDEX obs_by_time ON obs (collector, field, at);
CREATE TABLE events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    collector TEXT NOT NULL,
    run INTEGER NOT NULL,
    at INTEGER NOT NULL,
    key TEXT NOT NULL,
    kind TEXT NOT NULL,
    field TEXT,
    old_num REAL,
    new_num REAL,
    old_txt TEXT,
    new_txt TEXT
);
CREATE INDEX events_by_time ON events (collector, at);
CREATE INDEX events_by_item ON events (collector, key, at);
CREATE TABLE metrics (
    collector TEXT NOT NULL,
    run INTEGER NOT NULL,
    at INTEGER NOT NULL,
    metric TEXT NOT NULL,
    grp TEXT NOT NULL DEFAULT '',
    value REAL NOT NULL
);
CREATE INDEX metrics_by_metric ON metrics (collector, metric, at);
CREATE TABLE watch (
    collector TEXT NOT NULL,
    key TEXT NOT NULL,
    added INTEGER NOT NULL,
    PRIMARY KEY (collector, key)
) WITHOUT ROWID;
CREATE TABLE sinks (
    id TEXT PRIMARY KEY,
    collector_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    host TEXT NOT NULL,
    port INTEGER NOT NULL,
    database_name TEXT NOT NULL,
    username TEXT NOT NULL,
    table_name TEXT NOT NULL,
    fields_json TEXT NOT NULL,
    include_sensitive INTEGER NOT NULL DEFAULT 0,
    secret_id TEXT NOT NULL,
    header_name TEXT,
    enabled INTEGER NOT NULL DEFAULT 1,
    last_error TEXT,
    retry_at INTEGER NOT NULL DEFAULT 0,
    dropped_count INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE outbox (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    sink_id TEXT NOT NULL,
    collector_id TEXT NOT NULL,
    entity_key TEXT NOT NULL,
    field TEXT NOT NULL,
    at INTEGER NOT NULL,
    num REAL,
    txt TEXT,
    attempts INTEGER NOT NULL DEFAULT 0,
    FOREIGN KEY(sink_id) REFERENCES sinks(id) ON DELETE CASCADE
);
CREATE INDEX outbox_by_sink ON outbox (sink_id, sequence);
CREATE TABLE alert_rules (
    collector TEXT PRIMARY KEY,
    rule_json TEXT NOT NULL,
    was_active INTEGER NOT NULL DEFAULT 0,
    last_notified INTEGER
);
CREATE TABLE local_widgets (
    id TEXT PRIMARY KEY,
    json TEXT NOT NULL,
    position INTEGER NOT NULL
);
";

/// Tables version 12 added. `IF NOT EXISTS`: see `migrate`.
const ADDED_IN_12: &str = "
CREATE TABLE IF NOT EXISTS alert_rules (
    collector TEXT PRIMARY KEY,
    rule_json TEXT NOT NULL,
    was_active INTEGER NOT NULL DEFAULT 0,
    last_notified INTEGER
);
CREATE TABLE IF NOT EXISTS local_widgets (
    id TEXT PRIMARY KEY,
    json TEXT NOT NULL,
    position INTEGER NOT NULL
);
";

/// Brings the tables to `SCHEMA_VERSION`. The caller's transaction makes it all or nothing.
///
/// Before it did, an app killed while it set the file up left tables behind with the old version
/// number, and every later start failed on the first one that already existed. So each step also
/// accepts a file it was interrupted in.
fn migrate(transaction: &Transaction<'_>) -> Result<()> {
    let version: i64 = transaction
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(sql)?;
    if version > SCHEMA_VERSION {
        return Err(Error::UnsupportedVersion(
            u32::try_from(version).unwrap_or(u32::MAX),
        ));
    }
    if version == SCHEMA_VERSION {
        return Ok(());
    }
    if version < REBUILD_BELOW {
        for table in tables(transaction)? {
            transaction
                .execute_batch(&format!("DROP TABLE IF EXISTS \"{table}\";"))
                .map_err(sql)?;
        }
        transaction.execute_batch(DDL).map_err(sql)?;
    } else {
        if version == 10 {
            let has_added = transaction
                .prepare("SELECT 1 FROM pragma_table_info('state') WHERE name = 'added'")
                .and_then(|mut statement| statement.exists([]))
                .map_err(sql)?;
            if !has_added {
                transaction
                    .execute_batch("ALTER TABLE state ADD COLUMN added INTEGER NOT NULL DEFAULT 0;")
                    .map_err(sql)?;
            }
            transaction
                .execute_batch(
                    "UPDATE state SET added = 1 WHERE enabled = 1 OR last_run IS NOT NULL;",
                )
                .map_err(sql)?;
        }
        transaction.execute_batch(ADDED_IN_12).map_err(sql)?;
    }
    transaction
        .execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))
        .map_err(sql)
}

fn tables(connection: &Connection) -> Result<Vec<String>> {
    connection
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\'",
        )
        .and_then(|mut statement| {
            statement
                .query_map([], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()
        })
        .map_err(sql)
}

/// SQLite's own `lower()` changes ASCII letters only, so a search for "école" or "москва" never
/// found "École" or "Москва". This one folds what Rust folds in the text it is compared with.
fn fold_case_like_rust(connection: &Connection) -> Result<()> {
    connection
        .create_scalar_function(
            "lower",
            1,
            FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
            |context| {
                Ok(match context.get_raw(0) {
                    ValueRef::Text(text) => {
                        SqlValue::Text(String::from_utf8_lossy(text).to_lowercase())
                    }
                    other => SqlValue::try_from(other)?,
                })
            },
        )
        .map_err(sql)
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Self::with(Connection::open(path).map_err(sql)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::with(Connection::open_in_memory().map_err(sql)?)
    }

    fn with(mut connection: Connection) -> Result<Self> {
        fold_case_like_rust(&connection)?;
        // The version is read under the write lock, so an app and a background run that open a new
        // file together do not both create it.
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(sql)?;
        migrate(&transaction)?;
        transaction.commit().map_err(sql)?;
        connection
            .execute_batch(
                "PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;",
            )
            .or_else(|_| connection.execute_batch("PRAGMA foreign_keys = ON;"))
            .map_err(sql)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    pub(super) fn conn(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

fn state_from(row: &rusqlite::Row<'_>) -> rusqlite::Result<State> {
    Ok(State {
        id: row.get(0)?,
        enabled: row.get(1)?,
        interval_minutes: row.get(2)?,
        last_run: row.get(3)?,
        next_due: row.get(4)?,
        failures: row.get(5)?,
        paused: row.get(6)?,
        last_error: row.get(7)?,
        last_status: row.get(8)?,
        baseline_done: row.get(9)?,
        added: row.get(10)?,
    })
}

const STATE_SELECT: &str =
    "SELECT id, enabled, interval_minutes, last_run, next_due, failures, paused,
    last_error, last_status, baseline_done, added FROM state";

/// State, definitions, runs and user choices.
impl Store {
    pub fn state(&self, id: &str) -> Result<State> {
        let found = self
            .conn()
            .query_row(&format!("{STATE_SELECT} WHERE id = ?1"), [id], state_from)
            .optional()
            .map_err(sql)?;
        Ok(found.unwrap_or_else(|| State {
            id: id.to_owned(),
            ..State::default()
        }))
    }

    pub fn enabled_ids(&self) -> Result<Vec<String>> {
        let conn = self.conn();
        let mut statement = conn
            .prepare("SELECT id FROM state WHERE enabled = 1")
            .map_err(sql)?;
        statement
            .query_map([], |row| row.get(0))
            .map_err(sql)?
            .collect::<std::result::Result<_, _>>()
            .map_err(sql)
    }

    pub fn set_enabled(&self, id: &str, enabled: bool, now: i64) -> Result<()> {
        self.conn()
            .execute(
                "INSERT INTO state (id, enabled, added, next_due) VALUES (?1, ?2, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET enabled = ?2,
                   added = CASE WHEN ?2 = 1 THEN 1 ELSE added END,
                   next_due = CASE WHEN ?2 = 1 THEN ?3 ELSE next_due END,
                   paused = CASE WHEN ?2 = 1 THEN 0 ELSE paused END,
                   failures = CASE WHEN ?2 = 1 THEN 0 ELSE failures END",
                params![id, enabled, now],
            )
            .map_err(sql)?;
        Ok(())
    }

    /// Puts a collector on the My collectors page, or takes it off and switches it off. What it
    /// collected stays, so adding it again picks up where it stopped.
    pub fn set_added(&self, id: &str, added: bool, now: i64) -> Result<()> {
        self.conn()
            .execute(
                "INSERT INTO state (id, added, next_due) VALUES (?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET added = ?2,
                   enabled = CASE WHEN ?2 = 1 THEN enabled ELSE 0 END",
                params![id, added, now],
            )
            .map_err(sql)?;
        Ok(())
    }

    pub fn set_interval(&self, id: &str, minutes: Option<u32>, now: i64) -> Result<()> {
        let connection = self.conn();
        connection
            .execute(
                "INSERT INTO state (id, interval_minutes, next_due) VALUES (?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET interval_minutes = ?2",
                params![id, minutes, now],
            )
            .map_err(sql)?;
        if let Some(minutes) = minutes {
            connection
                .execute(
                    "UPDATE state SET next_due = MIN(next_due, COALESCE(last_run, ?2) + ?3 * 60)
                     WHERE id = ?1 AND last_run IS NOT NULL",
                    params![id, now, minutes],
                )
                .map_err(sql)?;
        }
        Ok(())
    }

    pub fn resume(&self, id: &str, now: i64) -> Result<()> {
        self.conn()
            .execute(
                "UPDATE state SET paused = 0, failures = 0, next_due = ?2 WHERE id = ?1",
                params![id, now],
            )
            .map_err(sql)?;
        Ok(())
    }

    pub fn due(&self, now: i64) -> Result<Vec<String>> {
        let connection = self.conn();
        let mut statement = connection
            .prepare("SELECT id FROM state WHERE enabled = 1 AND paused = 0 AND next_due <= ?1 ORDER BY next_due, id")
            .map_err(sql)?;
        statement
            .query_map([now], |row| row.get(0))
            .map_err(sql)?
            .collect::<std::result::Result<_, _>>()
            .map_err(sql)
    }

    pub fn local_widgets(&self) -> Result<Vec<String>> {
        let connection = self.conn();
        let mut statement = connection
            .prepare("SELECT json FROM local_widgets ORDER BY position, id")
            .map_err(sql)?;
        statement
            .query_map([], |row| row.get(0))
            .map_err(sql)?
            .collect::<std::result::Result<_, _>>()
            .map_err(sql)
    }

    pub fn save_local_widget(&self, id: &str, json: &str) -> Result<()> {
        self.conn()
            .execute(
                "INSERT INTO local_widgets (id, json, position)
                 VALUES (?1, ?2, COALESCE((SELECT MAX(position) + 1 FROM local_widgets), 0))
                 ON CONFLICT(id) DO UPDATE SET json = excluded.json",
                params![id, json],
            )
            .map_err(sql)?;
        Ok(())
    }

    pub fn delete_local_widget(&self, id: &str) -> Result<()> {
        let mut connection = self.conn();
        let transaction = connection.transaction().map_err(sql)?;
        transaction
            .execute("DELETE FROM local_widgets WHERE id = ?1", [id])
            .map_err(sql)?;
        transaction
            .execute(
                "UPDATE local_widgets SET position = (
                    SELECT COUNT(*) FROM local_widgets AS before
                    WHERE before.position < local_widgets.position
                       OR (before.position = local_widgets.position AND before.id < local_widgets.id)
                )",
                [],
            )
            .map_err(sql)?;
        transaction.commit().map_err(sql)
    }

    pub fn reorder_local_widgets(&self, ids: &[String]) -> Result<()> {
        let mut connection = self.conn();
        let transaction = connection.transaction().map_err(sql)?;
        let current: std::collections::HashSet<String> = {
            let mut statement = transaction
                .prepare("SELECT id FROM local_widgets")
                .map_err(sql)?;
            statement
                .query_map([], |row| row.get(0))
                .map_err(sql)?
                .collect::<std::result::Result<_, _>>()
                .map_err(sql)?
        };
        let requested: std::collections::HashSet<&str> = ids.iter().map(String::as_str).collect();
        if current.len() != ids.len()
            || requested.len() != ids.len()
            || current.iter().any(|id| !requested.contains(id.as_str()))
        {
            return Err(Error::Collector(
                "widget order must contain every local widget once".into(),
            ));
        }
        for (position, id) in ids.iter().enumerate() {
            transaction
                .execute(
                    "UPDATE local_widgets SET position = ?1 WHERE id = ?2",
                    params![position as i64, id],
                )
                .map_err(sql)?;
        }
        transaction.commit().map_err(sql)
    }

    pub fn save_def(&self, id: &str, json: &str) -> Result<()> {
        self.conn()
            .execute(
                "INSERT INTO defs (id, json) VALUES (?1, ?2) ON CONFLICT(id) DO UPDATE SET json = ?2",
                params![id, json],
            )
            .map_err(sql)?;
        Ok(())
    }

    pub fn defs(&self) -> Result<Vec<String>> {
        let connection = self.conn();
        let mut statement = connection
            .prepare("SELECT json FROM defs ORDER BY id")
            .map_err(sql)?;
        statement
            .query_map([], |row| row.get(0))
            .map_err(sql)?
            .collect::<std::result::Result<_, _>>()
            .map_err(sql)
    }

    /// Replaces local definitions as one SQLite transaction. Collector readings and sinks are not
    /// backup data and are intentionally untouched.
    pub fn replace_local_defs(&self, definitions: &[(String, String)]) -> Result<()> {
        let mut connection = self.conn();
        let transaction = connection.transaction().map_err(sql)?;
        transaction
            .execute("DELETE FROM defs WHERE id LIKE 'local.%'", [])
            .map_err(sql)?;
        for (id, json) in definitions {
            transaction
                .execute(
                    "INSERT INTO defs (id, json) VALUES (?1, ?2)",
                    params![id, json],
                )
                .map_err(sql)?;
        }
        transaction.commit().map_err(sql)?;
        Ok(())
    }

    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        self.conn()
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()
            .map_err(sql)
    }

    pub fn set_meta(&self, key: &str, value: Option<&str>) -> Result<()> {
        let connection = self.conn();
        match value {
            Some(value) => connection.execute(
                "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = ?2",
                params![key, value],
            ),
            None => connection.execute("DELETE FROM meta WHERE key = ?1", [key]),
        }
        .map_err(sql)?;
        Ok(())
    }

    /// Deletes everything collected for `id`, keeping the definition, the switch and the sinks.
    pub fn clear_data(&self, id: &str) -> Result<()> {
        let mut connection = self.conn();
        let transaction = connection.transaction().map_err(sql)?;
        for table in ["items", "obs", "events", "metrics", "runs", "watch"] {
            transaction
                .execute(&format!("DELETE FROM {table} WHERE collector = ?1"), [id])
                .map_err(sql)?;
        }
        transaction
            .execute(
                "UPDATE state SET last_run = NULL, failures = 0, paused = 0, last_error = NULL,
                   last_status = NULL, baseline_done = 0, next_due = 0 WHERE id = ?1",
                [id],
            )
            .map_err(sql)?;
        transaction.commit().map_err(sql)
    }

    /// Deletes a local collector with its data and sinks; returns the sink secrets to forget.
    pub fn remove(&self, id: &str) -> Result<Vec<uuid::Uuid>> {
        let mut connection = self.conn();
        let transaction = connection.transaction().map_err(sql)?;
        let secrets: Vec<String> = {
            let mut statement = transaction
                .prepare("SELECT secret_id FROM sinks WHERE collector_id = ?1")
                .map_err(sql)?;
            statement
                .query_map([id], |row| row.get(0))
                .map_err(sql)?
                .collect::<std::result::Result<_, _>>()
                .map_err(sql)?
        };
        transaction
            .execute("DELETE FROM alert_rules WHERE collector = ?1", [id])
            .map_err(sql)?;
        for table in ["items", "obs", "events", "metrics", "runs", "watch"] {
            transaction
                .execute(&format!("DELETE FROM {table} WHERE collector = ?1"), [id])
                .map_err(sql)?;
        }
        transaction
            .execute("DELETE FROM outbox WHERE collector_id = ?1", [id])
            .map_err(sql)?;
        transaction
            .execute("DELETE FROM sinks WHERE collector_id = ?1", [id])
            .map_err(sql)?;
        transaction
            .execute("DELETE FROM state WHERE id = ?1", [id])
            .map_err(sql)?;
        transaction
            .execute("DELETE FROM defs WHERE id = ?1", [id])
            .map_err(sql)?;
        transaction.commit().map_err(sql)?;
        Ok(secrets
            .iter()
            .filter_map(|secret| uuid::Uuid::parse_str(secret).ok())
            .collect())
    }

    /// Copies `from`'s data to a new collector id (the fork of a bundled collector).
    pub fn clone_data(&self, from: &str, to: &str) -> Result<()> {
        let mut connection = self.conn();
        let transaction = connection.transaction().map_err(sql)?;
        let copies = [
            "INSERT INTO items (collector, key, first_seen, last_seen, seen_run, gone, latest)
             SELECT ?2, key, first_seen, last_seen, seen_run, gone, latest FROM items WHERE collector = ?1",
            "INSERT INTO obs (collector, key, field, at, num, txt)
             SELECT ?2, key, field, at, num, txt FROM obs WHERE collector = ?1",
            "INSERT INTO events (collector, run, at, key, kind, field, old_num, new_num, old_txt, new_txt)
             SELECT ?2, run, at, key, kind, field, old_num, new_num, old_txt, new_txt FROM events WHERE collector = ?1",
            "INSERT INTO metrics (collector, run, at, metric, grp, value)
             SELECT ?2, run, at, metric, grp, value FROM metrics WHERE collector = ?1",
            "INSERT INTO runs (collector, started, finished, status, requests, records, new_count, changed_count, gone_count, skipped, error)
             SELECT ?2, started, finished, status, requests, records, new_count, changed_count, gone_count, skipped, error FROM runs WHERE collector = ?1",
            "INSERT INTO watch (collector, key, added) SELECT ?2, key, added FROM watch WHERE collector = ?1",
        ];
        for statement in copies {
            transaction
                .execute(statement, params![from, to])
                .map_err(sql)?;
        }
        transaction
            .execute(
                "INSERT INTO state (id, enabled, interval_minutes, last_run, next_due, failures, paused, last_error, last_status, baseline_done)
                 SELECT ?2, 0, interval_minutes, last_run, next_due, 0, 0, NULL, last_status, baseline_done FROM state WHERE id = ?1
                 ON CONFLICT(id) DO NOTHING",
                params![from, to],
            )
            .map_err(sql)?;
        transaction.commit().map_err(sql)
    }

    /// Records a failed run. `retry_in_seconds` is when the scheduler tries again.
    pub fn record_failure(
        &self,
        id: &str,
        error: &str,
        started: i64,
        finished: i64,
        requests: u32,
        retry_in_seconds: i64,
    ) -> Result<()> {
        let mut connection = self.conn();
        let transaction = connection.transaction().map_err(sql)?;
        let message: String = error.chars().take(300).collect();
        transaction
            .execute(
                "INSERT INTO runs (collector, started, finished, status, requests, records, new_count, changed_count, gone_count, skipped, error)
                 VALUES (?1, ?2, ?3, 'failed', ?4, 0, 0, 0, 0, 0, ?5)",
                params![id, started, finished, requests, message],
            )
            .map_err(sql)?;
        transaction
            .execute(
                "INSERT INTO state (id, last_run, next_due, failures, last_error, last_status)
                 VALUES (?1, ?2, ?3, 1, ?4, 'failed')
                 ON CONFLICT(id) DO UPDATE SET last_run = ?2, next_due = ?3, failures = failures + 1,
                   last_error = ?4, last_status = 'failed',
                   paused = CASE WHEN failures + 1 >= ?5 THEN 1 ELSE paused END",
                params![id, finished, finished + retry_in_seconds, message, MAX_FAILURES],
            )
            .map_err(sql)?;
        transaction.commit().map_err(sql)
    }

    pub fn run_count(&self, id: &str) -> Result<u32> {
        run_count_on(&self.conn(), id)
    }

    pub fn item_count(&self, id: &str) -> Result<u32> {
        item_count_on(&self.conn(), id)
    }

    pub fn first_run(&self, id: &str) -> Result<Option<i64>> {
        self.conn()
            .query_row(
                "SELECT MIN(finished) FROM runs WHERE collector = ?1 AND status != 'failed'",
                [id],
                |row| row.get(0),
            )
            .map_err(sql)
    }

    pub fn watch_count(&self, id: &str) -> Result<u32> {
        self.conn()
            .query_row(
                "SELECT COUNT(*) FROM watch WHERE collector = ?1",
                [id],
                |row| row.get(0),
            )
            .map_err(sql)
    }

    pub fn set_watched(&self, id: &str, key: &str, watched: bool, now: i64) -> Result<()> {
        let connection = self.conn();
        if watched {
            connection.execute(
                "INSERT OR IGNORE INTO watch (collector, key, added) SELECT ?1, ?2, ?3
                 WHERE EXISTS (SELECT 1 FROM items WHERE collector = ?1 AND key = ?2)",
                params![id, key, now],
            )
        } else {
            connection.execute(
                "DELETE FROM watch WHERE collector = ?1 AND key = ?2",
                params![id, key],
            )
        }
        .map_err(sql)?;
        Ok(())
    }
}

fn latest_json(record: &Rec) -> Map<String, Json> {
    record
        .values
        .iter()
        .map(|(name, value)| (name.clone(), value.to_json()))
        .collect()
}

fn same(old: &Json, new: &Json) -> bool {
    match (old.as_f64(), new.as_f64()) {
        (Some(old), Some(new)) => (old - new).abs() < EPSILON,
        _ => old == new,
    }
}

fn split(value: &Value) -> (Option<f64>, Option<String>) {
    match value {
        Value::Num(number) => (Some(*number), None),
        Value::Bool(flag) => (Some(f64::from(u8::from(*flag))), None),
        Value::Text(text) => (None, Some(text.clone())),
    }
}

struct Writer<'a> {
    transaction: &'a rusqlite::Transaction<'a>,
    collector: &'a str,
    run_id: i64,
    at: i64,
    baseline: bool,
    emitted: Vec<Observation>,
    new: u32,
    changed: u32,
}

impl Writer<'_> {
    fn observe(&mut self, key: &str, field: &str, value: &Value) -> Result<()> {
        let (num, txt) = split(value);
        self.transaction
            .execute(
                "INSERT INTO obs (collector, key, field, at, num, txt) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![self.collector, key, field, self.at, num, txt],
            )
            .map_err(sql)?;
        self.emitted.push(Observation {
            key: key.to_owned(),
            field: field.to_owned(),
            at: self.at,
            value: value.clone(),
        });
        Ok(())
    }

    fn event(
        &self,
        key: &str,
        kind: EventKind,
        field: Option<&str>,
        old: Option<&Value>,
        new: Option<&Value>,
    ) -> Result<()> {
        let (old_num, old_txt) = old.map_or((None, None), split);
        let (new_num, new_txt) = new.map_or((None, None), split);
        self.transaction
            .execute(
                "INSERT INTO events (collector, run, at, key, kind, field, old_num, new_num, old_txt, new_txt)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![self.collector, self.run_id, self.at, key, kind_name(kind), field, old_num, new_num, old_txt, new_txt],
            )
            .map_err(sql)?;
        Ok(())
    }

    fn insert_item(&mut self, collector: &Collector, record: &Rec) -> Result<()> {
        let latest = Json::Object(latest_json(record)).to_string();
        self.transaction
            .execute(
                "INSERT INTO items (collector, key, first_seen, last_seen, seen_run, gone, latest)
                 VALUES (?1, ?2, ?3, ?3, ?4, 0, ?5)",
                params![self.collector, record.key, self.at, self.run_id, latest],
            )
            .map_err(sql)?;
        for field in collector.tracked() {
            if let Some(value) = record.values.get(&field.name) {
                self.observe(&record.key, &field.name, value)?;
            }
        }
        if !self.baseline {
            self.event(&record.key, EventKind::New, None, None, None)?;
            self.new += 1;
        }
        Ok(())
    }

    fn update_item(
        &mut self,
        collector: &Collector,
        record: &Rec,
        old: &Map<String, Json>,
        was_gone: bool,
    ) -> Result<()> {
        for field in collector.tracked() {
            let Some(value) = record.values.get(&field.name) else {
                continue;
            };
            let previous = old.get(&field.name);
            if previous.is_some_and(|previous| same(previous, &value.to_json())) {
                continue;
            }
            self.observe(&record.key, &field.name, value)?;
            if let Some(previous) = previous.and_then(Value::from_json) {
                self.event(
                    &record.key,
                    EventKind::Changed,
                    Some(&field.name),
                    Some(&previous),
                    Some(value),
                )?;
                self.changed += 1;
            }
        }
        if was_gone {
            self.event(&record.key, EventKind::Back, None, None, None)?;
        }
        let latest = Json::Object(latest_json(record)).to_string();
        self.transaction
            .execute(
                "UPDATE items SET last_seen = ?3, seen_run = ?4, gone = 0, latest = ?5 WHERE collector = ?1 AND key = ?2",
                params![self.collector, record.key, self.at, self.run_id, latest],
            )
            .map_err(sql)?;
        Ok(())
    }
}

fn kind_name(kind: EventKind) -> &'static str {
    match kind {
        EventKind::New => "new",
        EventKind::Changed => "changed",
        EventKind::Gone => "gone",
        EventKind::Back => "back",
    }
}

impl Store {
    /// Applies one run's records in a single transaction: updates items, writes a row for every
    /// changed tracked value, the events, the run summary, the metrics and the sink queue.
    pub fn apply_run(
        &self,
        collector: &Collector,
        records: &[Rec],
        input: &RunInput,
    ) -> Result<Applied> {
        self.apply_run_resuming(collector, records, input, None)
    }

    /// `apply_run`, with the `meta` entry that remembers where a resuming crawl stopped written
    /// in the same transaction: the cursor moves only if the records it covers were stored.
    pub fn apply_run_resuming(
        &self,
        collector: &Collector,
        records: &[Rec],
        input: &RunInput,
        cursors: Option<(&str, Option<&str>)>,
    ) -> Result<Applied> {
        let mut connection = self.conn();
        let transaction = connection.transaction().map_err(sql)?;
        let id = collector.id.as_str();
        let baseline: bool = transaction
            .query_row(
                "SELECT baseline_done FROM state WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()
            .map_err(sql)?
            .is_none_or(|done: bool| !done);
        transaction
            .execute(
                "INSERT INTO runs (collector, started, finished, status, requests, records, new_count, changed_count, gone_count, skipped)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, 0, 0, ?7)",
                params![id, input.started, input.finished, input.status.label(), input.requests, u32::try_from(records.len()).unwrap_or(u32::MAX), input.skipped],
            )
            .map_err(sql)?;
        let run_id = transaction.last_insert_rowid();
        let mut writer = Writer {
            transaction: &transaction,
            collector: id,
            run_id,
            at: input.finished,
            baseline,
            emitted: Vec::new(),
            new: 0,
            changed: 0,
        };
        for record in records {
            let existing: Option<(String, bool)> = writer
                .transaction
                .query_row(
                    "SELECT latest, gone FROM items WHERE collector = ?1 AND key = ?2",
                    params![id, record.key],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(sql)?;
            match existing {
                None => writer.insert_item(collector, record)?,
                Some((latest, was_gone)) => {
                    let old = match serde_json::from_str::<Json>(&latest) {
                        Ok(Json::Object(map)) => map,
                        _ => Map::new(),
                    };
                    writer.update_item(collector, record, &old, was_gone)?;
                }
            }
        }
        let gone = if input.complete {
            mark_gone(&writer, id, run_id)?
        } else {
            0
        };
        let (new, changed, emitted) = (
            writer.new,
            writer.changed,
            std::mem::take(&mut writer.emitted),
        );
        query::store_metrics(&transaction, collector, run_id, input.finished)?;
        transaction
            .execute(
                "UPDATE runs SET new_count = ?2, changed_count = ?3, gone_count = ?4 WHERE id = ?1",
                params![run_id, new, changed, gone],
            )
            .map_err(sql)?;
        transaction
            .execute(
                "INSERT INTO state (id, last_run, next_due, failures, paused, last_error, last_status, baseline_done)
                 VALUES (?1, ?2, ?3, 0, 0, NULL, ?4, 1)
                 ON CONFLICT(id) DO UPDATE SET last_run = ?2, next_due = ?3, failures = 0, paused = 0,
                   last_error = NULL, last_status = ?4, baseline_done = 1",
                params![id, input.finished, input.finished + i64::from(input.interval_minutes) * 60, input.status.label()],
            )
            .map_err(sql)?;
        enqueue(&transaction, collector, &emitted)?;
        prune(&transaction, id, input.finished, input.retention_days)?;
        if let Some((key, value)) = cursors {
            match value {
                Some(value) => transaction.execute(
                    "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = ?2",
                    params![key, value],
                ),
                None => transaction.execute("DELETE FROM meta WHERE key = ?1", [key]),
            }
            .map_err(sql)?;
        }
        transaction.commit().map_err(sql)?;
        Ok(Applied {
            run_id,
            new,
            changed,
            gone,
        })
    }
}

fn mark_gone(writer: &Writer<'_>, id: &str, run_id: i64) -> Result<u32> {
    let keys: Vec<String> = {
        let mut statement = writer
            .transaction
            .prepare("SELECT key FROM items WHERE collector = ?1 AND gone = 0 AND seen_run != ?2")
            .map_err(sql)?;
        statement
            .query_map(params![id, run_id], |row| row.get(0))
            .map_err(sql)?
            .collect::<std::result::Result<_, _>>()
            .map_err(sql)?
    };
    for key in &keys {
        writer
            .transaction
            .execute(
                "UPDATE items SET gone = 1 WHERE collector = ?1 AND key = ?2",
                params![id, key],
            )
            .map_err(sql)?;
        writer.event(key, EventKind::Gone, None, None, None)?;
    }
    Ok(u32::try_from(keys.len()).unwrap_or(u32::MAX))
}

fn prune(
    transaction: &rusqlite::Transaction<'_>,
    id: &str,
    now: i64,
    retention_days: u32,
) -> Result<()> {
    let cutoff = now - i64::from(retention_days) * 86_400;
    transaction
        .execute(
            "DELETE FROM obs WHERE collector = ?1 AND at < ?2 AND rowid NOT IN (
               SELECT MAX(rowid) FROM obs WHERE collector = ?1 GROUP BY key, field)",
            params![id, cutoff],
        )
        .map_err(sql)?;
    transaction
        .execute(
            "DELETE FROM events WHERE collector = ?1 AND at < ?2",
            params![id, cutoff],
        )
        .map_err(sql)?;
    transaction
        .execute(
            "DELETE FROM metrics WHERE collector = ?1 AND at < ?2",
            params![id, cutoff],
        )
        .map_err(sql)?;
    transaction
        .execute(
            "DELETE FROM runs WHERE collector = ?1 AND id NOT IN (
               SELECT id FROM runs WHERE collector = ?1 ORDER BY id DESC LIMIT ?2)",
            params![id, MAX_RUNS_KEPT],
        )
        .map_err(sql)?;
    transaction
        .execute(
            "DELETE FROM items WHERE collector = ?1 AND gone = 1 AND last_seen < ?2
               AND key NOT IN (SELECT key FROM watch WHERE collector = ?1)",
            params![id, cutoff],
        )
        .map_err(sql)?;
    Ok(())
}

fn enqueue(
    transaction: &rusqlite::Transaction<'_>,
    collector: &Collector,
    emitted: &[Observation],
) -> Result<()> {
    if emitted.is_empty() {
        return Ok(());
    }
    let configs: Vec<(String, String, bool)> = {
        let mut statement = transaction
            .prepare("SELECT id, fields_json, include_sensitive FROM sinks WHERE collector_id = ?1 AND enabled = 1")
            .map_err(sql)?;
        statement
            .query_map([&collector.id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .map_err(sql)?
            .collect::<std::result::Result<_, _>>()
            .map_err(sql)?
    };
    for (sink_id, fields, include_sensitive) in configs {
        let selected: Vec<String> = serde_json::from_str(&fields).unwrap_or_default();
        for observation in emitted {
            let sensitive = collector
                .field(&observation.field)
                .is_some_and(|field| field.sensitive);
            if (!selected.is_empty() && !selected.contains(&observation.field))
                || (sensitive && !include_sensitive)
            {
                continue;
            }
            let (num, txt) = split(&observation.value);
            transaction
                .execute(
                    "INSERT INTO outbox (sink_id, collector_id, entity_key, field, at, num, txt) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![sink_id, collector.id, observation.key, observation.field, observation.at, num, txt],
                )
                .map_err(sql)?;
        }
    }
    let excess: i64 = transaction
        .query_row(
            "SELECT MAX(COUNT(*) - ?1, 0) FROM outbox",
            [OUTBOX_CAP],
            |row| row.get(0),
        )
        .map_err(sql)?;
    if excess > 0 {
        transaction
            .execute(
                "UPDATE sinks SET dropped_count = dropped_count + (
                   SELECT COUNT(*) FROM outbox WHERE sequence IN (SELECT sequence FROM outbox ORDER BY sequence LIMIT ?1)
                     AND sink_id = sinks.id), last_error = 'Outbox limit dropped the oldest queued rows'
                 WHERE id IN (SELECT sink_id FROM (SELECT sink_id FROM outbox ORDER BY sequence LIMIT ?1))",
                [excess],
            )
            .map_err(sql)?;
        transaction
            .execute(
                "DELETE FROM outbox WHERE sequence IN (SELECT sequence FROM outbox ORDER BY sequence LIMIT ?1)",
                [excess],
            )
            .map_err(sql)?;
    }
    Ok(())
}

pub(super) fn value_of(num: Option<f64>, txt: Option<String>) -> Value {
    match (num, txt) {
        (Some(number), _) => Value::Num(number),
        (None, Some(text)) => Value::Text(text),
        (None, None) => Value::Text(String::new()),
    }
}

/// Sinks and their queue.
impl Store {
    pub fn save_sink(&self, config: &SinkConfig, secret_id: uuid::Uuid) -> Result<()> {
        let fields = serde_json::to_string(&config.fields)?;
        self.conn()
            .execute(
                "INSERT INTO sinks (id, collector_id, kind, host, port, database_name, username,
                   table_name, fields_json, include_sensitive, secret_id, header_name)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(id) DO UPDATE SET collector_id=?2, kind=?3, host=?4, port=?5,
                   database_name=?6, username=?7, table_name=?8, fields_json=?9,
                   include_sensitive=?10, secret_id=?11, header_name=?12",
                params![
                    config.id.to_string(),
                    config.collector_id,
                    sink_kind(config.kind),
                    config.host,
                    config.port,
                    config.database,
                    config.username,
                    config.table,
                    fields,
                    config.include_sensitive,
                    secret_id.to_string(),
                    config.header_name
                ],
            )
            .map_err(sql)?;
        Ok(())
    }

    pub fn sinks(&self) -> Result<Vec<SinkState>> {
        let connection = self.conn();
        let mut statement = connection
            .prepare(
                "SELECT id, collector_id, kind, host, port, database_name, username, table_name,
                   fields_json, include_sensitive, header_name, enabled, last_error, retry_at,
                   dropped_count, secret_id FROM sinks ORDER BY collector_id, id",
            )
            .map_err(sql)?;
        let rows = statement
            .query_map([], |row| {
                let kind: String = row.get(2)?;
                let id: String = row.get(0)?;
                let fields: String = row.get(8)?;
                let secret: String = row.get(15)?;
                Ok(SinkState {
                    config: SinkConfig {
                        id: uuid::Uuid::parse_str(&id).unwrap_or_default(),
                        collector_id: row.get(1)?,
                        kind: parse_sink_kind(&kind).unwrap_or(SinkKind::Http),
                        host: row.get(3)?,
                        port: row.get(4)?,
                        database: row.get(5)?,
                        username: row.get(6)?,
                        table: row.get(7)?,
                        fields: serde_json::from_str(&fields).unwrap_or_default(),
                        include_sensitive: row.get(9)?,
                        header_name: row.get(10)?,
                    },
                    enabled: row.get(11)?,
                    last_error: row.get(12)?,
                    retry_at: row.get(13)?,
                    dropped_count: row.get(14)?,
                    secret_id: uuid::Uuid::parse_str(&secret).unwrap_or_default(),
                })
            })
            .map_err(sql)?;
        rows.collect::<std::result::Result<_, _>>().map_err(sql)
    }

    pub fn sink_secret(&self, id: uuid::Uuid) -> Result<Option<uuid::Uuid>> {
        self.conn()
            .query_row(
                "SELECT secret_id FROM sinks WHERE id = ?1",
                [id.to_string()],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(sql)?
            .map(|value| {
                uuid::Uuid::parse_str(&value)
                    .map_err(|_| Error::Collector("sink secret reference is invalid".into()))
            })
            .transpose()
    }

    pub fn delete_sink(&self, id: uuid::Uuid) -> Result<Option<uuid::Uuid>> {
        let mut connection = self.conn();
        let transaction = connection.transaction().map_err(sql)?;
        let secret: Option<String> = transaction
            .query_row(
                "SELECT secret_id FROM sinks WHERE id = ?1",
                [id.to_string()],
                |row| row.get(0),
            )
            .optional()
            .map_err(sql)?;
        transaction
            .execute("DELETE FROM outbox WHERE sink_id = ?1", [id.to_string()])
            .map_err(sql)?;
        transaction
            .execute("DELETE FROM sinks WHERE id = ?1", [id.to_string()])
            .map_err(sql)?;
        transaction.commit().map_err(sql)?;
        secret
            .map(|value| {
                uuid::Uuid::parse_str(&value)
                    .map_err(|_| Error::Collector("sink secret reference is invalid".into()))
            })
            .transpose()
    }

    pub fn outbox(&self, sink_id: uuid::Uuid, limit: u32) -> Result<Vec<OutboxRow>> {
        let connection = self.conn();
        let mut statement = connection
            .prepare(
                "SELECT sequence, collector_id, entity_key, field, at, num, txt, attempts FROM outbox
                 WHERE sink_id = ?1 ORDER BY sequence LIMIT ?2",
            )
            .map_err(sql)?;
        statement
            .query_map(params![sink_id.to_string(), limit], |row| {
                Ok(OutboxRow {
                    sequence: row.get(0)?,
                    collector_id: row.get(1)?,
                    key: row.get(2)?,
                    field: row.get(3)?,
                    at: row.get(4)?,
                    value: value_of(row.get(5)?, row.get(6)?),
                    attempts: row.get(7)?,
                })
            })
            .map_err(sql)?
            .collect::<std::result::Result<_, _>>()
            .map_err(sql)
    }

    pub fn outbox_success(&self, sink_id: uuid::Uuid, through: i64) -> Result<()> {
        let connection = self.conn();
        connection
            .execute(
                "DELETE FROM outbox WHERE sink_id = ?1 AND sequence <= ?2",
                params![sink_id.to_string(), through],
            )
            .map_err(sql)?;
        connection
            .execute(
                "UPDATE sinks SET last_error = NULL, retry_at = 0 WHERE id = ?1",
                [sink_id.to_string()],
            )
            .map_err(sql)?;
        Ok(())
    }

    pub fn outbox_failure(&self, sink_id: uuid::Uuid, now: i64, message: &str) -> Result<()> {
        let connection = self.conn();
        connection
            .execute(
                "UPDATE outbox SET attempts = attempts + 1 WHERE sink_id = ?1",
                [sink_id.to_string()],
            )
            .map_err(sql)?;
        connection
            .execute(
                "UPDATE sinks SET last_error = ?2, retry_at = ?3 + MIN(21600, 10 * (1 << MIN(
                   COALESCE((SELECT MAX(attempts) FROM outbox WHERE sink_id = ?1), 1), 11))) WHERE id = ?1",
                params![sink_id.to_string(), message.chars().take(160).collect::<String>(), now],
            )
            .map_err(sql)?;
        Ok(())
    }

    /// Every change row of a collector, oldest first, for export.
    pub fn observations(&self, id: &str) -> Result<Vec<Observation>> {
        let connection = self.conn();
        let mut statement = connection
            .prepare(
                "SELECT key, field, at, num, txt FROM obs WHERE collector = ?1 ORDER BY at, rowid",
            )
            .map_err(sql)?;
        statement
            .query_map([id], |row| {
                Ok(Observation {
                    key: row.get(0)?,
                    field: row.get(1)?,
                    at: row.get(2)?,
                    value: value_of(row.get(3)?, row.get(4)?),
                })
            })
            .map_err(sql)?
            .collect::<std::result::Result<_, _>>()
            .map_err(sql)
    }

    /// The current values of every item that is not gone, for export.
    pub fn current_items(&self, id: &str) -> Result<Vec<CurrentItem>> {
        let connection = self.conn();
        let mut statement = connection
            .prepare("SELECT key, latest, first_seen, last_seen FROM items WHERE collector = ?1 AND gone = 0 ORDER BY key")
            .map_err(sql)?;
        let rows = statement
            .query_map([id], |row| {
                let latest: String = row.get(1)?;
                Ok((
                    row.get::<_, String>(0)?,
                    latest,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            })
            .map_err(sql)?;
        let mut out = Vec::new();
        for row in rows {
            let (key, latest, first, last) = row.map_err(sql)?;
            let values = match serde_json::from_str::<Json>(&latest) {
                Ok(Json::Object(map)) => map
                    .iter()
                    .filter_map(|(name, value)| {
                        Value::from_json(value).map(|value| (name.clone(), value))
                    })
                    .collect(),
                _ => HashMap::new(),
            };
            out.push((key, values, first, last));
        }
        Ok(out)
    }
}

fn sink_kind(kind: SinkKind) -> &'static str {
    match kind {
        SinkKind::Http => "http",
        SinkKind::Postgres => "postgres",
        SinkKind::Mysql => "mysql",
    }
}

fn parse_sink_kind(kind: &str) -> Option<SinkKind> {
    match kind {
        "http" => Some(SinkKind::Http),
        "postgres" => Some(SinkKind::Postgres),
        "mysql" => Some(SinkKind::Mysql),
        _ => None,
    }
}

pub(super) fn runs_on(connection: &Connection, id: &str, limit: u32) -> Result<Vec<RunRow>> {
    let mut statement = connection
        .prepare(
            "SELECT id, started, finished, status, requests, records, new_count, changed_count,
               gone_count, skipped, error FROM runs WHERE collector = ?1 ORDER BY id DESC LIMIT ?2",
        )
        .map_err(sql)?;
    statement
        .query_map(params![id, limit], |row| {
            Ok(RunRow {
                id: row.get(0)?,
                started: row.get(1)?,
                finished: row.get(2)?,
                status: row.get(3)?,
                requests: row.get(4)?,
                records: row.get(5)?,
                new: row.get(6)?,
                changed: row.get(7)?,
                gone: row.get(8)?,
                skipped: row.get(9)?,
                error: row.get(10)?,
            })
        })
        .map_err(sql)?
        .collect::<std::result::Result<_, _>>()
        .map_err(sql)
}

pub(super) fn run_count_on(connection: &Connection, id: &str) -> Result<u32> {
    connection
        .query_row(
            "SELECT COUNT(*) FROM runs WHERE collector = ?1 AND status != 'failed'",
            [id],
            |row| row.get(0),
        )
        .map_err(sql)
}

pub(super) fn item_count_on(connection: &Connection, id: &str) -> Result<u32> {
    connection
        .query_row(
            "SELECT COUNT(*) FROM items WHERE collector = ?1 AND gone = 0",
            [id],
            |row| row.get(0),
        )
        .map_err(sql)
}
impl Store {
    pub fn alert_rule(
        &self,
        id: &str,
    ) -> Result<Option<(super::alerts::AlertRule, bool, Option<i64>)>> {
        self.conn()
            .query_row(
                "SELECT rule_json, was_active, last_notified FROM alert_rules WHERE collector = ?1",
                [id],
                |row| {
                    let json: String = row.get(0)?;
                    let active: bool = row.get(1)?;
                    let last_notified: Option<i64> = row.get(2)?;
                    let rule = serde_json::from_str(&json).map_err(|error| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(error),
                        )
                    })?;
                    Ok((rule, active, last_notified))
                },
            )
            .optional()
            .map_err(sql)
    }

    pub fn save_alert_rule(&self, id: &str, rule: &super::alerts::AlertRule) -> Result<()> {
        let json = serde_json::to_string(rule)
            .map_err(|error| Error::Collector(format!("alert rule could not be saved: {error}")))?;
        self.conn()
            .execute(
                "INSERT INTO alert_rules (collector, rule_json) VALUES (?1, ?2)
                 ON CONFLICT(collector) DO UPDATE SET rule_json = ?2, was_active = 0, last_notified = NULL",
                params![id, json],
            )
            .map_err(sql)?;
        Ok(())
    }

    pub fn evaluate_alert(&self, id: &str, now: i64) -> Result<bool> {
        let Some((rule, was_active, last_notified)) = self.alert_rule(id)? else {
            return Ok(false);
        };
        let matched = if rule.enabled {
            let connection = self.conn();
            let mut statement = connection
                .prepare("SELECT latest FROM items WHERE collector = ?1 AND gone = 0")
                .map_err(sql)?;
            let latest = statement
                .query_map([id], |row| row.get::<_, String>(0))
                .map_err(sql)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(sql)?;
            let values = latest
                .iter()
                .filter_map(|json| serde_json::from_str::<Json>(json).ok())
                .filter_map(|record| record.get(&rule.field).and_then(Json::as_f64))
                .collect::<Vec<_>>();
            rule.matches(&values)
        } else {
            false
        };
        let notify = super::alerts::should_notify(
            matched,
            was_active,
            last_notified,
            now,
            rule.frequency_minutes,
        );
        self.conn()
            .execute(
                "UPDATE alert_rules SET was_active = ?2, last_notified = CASE WHEN ?3 THEN ?4 ELSE last_notified END WHERE collector = ?1",
                params![id, matched, notify, now],
            )
            .map_err(sql)?;
        Ok(notify)
    }
}

#[cfg(test)]
mod alert_tests {
    use super::*;
    use crate::collectors::alerts::{AlertRule, Comparison};

    #[test]
    fn persisted_alert_suppresses_repeats_and_rearms_after_clear() {
        let store = Store::with(Connection::open_in_memory().expect("in-memory database"))
            .expect("store schema");
        store
            .save_alert_rule(
                "test.collector",
                &AlertRule {
                    field: "price".into(),
                    comparison: Comparison::Below,
                    threshold: 10.0,
                    frequency_minutes: 15,
                    enabled: true,
                },
            )
            .expect("save alert rule");
        let insert = |latest: &str| {
            store
                .conn()
                .execute(
                    "INSERT INTO items (collector, key, first_seen, last_seen, seen_run, latest)
                     VALUES ('test.collector', 'item', 0, 0, 0, ?1)
                     ON CONFLICT(collector, key) DO UPDATE SET latest = ?1, gone = 0",
                    [latest],
                )
                .expect("set current item");
        };

        insert(r#"{"price":9.5}"#);
        assert!(
            store
                .evaluate_alert("test.collector", 1_000)
                .expect("evaluate")
        );
        assert!(
            !store
                .evaluate_alert("test.collector", 1_001)
                .expect("suppress repeat")
        );
        insert(r#"{"price":12}"#);
        assert!(
            !store
                .evaluate_alert("test.collector", 1_002)
                .expect("clear condition")
        );
        insert(r#"{"price":9}"#);
        assert!(
            store
                .evaluate_alert("test.collector", 1_003)
                .expect("rearm condition")
        );
        assert!(
            !store
                .evaluate_alert("test.collector", 1_004)
                .expect("suppress repeat")
        );
        assert!(
            store
                .evaluate_alert("test.collector", 1_903)
                .expect("frequency elapsed")
        );
        insert(r#"{"other":9}"#);
        assert!(
            !store
                .evaluate_alert("test.collector", 1_904)
                .expect("missing value clears")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacing_definitions_rolls_back_on_partial_failure() {
        let store = Store::in_memory().unwrap();
        store.save_def("local.kept", "{}").unwrap();
        let result = store.replace_local_defs(&[
            ("local.new".into(), "{}".into()),
            ("local.new".into(), "{}".into()),
        ]);
        assert!(result.is_err());
        assert_eq!(store.defs().unwrap(), vec!["{}"])
    }
}

#[cfg(test)]
mod local_widget_store_tests {
    use super::*;

    #[test]
    fn migrates_schema_eleven_and_preserves_local_widget_order() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch("PRAGMA user_version = 11;")
            .unwrap();
        let store = Store::with(connection).unwrap();
        assert_eq!(SCHEMA_VERSION, 12);
        store.save_local_widget("one", r#"{"id":"one"}"#).unwrap();
        store.save_local_widget("two", r#"{"id":"two"}"#).unwrap();
        store
            .reorder_local_widgets(&["two".into(), "one".into()])
            .unwrap();
        assert_eq!(
            store.local_widgets().unwrap(),
            [r#"{"id":"two"}"#, r#"{"id":"one"}"#]
        );
        store.delete_local_widget("two").unwrap();
        assert_eq!(store.local_widgets().unwrap(), [r#"{"id":"one"}"#]);
        assert!(store.reorder_local_widgets(&["missing".into()]).is_err());
    }
}
