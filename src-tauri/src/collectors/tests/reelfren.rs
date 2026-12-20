use serde_json::{Value as Json, json};

use super::{Fake, block_on};
use crate::collectors::bundled;
use crate::collectors::dashboard::PanelResult;
use crate::collectors::engine::{Control, Limits, crawl};
use crate::collectors::schema::Collector;
use crate::collectors::value::Value;
use crate::collectors::{Collectors, Store};

const FEED: &str = "https://api.reelfren.net/api/home";
const FIXTURE: &str = include_str!("../../../../collectors/fixtures/reelfren-net/home.json");
const NOW: i64 = 1_800_000_000;

fn collector() -> Collector {
    bundled::all()
        .iter()
        .find(|bundled| bundled.collector.id == "market.official.reelfren-net")
        .expect("the ReelFren collector is bundled")
        .collector
        .clone()
}

/// The fixture's titles plus `extra` generated ones, enough to clear the collector's `minRecords`.
fn feed(extra: std::ops::Range<u32>) -> Json {
    let mut feed: Json = serde_json::from_str(FIXTURE).unwrap();
    let rows = feed["data"].as_array_mut().unwrap();
    let providers = ["netshort", "dramabox", "reelshort"];
    for number in extra {
        rows.push(json!({
            "id": format!("9{number:06}"),
            "provider": providers[number as usize % providers.len()],
            "title": format!("Generated drama {number}"),
            "cover": "https://cdn.example.invalid/c/generated.jpg",
            "intro": "A generated synopsis.",
            "episodes": 10 + number % 90,
        }));
    }
    feed
}

fn collectors_with(id: &str) -> Collectors {
    let mut collector = collector();
    collector.id = id.into();
    let collectors = Collectors::with(Store::in_memory().unwrap());
    collectors.save_local(&collector, true).unwrap();
    collectors.set_enabled(id, true, true, NOW).unwrap();
    collectors
}

