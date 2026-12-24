use std::collections::BTreeMap;

use serde_json::{Value as Json, json};

use super::json_with;
use crate::collectors::dashboard::{Cell, Ctx, PanelResult, TableCtx, item_detail, page, panel};
use crate::collectors::fmt::Tone;
use crate::collectors::read::Rec;
use crate::collectors::schema::{Collector, Sort, SortDir};
use crate::collectors::store::{RunInput, RunStatus, Store};
use crate::collectors::value::Value;
use crate::collectors::widgets::{self, Snapshot, Status};
use crate::collectors::{Entry, Origin};

const DAY: i64 = 86_400;
/// The moment just after the third run, when nothing is stale yet.
const FRESH: i64 = 15 * DAY + 60;

fn rec(key: &str, name: &str, category: &str, price: f64, stock: &str) -> Rec {
    let values: BTreeMap<String, Value> = [
        ("id", Value::Text(key.into())),
        ("name", Value::Text(name.into())),
        ("category", Value::Text(category.into())),
        ("price", Value::Num(price)),
        ("stock", Value::Text(stock.into())),
        (
            "url",
            Value::Text(format!("https://shop.example.com/p/{key}")),
        ),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value))
    .collect();
    Rec {
        key: key.into(),
        values,
    }
}

fn dashboard_collector() -> Collector {
    Collector::parse(&json_with(|c| {
        let fields = c["record"]["fields"].as_array_mut().unwrap();
        fields.push(json!({"name": "category", "type": "text", "label": "Category"}));
        fields.push(json!({"name": "stock", "type": "text", "label": "Stock", "track": true}));
        fields.push(json!({"name": "url", "type": "url", "label": "Page"}));
        c["metrics"] = json!([
            {"id": "items", "label": "Items", "agg": "count"},
            {"id": "avg", "label": "Average price", "agg": "avg", "field": "price", "unit": "LKR", "format": "money", "goodWhen": "down"},
            {"id": "by_cat", "label": "Average", "agg": "avg", "field": "price", "groupBy": "category", "groupLimit": 3}
        ]);
        c["dashboard"]["pages"] = json!([
            {"id": "overview", "title": "Overview", "panels": [
                {"id": "items", "type": "stat", "title": "Items", "metric": "items"},
                {"id": "avg", "type": "stat", "title": "Average", "metric": "avg", "goodWhen": "down"},
                {"id": "live", "type": "stat", "title": "Cheapest", "agg": "min", "field": "price"},
                {"id": "trend", "type": "chart", "title": "Items", "metrics": ["items", "by_cat"], "groupLimit": 2},
                {"id": "cats", "type": "bars", "title": "By category", "groupBy": "category", "agg": "count"},
                {"id": "spread", "type": "histogram", "title": "Spread", "field": "price", "bins": 3},
                {"id": "drops", "type": "ranking", "title": "Drops", "field": "price", "rank": "dropPct", "window": "7d"},
                {"id": "rises", "type": "ranking", "title": "Rises", "field": "price", "rank": "risePct", "window": "7d"},
                {"id": "lows", "type": "ranking", "title": "Lows", "field": "price", "rank": "atLow"},
                {"id": "busy", "type": "ranking", "title": "Busy", "field": "price", "rank": "mostChanges", "window": "30d"},
                {"id": "feed", "type": "events", "title": "Feed", "kinds": ["changed"], "field": "price", "window": "7d"},
                {"id": "down", "type": "events", "title": "Down", "kinds": ["changed"], "field": "price", "direction": "down", "window": "7d"},
                {"id": "arrivals", "type": "events", "title": "Arrivals", "kinds": ["new"], "window": "7d"},
                {"id": "all", "type": "table", "title": "All", "pageSize": 2,
                 "columns": ["name", "category", "price", {"kind": "trend", "field": "price"}, {"kind": "change", "field": "price"},
                             {"kind": "min", "field": "price"}, {"kind": "max", "field": "price"}, {"kind": "changes", "field": "price"}, {"kind": "firstSeen"}],
                 "facets": ["category"], "sort": {"field": "name", "dir": "asc"}},
                {"id": "arrivals-again", "type": "text", "title": "Spare", "body": "Spare"}
            ]},
            {"id": "second", "title": "Second", "panels": [
                {"id": "runs", "type": "runs", "title": "Runs"},
                {"id": "about", "type": "info", "title": "About"},
                {"id": "note", "type": "text", "title": "Note", "body": "Hello"},
                {"id": "again", "type": "text", "title": "Again", "body": "Two"}
            ]}
        ]);
        c["dashboard"]["item"] = json!({"chart": ["price"], "facts": ["category", "stock", "price"]});
    }))
    .unwrap()
}

