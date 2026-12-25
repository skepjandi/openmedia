use std::collections::BTreeMap;

use serde_json::json;

use super::json_with;
use crate::collectors::read::Rec;
use crate::collectors::schema::Collector;
use crate::collectors::store::{RunInput, RunStatus, SCHEMA_VERSION, SinkConfig, SinkKind, Store};
use crate::collectors::value::Value;

pub(super) fn rec(key: &str, name: &str, price: Option<f64>) -> Rec {
    let mut values = BTreeMap::new();
    values.insert("id".to_owned(), Value::Text(key.to_owned()));
    values.insert("name".to_owned(), Value::Text(name.to_owned()));
    if let Some(price) = price {
        values.insert("price".to_owned(), Value::Num(price));
    }
    Rec {
        key: key.to_owned(),
        values,
    }
}

pub(super) fn input(at: i64, complete: bool) -> RunInput {
    RunInput {
        started: at - 5,
        finished: at,
        status: if complete {
            RunStatus::Ok
        } else {
            RunStatus::Partial
        },
        requests: 3,
        skipped: 0,
        complete,
        interval_minutes: 60,
        retention_days: 730,
    }
}

pub(super) fn collector() -> Collector {
    Collector::parse(&json_with(|c| {
        c["record"]["fields"][1]["track"] = json!(true);
        c["metrics"] = json!([
            {"id": "items", "label": "Items", "agg": "count"},
            {"id": "avg", "label": "Average", "agg": "avg", "field": "price", "unit": "LKR"}
        ]);
    }))
    .unwrap()
}

fn count(store: &Store, sql: &str) -> i64 {
    store.conn().query_row(sql, [], |row| row.get(0)).unwrap()
}

