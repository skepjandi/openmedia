//! The TecRoot collector against saved copies of the real pages (a few products each).
//! Every step renders: Cloudflare answers a plain read with a browser check, so the
//! collector reads through the app's browser view.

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
            "../../../../collectors/fixtures/tecroot-lk/",
            $name
        ))
    };
}

fn shop() -> Fake {
    let fake = Fake::at(NOW);
    fake.set("https://tecroot.lk/", fixture!("home.html"));
    fake.set(
        "https://tecroot.lk/product-category/audio/",
        fixture!("audio-1.html"),
    );
    fake.set(
        "https://tecroot.lk/product-category/audio/page/2/",
        fixture!("audio-2.html"),
    );
    fake.set(
        "https://tecroot.lk/product-category/gaming-consoles/",
        fixture!("consoles-1.html"),
    );
    fake
}

fn official() -> Collector {
    bundled::all()
        .iter()
        .find(|bundled| bundled.collector.id == "market.official.tecroot-lk")
        .expect("the tecroot collector is bundled")
        .collector
        .clone()
}

/// The same collector under a local id, expecting the few products the fixtures hold.
fn for_fixtures() -> Collector {
    let mut collector = official();
    collector.id = "local.tecroot-fixture".into();
    collector.source.min_records = 1;
    collector
}

#[test]
fn the_crawl_reads_the_top_level_categories_once_and_follows_pagination() {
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
        result.requests, 4,
        "home + two audio pages + one consoles page"
    );
    assert!(result.complete);
    assert_eq!(result.records.len(), 24);
    assert_eq!(result.skipped, 0);
    let requested = fake.fetched.lock().unwrap().clone();
    assert!(
        !requested
            .iter()
            .any(|url| url.contains("covers-grips-skins")
                || url.contains("orderby=")
                || url.contains("/shop/")
                || url.contains("/product/")),
        "only the two top-level category archives are read: {requested:?}"
    );
}

#[test]
fn products_carry_prices_offers_brands_ratings_and_absolute_addresses() {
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
    let discounted = find("Xtreme 3");
    assert_eq!(discounted.key, "8427");
    assert_eq!(discounted.values["price"], Value::Num(77_500.0));
    assert_eq!(discounted.values["list_price"], Value::Num(102_300.0));
    assert_eq!(discounted.values["discount_pct"], Value::Num(16.0));
    assert_eq!(discounted.values["brand"], Value::Text("JBL".into()));
    assert_eq!(discounted.values["rating"], Value::Num(5.0));
    assert_eq!(discounted.values["category"], Value::Text("Audio".into()));
    assert_eq!(discounted.values["stock"], Value::Text("In stock".into()));
    let Value::Text(url) = &discounted.values["url"] else {
        panic!("url")
    };
    assert!(url.starts_with("https://tecroot.lk/product/"), "{url}");
    let Value::Text(image) = &discounted.values["image"] else {
        panic!("image")
    };
    assert!(
        image.starts_with("https://i0.wp.com/tecroot.lk/"),
        "{image}"
    );

    let plain = find("BlackShark V2 X");
    assert!(!plain.values.contains_key("list_price"));

    let unrated = find("Bass Module 700");
    assert!(
        !unrated.values.contains_key("rating"),
        "a product without reviews has no rating"
    );

    let console = find("Xbox Series X");
    assert_eq!(
        console.values["category"],
        Value::Text("Gaming Consoles".into())
    );
}