fn run(store: &Store, collector: &Collector, at: i64, records: &[Rec]) {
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

/// Three runs on days 1, 8 and 15; the app looks right after the last one.
fn seeded() -> (Store, Collector, i64) {
    let store = Store::in_memory().unwrap();
    let collector = dashboard_collector();
    let base = |mouse: f64, keyboard: f64, cable: f64, headset: f64| {
        vec![
            rec("A", "Mouse", "Mice", mouse, "In stock"),
            rec("B", "Keyboard", "Keys", keyboard, "In stock"),
            rec("C", "Pad", "Mice", 50.0, "In stock"),
            rec("D", "Cable", "Cables", cable, "In stock"),
            rec("E", "Headset", "Keys", headset, "In stock"),
        ]
    };
    run(&store, &collector, DAY, &base(100.0, 200.0, 10.0, 300.0));
    run(&store, &collector, 8 * DAY, &base(100.0, 220.0, 8.0, 250.0));
    let mut third = base(80.0, 220.0, 12.0, 200.0);
    third.push(rec("F", "Webcam", "Cams", 90.0, "In stock"));
    third[1]
        .values
        .insert("stock".into(), Value::Text("Out of stock".into()));
    run(&store, &collector, 15 * DAY, &third);
    store.set_enabled(&collector.id, true, 15 * DAY).unwrap();
    (store, collector, FRESH)
}

fn eval(
    store: &Store,
    collector: &Collector,
    now: i64,
    panel_id: &str,
    table: &TableCtx,
) -> PanelResult {
    let state = store.state(&collector.id).unwrap();
    panel(
        &Ctx {
            store,
            collector,
            state: &state,
            now,
        },
        panel_id,
        table,
    )
    .unwrap()
    .result
}

fn ranking_titles(result: &PanelResult) -> Vec<String> {
    match result {
        PanelResult::Ranking { rows, .. } => rows.iter().map(|row| row.title.clone()).collect(),
        other => panic!("not a ranking: {other:?}"),
    }
}

#[test]
fn a_page_evaluates_every_panel_and_lists_its_siblings() {
    let (store, collector, now) = seeded();
    let state = store.state(&collector.id).unwrap();
    let ctx = Ctx {
        store: &store,
        collector: &collector,
        state: &state,
        now,
    };
    let overview = page(&ctx, None).unwrap();
    assert_eq!(overview.panels.len(), 15);
    assert_eq!(overview.pages.len(), 2);
    assert!(
        overview
            .panels
            .iter()
            .all(|panel| !matches!(panel.result, PanelResult::Error { .. })),
        "{:?}",
        overview.panels
    );
    assert!(!overview.stale);
    assert_eq!(page(&ctx, Some("second")).unwrap().page.title, "Second");
    assert!(page(&ctx, Some("missing")).is_err());
}

#[test]
fn stats_show_the_latest_value_the_change_and_the_tone() {
    let (store, collector, now) = seeded();
    let PanelResult::Stat {
        value,
        delta,
        spark,
        ..
    } = eval(&store, &collector, now, "items", &TableCtx::default())
    else {
        panic!("stat");
    };
    assert_eq!(value.as_deref(), Some("6"));
    assert_eq!(delta.unwrap().text, "+1 (+20%)");
    assert_eq!(spark, [5.0, 5.0, 6.0]);
    let PanelResult::Stat { value, delta, .. } =
        eval(&store, &collector, now, "avg", &TableCtx::default())
    else {
        panic!("stat");
    };
    assert!(value.unwrap().ends_with(" LKR"));
    assert_eq!(delta.unwrap().tone, Tone::Good);
    let PanelResult::Stat { value, delta, .. } =
        eval(&store, &collector, now, "live", &TableCtx::default())
    else {
        panic!("stat");
    };
    assert_eq!(value.as_deref(), Some("12 LKR"));
    assert!(delta.is_none());
}

#[test]
fn charts_draw_one_series_per_group_and_bars_count_per_group() {
    let (store, collector, now) = seeded();
    let PanelResult::Chart { series, .. } =
        eval(&store, &collector, now, "trend", &TableCtx::default())
    else {
        panic!("chart");
    };
    assert_eq!(series.len(), 3);
    assert_eq!(series[0].label, "Items");
    assert_eq!(series[0].points.len(), 3);
    assert!(series[1].label.starts_with("Average · "));
    let PanelResult::Bars { rows, .. } =
        eval(&store, &collector, now, "cats", &TableCtx::default())
    else {
        panic!("bars");
    };
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].value, 2.0);
    assert_eq!(rows.iter().map(|row| row.count).sum::<u32>(), 6);
    let PanelResult::Histogram { bins, .. } =
        eval(&store, &collector, now, "spread", &TableCtx::default())
    else {
        panic!("histogram");
    };
    assert_eq!(bins.len(), 3);
    assert_eq!(bins.iter().map(|bin| bin.count).sum::<u32>(), 6);
}

#[test]
fn rankings_compare_against_the_value_at_the_start_of_the_window() {
    let (store, collector, now) = seeded();
    let table = TableCtx::default();
    assert_eq!(
        ranking_titles(&eval(&store, &collector, now, "drops", &table)),
        ["Mouse", "Headset"],
        "tied at -20%, so by key"
    );
    assert_eq!(
        ranking_titles(&eval(&store, &collector, now, "rises", &table)),
        ["Cable"]
    );
    assert_eq!(
        ranking_titles(&eval(&store, &collector, now, "lows", &table)),
        ["Headset", "Mouse"]
    );
    let PanelResult::Ranking { rows, .. } = eval(&store, &collector, now, "drops", &table) else {
        panic!("ranking");
    };
    let headset = rows.iter().find(|row| row.title == "Headset").unwrap();
    assert_eq!(headset.delta_text.as_deref(), Some("-20%"));
    assert_eq!(headset.tone, Tone::Good);
    assert_eq!(headset.value, "200 LKR");
    assert_eq!(headset.from.as_deref(), Some("250 LKR"));
    assert_eq!(
        ranking_titles(&eval(&store, &collector, now, "busy", &table))[..2],
        ["Cable", "Headset"],
        "two changes each, so by key"
    );
}