#[test]
fn reads_the_home_feed_in_one_request_and_tidies_each_title() {
    let fake = Fake::at(NOW);
    fake.set(FEED, FIXTURE);
    let result = block_on(crawl(
        &collector(),
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .expect("fixture parses");

    assert!(result.complete);
    assert_eq!(fake.fetched.lock().unwrap().as_slice(), [FEED]);
    assert_eq!(
        result.records.len(),
        7,
        "a title mirrored by two providers counts once"
    );
    assert_eq!(result.duplicates, 1);
    let record = |key: &str| result.records.iter().find(|r| r.key == key).unwrap();

    let heiress = record("100001");
    assert_eq!(heiress.values["provider"], Value::Text("dramabox".into()));
    assert_eq!(heiress.values["episodes"], Value::Num(62.0));

    let winter = record("100005");
    assert_eq!(
        winter.values["title"],
        Value::Text("The Long Winter".into())
    );
    let Value::Text(intro) = &winter.values["intro"] else {
        panic!("the synopsis is text")
    };
    assert!(!intro.contains("  "), "runs of spaces are collapsed");
    assert_eq!(
        intro.chars().count(),
        500,
        "the engine keeps the first 500 characters"
    );
    assert!(intro.starts_with("A quiet bookkeeper"));

    let break_in_text = record("100006");
    assert_eq!(
        break_in_text.values["intro"],
        Value::Text("Line one. Line two after a break.".into())
    );
}

#[test]
fn a_title_without_a_known_length_or_synopsis_is_kept_with_those_fields_empty() {
    let fake = Fake::at(NOW);
    fake.set(FEED, FIXTURE);
    let result = block_on(crawl(
        &collector(),
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    let unknown = result.records.iter().find(|r| r.key == "100004").unwrap();
    assert_eq!(
        unknown.values["title"],
        Value::Text("Vows in the Dark".into())
    );
    assert!(!unknown.values.contains_key("episodes"));
    assert!(!unknown.values.contains_key("intro"));
}

#[test]
fn a_rotation_of_the_feed_is_newly_featured_titles_and_series_that_gained_episodes() {
    let collectors = collectors_with("local.reelfren-rotation");
    let fake = Fake::at(NOW);
    fake.set(FEED, &feed(0..1_600).to_string());
    let baseline = block_on(collectors.run(&fake, "local.reelfren-rotation", true)).unwrap();
    assert_eq!(baseline.records, 1_607);
    assert_eq!(baseline.new, 0, "the first run is the baseline");

    fake.tick(6 * 3_600);
    let mut rotated = feed(40..1_625);
    rotated["data"].as_array_mut().unwrap()[0]["episodes"] = json!(68);
    fake.set(FEED, &rotated.to_string());
    let second = block_on(collectors.run(&fake, "local.reelfren-rotation", true)).unwrap();
    assert_eq!(second.new, 25);
    assert_eq!(second.gone, 40);
    assert_eq!(second.changed, 1);

    let later = NOW + 6 * 3_600 + 60;
    let panel = |id: &str| {
        collectors
            .dashboard_panel(
                "local.reelfren-rotation",
                id,
                &Default::default(),
                true,
                later,
            )
            .unwrap()
            .result
    };
    let PanelResult::Stat { value, .. } = panel("new-titles") else {
        panic!("a stat")
    };
    assert_eq!(value.as_deref(), Some("25"));
    let PanelResult::Ranking { rows, .. } = panel("gaining") else {
        panic!("a ranking")
    };
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].title, "The Heiress Returns");
    assert_eq!(rows[0].from.as_deref(), Some("62 ep"));
    assert_eq!(rows[0].value, "68 ep");
}

#[test]
fn every_dashboard_panel_and_widget_works_over_two_runs() {
    let collectors = collectors_with("local.reelfren-dashboards");
    let fake = Fake::at(NOW);
    fake.set(FEED, &feed(0..1_600).to_string());
    block_on(collectors.run(&fake, "local.reelfren-dashboards", true)).unwrap();
    fake.tick(6 * 3_600);
    fake.set(FEED, &feed(30..1_630).to_string());
    block_on(collectors.run(&fake, "local.reelfren-dashboards", true)).unwrap();

    let later = NOW + 6 * 3_600 + 60;
    for page in &collector().dashboard.pages {
        let rendered = collectors
            .dashboard_page("local.reelfren-dashboards", Some(&page.id), true, later)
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
    let snapshot = collectors.widget_snapshot(true, later).unwrap();
    let ours: Vec<_> = snapshot
        .widgets
        .iter()
        .filter(|entry| entry.collector_id == "local.reelfren-dashboards")
        .collect();
    assert_eq!(ours.len(), 4);
    let newly = ours
        .iter()
        .find(|entry| entry.widget_id == "newly-featured")
        .unwrap();
    assert_eq!(newly.rows.as_ref().unwrap().len(), 5);
    let summary = ours
        .iter()
        .find(|entry| entry.widget_id == "summary")
        .unwrap();
    assert_eq!(summary.tiles.as_ref().unwrap()[0].value, "1,607");
}

#[test]
fn a_feed_that_comes_back_thin_fails_the_run_instead_of_marking_everything_gone() {
    let collectors = collectors_with("local.reelfren-thin");
    let fake = Fake::at(NOW);
    fake.set(FEED, &feed(0..1_600).to_string());
    block_on(collectors.run(&fake, "local.reelfren-thin", true)).unwrap();

    fake.tick(6 * 3_600);
    fake.set(FEED, FIXTURE);
    assert!(block_on(collectors.run(&fake, "local.reelfren-thin", true)).is_err());

    fake.tick(6 * 3_600);
    fake.set(FEED, r#"{"error":"Unauthorized."}"#);
    assert!(block_on(collectors.run(&fake, "local.reelfren-thin", true)).is_err());

    let item = collectors
        .item_for("local.reelfren-thin", true, NOW + 13 * 3_600)
        .unwrap();
    assert_eq!(item.item_count, 1_607);
}
