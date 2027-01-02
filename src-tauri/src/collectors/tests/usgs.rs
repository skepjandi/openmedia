use super::{Fake, block_on};
use crate::collectors::bundled;
use crate::collectors::dashboard::PanelResult;
use crate::collectors::engine::{Control, Limits, crawl};
use crate::collectors::schema::Collector;
use crate::collectors::value::Value;
use crate::collectors::widgets::Status;
use crate::collectors::{Collectors, Store};

const FIXTURE: &str =
    include_str!("../../../../collectors/fixtures/usgs-significant-earthquakes/events.json");

fn collector() -> Collector {
    bundled::all()
        .iter()
        .find(|bundled| bundled.collector.id == "market.official.usgs-significant-earthquakes")
        .expect("the USGS collector is bundled")
        .collector
        .clone()
}

#[test]
fn reads_the_declared_json_feed_and_tracks_public_event_values() {
    let fake = Fake::at(1_800_000_000);
    fake.set(
        "https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/significant_month.geojson",
        FIXTURE,
    );
    let result = block_on(crawl(
        &collector(),
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .expect("fixture parses");

    assert!(result.complete);
    assert_eq!(result.records.len(), 2);
    let largest = result
        .records
        .iter()
        .find(|record| record.key == "us-example")
        .unwrap();
    assert_eq!(
        largest.values["place"],
        Value::Text("120 km east of Example Bay, Alaska".into())
    );
    assert_eq!(largest.values["magnitude"], Value::Num(6.2));
    assert_eq!(largest.values["depth_km"], Value::Num(42.5));
    assert_eq!(
        fake.fetched.lock().unwrap().as_slice(),
        ["https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/significant_month.geojson"]
    );
}

#[test]
fn the_widgets_rank_the_strongest_quakes_and_show_the_magnitude_of_the_newly_reported_ones() {
    const FEED: &str =
        "https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/significant_month.geojson";
    let now = 1_800_000_000;
    let mut collector = collector();
    collector.id = "local.usgs-fixture".into();
    let collectors = Collectors::with(Store::in_memory().unwrap());
    collectors.save_local(&collector, true).unwrap();
    collectors
        .set_enabled(&collector.id, true, true, now)
        .unwrap();
    let fake = Fake::at(now);
    fake.set(FEED, FIXTURE);
    block_on(collectors.run(&fake, &collector.id, true)).unwrap();

    let first = collectors.widget_snapshot(true, now + 60).unwrap();
    let on_first_run = |id: &str| {
        first
            .widgets
            .iter()
            .find(|entry| entry.collector_id == collector.id && entry.widget_id == id)
            .unwrap()
    };
    assert_eq!(
        on_first_run("strength").headline.as_ref().unwrap().value,
        "Strong"
    );
    assert_eq!(on_first_run("latest").status, Status::Empty);
    let strongest = on_first_run("strongest");
    assert_eq!(strongest.status, Status::Ok);
    let ranked = strongest.rows.as_ref().unwrap();
    assert_eq!(ranked.len(), 2);
    assert_eq!(ranked[0].title, "120 km east of Example Bay, Alaska");
    assert_eq!(ranked[0].value, "6.2");
    assert_eq!(
        ranked[0].subtitle.as_deref(),
        Some("Significant damage likely")
    );
    assert_eq!(ranked[0].delta, None);

    fake.tick(3_600);
    let reported = r#"{"type":"Feature","properties":{"mag":7.1,"place":"90 km south of Newly Reported","time":1800003000000,"url":"https://earthquake.usgs.gov/earthquakes/eventpage/us-new"},"geometry":{"type":"Point","coordinates":[100.0,-5.0,30.0]},"id":"us-new"},"#;
    fake.set(
        FEED,
        &FIXTURE.replacen("\"features\":[", &format!("\"features\":[{reported}"), 1),
    );
    block_on(collectors.run(&fake, &collector.id, true)).unwrap();

    let mut snapshot = collectors.widget_snapshot(true, now + 3_700).unwrap();
    snapshot
        .widgets
        .retain(|entry| entry.collector_id == collector.id);
    assert_eq!(snapshot.widgets.len(), 4);
    let entry = |id: &str| {
        snapshot
            .widgets
            .iter()
            .find(|entry| entry.widget_id == id)
            .unwrap()
    };
    let strength = entry("strength");
    assert_eq!(strength.status, Status::Ok);
    assert_eq!(strength.headline.as_ref().unwrap().value, "Major");
    let latest = entry("latest");
    assert_eq!(latest.status, Status::Ok);
    let rows = latest.rows.as_ref().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].title, "90 km south of Newly Reported");
    assert_eq!(rows[0].value, "7.1");
    assert_eq!(entry("strongest").rows.as_ref().unwrap()[0].value, "7.1");
    assert_eq!(entry("summary").tiles.as_ref().unwrap()[0].value, "3");
}