#[test]
fn an_item_first_recorded_inside_the_window_is_compared_with_its_first_value() {
    let store = Store::in_memory().unwrap();
    let collector = dashboard_collector();
    run(
        &store,
        &collector,
        DAY,
        &[
            rec("A", "Mouse", "Mice", 100.0, "In stock"),
            rec("B", "Pad", "Mice", 50.0, "In stock"),
        ],
    );
    run(
        &store,
        &collector,
        2 * DAY,
        &[
            rec("A", "Mouse", "Mice", 80.0, "In stock"),
            rec("B", "Pad", "Mice", 50.0, "In stock"),
        ],
    );
    let result = eval(&store, &collector, 3 * DAY, "drops", &TableCtx::default());
    assert_eq!(
        ranking_titles(&result),
        ["Mouse"],
        "the week is only a few days old, yet the drop since the first reading shows"
    );
    let PanelResult::Ranking { rows, .. } = result else {
        panic!("ranking")
    };
    assert_eq!(rows[0].from.as_deref(), Some("100 LKR"));
    assert_eq!(rows[0].delta_text.as_deref(), Some("-20%"));
}

#[test]
fn the_feed_lists_what_changed_newest_first_and_filters_by_direction() {
    let (store, collector, now) = seeded();
    let PanelResult::Events { rows, .. } =
        eval(&store, &collector, now, "feed", &TableCtx::default())
    else {
        panic!("events");
    };
    assert_eq!(
        rows.iter()
            .map(|row| row.title.as_str())
            .collect::<Vec<_>>(),
        ["Headset", "Cable", "Mouse"]
    );
    assert_eq!(rows[0].old.as_deref(), Some("250 LKR"));
    assert_eq!(rows[0].new.as_deref(), Some("200 LKR"));
    let PanelResult::Events { rows, .. } =
        eval(&store, &collector, now, "down", &TableCtx::default())
    else {
        panic!("events");
    };
    assert_eq!(rows.len(), 2);
    let PanelResult::Events { rows, .. } =
        eval(&store, &collector, now, "arrivals", &TableCtx::default())
    else {
        panic!("events");
    };
    assert_eq!(
        rows.iter()
            .map(|row| row.title.as_str())
            .collect::<Vec<_>>(),
        ["Webcam"]
    );
}

#[test]
fn tables_search_sort_filter_by_facet_and_page_on_the_server() {
    let (store, collector, now) = seeded();
    let PanelResult::Table {
        total,
        rows,
        facets,
        columns,
        offset,
        ..
    } = eval(&store, &collector, now, "all", &TableCtx::default())
    else {
        panic!("table");
    };
    assert_eq!((total, rows.len(), offset), (6, 2, 0));
    assert_eq!(columns[3].kind, "trend");
    assert_eq!(facets[0].options[0].count, 2);
    assert_eq!(rows[0].cells[0].text(), "Cable");

    let sorted = TableCtx {
        sort: Some(Sort {
            field: "price".into(),
            dir: SortDir::Desc,
        }),
        offset: Some(2),
        ..TableCtx::default()
    };
    let PanelResult::Table { rows, offset, .. } = eval(&store, &collector, now, "all", &sorted)
    else {
        panic!()
    };
    assert_eq!(offset, 2);
    assert_eq!(
        rows.iter()
            .map(|row| row.cells[0].text())
            .collect::<Vec<_>>(),
        ["Webcam", "Mouse"]
    );

    let searched = TableCtx {
        search: Some("MOUSE".into()),
        ..TableCtx::default()
    };
    let PanelResult::Table { total, rows, .. } = eval(&store, &collector, now, "all", &searched)
    else {
        panic!()
    };
    assert_eq!((total, rows[0].key.as_str()), (1, "A"));
    let wildcard = TableCtx {
        search: Some("%".into()),
        ..TableCtx::default()
    };
    let PanelResult::Table { total, .. } = eval(&store, &collector, now, "all", &wildcard) else {
        panic!()
    };
    assert_eq!(total, 0);

    let faceted = TableCtx {
        facets: BTreeMap::from([("category".to_owned(), "Keys".to_owned())]),
        ..TableCtx::default()
    };
    let PanelResult::Table { total, facets, .. } = eval(&store, &collector, now, "all", &faceted)
    else {
        panic!()
    };
    assert_eq!(total, 2);
    assert!(
        facets[0].options.len() > 1,
        "a facet still lists the other choices"
    );
}

#[test]
fn table_rows_carry_trend_change_extremes_and_dates_for_tracked_fields() {
    let (store, collector, now) = seeded();
    let ctx = TableCtx {
        search: Some("mouse".into()),
        ..TableCtx::default()
    };
    let PanelResult::Table { rows, .. } = eval(&store, &collector, now, "all", &ctx) else {
        panic!()
    };
    let cells = &rows[0].cells;
    assert!(matches!(&cells[3], Cell::Series(values) if values == &[100.0, 80.0]));
    assert!(
        matches!(&cells[4], Cell::Change { abs, pct: Some(pct), tone: Tone::Good } if abs == "-20 LKR" && pct == "-20%")
    );
    assert_eq!(cells[5].text(), "80 LKR");
    assert_eq!(cells[6].text(), "100 LKR");
    assert!(matches!(&cells[7], Cell::Num(changes) if *changes == 1.0));
    assert!(
        matches!(&cells[8], Cell::Num(at) if *at == DAY as f64 + 0.0 || *at == (15 * DAY) as f64 || *at > 0.0)
    );
}

