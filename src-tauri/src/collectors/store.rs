//! A profile's collected data, in one SQLite file next to its other stores: what each collector
//! last did, every sample it read, and the collectors the user's assistant wrote.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use super::extract::{Reading, Value};
use super::schema::Retention;
use crate::error::{Error, Result};

/// After this many failed runs in a row a collector pauses until the user resumes it.
pub const MAX_FAILURES: u32 = 5;
const SCHEMA_VERSION: i64 = 4;

pub const OUTBOX_CAP: i64 = 10_000;
pub struct Store {
    connection: Mutex<Connection>,
}

/// What a collector did and whether it is switched on.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub id: String,
    pub enabled: bool,
    pub last_run: Option<i64>,
    pub next_due: i64,
    pub failures: u32,
    pub paused: bool,
    pub last_error: Option<String>,
    pub show_on_page: bool,
    pub cross_host_ack: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub at: i64,
    pub value: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Latest {
    pub field: String,
    pub at: i64,
    pub value: Value,
}

/// One stored value with its collector and field, for exports and sinks.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: String,
    pub field: String,
    pub at: i64,
    pub value: Value,
}

fn sql(error: rusqlite::Error) -> Error {
    Error::Collector(format!("the collector store failed: {error}"))
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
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

#[derive(Debug, Clone, Copy, Serialize, serde::Deserialize, PartialEq, Eq)]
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
    pub field: String,
    pub at: i64,
    pub value: Value,
    pub attempts: u32,
}
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Self::with(Connection::open(path).map_err(sql)?)
    }

    #[cfg(test)]
    pub fn in_memory() -> Result<Self> {
        Self::with(Connection::open_in_memory().map_err(sql)?)
    }

    fn with(connection: Connection) -> Result<Self> {
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(sql)?;
        if version > SCHEMA_VERSION {
            return Err(Error::UnsupportedVersion(
                u32::try_from(version).unwrap_or(u32::MAX),
            ));
        }
        if version < 1 {
            connection
                .execute_batch(
                    "CREATE TABLE state (
                        id TEXT PRIMARY KEY,
                        enabled INTEGER NOT NULL DEFAULT 0,
                        last_run INTEGER,
                        next_due INTEGER NOT NULL DEFAULT 0,
                        failures INTEGER NOT NULL DEFAULT 0,
                        paused INTEGER NOT NULL DEFAULT 0,
                        last_error TEXT,
                        show_on_page INTEGER NOT NULL DEFAULT 0
                    );
                    CREATE TABLE samples (
                        id TEXT NOT NULL,
                        field TEXT NOT NULL,
                        at INTEGER NOT NULL,
                        num REAL,
                        text TEXT
                    );
                    CREATE INDEX samples_by_field ON samples (id, field, at);
                    CREATE TABLE local (
                        id TEXT PRIMARY KEY,
                        json TEXT NOT NULL
                    );
                    PRAGMA user_version = 1;",
                )
                .map_err(sql)?;
        }
        if version < 2 {
            connection
                .execute_batch(
                    "CREATE TABLE sinks (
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
                CREATE INDEX sinks_by_collector ON sinks (collector_id);
                CREATE TABLE outbox (
                    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
                    sink_id TEXT NOT NULL,
                    collector_id TEXT NOT NULL,
                    field TEXT NOT NULL,
                    at INTEGER NOT NULL,
                    num REAL,
                    text TEXT,
                    attempts INTEGER NOT NULL DEFAULT 0,
                    FOREIGN KEY(sink_id) REFERENCES sinks(id) ON DELETE CASCADE
                );
                CREATE INDEX outbox_by_sink ON outbox (sink_id, sequence);
                PRAGMA user_version = 2;",
                )
                .map_err(sql)?;
        }
        if version < 3 {
            connection
                .execute_batch(
                    "ALTER TABLE state ADD COLUMN cross_host_ack TEXT NOT NULL DEFAULT '[]';
                     PRAGMA user_version = 3;",
                )
                .map_err(sql)?;
        }
        if version < 4 {
            connection
                .execute_batch(
                    "CREATE TABLE dashboards (
                        id TEXT PRIMARY KEY,
                        json TEXT NOT NULL
                    );
                    PRAGMA user_version = 4;",
                )
                .map_err(sql)?;
        }
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    fn connection(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub fn state(&self, id: &str) -> Result<State> {
        Ok(
            read_state(&self.connection(), id)?.unwrap_or_else(|| State {
                id: id.to_owned(),
                ..State::default()
            }),
        )
    }

    pub fn states(&self) -> Result<Vec<State>> {
        let connection = self.connection();
        let mut statement = connection.prepare(STATE_SELECT).map_err(sql)?;
        let rows = statement
            .query_map([], state_of)
            .map_err(sql)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(sql)?;
        Ok(rows)
    }

    pub fn enabled_count(&self) -> Result<u32> {
        self.connection()
            .query_row("SELECT COUNT(*) FROM state WHERE enabled = 1", [], |row| {
                row.get(0)
            })
            .map_err(sql)
    }

    /// Switching on makes the collector due now and clears a pause; switching off keeps history.
    pub fn set_enabled(&self, id: &str, enabled: bool, now: i64) -> Result<()> {
        self.connection()
            .execute(
                "INSERT INTO state (id, enabled, next_due) VALUES (?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET enabled = ?2,
                   next_due = CASE WHEN ?2 = 1 THEN ?3 ELSE next_due END,
                   failures = CASE WHEN ?2 = 1 THEN 0 ELSE failures END,
                   paused = CASE WHEN ?2 = 1 THEN 0 ELSE paused END,
                   last_error = CASE WHEN ?2 = 1 THEN NULL ELSE last_error END",
                params![id, enabled, now],
            )
            .map_err(sql)?;
        Ok(())
    }

    pub fn set_show_on_page(&self, id: &str, show: bool) -> Result<()> {
        self.connection()
            .execute(
                "INSERT INTO state (id, show_on_page) VALUES (?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET show_on_page = ?2",
                params![id, show],
            )
            .map_err(sql)?;
        Ok(())
    }

    pub fn set_cross_host_ack(&self, id: &str, host: &str, ack: bool) -> Result<()> {
        let mut hosts = self.state(id)?.cross_host_ack;
        if ack {
            if !hosts.iter().any(|saved| saved == host) {
                hosts.push(host.to_owned());
                hosts.sort();
            }
        } else {
            hosts.retain(|saved| saved != host);
        }
        let json = serde_json::to_string(&hosts)?;
        self.connection()
            .execute(
                "INSERT INTO state (id, cross_host_ack) VALUES (?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET cross_host_ack = ?2",
                params![id, json],
            )
            .map_err(sql)?;
        Ok(())
    }

    /// Clears a pause after repeated failures and makes the collector due now.
    pub fn resume(&self, id: &str, now: i64) -> Result<()> {
        self.connection()
            .execute(
                "UPDATE state SET paused = 0, failures = 0, last_error = NULL, next_due = ?2
                 WHERE id = ?1",
                params![id, now],
            )
            .map_err(sql)?;
        Ok(())
    }

    /// The ids of enabled, unpaused collectors whose time has come.
    pub fn due(&self, now: i64) -> Result<Vec<String>> {
        let connection = self.connection();
        let mut statement = connection
            .prepare(
                "SELECT id FROM state
                 WHERE enabled = 1 AND paused = 0 AND next_due <= ?1 ORDER BY next_due, id",
            )
            .map_err(sql)?;
        statement
            .query_map([now], |row| row.get(0))
            .map_err(sql)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(sql)
    }

    /// Stores one run's readings and schedules the next run; trims what retention no longer keeps.
    pub fn record(
        &self,
        id: &str,
        readings: &[Reading],
        at: i64,
        every_minutes: u32,
        retention: &Retention,
    ) -> Result<()> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(sql)?;
        for reading in readings {
            let (num, text) = match &reading.value {
                Value::Number(number) => (Some(*number), None),
                Value::Text(text) => (None, Some(text.as_str())),
            };
            transaction
                .execute(
                    "INSERT INTO samples (id, field, at, num, text) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![id, reading.field, at, num, text],
                )
                .map_err(sql)?;
        }
        transaction
            .execute(
                "DELETE FROM samples WHERE id = ?1 AND at < ?2",
                params![id, at - i64::from(retention.days) * 86_400],
            )
            .map_err(sql)?;
        for reading in readings {
            transaction
                .execute(
                    "DELETE FROM samples WHERE id = ?1 AND field = ?2 AND rowid NOT IN (
                       SELECT rowid FROM samples WHERE id = ?1 AND field = ?2
                       ORDER BY at DESC, rowid DESC LIMIT ?3)",
                    params![id, reading.field, retention.max_samples],
                )
                .map_err(sql)?;
        }
        transaction
            .execute(
                "INSERT INTO state (id, last_run, next_due, failures, paused, last_error)
                 VALUES (?1, ?2, ?3, 0, 0, NULL)
                 ON CONFLICT(id) DO UPDATE SET last_run = ?2, next_due = ?3,
                   failures = 0, paused = 0, last_error = NULL",
                params![id, at, at + i64::from(every_minutes) * 60],
            )
            .map_err(sql)?;
        transaction.commit().map_err(sql)
    }

    /// Counts a failed run. The next try waits one interval; the run that reaches
    /// `MAX_FAILURES` pauses the collector.
    pub fn record_failure(&self, id: &str, error: &str, at: i64, every_minutes: u32) -> Result<()> {
        let message: String = error.chars().take(200).collect();
        self.connection()
            .execute(
                "INSERT INTO state (id, last_run, next_due, failures, last_error, paused)
                 VALUES (?1, ?2, ?3, 1, ?4, 0)
                 ON CONFLICT(id) DO UPDATE SET last_run = ?2, next_due = ?3,
                   failures = failures + 1, last_error = ?4,
                   paused = CASE WHEN failures + 1 >= ?5 THEN 1 ELSE 0 END",
                params![
                    id,
                    at,
                    at + i64::from(every_minutes) * 60,
                    message,
                    MAX_FAILURES
                ],
            )
            .map_err(sql)?;
        Ok(())
    }

    /// The newest `limit` samples of a field, oldest first.
    pub fn history(&self, id: &str, field: &str, limit: u32) -> Result<Vec<Sample>> {
        let connection = self.connection();
        let mut statement = connection
            .prepare(
                "SELECT at, num, text FROM (
                   SELECT at, num, text, rowid FROM samples WHERE id = ?1 AND field = ?2
                   ORDER BY at DESC, rowid DESC LIMIT ?3) ORDER BY at, rowid",
            )
            .map_err(sql)?;
        statement
            .query_map(params![id, field, limit], |row| {
                Ok(Sample {
                    at: row.get(0)?,
                    value: value_of(row.get(1)?, row.get(2)?),
                })
            })
            .map_err(sql)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(sql)
    }

    pub fn latest(&self, id: &str) -> Result<Vec<Latest>> {
        let connection = self.connection();
        let mut statement = connection
            .prepare(
                "SELECT field, at, num, text FROM samples s WHERE id = ?1 AND rowid = (
                   SELECT rowid FROM samples WHERE id = s.id AND field = s.field
                   ORDER BY at DESC, rowid DESC LIMIT 1) ORDER BY field",
            )
            .map_err(sql)?;
        statement
            .query_map([id], |row| {
                Ok(Latest {
                    field: row.get(0)?,
                    at: row.get(1)?,
                    value: value_of(row.get(2)?, row.get(3)?),
                })
            })
            .map_err(sql)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(sql)
    }

    /// Every sample of a collector, oldest first, for an export.
    pub fn rows(&self, id: &str) -> Result<Vec<Row>> {
        let connection = self.connection();
        let mut statement = connection
            .prepare("SELECT field, at, num, text FROM samples WHERE id = ?1 ORDER BY at, rowid")
            .map_err(sql)?;
        statement
            .query_map([id], |row| {
                Ok(Row {
                    id: id.to_owned(),
                    field: row.get(0)?,
                    at: row.get(1)?,
                    value: value_of(row.get(2)?, row.get(3)?),
                })
            })
            .map_err(sql)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(sql)
    }

    pub fn save_local(&self, id: &str, json: &str) -> Result<()> {
        self.connection()
            .execute(
                "INSERT INTO local (id, json) VALUES (?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET json = ?2",
                params![id, json],
            )
            .map_err(sql)?;
        Ok(())
    }

    pub fn locals(&self) -> Result<Vec<String>> {
        let connection = self.connection();
        let mut statement = connection
            .prepare("SELECT json FROM local ORDER BY id")
            .map_err(sql)?;
        statement
            .query_map([], |row| row.get(0))
            .map_err(sql)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(sql)
    }

    pub fn local(&self, id: &str) -> Result<Option<String>> {
        self.connection()
            .query_row("SELECT json FROM local WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()
            .map_err(sql)
    }

    pub fn dashboard_save_local(&self, id: &str, json: &str) -> Result<()> {
        self.connection()
            .execute(
                "INSERT INTO dashboards (id, json) VALUES (?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET json = ?2",
                params![id, json],
            )
            .map_err(sql)?;
        Ok(())
    }

    pub fn dashboard_locals(&self) -> Result<Vec<String>> {
        let connection = self.connection();
        let mut statement = connection
            .prepare("SELECT json FROM dashboards ORDER BY id")
            .map_err(sql)?;
        statement
            .query_map([], |row| row.get(0))
            .map_err(sql)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(sql)
    }

    pub fn dashboard_local(&self, id: &str) -> Result<Option<String>> {
        self.connection()
            .query_row("SELECT json FROM dashboards WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()
            .map_err(sql)
    }

    pub fn dashboard_delete_local(&self, id: &str) -> Result<()> {
        self.connection()
            .execute("DELETE FROM dashboards WHERE id = ?1", [id])
            .map_err(sql)?;
        Ok(())
    }

    /// Removes a local collector with its state and every sample.
    pub fn remove_local(&self, id: &str) -> Result<()> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(sql)?;
        for table in ["local", "state"] {
            transaction
                .execute(&format!("DELETE FROM {table} WHERE id = ?1"), [id])
                .map_err(sql)?;
        }
        transaction
            .execute("DELETE FROM samples WHERE id = ?1", [id])
            .map_err(sql)?;
        transaction.commit().map_err(sql)
    }

    /// Deletes a collector's history and keeps it installed.
    pub fn clear_history(&self, id: &str) -> Result<()> {
        self.connection()
            .execute("DELETE FROM samples WHERE id = ?1", [id])
            .map_err(sql)?;
        Ok(())
    }
}

