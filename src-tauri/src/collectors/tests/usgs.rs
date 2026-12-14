use super::{Fake, block_on};
use crate::collectors::bundled;
use crate::collectors::engine::{Control, Limits, crawl};
use crate::collectors::schema::Collector;
use crate::collectors::value::Value;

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
