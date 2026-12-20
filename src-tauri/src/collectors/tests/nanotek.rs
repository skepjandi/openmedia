//! The first official collector against saved copies of the real pages (a few products each).

use super::{Fake, block_on};
use crate::collectors::bundled;
use crate::collectors::dashboard::PanelResult;
use crate::collectors::engine::{Control, Limits, crawl};
use crate::collectors::schema::Collector;
use crate::collectors::value::Value;
use crate::collectors::widgets::Status;
use crate::collectors::{Collectors, Store};

const NOW: i64 = 1_800_000_000;
const DAY: i64 = 86_400;

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!(
            "../../../../collectors/fixtures/nanotek-lk/",
            $name
        ))
    };
}

fn shop() -> Fake {
    let fake = Fake::at(NOW);
    fake.set("https://www.nanotek.lk/", fixture!("home.html"));
    fake.set(
        "https://www.nanotek.lk/category/projectors",
        fixture!("projectors-1.html"),
    );
    fake.set(
        "https://www.nanotek.lk/category/projectors?page=2",
        fixture!("projectors-2.html"),
    );
    fake.set(
        "https://www.nanotek.lk/category/os-software",
        fixture!("os-software-1.html"),
    );
    fake.set(
        "https://www.nanotek.lk/category/desktop-workstations",
        fixture!("desktop-workstations-1.html"),
    );
    fake
}

fn official() -> Collector {
    bundled::all()
        .iter()
        .find(|bundled| bundled.collector.id == "market.official.nanotek-lk")
        .expect("the nanotek collector is bundled")
        .collector
        .clone()
}

/// The same collector under a local id, expecting the few products the fixtures hold.
fn for_fixtures() -> Collector {
    let mut collector = official();
    collector.id = "local.nanotek-fixture".into();
    collector.source.min_records = 1;
    collector
}