impl Store {
    pub fn save_sink(&self, config: &SinkConfig, secret_id: uuid::Uuid) -> Result<()> {
        let fields = serde_json::to_string(&config.fields)?;
        self.connection()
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
        let connection = self.connection();
        let mut statement = connection.prepare(
            "SELECT id, collector_id, kind, host, port, database_name, username, table_name,
             fields_json, include_sensitive, header_name, enabled, last_error, retry_at, dropped_count,
             secret_id FROM sinks ORDER BY collector_id, id",
        ).map_err(sql)?;
        let rows = statement
            .query_map([], |row| {
                let kind: String = row.get(2)?;
                let id: String = row.get(0)?;
                let fields: String = row.get(8)?;
                Ok((
                    SinkConfig {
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
                    row.get(11)?,
                    row.get(12)?,
                    row.get(13)?,
                    row.get(14)?,
                    row.get::<_, String>(15)?,
                ))
            })
            .map_err(sql)?;
        let mut sinks = Vec::new();
        for row in rows {
            let (config, enabled, last_error, retry_at, dropped_count, secret_id) =
                row.map_err(sql)?;
            sinks.push(SinkState {
                config,
                enabled,
                last_error,
                retry_at,
                dropped_count,
                secret_id: uuid::Uuid::parse_str(&secret_id).unwrap_or_default(),
            });
        }
        Ok(sinks)
    }

    pub fn sink_secret(&self, id: uuid::Uuid) -> Result<Option<uuid::Uuid>> {
        self.connection()
            .query_row(
                "SELECT secret_id FROM sinks WHERE id=?1",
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
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(sql)?;
        let secret: Option<String> = transaction
            .query_row(
                "SELECT secret_id FROM sinks WHERE id=?1",
                [id.to_string()],
                |row| row.get(0),
            )
            .optional()
            .map_err(sql)?;
        transaction
            .execute("DELETE FROM outbox WHERE sink_id=?1", [id.to_string()])
            .map_err(sql)?;
        transaction
            .execute("DELETE FROM sinks WHERE id=?1", [id.to_string()])
            .map_err(sql)?;
        transaction.commit().map_err(sql)?;
        secret
            .map(|value| {
                uuid::Uuid::parse_str(&value)
                    .map_err(|_| Error::Collector("sink secret reference is invalid".into()))
            })
            .transpose()
    }

    pub fn enqueue(
        &self,
        collector_id: &str,
        readings: &[Reading],
        sensitive: &[String],
        at: i64,
    ) -> Result<()> {
        let mut connection = self.connection();
        let transaction = connection.transaction().map_err(sql)?;
        let mut sinks = transaction.prepare(
            "SELECT id, fields_json, include_sensitive FROM sinks WHERE collector_id=?1 AND enabled=1"
        ).map_err(sql)?;
        let configs = sinks
            .query_map([collector_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, bool>(2)?,
                ))
            })
            .map_err(sql)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(sql)?;
        drop(sinks);
        for (sink_id, fields, include_sensitive) in configs {
            let selected: Vec<String> = serde_json::from_str(&fields).unwrap_or_default();
            for reading in readings
                .iter()
                .filter(|reading| {
                    selected.is_empty() || selected.iter().any(|field| field == &reading.field)
                })
                .filter(|reading| include_sensitive || !sensitive.contains(&reading.field))
            {
                let (num, text) = match &reading.value {
                    Value::Number(value) => (Some(*value), None),
                    Value::Text(value) => (None, Some(value.as_str())),
                };
                transaction
                    .execute(
                        "INSERT INTO outbox (sink_id, collector_id, field, at, num, text)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        params![sink_id, collector_id, reading.field, at, num, text],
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
                    "UPDATE sinks SET dropped_count=dropped_count + (
                    SELECT COUNT(*) FROM outbox WHERE sequence IN (
                      SELECT sequence FROM outbox ORDER BY sequence LIMIT ?1) AND sink_id=sinks.id
                 ), last_error='Outbox limit dropped oldest queued samples'",
                    [excess],
                )
                .map_err(sql)?;
            transaction.execute("DELETE FROM outbox WHERE sequence IN (SELECT sequence FROM outbox ORDER BY sequence LIMIT ?1)", [excess]).map_err(sql)?;
        }
        transaction.commit().map_err(sql)
    }

