use std::collections::BTreeMap;

use serde_json::{Value as Json, json};

use super::json_with;
use crate::collectors::ask::{SKILLS, iso, run};
use crate::collectors::dashboard::Ctx;
use crate::collectors::read::Rec;
use crate::collectors::schema::Collector;
use crate::collectors::store::{RunInput, RunStatus, Store};
use crate::collectors::value::Value;

const DAY: i64 = 86_400;
const NOW: i64 = 15 * DAY + 60;

fn collector() -> Collector {
    Collector::parse(&json_with(|c| {
        let fields = c["record"]["fields"].as_array_mut().unwrap();
        fields.push(json!({"name": "category", "type": "text", "label": "Category"}));
        fields.push(json!({"name": "owner", "type": "text", "label": "Owner", "sensitive": true}));
        fields.push(json!({"name": "stock", "type": "text", "label": "Stock", "track": true}));
        c["metrics"] = json!([
            {"id": "items", "label": "Items", "agg": "count"},
            {"id": "avg", "label": "Average price", "agg": "avg", "field": "price", "unit": "LKR"},
            {"id": "by_owner", "label": "By owner", "agg": "count", "groupBy": "owner"}
        ]);
    }))
    .unwrap()
}

fn rec(key: &str, name: &str, category: &str, price: f64) -> Rec {
    let values: BTreeMap<String, Value> = [
        ("id", Value::Text(key.into())),
        ("name", Value::Text(name.into())),
        ("category", Value::Text(category.into())),
        ("owner", Value::Text("alice@example.com".into())),
        ("stock", Value::Text("In stock".into())),
        ("price", Value::Num(price)),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value))
    .collect();
    Rec {
        key: key.into(),
        values,
    }
}

fn apply(store: &Store, collector: &Collector, at: i64, records: &[Rec]) {
    store
        .apply_run(
            collector,
            records,
            &RunInput {
                started: at - 10,
                finished: at,
                status: RunStatus::Ok,
                requests: 2,
                skipped: 0,
                complete: true,
                interval_minutes: 60,
                retention_days: 730,
            },
        )
        .unwrap();
}

/// Runs on days 1, 8 and 15; the app looks right after the last one.
fn seeded() -> (Store, Collector) {
    let store = Store::in_memory().unwrap();
    let collector = collector();
    let at = |a: f64, b: f64, d: f64, e: f64| {
        vec![
            rec("A", "Mouse", "Mice", a),
            rec("B", "Keyboard", "Keys", b),
            rec("C", "Pad", "Mice", 50.0),
            rec("D", "Cable", "Cables", d),
            rec("E", "Headset", "Keys", e),
        ]
    };
    apply(&store, &collector, DAY, &at(100.0, 200.0, 10.0, 300.0));
    apply(&store, &collector, 8 * DAY, &at(100.0, 220.0, 8.0, 250.0));
    let mut third = at(80.0, 220.0, 12.0, 200.0);
    third.push(rec("F", "Webcam", "Cams", 90.0));
    apply(&store, &collector, 15 * DAY, &third);
    (store, collector)
}

fn ask(skill: &str, args: Json) -> Result<Json, String> {
    let (store, collector) = seeded();
    ask_in(&store, &collector, skill, &args)
}

fn ask_in(store: &Store, collector: &Collector, skill: &str, args: &Json) -> Result<Json, String> {
    let state = store.state(&collector.id).unwrap();
    run(
        &Ctx {
            store,
            collector,
            state: &state,
            now: NOW,
        },
        skill,
        args,
    )
}