#[test]
fn a_product_that_is_out_of_stock_is_kept_with_its_price() {
    let result = block_on(crawl(
        &official(),
        &shop(),
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    let out: Vec<_> = result
        .records
        .iter()
        .filter(|record| record.values.get("stock") == Some(&Value::Text("Out of stock".into())))
        .collect();
    assert_eq!(out.len(), 3);
    assert!(
        out.iter()
            .all(|record| matches!(record.values.get("price"), Some(Value::Num(_))))
    );
    let sold_out = out
        .iter()
        .find(|record| matches!(record.values.get("name"), Some(Value::Text(text)) if text.starts_with("PlayStation 5 Console")))
        .unwrap();
    assert_eq!(sold_out.values["price"], Value::Num(187_500.0));
    assert_eq!(
        sold_out.values["category"],
        Value::Text("Gaming Consoles".into())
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

    // A week later a headset got cheaper and a console dearer.
    fake.tick(8 * DAY);
    let cheaper = fixture!("audio-1.html").replacen("20,600", "18,540", 1);
    fake.set("https://tecroot.lk/product-category/audio/", &cheaper);
    let dearer = fixture!("consoles-1.html").replacen("117,500", "125,000", 1);
    fake.set(
        "https://tecroot.lk/product-category/gaming-consoles/",
        &dearer,
    );
    let report = block_on(collectors.run(&fake, &collector.id, true)).unwrap();
    assert_eq!((report.records, report.changed, report.gone), (24, 2, 0));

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
    assert!(rows[0].title.starts_with("BlackShark V2 X"));
    assert_eq!(rows[0].delta_text.as_deref(), Some("-10%"));
    assert_eq!(rows[0].value, "18,540 LKR");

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
    assert_eq!(list.rows.as_ref().unwrap()[0].value, "18,540 LKR");
    let deals = snapshot
        .widgets
        .iter()
        .find(|entry| entry.widget_id == "deals")
        .unwrap();
    assert_eq!(deals.status, Status::Ok);
    let discounts = deals.rows.as_ref().unwrap();
    assert!(discounts[0].value.ends_with('%'), "{:?}", discounts[0]);
    assert!(discounts[0].delta.is_none());
    let summary = snapshot
        .widgets
        .iter()
        .find(|entry| entry.widget_id == "summary")
        .unwrap();
    assert_eq!(summary.tiles.as_ref().unwrap()[0].value, "24");
    let watch = snapshot
        .widgets
        .iter()
        .find(|entry| entry.widget_id == "watch")
        .unwrap();
    assert_eq!(watch.status, Status::Empty);
}

#[test]
fn the_official_collector_renders_every_step_and_stays_polite() {
    let collector = official();
    assert_eq!(collector.source.hosts, ["tecroot.lk"]);
    assert!(
        collector.has_render(),
        "Cloudflare answers a plain read with a browser check, so every step renders"
    );
    assert!(collector.source.delay_ms >= 400);
    assert!(collector.source.max_requests <= 300);
    assert_eq!(collector.min_interval(), 60);
    assert_eq!(collector.schedule.every_minutes, 1_440);
    assert!(collector.widgets.len() <= 4);
}

#[test]
fn a_deep_page_of_the_shop_as_served_in_december_reads_in_stock_and_sold_out_products() {
    let fake = shop();
    fake.set(
        "https://tecroot.lk/product-category/gaming-consoles/",
        fixture!("video-games-20.html"),
    );
    let result = block_on(crawl(
        &for_fixtures(),
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .expect("fixture parses");

    let page: Vec<_> = result
        .records
        .iter()
        .filter(|record| record.values["category"] == Value::Text("Video Games".into()))
        .collect();
    assert_eq!(page.len(), 8);
    assert_eq!(result.skipped, 0);
    let stock = |wanted: &str| {
        page.iter()
            .filter(|record| record.values["stock"] == Value::Text(wanted.into()))
            .count()
    };
    assert_eq!((stock("In stock"), stock("Out of stock")), (4, 4));
    assert!(
        page.iter()
            .all(|record| matches!(record.values["price"], Value::Num(price) if price > 0.0))
    );
    assert!(
        fake.fetched
            .lock()
            .unwrap()
            .iter()
            .any(|url| url.ends_with("/page/21/"))
    );
}

#[test]
fn the_budget_and_page_cap_cover_the_shop_as_it_is_today() {
    let collector = official();
    assert!(
        collector.source.max_requests >= 230,
        "212 page loads in December 2026"
    );
    let products = &collector.source.steps[1];
    assert!(products.paginate.as_ref().unwrap().max_pages >= 77);
}