    pub fn outbox(&self, sink_id: uuid::Uuid, limit: u32) -> Result<Vec<OutboxRow>> {
        let connection = self.connection();
        let mut statement = connection
            .prepare(
                "SELECT sequence, collector_id, field, at, num, text, attempts FROM outbox
             WHERE sink_id=?1 ORDER BY sequence LIMIT ?2",
            )
            .map_err(sql)?;
        statement
            .query_map(params![sink_id.to_string(), limit], |row| {
                Ok(OutboxRow {
                    sequence: row.get(0)?,
                    collector_id: row.get(1)?,
                    field: row.get(2)?,
                    at: row.get(3)?,
                    value: value_of(row.get(4)?, row.get(5)?),
                    attempts: row.get(6)?,
                })
            })
            .map_err(sql)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(sql)
    }

    pub fn outbox_success(&self, sink_id: uuid::Uuid, through: i64) -> Result<()> {
        self.connection()
            .execute(
                "DELETE FROM outbox WHERE sink_id=?1 AND sequence<=?2",
                params![sink_id.to_string(), through],
            )
            .map_err(sql)?;
        self.connection()
            .execute(
                "UPDATE sinks SET last_error=NULL, retry_at=0 WHERE id=?1",
                [sink_id.to_string()],
            )
            .map_err(sql)?;
        Ok(())
    }