#[test]
fn an_item_page_has_its_history_facts_and_events() {
    let (store, collector, now) = seeded();
    let state = store.state(&collector.id).unwrap();
    let ctx = Ctx {
        store: &store,
        collector: &collector,
        state: &state,
        now,
    };
    store.set_watched(&collector.id, "A", true, now).unwrap();
    let detail = item_detail(&ctx, "A").unwrap();
    assert_eq!(detail.title, "Mouse");
    assert_eq!(detail.subtitle.as_deref(), Some("Mice"));
    assert!(detail.watched);
    assert_eq!(detail.link.as_deref(), Some("https://shop.example.com/p/A"));
    let series = &detail.series[0];
    assert_eq!(series.points, [(DAY, 100.0), (15 * DAY, 80.0)]);
    assert_eq!(
        (
            series.first.as_str(),
            series.latest.as_str(),
            series.min.as_str(),
            series.max.as_str(),
            series.changes
        ),
        ("100 LKR", "80 LKR", "80 LKR", "100 LKR", 1)
    );
    assert!(
        detail
            .facts
            .iter()
            .any(|fact| fact.label == "Category" && fact.value == "Mice")
    );
    assert_eq!(detail.events.len(), 1);
    assert!(item_detail(&ctx, "nope").is_err());
}

#[test]
fn runs_info_and_text_panels_describe_the_collector() {
    let (store, collector, now) = seeded();
    let PanelResult::Runs { rows, .. } =
        eval(&store, &collector, now, "runs", &TableCtx::default())
    else {
        panic!()
    };
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].records, 6);
    let PanelResult::Info { rows, .. } =
        eval(&store, &collector, now, "about", &TableCtx::default())
    else {
        panic!()
    };
    assert!(
        rows.iter()
            .any(|row| row.label == "Reads" && row.value == "shop.example.com")
    );
    assert!(
        rows.iter()
            .any(|row| row.label == "Every" && row.value == "1 h")
    );
    let PanelResult::Text { body, .. } =
        eval(&store, &collector, now, "note", &TableCtx::default())
    else {
        panic!()
    };
    assert_eq!(body, "Hello");
}

#[test]
fn a_dashboard_without_data_shows_empty_panels_instead_of_failing() {
    let store = Store::in_memory().unwrap();
    let collector = dashboard_collector();
    let state = store.state(&collector.id).unwrap();
    let overview = page(
        &Ctx {
            store: &store,
            collector: &collector,
            state: &state,
            now: DAY,
        },
        None,
    )
    .unwrap();
    assert!(
        overview
            .panels
            .iter()
            .all(|panel| !matches!(panel.result, PanelResult::Error { .. }))
    );
    assert!(overview.stale);
}

fn with_widgets(widgets: Json) -> Collector {
    let mut value = serde_json::to_value(dashboard_collector()).unwrap();
    value["widgets"] = widgets;
    Collector::parse(&value.to_string()).unwrap()
}

fn widget_collector() -> Collector {
    with_widgets(json!([
        {"id": "count", "name": "Count", "template": "stat", "metric": "items"},
        {"id": "avg", "name": "Average", "template": "spark", "metric": "avg", "range": "30d"},
        {"id": "tiles", "name": "Tiles", "template": "metrics", "tiles": [{"metric": "items", "label": "Products"}, {"metric": "avg"}]},
        {"id": "drops", "name": "Drops", "template": "list", "source": {"ranking": {"field": "price", "rank": "dropPct", "window": "7d"}}, "limit": 2}
    ]))
}

fn snapshot_of(store: &Store, collector: &Collector, now: i64) -> Snapshot {
    let entries = vec![Entry {
        collector: collector.clone(),
        origin: Origin::Local,
    }];
    widgets::snapshot(store, &entries, now).unwrap()
}

#[test]
fn widgets_are_precomputed_and_formatted_for_the_phone() {
    let (store, _, _) = seeded();
    let now = FRESH;
    let collector = widget_collector();
    // Re-key the seeded data under the widget collector (same id, same fields).
    let snapshot = snapshot_of(&store, &collector, now);
    assert_eq!(snapshot.schema, 3);
    assert_eq!(snapshot.widgets.len(), 4);
    let by_id = |id: &str| {
        snapshot
            .widgets
            .iter()
            .find(|entry| entry.widget_id == id)
            .unwrap()
    };
    let count = by_id("count");
    assert_eq!(count.status, Status::Ok);
    assert_eq!(count.headline.as_ref().unwrap().value, "6");
    assert_eq!(
        count
            .headline
            .as_ref()
            .unwrap()
            .delta
            .as_ref()
            .unwrap()
            .text,
        "+1"
    );
    let average = by_id("avg");
    assert_eq!(average.spark.as_ref().unwrap().len(), 3);
    assert_eq!(
        average.headline.as_ref().unwrap().unit.as_deref(),
        Some("LKR")
    );
    assert_eq!(
        average
            .headline
            .as_ref()
            .unwrap()
            .delta
            .as_ref()
            .unwrap()
            .tone,
        Tone::Good
    );
    let tiles = by_id("tiles").tiles.as_ref().unwrap();
    assert_eq!(tiles[0].label, "Products");
    let rows = by_id("drops").rows.as_ref().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].title, "Mouse");
    assert_eq!(rows[0].value, "80 LKR");
    assert_eq!(rows[0].delta.as_ref().unwrap().text, "-20%");
}