#[test]
fn the_first_run_is_a_baseline_without_new_events_and_later_runs_report_changes() {
    let store = Store::in_memory().unwrap();
    let collector = collector();
    let first = store
        .apply_run(
            &collector,
            &[rec("1", "Mouse", Some(100.0)), rec("2", "Pad", Some(50.0))],
            &input(1_000, true),
        )
        .unwrap();
    assert_eq!((first.new, first.changed, first.gone), (0, 0, 0));
    assert_eq!(count(&store, "SELECT COUNT(*) FROM events"), 0);
    assert_eq!(
        count(&store, "SELECT COUNT(*) FROM obs WHERE field = 'price'"),
        2
    );

    let second = store
        .apply_run(
            &collector,
            &[
                rec("1", "Mouse", Some(90.0)),
                rec("2", "Pad", Some(50.0)),
                rec("3", "Cable", Some(10.0)),
            ],
            &input(2_000, true),
        )
        .unwrap();
    assert_eq!((second.new, second.changed, second.gone), (1, 1, 0));
    let (kind, old, new): (String, f64, f64) = store
        .conn()
        .query_row(
            "SELECT kind, old_num, new_num FROM events WHERE kind = 'changed'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!((kind.as_str(), old, new), ("changed", 100.0, 90.0));
    assert_eq!(
        count(
            &store,
            "SELECT COUNT(*) FROM obs WHERE key = '1' AND field = 'price'"
        ),
        2
    );
    assert_eq!(
        count(
            &store,
            "SELECT COUNT(*) FROM obs WHERE key = '2' AND field = 'price'"
        ),
        1
    );
    assert_eq!(store.state(&collector.id).unwrap().next_due, 2_000 + 3_600);
}

#[test]
fn an_unchanged_run_writes_no_history_rows() {
    let store = Store::in_memory().unwrap();
    let collector = collector();
    let items = [rec("1", "Mouse", Some(100.0))];
    store
        .apply_run(&collector, &items, &input(1_000, true))
        .unwrap();
    store
        .apply_run(&collector, &items, &input(2_000, true))
        .unwrap();
    assert_eq!(
        count(&store, "SELECT COUNT(*) FROM obs"),
        2,
        "one row per tracked field, none for the repeat"
    );
    assert_eq!(count(&store, "SELECT last_seen FROM items"), 2_000);
}

#[test]
fn items_are_gone_only_after_a_complete_run_and_come_back_with_an_event() {
    let store = Store::in_memory().unwrap();
    let collector = collector();
    store
        .apply_run(
            &collector,
            &[rec("1", "Mouse", Some(100.0)), rec("2", "Pad", Some(50.0))],
            &input(1_000, true),
        )
        .unwrap();
    let partial = store
        .apply_run(
            &collector,
            &[rec("1", "Mouse", Some(100.0))],
            &input(2_000, false),
        )
        .unwrap();
    assert_eq!(partial.gone, 0);
    assert_eq!(store.item_count(&collector.id).unwrap(), 2);
    let complete = store
        .apply_run(
            &collector,
            &[rec("1", "Mouse", Some(100.0))],
            &input(3_000, true),
        )
        .unwrap();
    assert_eq!(complete.gone, 1);
    assert_eq!(store.item_count(&collector.id).unwrap(), 1);
    store
        .apply_run(
            &collector,
            &[rec("1", "Mouse", Some(100.0)), rec("2", "Pad", Some(50.0))],
            &input(4_000, true),
        )
        .unwrap();
    assert_eq!(
        count(&store, "SELECT COUNT(*) FROM events WHERE kind = 'back'"),
        1
    );
    assert_eq!(store.item_count(&collector.id).unwrap(), 2);
}

#[test]
fn metrics_are_stored_per_run() {
    let store = Store::in_memory().unwrap();
    let collector = collector();
    store
        .apply_run(
            &collector,
            &[rec("1", "Mouse", Some(100.0)), rec("2", "Pad", Some(50.0))],
            &input(1_000, true),
        )
        .unwrap();
    store
        .apply_run(
            &collector,
            &[rec("1", "Mouse", Some(100.0))],
            &input(2_000, true),
        )
        .unwrap();
    let items: Vec<f64> = store
        .conn()
        .prepare("SELECT value FROM metrics WHERE metric = 'items' ORDER BY at")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(items, [2.0, 1.0]);
    assert_eq!(
        count(&store, "SELECT COUNT(*) FROM metrics WHERE metric = 'avg'"),
        2
    );
}

#[test]
fn retention_prunes_old_rows_but_keeps_the_newest_value_of_every_field() {
    let store = Store::in_memory().unwrap();
    let collector = collector();
    let day = 86_400;
    let mut run = input(1_000, true);
    run.retention_days = 90;
    store
        .apply_run(
            &collector,
            &[rec("1", "Mouse", Some(100.0)), rec("2", "Pad", Some(50.0))],
            &run,
        )
        .unwrap();
    run.started = 1_000 + 120 * day;
    run.finished = run.started + 5;
    store
        .apply_run(
            &collector,
            &[rec("1", "Mouse", Some(80.0)), rec("2", "Pad", Some(50.0))],
            &run,
        )
        .unwrap();
    let prices: Vec<f64> = store
        .conn()
        .prepare("SELECT num FROM obs WHERE key = '1' AND field = 'price' ORDER BY at")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(prices, [80.0]);
    assert_eq!(
        count(
            &store,
            "SELECT COUNT(*) FROM obs WHERE key = '2' AND field = 'price'"
        ),
        1
    );
    assert_eq!(
        count(&store, "SELECT COUNT(*) FROM events"),
        1,
        "recent events are kept"
    );
}

#[test]
fn failures_pause_the_collector_after_three_in_a_row_and_success_clears_them() {
    let store = Store::in_memory().unwrap();
    let collector = collector();
    for round in 1..=3 {
        store
            .record_failure(
                &collector.id,
                "the site could not be read",
                round * 100,
                round * 100 + 1,
                1,
                3_600,
            )
            .unwrap();
    }
    let state = store.state(&collector.id).unwrap();
    assert_eq!((state.failures, state.paused), (3, true));
    assert_eq!(
        state.last_error.as_deref(),
        Some("the site could not be read")
    );
    store.resume(&collector.id, 1_000).unwrap();
    store
        .apply_run(
            &collector,
            &[rec("1", "Mouse", Some(1.0))],
            &input(2_000, true),
        )
        .unwrap();
    let state = store.state(&collector.id).unwrap();
    assert_eq!((state.failures, state.paused), (0, false));
    assert_eq!(state.last_status.as_deref(), Some("ok"));
}

#[test]
fn watching_clearing_and_cloning_work_per_collector() {
    let store = Store::in_memory().unwrap();
    let collector = collector();
    store
        .apply_run(
            &collector,
            &[rec("1", "Mouse", Some(100.0))],
            &input(1_000, true),
        )
        .unwrap();
    store.set_watched(&collector.id, "1", true, 1_100).unwrap();
    store
        .set_watched(&collector.id, "ghost", true, 1_100)
        .unwrap();
    assert_eq!(store.watch_count(&collector.id).unwrap(), 1);
    store.clone_data(&collector.id, "local.copy").unwrap();
    assert_eq!(store.item_count("local.copy").unwrap(), 1);
    assert_eq!(store.watch_count("local.copy").unwrap(), 1);
    assert_eq!(store.run_count("local.copy").unwrap(), 1);
    store.clear_data(&collector.id).unwrap();
    assert_eq!(store.item_count(&collector.id).unwrap(), 0);
    assert_eq!(store.item_count("local.copy").unwrap(), 1);
    assert!(!store.state(&collector.id).unwrap().baseline_done);
}

#[test]
fn sink_rows_exclude_sensitive_fields_unless_the_user_included_them() {
    let store = Store::in_memory().unwrap();
    let mut collector = collector();
    collector.record.fields[1].sensitive = true;
    for (include, expected) in [(false, vec!["price"]), (true, vec!["name", "price"])] {
        let sink = SinkConfig {
            id: uuid::Uuid::new_v4(),
            collector_id: collector.id.clone(),
            kind: SinkKind::Http,
            host: "https://example.com/in".into(),
            port: 443,
            database: String::new(),
            username: String::new(),
            table: "samples".into(),
            fields: Vec::new(),
            include_sensitive: include,
            header_name: None,
        };
        store.save_sink(&sink, uuid::Uuid::new_v4()).unwrap();
        let name = if include { "Mouse v2" } else { "Mouse" };
        store
            .apply_run(
                &collector,
                &[rec("1", name, Some(100.0 + f64::from(u8::from(include))))],
                &input(1_000 + i64::from(u8::from(include)) * 100, true),
            )
            .unwrap();
        let mut fields: Vec<String> = store
            .outbox(sink.id, 100)
            .unwrap()
            .into_iter()
            .map(|row| row.field)
            .collect();
        fields.sort();
        fields.dedup();
        assert_eq!(fields, expected, "include sensitive: {include}");
        store.delete_sink(sink.id).unwrap();
    }
}

#[test]
fn a_database_from_the_first_collector_design_is_replaced() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("collectors.db");
    {
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection
            .execute_batch("CREATE TABLE samples (id TEXT, field TEXT, at INTEGER, num REAL, text TEXT); CREATE TABLE state (id TEXT PRIMARY KEY, enabled INTEGER); PRAGMA user_version = 4;")
            .unwrap();
    }
    let store = Store::open(&path).unwrap();
    assert_eq!(count(&store, "PRAGMA user_version"), SCHEMA_VERSION);
    assert_eq!(
        count(
            &store,
            "SELECT COUNT(*) FROM sqlite_master WHERE name = 'samples'"
        ),
        0
    );
    assert_eq!(count(&store, "SELECT COUNT(*) FROM state"), 0);
}