    pub fn outbox_failure(&self, sink_id: uuid::Uuid, now: i64, message: &str) -> Result<()> {
        let connection = self.connection();
        connection
            .execute(
                "UPDATE outbox SET attempts=attempts+1 WHERE sink_id=?1",
                [sink_id.to_string()],
            )
            .map_err(sql)?;
        connection
            .execute(
                "UPDATE sinks SET last_error=?2, retry_at=?3 + MIN(21600, 10 * (1 << MIN(
              COALESCE((SELECT MAX(attempts) FROM outbox WHERE sink_id=?1), 1), 11))) WHERE id=?1",
                params![
                    sink_id.to_string(),
                    message.chars().take(160).collect::<String>(),
                    now
                ],
            )
            .map_err(sql)?;
        Ok(())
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

const STATE_SELECT: &str = "SELECT id, enabled, last_run, next_due, failures, paused, last_error,
    show_on_page, cross_host_ack FROM state ORDER BY id";

fn state_of(row: &rusqlite::Row<'_>) -> rusqlite::Result<State> {
    Ok(State {
        id: row.get(0)?,
        enabled: row.get(1)?,
        last_run: row.get(2)?,
        next_due: row.get(3)?,
        failures: row.get(4)?,
        paused: row.get(5)?,
        last_error: row.get(6)?,
        show_on_page: row.get(7)?,
        cross_host_ack: serde_json::from_str(&row.get::<_, String>(8)?).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                8,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
    })
}