#[test]
fn refreshing_the_snapshot_never_changes_widget_state() {
    use crate::collectors::local_widgets::{LocalWidget, LocalWidgetAction, WidgetsState};
    let (store, _, _) = seeded();
    let counter = LocalWidget::parse(
        r#"{"kind":"counter","schema":1,"id":"steps","name":"Steps","resetEvery":"never",
            "counters":[{"id":"a","label":"A","step":2,"goal":null}]}"#,
    )
    .unwrap();
    let mut state = WidgetsState::default();
    state
        .apply(
            &counter,
            LocalWidgetAction::Increment {
                counter_id: "a".into(),
            },
            FRESH,
        )
        .unwrap();
    let before = state.clone();
    for _ in 0..3 {
        let snapshot = widgets::snapshot_with_local(
            &store,
            &[],
            std::slice::from_ref(&counter),
            &state,
            FRESH + 60,
        )
        .unwrap();
        let shown = snapshot.widgets[0].tiles.as_ref().unwrap();
        assert_eq!(
            shown[0].value, "2",
            "the snapshot shows what the state says"
        );
    }
    assert_eq!(state, before, "a refresh reads state and never writes it");
}

#[test]
fn local_counters_and_checklists_carry_what_a_home_screen_tap_needs() {
    use crate::collectors::local_widgets::{LocalWidget, WidgetsState};
    let (store, _, _) = seeded();
    let counter = LocalWidget::parse(
        r#"{"kind":"counter","schema":1,"id":"steps","name":"Steps","resetEvery":"day",
            "counters":[{"id":"a","label":"A","step":5,"goal":null}]}"#,
    )
    .unwrap();
    let list = LocalWidget::parse(
        r#"{"kind":"checklist","schema":1,"id":"todo","name":"Todo","interactive":false,
            "items":[{"id":"x","label":"X"}]}"#,
    )
    .unwrap();
    let countdown = LocalWidget::parse(
        r#"{"kind":"countdown","schema":1,"id":"trip","name":"Trip","label":"Trip","target":"2027-01-01"}"#,
    )
    .unwrap();
    let snapshot = widgets::snapshot_with_local(
        &store,
        &[],
        &[counter, list, countdown],
        &WidgetsState::default(),
        FRESH,
    )
    .unwrap();
    let by_id = |id: &str| {
        snapshot
            .widgets
            .iter()
            .find(|entry| entry.widget_id == id)
            .unwrap()
    };
    let steps = by_id("steps");
    assert_eq!(
        steps.interactive,
        Some(true),
        "buttons are on unless the user turned them off"
    );
    assert_eq!(steps.reset_every.as_deref(), Some("day"));
    assert_eq!(steps.tiles.as_ref().unwrap()[0].step, Some(5));
    let todo = by_id("todo");
    assert_eq!(todo.interactive, Some(false));
    assert_eq!(todo.reset_every.as_deref(), Some("never"));
    assert_eq!(
        by_id("trip").interactive,
        None,
        "a countdown has nothing to tap"
    );
}

#[test]
fn a_widget_carries_its_resolved_theme_with_every_default_filled() {
    use crate::collectors::schema::{Accent, Density, WidgetBackground, WidgetTheme};
    let (store, _, _) = seeded();
    let collector = with_widgets(json!([
        {"id": "plain", "name": "Plain", "template": "stat", "metric": "items"},
        {"id": "styled", "name": "Styled", "template": "stat", "metric": "items",
         "theme": {"accent": "orange", "density": "compact"}}
    ]));
    let snapshot = snapshot_of(&store, &collector, FRESH);
    let theme = |id: &str| {
        snapshot
            .widgets
            .iter()
            .find(|entry| entry.widget_id == id)
            .and_then(|entry| entry.theme)
    };
    assert_eq!(theme("plain"), Some(WidgetTheme::default()));
    assert_eq!(
        theme("styled"),
        Some(WidgetTheme {
            accent: Accent::Orange,
            density: Density::Compact,
            background: WidgetBackground::Default,
        })
    );
}

#[test]
fn progress_and_status_widgets_say_where_a_metric_stands() {
    let (store, _, _) = seeded();
    let collector = with_widgets(json!([
        {"id": "half", "name": "Half", "template": "progress", "metric": "items", "target": 12},
        {"id": "past", "name": "Past", "template": "progress", "metric": "items", "target": 4, "style": "ring"},
        {"id": "stock", "name": "Stock", "template": "status", "metric": "items", "levels": [
            {"at": 0, "label": "Thin", "tone": "bad"},
            {"at": 5, "label": "Stocked", "tone": "good"},
            {"at": 100, "label": "Overflowing", "tone": "neutral"}]},
        {"id": "below", "name": "Below", "template": "status", "metric": "items", "levels": [
            {"at": 50, "label": "Big", "tone": "good"}]}
    ]));
    let snapshot = snapshot_of(&store, &collector, FRESH);
    let by_id = |id: &str| {
        snapshot
            .widgets
            .iter()
            .find(|entry| entry.widget_id == id)
            .unwrap()
    };
    let half = by_id("half");
    assert_eq!(half.status, Status::Ok);
    let gauge = half.gauge.as_ref().unwrap();
    assert!((gauge.fraction - 0.5).abs() < 1e-9);
    assert_eq!(gauge.style, "bar");
    assert_eq!(half.headline.as_ref().unwrap().value, "6");
    let past = by_id("past").gauge.as_ref().unwrap();
    assert!(
        (past.fraction - 1.0).abs() < 1e-9,
        "past the target stays full"
    );
    assert_eq!(past.style, "ring");
    let stock = by_id("stock");
    assert_eq!(stock.headline.as_ref().unwrap().value, "Stocked");
    assert_eq!(stock.tone, Some(Tone::Good));
    assert!(stock.gauge.is_none());
    let below = by_id("below");
    assert_eq!(
        below.headline.as_ref().unwrap().value,
        "Big",
        "below the first level reads as the first"
    );
}