#[test]
fn reads_review_state_alerts_felt_reports_and_the_region() {
    const FEED: &str =
        "https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/significant_month.geojson";
    let fake = Fake::at(1_800_000_000);
    fake.set(FEED, FIXTURE);
    let result = block_on(crawl(
        &collector(),
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    let strong = result
        .records
        .iter()
        .find(|record| record.key == "us-example")
        .unwrap();
    assert_eq!(strong.values["region"], Value::Text("Alaska".into()));
    assert_eq!(strong.values["significance"], Value::Num(720.0));
    assert_eq!(strong.values["felt"], Value::Num(340.0));
    assert_eq!(strong.values["alert"], Value::Text("Orange".into()));
    assert_eq!(strong.values["status"], Value::Text("reviewed".into()));
    assert_eq!(strong.values["tsunami"], Value::Bool(true));
    let quiet = result
        .records
        .iter()
        .find(|record| record.key == "us-sample")
        .unwrap();
    assert!(!quiet.values.contains_key("felt"));
    assert_eq!(quiet.values["tsunami"], Value::Bool(false));
}

#[test]
fn every_dashboard_panel_evaluates_and_the_alert_metrics_count_the_fixture() {
    const FEED: &str =
        "https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/significant_month.geojson";
    let now = 1_800_000_000;
    let mut collector = collector();
    collector.id = "local.usgs-dashboards".into();
    let collectors = Collectors::with(Store::in_memory().unwrap());
    collectors.save_local(&collector, true).unwrap();
    collectors
        .set_enabled(&collector.id, true, true, now)
        .unwrap();
    let fake = Fake::at(now);
    fake.set(FEED, FIXTURE);
    block_on(collectors.run(&fake, &collector.id, true)).unwrap();
    for page in &collector.dashboard.pages {
        let rendered = collectors
            .dashboard_page(&collector.id, Some(&page.id), true, now + 60)
            .unwrap();
        for panel in rendered.panels {
            assert!(
                !matches!(panel.result, PanelResult::Error { .. }),
                "{} / {}: {:?}",
                page.id,
                panel.id,
                panel.result
            );
        }
    }
    let stat = |id: &str| {
        let out = collectors
            .dashboard_panel(&collector.id, id, &Default::default(), true, now + 60)
            .unwrap();
        let PanelResult::Stat { value, .. } = out.result else {
            panic!("{id} is a stat")
        };
        value
    };
    let strongest = collectors
        .dashboard_panel(
            &collector.id,
            "strongest",
            &Default::default(),
            true,
            now + 60,
        )
        .unwrap();
    let PanelResult::Ranking { rows, .. } = strongest.result else {
        panic!("strongest is a ranking")
    };
    let values: Vec<_> = rows.iter().map(|row| row.value.as_str()).collect();
    assert_eq!(values, ["6.2", "5.8"]);
    assert!(
        rows.iter()
            .all(|row| row.delta_text.is_none() && row.from.is_none())
    );
    assert_eq!(stat("alerting").as_deref(), Some("1"));
    assert_eq!(stat("tsunami").as_deref(), Some("1"));
    let item = collectors
        .item_detail(&collector.id, "us-example", true, now + 60)
        .unwrap();
    let time = item.facts.iter().find(|fact| fact.label == "Time").unwrap();
    assert!(time.date);
    assert_eq!(time.value, "2027-01-15T08:00:00Z");
}

#[test]
fn a_month_with_no_significant_events_is_a_result_and_an_unrecognisable_answer_is_not() {
    const FEED: &str =
        "https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/significant_month.geojson";
    let now = 1_800_000_000;
    let mut collector = collector();
    collector.id = "local.usgs-quiet".into();
    let collectors = Collectors::with(Store::in_memory().unwrap());
    collectors.save_local(&collector, true).unwrap();
    collectors
        .set_enabled(&collector.id, true, true, now)
        .unwrap();
    let fake = Fake::at(now);
    fake.set(FEED, FIXTURE);
    block_on(collectors.run(&fake, &collector.id, true)).unwrap();

    fake.tick(3_600);
    fake.set(
        FEED,
        r#"{"type":"FeatureCollection","metadata":{"title":"Significant Earthquakes, Past Month"},"features":[]}"#,
    );
    let quiet = block_on(collectors.run(&fake, &collector.id, true)).unwrap();
    assert_eq!(quiet.records, 0);
    assert_eq!(quiet.gone, 2);

    fake.tick(3_600);
    fake.set(FEED, r#"{"message":"maintenance","features":[]}"#);
    assert!(block_on(collectors.run(&fake, &collector.id, true)).is_err());
}