#[test]
fn a_version_ten_database_keeps_its_collectors_and_lists_the_used_ones_as_added() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("collectors.db");
    {
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE state (id TEXT PRIMARY KEY, enabled INTEGER NOT NULL DEFAULT 0,
                    interval_minutes INTEGER, last_run INTEGER, next_due INTEGER NOT NULL DEFAULT 0,
                    failures INTEGER NOT NULL DEFAULT 0, paused INTEGER NOT NULL DEFAULT 0,
                    last_error TEXT, last_status TEXT, baseline_done INTEGER NOT NULL DEFAULT 0);
                 INSERT INTO state (id, enabled) VALUES ('on', 1);
                 INSERT INTO state (id, enabled, last_run) VALUES ('ran', 0, 5);
                 INSERT INTO state (id, enabled) VALUES ('untouched', 0);
                 PRAGMA user_version = 10;",
            )
            .unwrap();
    }
    let store = Store::open(&path).unwrap();
    assert_eq!(count(&store, "PRAGMA user_version"), SCHEMA_VERSION);
    assert!(store.state("on").unwrap().added);
    assert!(store.state("ran").unwrap().added);
    assert!(!store.state("untouched").unwrap().added);
}

#[test]
fn a_first_start_that_was_interrupted_does_not_stop_the_next_one() {
    let directory = tempfile::tempdir().unwrap();
    let whole = directory.path().join("whole.db");
    drop(Store::open(&whole).unwrap());
    let statements: Vec<String> = rusqlite::Connection::open(&whole)
        .unwrap()
        .prepare("SELECT sql FROM sqlite_master WHERE name NOT LIKE 'sqlite%' ORDER BY rowid")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    for done in 1..=statements.len() {
        let path = directory.path().join(format!("interrupted-{done}.db"));
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute_batch(&statements[..done].join(";"))
            .unwrap();
        let store = Store::open(&path)
            .unwrap_or_else(|error| panic!("stopped after {done} statements: {error}"));
        assert_eq!(count(&store, "PRAGMA user_version"), SCHEMA_VERSION);
        assert_eq!(
            count(
                &store,
                "SELECT COUNT(*) FROM sqlite_master WHERE name NOT LIKE 'sqlite%'"
            ),
            i64::try_from(statements.len()).unwrap()
        );
    }
}