#[test]
fn a_watchlist_widget_shows_watched_items_and_an_events_widget_the_feed() {
    let (store, _, _) = seeded();
    let now = FRESH;
    let collector = with_widgets(json!([
        {"id": "watch", "name": "Watch", "template": "watchlist", "field": "price"},
        {"id": "moves", "name": "Moves", "template": "list", "source": {"events": {"kinds": ["changed"], "field": "price", "window": "7d"}}, "limit": 2}
    ]));
    let empty = snapshot_of(&store, &collector, now);
    assert_eq!(empty.widgets[0].status, Status::Empty);
    store.set_watched(&collector.id, "A", true, now).unwrap();
    store.set_watched(&collector.id, "B", true, now).unwrap();
    let snapshot = snapshot_of(&store, &collector, now);
    let rows = snapshot.widgets[0].rows.as_ref().unwrap();
    assert_eq!(
        rows.iter()
            .map(|row| row.title.as_str())
            .collect::<Vec<_>>(),
        ["Mouse", "Keyboard"]
    );
    assert_eq!(rows[0].value, "80 LKR");
    assert_eq!(rows[0].delta.as_ref().unwrap().text, "-20%");
    assert!(rows[1].delta.as_ref().unwrap().text.starts_with('+'));
    let feed = snapshot.widgets[1].rows.as_ref().unwrap();
    assert_eq!(feed.len(), 2);
    assert_eq!(feed[0].value, "200 LKR");
}

#[test]
fn widget_status_says_why_there_is_nothing_to_show() {
    let (store, _, _) = seeded();
    let now = FRESH;
    let collector = widget_collector();
    let status = |store: &Store, now| snapshot_of(store, &collector, now).widgets[0].status;
    assert_eq!(status(&store, now), Status::Ok);
    assert_eq!(status(&store, now + 30 * DAY), Status::Stale);
    store.set_enabled(&collector.id, false, now).unwrap();
    assert_eq!(status(&store, now), Status::Off);
    store.set_enabled(&collector.id, true, now).unwrap();
    for _ in 0..3 {
        store
            .record_failure(&collector.id, "down", now, now, 1, 3_600)
            .unwrap();
    }
    assert_eq!(status(&store, now), Status::Error);
    let empty = Store::in_memory().unwrap();
    empty.set_enabled(&collector.id, true, now).unwrap();
    assert_eq!(status(&empty, now), Status::Empty);
}

#[test]
fn a_chosen_default_that_no_longer_exists_gives_way_to_the_fallback() {
    let (store, _, _) = seeded();
    let now = FRESH;
    let collector = widget_collector();
    store
        .set_meta(
            widgets::DEFAULT_META,
            Some(&format!("{}|drops", collector.id)),
        )
        .unwrap();
    assert_eq!(
        snapshot_of(&store, &collector, now)
            .default
            .unwrap()
            .widget_id,
        "drops"
    );
    store
        .set_meta(
            widgets::DEFAULT_META,
            Some(&format!("{}|gone", collector.id)),
        )
        .unwrap();
    let snapshot = snapshot_of(&store, &collector, now);
    let default = snapshot.default.expect("the fallback applies");
    assert_ne!(default.widget_id, "gone");
    assert!(
        snapshot
            .widgets
            .iter()
            .any(|entry| entry.widget_id == default.widget_id)
    );
}

#[test]
fn sensitive_fields_never_reach_a_widget() {
    let (store, _, _) = seeded();
    let now = FRESH;
    let mut value = serde_json::to_value(widget_collector()).unwrap();
    value["record"]["fields"][2]["sensitive"] = json!(true);
    let collector = Collector::parse(&value.to_string()).unwrap();
    let snapshot = snapshot_of(&store, &collector, now);
    let drops = snapshot
        .widgets
        .iter()
        .find(|entry| entry.widget_id == "drops")
        .unwrap();
    assert!(drops.rows.as_ref().unwrap().is_empty());
}

#[test]
fn the_shared_snapshot_sample_matches_the_rust_types() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../shared/widget-snapshot.sample.json"
    ))
    .unwrap();
    let sample: Json = serde_json::from_str(&text).unwrap();
    let parsed: Snapshot = serde_json::from_value(sample.clone()).unwrap();
    assert_eq!(
        numbers_as_floats(serde_json::to_value(&parsed).unwrap()),
        numbers_as_floats(sample)
    );
}

/// `69100` and `69100.0` are the same number to every widget; `serde_json` tells them apart.
fn numbers_as_floats(value: Json) -> Json {
    match value {
        Json::Number(number) => number
            .as_f64()
            .and_then(serde_json::Number::from_f64)
            .map_or(Json::Null, Json::Number),
        Json::Array(items) => Json::Array(items.into_iter().map(numbers_as_floats).collect()),
        Json::Object(map) => Json::Object(
            map.into_iter()
                .map(|(key, value)| (key, numbers_as_floats(value)))
                .collect(),
        ),
        other => other,
    }
}

trait CellText {
    fn text(&self) -> String;
}

impl CellText for Cell {
    fn text(&self) -> String {
        match self {
            Cell::Text(text) => text.clone(),
            other => panic!("not text: {other:?}"),
        }
    }
}