fn titles(answer: &Json, list: &str) -> Vec<String> {
    answer[list]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["title"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn every_skill_name_is_answered() {
    for skill in SKILLS {
        let answer = ask(skill, json!({}));
        let unknown = answer
            .err()
            .is_some_and(|text| text.contains("no skill named"));
        assert!(!unknown, "{skill}");
    }
    assert!(ask("drop_tables", json!({})).is_err());
}

#[test]
fn times_are_utc_calendar_dates() {
    assert_eq!(iso(0), "1970-01-01 00:00Z");
    assert_eq!(iso(1_790_000_000), "2026-09-21 14:13Z");
    assert_eq!(iso(951_782_400), "2000-02-29 00:00Z");
}

#[test]
fn describing_hides_sensitive_fields_and_what_is_built_on_them() {
    let answer = ask("describe_collector", json!({})).unwrap();
    let fields: Vec<&str> = answer["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|field| field["name"].as_str().unwrap())
        .collect();
    assert!(!fields.contains(&"owner"));
    assert!(fields.contains(&"price"));
    assert_eq!(answer["hiddenFields"], 1);
    let metrics = answer["metrics"].to_string();
    assert!(metrics.contains("avg") && !metrics.contains("by_owner"));
    assert_eq!(answer["currentItems"], 6);
    assert_eq!(answer["successfulRuns"], 3);
    assert_eq!(answer["now"], iso(NOW));
    assert!(!answer.to_string().contains("alice"));
}

#[test]
fn searching_filters_sorts_and_never_returns_sensitive_values() {
    let answer = ask(
        "search_items",
        json!({"sort": {"field": "price", "dir": "asc"}, "limit": 2}),
    )
    .unwrap();
    assert_eq!(answer["matching"], 6);
    assert_eq!(titles(&answer, "items"), ["Cable", "Pad"]);
    assert_eq!(answer["items"][0]["values"]["price"], 12.0);
    assert_eq!(answer["units"]["price"], "LKR");
    assert!(!answer.to_string().contains("alice"));

    let filtered = ask(
        "search_items",
        json!({"where": [{"field": "category", "op": "eq", "value": "Keys"}], "sort": {"field": "price"}}),
    )
    .unwrap();
    assert_eq!(titles(&filtered, "items"), ["Keyboard", "Headset"]);

    let named = ask("search_items", json!({"text": "web"})).unwrap();
    assert_eq!(titles(&named, "items"), ["Webcam"]);
}

#[test]
fn a_sensitive_field_cannot_be_probed() {
    let owner = json!([{"field": "owner", "op": "startsWith", "value": "a"}]);
    let no_field = "no field named `owner`";
    let probes = [
        ("search_items", json!({"where": owner}), no_field),
        ("search_items", json!({"fields": ["owner"]}), no_field),
        (
            "search_items",
            json!({"sort": {"field": "owner"}}),
            no_field,
        ),
        (
            "aggregate",
            json!({"agg": "count", "groupBy": "owner"}),
            no_field,
        ),
        (
            "aggregate",
            json!({"agg": "distinct", "field": "owner"}),
            no_field,
        ),
        (
            "aggregate",
            json!({"agg": "count", "where": owner}),
            no_field,
        ),
        (
            "field_stats",
            json!({"field": "price", "where": owner}),
            no_field,
        ),
        ("field_stats", json!({"field": "owner"}), no_field),
        (
            "movers",
            json!({"field": "owner", "rank": "dropPct"}),
            no_field,
        ),
        (
            "movers",
            json!({"field": "price", "rank": "dropPct", "where": owner}),
            no_field,
        ),
        ("events", json!({"field": "owner"}), no_field),
        ("events", json!({"where": owner}), no_field),
        (
            "metric_history",
            json!({"metric": "by_owner"}),
            "no metric named `by_owner`",
        ),
    ];
    for (skill, args, expected) in probes {
        let text = ask(skill, args.clone()).unwrap_err();
        assert!(text.contains(expected), "{skill} {args}: {text}");
    }
}

#[test]
fn bad_arguments_are_explained_to_the_model() {
    let text = ask("search_items", json!({"colour": "red"})).unwrap_err();
    assert!(text.contains("bad arguments"), "{text}");
    let text = ask("aggregate", json!({"agg": "sum", "field": "category"})).unwrap_err();
    assert!(text.contains("not a number"), "{text}");
    let text = ask("aggregate", json!({"agg": "avg"})).unwrap_err();
    assert!(text.contains("needs a `field`"), "{text}");
    let text = ask("movers", json!({"field": "stock", "rank": "dropPct"})).unwrap_err();
    assert!(text.contains("not a number"), "{text}");
}

#[test]
fn watched_items_can_be_listed() {
    let (store, collector) = seeded();
    store.set_watched(&collector.id, "A", true, NOW).unwrap();
    let answer = ask_in(
        &store,
        &collector,
        "search_items",
        &json!({"watchedOnly": true}),
    )
    .unwrap();
    assert_eq!(titles(&answer, "items"), ["Mouse"]);
    assert_eq!(answer["items"][0]["watched"], true);
}

#[test]
fn aggregates_group_and_count() {
    let grouped = ask(
        "aggregate",
        json!({"agg": "avg", "field": "price", "groupBy": "category"}),
    )
    .unwrap();
    let groups = grouped["groups"].as_array().unwrap();
    assert_eq!(groups[0], json!({"group": "Keys", "value": 210.0}));
    assert_eq!(groups[3], json!({"group": "Cables", "value": 12.0}));
    let counted = ask(
        "aggregate",
        json!({"agg": "count", "where": [{"field": "price", "op": "gt", "value": 85}]}),
    )
    .unwrap();
    assert_eq!(counted["value"], 3.0);
}

#[test]
fn statistics_describe_the_spread() {
    let stats = ask("field_stats", json!({"field": "price"})).unwrap();
    assert_eq!(stats["count"], 6);
    assert_eq!(stats["min"], 12.0);
    assert_eq!(stats["max"], 220.0);
    assert_eq!(stats["median"], 85.0);
    assert_eq!(stats["sum"], 652.0);
    let binned: u64 = stats["histogram"]
        .as_array()
        .unwrap()
        .iter()
        .map(|bin| bin["count"].as_u64().unwrap())
        .sum();
    assert_eq!(binned, 6);
    let none = ask(
        "field_stats",
        json!({"field": "price", "where": [{"field": "category", "op": "eq", "value": "Nothing"}]}),
    )
    .unwrap();
    assert_eq!(none["count"], 0);
}

#[test]
fn movers_rank_by_how_much_a_value_moved() {
    let drops = ask(
        "movers",
        json!({"field": "price", "rank": "dropPct", "window": "30d", "limit": 2}),
    )
    .unwrap();
    assert_eq!(titles(&drops, "rows"), ["Headset", "Mouse"]);
    assert_eq!(drops["rows"][0]["before"], 300.0);
    assert_eq!(drops["rows"][0]["current"], 200.0);
    let busiest = ask(
        "movers",
        json!({"field": "price", "rank": "mostChanges", "window": "30d", "limit": 1}),
    )
    .unwrap();
    assert!(busiest["rows"][0]["changes"].as_u64().unwrap() >= 2);
}

#[test]
fn events_list_what_changed_newest_first() {
    let falls = ask(
        "events",
        json!({"kinds": ["changed"], "field": "price", "direction": "down", "window": "30d", "limit": 25}),
    )
    .unwrap();
    let rows = falls["events"].as_array().unwrap();
    assert_eq!(rows.len(), 4);
    assert!(
        rows.iter()
            .all(|row| row["kind"] == "changed" && row["field"] == "price")
    );
    let times: Vec<&str> = rows.iter().map(|row| row["at"].as_str().unwrap()).collect();
    assert!(times.windows(2).all(|pair| pair[0] >= pair[1]));
    let arrivals = ask("events", json!({"kinds": ["new"], "window": "30d"})).unwrap();
    assert_eq!(titles(&arrivals, "events"), ["Webcam"]);
}

#[test]
fn one_item_has_a_history() {
    let answer = ask("item_history", json!({"title": "headset"})).unwrap();
    assert_eq!(answer["key"], "E");
    let price = &answer["history"][0];
    assert_eq!(price["field"], "price");
    assert_eq!(price["first"], 300.0);
    assert_eq!(price["latest"], 200.0);
    assert_eq!(price["lowest"], 200.0);
    assert_eq!(price["highest"], 300.0);
    assert_eq!(price["changes"], 2);
    assert!(!answer.to_string().contains("alice"));

    let by_key = ask("item_history", json!({"key": "F"})).unwrap();
    assert_eq!(by_key["title"], "Webcam");
}

#[test]
fn an_unclear_item_is_not_guessed() {
    let several = ask("item_history", json!({"title": "e"})).unwrap();
    assert!(several["error"].as_str().unwrap().contains("several"));
    assert!(several["matches"].as_array().unwrap().len() > 1);
    let missing = ask("item_history", json!({"title": "zzz"})).unwrap();
    assert_eq!(missing["error"], "no item matches");
    let neither = ask("item_history", json!({})).unwrap();
    assert!(neither["error"].as_str().unwrap().contains("either"));
}

#[test]
fn metrics_have_a_history() {
    let built_in = ask(
        "metric_history",
        json!({"metric": "_items", "range": "all"}),
    )
    .unwrap();
    let points = built_in["series"][0]["points"].as_array().unwrap();
    assert_eq!(points.len(), 3);
    assert_eq!(built_in["series"][0]["first"], 5.0);
    assert_eq!(built_in["series"][0]["latest"], 6.0);
    let declared = ask("metric_history", json!({"metric": "avg"})).unwrap();
    assert_eq!(declared["unit"], "LKR");
    assert_eq!(declared["series"][0]["readings"], 3);
    assert!(ask("metric_history", json!({"metric": "nope"})).is_err());
}

#[test]
fn recent_runs_are_listed() {
    let answer = ask("runs", json!({"limit": 2})).unwrap();
    let runs = answer["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0]["records"], 6);
    assert_eq!(runs[0]["new"], 1);
}

#[test]
fn the_calculator_does_arithmetic_and_nothing_else() {
    let sum = |text: &str| ask("calculate", json!({"expression": text}));
    assert_eq!(sum("(200 - 300) / 300 * 100").unwrap()["result"], -33.3333);
    assert_eq!(sum("2 ^ 3 ^ 2").unwrap()["result"], 512.0);
    assert_eq!(sum("-(1 + 2) * 4.5").unwrap()["result"], -13.5);
    assert!(sum("1 / 0").is_err());
    assert!(sum("1 + ").is_err());
    assert!(sum("max(1, 2)").is_err());
    assert!(sum("1; drop table").is_err());
    assert!(sum(&format!("{}1{}", "(".repeat(40), ")".repeat(40))).is_err());
    assert!(sum(&"1+".repeat(200)).is_err());
}