#[test]
fn the_crawl_finds_each_category_once_follows_pagination_and_reads_every_product() {
    let fake = shop();
    let result = block_on(crawl(
        &official(),
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert_eq!(
        result.requests, 5,
        "home + two projector pages + two more categories"
    );
    assert!(result.complete);
    assert_eq!(result.records.len(), 11);
    assert_eq!(result.skipped, 0);
    let requested = fake.fetched.lock().unwrap().clone();
    assert!(
        !requested
            .iter()
            .any(|url| url.contains("example.com") || url.contains("/product/"))
    );
}

#[test]
fn products_carry_prices_offers_stock_categories_and_absolute_addresses() {
    let result = block_on(crawl(
        &official(),
        &shop(),
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    let find = |name: &str| {
        result.records.iter().find(|record| matches!(record.values.get("name"), Some(Value::Text(text)) if text.starts_with(name))).unwrap()
    };
    let discounted = find("Wanbo X5 FHD AUTO FOCUS");
    assert_eq!(discounted.values["price"], Value::Num(65_000.0));
    assert_eq!(discounted.values["list_price"], Value::Num(70_000.0));
    assert_eq!(
        discounted.values["category"],
        Value::Text("Projectors".into())
    );
    assert_eq!(
        discounted.values["stock"],
        Value::Text("Out of stock".into())
    );
    let Value::Text(url) = &discounted.values["url"] else {
        panic!("url")
    };
    assert!(url.starts_with("https://www.nanotek.lk/product/"), "{url}");
    let Value::Text(image) = &discounted.values["image"] else {
        panic!("image")
    };
    assert!(
        image.starts_with("https://www.nanotek.lk/storage/products/"),
        "{image}"
    );
    assert!(!discounted.key.is_empty() && discounted.key.chars().all(|c| c.is_ascii_digit()));

    let plain = find("Wanbo DaVinci 1 Pro");
    assert!(!plain.values.contains_key("list_price"));

    let in_stock = find("Microsoft Windows 11");
    assert_eq!(in_stock.values["stock"], Value::Text("In stock".into()));
    assert_eq!(in_stock.values["price"], Value::Num(75_000.0));

    let pipe = find("Wanbo EVA Capsule");
    let Value::Text(name) = &pipe.values["name"] else {
        panic!("name")
    };
    assert!(
        name.contains('|'),
        "a pipe in a product name is kept: {name}"
    );
    assert_eq!(pipe.values["category"], Value::Text("Projectors".into()));
}

#[test]
fn a_product_that_asks_for_a_quote_is_kept_without_a_price() {
    let result = block_on(crawl(
        &official(),
        &shop(),
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    let quote: Vec<_> = result
        .records
        .iter()
        .filter(|record| record.values.get("stock") == Some(&Value::Text("Ask for price".into())))
        .collect();
    assert_eq!(quote.len(), 2);
    assert!(
        quote
            .iter()
            .all(|record| !record.values.contains_key("price"))
    );
    assert!(
        !format!("{:?}", result.records).contains("Contact for Pricing"),
        "the shop's phone number is never stored"
    );
}

#[test]
fn a_run_builds_the_dashboard_the_rankings_and_the_widgets() {
    let collectors = Collectors::with(Store::in_memory().unwrap());
    let collector = for_fixtures();
    collectors.save_local(&collector, true).unwrap();
    collectors
        .set_enabled(&collector.id, true, true, NOW)
        .unwrap();
    let fake = shop();
    block_on(collectors.run(&fake, &collector.id, true)).unwrap();

    // A week later one projector got cheaper and a Windows licence dearer.
    fake.tick(8 * DAY);
    let cheaper = fixture!("projectors-1.html").replacen("65,000 LKR", "58,500 LKR", 1);
    fake.set("https://www.nanotek.lk/category/projectors", &cheaper);
    let dearer = fixture!("os-software-1.html").replacen("75,000 LKR", "80,000 LKR", 1);
    fake.set("https://www.nanotek.lk/category/os-software", &dearer);
    let report = block_on(collectors.run(&fake, &collector.id, true)).unwrap();
    assert_eq!((report.records, report.changed, report.gone), (11, 2, 0));

    let at = NOW + 8 * DAY + 60;
    for page in &collector.dashboard.pages {
        let rendered = collectors
            .dashboard_page(&collector.id, Some(&page.id), true, at)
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
    let drops = collectors
        .dashboard_panel(&collector.id, "drops-week", &Default::default(), true, at)
        .unwrap();
    let PanelResult::Ranking { rows, .. } = drops.result else {
        panic!("ranking")
    };
    assert_eq!(rows.len(), 1);
    assert!(rows[0].title.starts_with("Wanbo X5 FHD"));
    assert_eq!(rows[0].delta_text.as_deref(), Some("-10%"));
    assert_eq!(rows[0].value, "58,500 LKR");

    let mut snapshot = collectors.widget_snapshot(true, at).unwrap();
    snapshot
        .widgets
        .retain(|entry| entry.collector_id == collector.id);
    assert_eq!(snapshot.widgets.len(), 4);
    let list = snapshot
        .widgets
        .iter()
        .find(|entry| entry.widget_id == "drops")
        .unwrap();
    assert_eq!(list.status, Status::Ok);
    assert_eq!(list.rows.as_ref().unwrap()[0].value, "58,500 LKR");
    let summary = snapshot
        .widgets
        .iter()
        .find(|entry| entry.widget_id == "summary")
        .unwrap();
    assert_eq!(summary.tiles.as_ref().unwrap()[0].value, "11");
    let watch = snapshot
        .widgets
        .iter()
        .find(|entry| entry.widget_id == "watch")
        .unwrap();
    assert_eq!(watch.status, Status::Empty);
}

#[test]
fn the_official_collector_is_polite_and_cheap_enough_to_run_daily() {
    let collector = official();
    assert_eq!(collector.source.hosts, ["www.nanotek.lk"]);
    assert!(collector.source.delay_ms >= 250);
    assert!(collector.source.max_requests <= 300);
    assert_eq!(collector.min_interval(), 60);
    assert_eq!(collector.schedule.every_minutes, 1_440);
    assert!(
        !collector.has_render(),
        "the shop serves complete HTML, no browser needed"
    );
    assert!(collector.widgets.len() <= 4);
}

#[test]
fn the_shops_own_new_and_special_badges_are_read_from_the_card() {
    let result = block_on(crawl(
        &official(),
        &shop(),
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    let count = |badge: &str| {
        result
            .records
            .iter()
            .filter(|record| record.values.get("badge") == Some(&Value::Text(badge.into())))
            .count()
    };
    assert_eq!((count("New"), count("Special"), count("None")), (2, 2, 7));
}