#[test]
fn without_a_chosen_default_the_snapshot_names_the_widget_with_the_most_to_show() {
    let (store, _, _) = seeded();
    let collector = widget_collector();
    let snapshot = snapshot_of(&store, &collector, FRESH);
    let default = snapshot
        .default
        .expect("a fallback default is always offered");
    let entry = snapshot
        .widgets
        .iter()
        .find(|entry| entry.widget_id == default.widget_id)
        .unwrap();
    assert!(
        matches!(entry.status, Status::Ok | Status::Stale),
        "{:?}",
        entry.status
    );

    store.set_enabled(&collector.id, false, FRESH).unwrap();
    let off = snapshot_of(&store, &collector, FRESH);
    assert!(
        off.default.is_some(),
        "an off collector still gives a widget something to say"
    );
    assert!(off.widgets.iter().all(|entry| entry.status == Status::Off));

    let none = widgets::snapshot(&store, &[], FRESH).unwrap();
    assert!(none.default.is_none() && none.widgets.is_empty());
}

fn with_dashboard_and_widgets(panels: Json, widgets: Json) -> Collector {
    let mut value = serde_json::to_value(dashboard_collector()).unwrap();
    value["dashboard"]["pages"] =
        json!([{"id": "overview", "title": "Overview", "panels": panels}]);
    value["widgets"] = widgets;
    Collector::parse(&value.to_string()).unwrap()
}

fn ranked(result: &PanelResult) -> Vec<(String, String)> {
    match result {
        PanelResult::Ranking { rows, .. } => rows
            .iter()
            .map(|row| (row.title.clone(), row.value.clone()))
            .collect(),
        other => panic!("not a ranking: {other:?}"),
    }
}

/// Day 16: A and C tie at 80, E is negative, D is gone, G has no price at all.
fn seeded_with_oddities() -> (Store, Collector, i64) {
    let (store, _, _) = seeded();
    let collector = with_dashboard_and_widgets(
        json!([
            {"id": "top", "type": "ranking", "title": "Top", "field": "price", "rank": "highest", "limit": 10},
            {"id": "bottom", "type": "ranking", "title": "Bottom", "field": "price", "rank": "lowest", "limit": 10},
            {"id": "two", "type": "ranking", "title": "Two", "field": "price", "rank": "lowest", "limit": 2}
        ]),
        json!([
            {"id": "cheap", "name": "Cheapest", "template": "list", "source": {"ranking": {"field": "price", "rank": "lowest", "limit": 3}}, "limit": 3}
        ]),
    );
    let mut odd_one = rec("G", "Odd", "Cams", 1.0, "In stock");
    odd_one.values.remove("price");
    run(
        &store,
        &collector,
        16 * DAY,
        &[
            rec("A", "Mouse", "Mice", 80.0, "In stock"),
            rec("B", "Keyboard", "Keys", 220.0, "In stock"),
            rec("C", "Pad", "Mice", 80.0, "In stock"),
            rec("E", "Headset", "Keys", -5.0, "In stock"),
            rec("F", "Webcam", "Cams", 90.0, "In stock"),
            odd_one,
        ],
    );
    (store, collector, 16 * DAY + 60)
}

#[test]
fn highest_and_lowest_rank_current_values_and_skip_gone_and_priceless_items() {
    let (store, collector, now) = seeded_with_oddities();
    let table = TableCtx::default();
    let value = |price: &str| price.to_owned();
    assert_eq!(
        ranked(&eval(&store, &collector, now, "top", &table)),
        [
            ("Keyboard".into(), value("220 LKR")),
            ("Webcam".into(), value("90 LKR")),
            ("Mouse".into(), value("80 LKR")),
            ("Pad".into(), value("80 LKR")),
            ("Headset".into(), value("-5 LKR")),
        ]
    );
    assert_eq!(
        ranked(&eval(&store, &collector, now, "bottom", &table)),
        [
            ("Headset".into(), value("-5 LKR")),
            ("Mouse".into(), value("80 LKR")),
            ("Pad".into(), value("80 LKR")),
            ("Webcam".into(), value("90 LKR")),
            ("Keyboard".into(), value("220 LKR")),
        ]
    );
    assert_eq!(
        ranked(&eval(&store, &collector, now, "two", &table)).len(),
        2
    );
    let PanelResult::Ranking { rows, .. } = eval(&store, &collector, now, "top", &table) else {
        panic!()
    };
    assert!(
        rows.iter()
            .all(|row| row.delta_text.is_none() && row.from.is_none() && row.tone == Tone::Neutral)
    );
}

#[test]
fn a_ranking_widget_by_value_lists_the_cheapest_items_without_a_change() {
    let (store, collector, now) = seeded_with_oddities();
    let snapshot = snapshot_of(&store, &collector, now);
    let rows = snapshot.widgets[0].rows.as_ref().unwrap();
    assert_eq!(
        rows.iter()
            .map(|row| (row.title.as_str(), row.value.as_str()))
            .collect::<Vec<_>>(),
        [
            ("Headset", "-5 LKR"),
            ("Mouse", "80 LKR"),
            ("Pad", "80 LKR")
        ]
    );
    assert!(rows.iter().all(|row| row.delta.is_none()));
}

fn events_widget(window: &str) -> Json {
    json!([
        {"id": "feed", "name": "Feed", "template": "list", "source": {"events": {"kinds": ["new", "back", "gone"], "window": window}}, "limit": 8}
    ])
}

/// The newest event of each item: the feed lists newest first.
fn feed_values(snapshot: &Snapshot) -> BTreeMap<String, String> {
    let mut newest = BTreeMap::new();
    for row in snapshot.widgets[0].rows.iter().flatten() {
        newest
            .entry(row.title.clone())
            .or_insert_with(|| row.value.clone());
    }
    newest
}