fn read_state(connection: &Connection, id: &str) -> Result<Option<State>> {
    connection
        .query_row(
            "SELECT id, enabled, last_run, next_due, failures, paused, last_error,
             show_on_page, cross_host_ack FROM state WHERE id = ?1",
            [id],
            state_of,
        )
        .optional()
        .map_err(sql)
}

fn value_of(num: Option<f64>, text: Option<String>) -> Value {
    match (num, text) {
        (Some(number), _) => Value::Number(number),
        (None, text) => Value::Text(text.unwrap_or_default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(field: &str, value: f64) -> Reading {
        Reading {
            field: field.into(),
            value: Value::Number(value),
        }
    }

    #[test]
    fn a_run_stores_samples_and_schedules_the_next_one() {
        let store = Store::in_memory().unwrap();
        store.set_enabled("a", true, 100).unwrap();
        assert_eq!(store.due(100).unwrap(), ["a"]);
        store
            .record(
                "a",
                &[reading("price", 5.0)],
                100,
                30,
                &Retention::default(),
            )
            .unwrap();
        assert!(store.due(100 + 29 * 60).unwrap().is_empty());
        assert_eq!(store.due(100 + 30 * 60).unwrap(), ["a"]);
        let state = store.state("a").unwrap();
        assert_eq!(state.last_run, Some(100));
        assert_eq!(state.failures, 0);
    }

    #[test]
    fn history_returns_the_newest_samples_oldest_first_and_latest_the_last_per_field() {
        let store = Store::in_memory().unwrap();
        for (at, price) in [(10, 1.0), (20, 2.0), (30, 3.0)] {
            store
                .record(
                    "a",
                    &[reading("price", price)],
                    at,
                    15,
                    &Retention::default(),
                )
                .unwrap();
        }
        let history = store.history("a", "price", 2).unwrap();
        assert_eq!(history.iter().map(|s| s.at).collect::<Vec<_>>(), [20, 30]);
        let latest = store.latest("a").unwrap();
        assert_eq!(latest.len(), 1);
        assert_eq!(latest[0].value, Value::Number(3.0));
    }

    #[test]
    fn retention_drops_old_samples_and_caps_the_count_per_field() {
        let store = Store::in_memory().unwrap();
        let retention = Retention {
            days: 1,
            max_samples: 100,
        };
        for at in 0..150 {
            store
                .record("a", &[reading("price", at as f64)], at * 60, 15, &retention)
                .unwrap();
        }
        assert_eq!(store.history("a", "price", 1000).unwrap().len(), 100);
        store
            .record("a", &[reading("price", 1.0)], 3 * 86_400, 15, &retention)
            .unwrap();
        assert_eq!(store.history("a", "price", 1000).unwrap().len(), 1);
    }

    #[test]
    fn repeated_failures_pause_a_collector_until_it_is_resumed() {
        let store = Store::in_memory().unwrap();
        store.set_enabled("a", true, 0).unwrap();
        for attempt in 1..=MAX_FAILURES {
            store
                .record_failure("a", "boom", i64::from(attempt), 15)
                .unwrap();
        }
        let state = store.state("a").unwrap();
        assert!(state.paused);
        assert_eq!(state.last_error.as_deref(), Some("boom"));
        assert!(store.due(1_000_000).unwrap().is_empty());
        store.resume("a", 2_000_000).unwrap();
        assert_eq!(store.due(2_000_000).unwrap(), ["a"]);
    }

    #[test]
    fn a_success_clears_the_failure_count() {
        let store = Store::in_memory().unwrap();
        store.record_failure("a", "boom", 1, 15).unwrap();
        store
            .record("a", &[reading("p", 1.0)], 2, 15, &Retention::default())
            .unwrap();
        assert_eq!(store.state("a").unwrap().failures, 0);
    }

    #[test]
    fn disabling_keeps_history_and_removing_a_local_collector_deletes_it() {
        let store = Store::in_memory().unwrap();
        store.save_local("local.a", "{}").unwrap();
        store
            .record(
                "local.a",
                &[reading("p", 1.0)],
                1,
                15,
                &Retention::default(),
            )
            .unwrap();
        store.set_enabled("local.a", true, 1).unwrap();
        store.set_enabled("local.a", false, 2).unwrap();
        assert_eq!(store.history("local.a", "p", 10).unwrap().len(), 1);
        assert_eq!(store.enabled_count().unwrap(), 0);
        store.remove_local("local.a").unwrap();
        assert!(store.local("local.a").unwrap().is_none());
        assert!(store.history("local.a", "p", 10).unwrap().is_empty());
    }
}