#[test]
fn an_interrupted_update_from_version_ten_goes_on_where_it_stopped() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("collectors.db");
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch(
            "CREATE TABLE state (id TEXT PRIMARY KEY, enabled INTEGER NOT NULL DEFAULT 0,
                interval_minutes INTEGER, last_run INTEGER, next_due INTEGER NOT NULL DEFAULT 0,
                failures INTEGER NOT NULL DEFAULT 0, paused INTEGER NOT NULL DEFAULT 0,
                last_error TEXT, last_status TEXT, baseline_done INTEGER NOT NULL DEFAULT 0,
                added INTEGER NOT NULL DEFAULT 0);
             INSERT INTO state (id, enabled) VALUES ('on', 1);
             CREATE TABLE alert_rules (collector TEXT PRIMARY KEY, rule_json TEXT NOT NULL,
                was_active INTEGER NOT NULL DEFAULT 0, last_notified INTEGER);
             PRAGMA user_version = 10;",
        )
        .unwrap();
    let store = Store::open(&path).unwrap();
    assert_eq!(count(&store, "PRAGMA user_version"), SCHEMA_VERSION);
    assert!(store.state("on").unwrap().added);
    assert_eq!(count(&store, "SELECT COUNT(*) FROM local_widgets"), 0);
}

#[test]
fn a_new_database_opened_twice_at_once_is_created_once() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("collectors.db");
    std::thread::scope(|scope| {
        let opening: Vec<_> = (0..4).map(|_| scope.spawn(|| Store::open(&path))).collect();
        for opened in opening {
            opened.join().unwrap().unwrap();
        }
    });
}

#[test]
fn a_database_from_a_newer_app_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("collectors.db");
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch("PRAGMA user_version = 99;")
        .unwrap();
    assert!(Store::open(&path).is_err());
}
