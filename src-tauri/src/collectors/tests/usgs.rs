use super::{Fake, block_on};
use crate::collectors::bundled;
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
        Value::Text("120 km east of Example Bay".into())
    );
    assert_eq!(largest.values["magnitude"], Value::Num(6.2));
    assert_eq!(largest.values["depth_km"], Value::Num(42.5));
    assert_eq!(
        fake.fetched.lock().unwrap().as_slice(),
        ["https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/significant_month.geojson"]
    );
}

#[test]
fn the_widgets_name_the_strongest_quake_and_list_the_newly_reported_ones() {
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
    assert_eq!(entry("summary").tiles.as_ref().unwrap()[0].value, "3");
}