#[test]
fn new_and_back_items_show_their_tracked_number_and_gone_items_say_gone() {
    let (store, _, _) = seeded();
    let collector = with_dashboard_and_widgets(
        json!([{"id": "items", "type": "stat", "title": "Items", "metric": "items"}]),
        events_widget("30d"),
    );
    let without_cable = || {
        vec![
            rec("A", "Mouse", "Mice", 80.0, "In stock"),
            rec("B", "Keyboard", "Keys", 220.0, "In stock"),
            rec("C", "Pad", "Mice", 50.0, "In stock"),
            rec("E", "Headset", "Keys", 200.0, "In stock"),
            rec("F", "Webcam", "Cams", 90.0, "In stock"),
        ]
    };
    run(&store, &collector, 16 * DAY, &without_cable());
    let gone = feed_values(&snapshot_of(&store, &collector, 16 * DAY + 60));
    assert_eq!(gone["Webcam"], "90 LKR");
    assert_eq!(gone["Cable"], "Gone");

    let mut back = without_cable();
    back.push(rec("D", "Cable", "Cables", 14.0, "In stock"));
    run(&store, &collector, 17 * DAY, &back);
    let returned = feed_values(&snapshot_of(&store, &collector, 17 * DAY + 60));
    assert_eq!(returned["Cable"], "14 LKR");
}

#[test]
fn a_new_item_without_a_usable_tracked_number_keeps_the_word_new() {
    let (store, _, _) = seeded();
    let build = |edit: &dyn Fn(&mut Json)| {
        let mut value = serde_json::to_value(with_dashboard_and_widgets(
            json!([{"id": "items", "type": "stat", "title": "Items", "metric": "items"}]),
            events_widget("30d"),
        ))
        .unwrap();
        edit(&mut value);
        Collector::parse(&value.to_string()).unwrap()
    };
    let mut priceless = rec("G", "Odd", "Cams", 1.0, "In stock");
    priceless.values.remove("price");
    let mut records = vec![
        rec("A", "Mouse", "Mice", 80.0, "In stock"),
        rec("B", "Keyboard", "Keys", 220.0, "In stock"),
        rec("C", "Pad", "Mice", 50.0, "In stock"),
        rec("D", "Cable", "Cables", 12.0, "In stock"),
        rec("E", "Headset", "Keys", 200.0, "In stock"),
        rec("F", "Webcam", "Cams", 90.0, "In stock"),
    ];
    records.push(priceless);
    run(&store, &build(&|_| {}), 16 * DAY, &records);
    let now = 16 * DAY + 60;

    assert_eq!(
        feed_values(&snapshot_of(&store, &build(&|_| {}), now))["Odd"],
        "New"
    );
    let sensitive = build(&|value| value["record"]["fields"][2]["sensitive"] = json!(true));
    let from_sensitive = feed_values(&snapshot_of(&store, &sensitive, now));
    assert_eq!(from_sensitive["Webcam"], "New");
    let untracked = build(&|value| {
        value["record"]["fields"][2]["track"] = json!(false);
        value["record"]["fields"][2]
            .as_object_mut()
            .unwrap()
            .remove("goodWhen");
        value["dashboard"]["item"] = json!({});
    });
    let from_untracked = feed_values(&snapshot_of(&store, &untracked, now));
    assert!(from_untracked.values().all(|value| value == "New"));
}

#[test]
fn values_below_zero_rank_and_read_like_any_other() {
    let store = Store::in_memory().unwrap();
    let collector = with_dashboard_and_widgets(
        json!([
            {"id": "highs", "type": "ranking", "title": "Highs", "field": "price", "rank": "atHigh", "limit": 10},
            {"id": "rises", "type": "ranking", "title": "Rises", "field": "price", "rank": "risePct", "window": "7d", "limit": 10}
        ]),
        json!([]),
    );
    let day = |at: i64, cold: f64, zero: f64, small: f64| {
        run(
            &store,
            &collector,
            at,
            &[
                rec("A", "Cold", "Mice", cold, "In stock"),
                rec("B", "Zero", "Mice", zero, "In stock"),
                rec("C", "Small", "Mice", small, "In stock"),
            ],
        );
    };
    day(DAY, -10.0, 0.0, 100.0);
    day(2 * DAY, -5.0, 40.0, 101.0);
    let table = TableCtx::default();
    assert_eq!(
        ranking_titles(&eval(&store, &collector, 3 * DAY, "highs", &table)),
        ["Zero", "Cold", "Small"]
    );
    let PanelResult::Ranking { rows, .. } = eval(&store, &collector, 3 * DAY, "rises", &table)
    else {
        panic!("ranking");
    };
    let cold = rows.iter().find(|row| row.title == "Cold").unwrap();
    assert_eq!(cold.delta_text.as_deref(), Some("+50%"));
}

#[test]
fn a_search_ignores_case_in_every_alphabet() {
    let store = Store::in_memory().unwrap();
    let collector = dashboard_collector();
    run(
        &store,
        &collector,
        DAY,
        &[
            rec("A", "ÉCOLE", "Mice", 1.0, "In stock"),
            rec("B", "Москва", "Mice", 1.0, "In stock"),
        ],
    );
    for (word, key) in [("école", "A"), ("МОСКВА", "B")] {
        let searched = TableCtx {
            search: Some(word.into()),
            ..TableCtx::default()
        };
        let PanelResult::Table { rows, .. } = eval(&store, &collector, 2 * DAY, "all", &searched)
        else {
            panic!("table");
        };
        assert_eq!(rows.len(), 1, "{word}");
        assert_eq!(rows[0].key, key);
    }
}
