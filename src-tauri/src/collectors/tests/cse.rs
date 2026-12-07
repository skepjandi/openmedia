//! The CSE collector against saved copies of the rendered pages (all client-side Next.js pages,
//! so every step reads a rendered document; the fake runtime serves the saved DOM the same way).

use super::{Fake, block_on};
use crate::collectors::bundled;
use crate::collectors::dashboard::PanelResult;
use crate::collectors::engine::{Control, Limits, crawl};
use crate::collectors::schema::Collector;
use crate::collectors::value::Value;
use crate::collectors::widgets::Status;
use crate::collectors::{Collectors, Store};

const NOW: i64 = 1_800_000_000;
const HOUR: i64 = 3_600;

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("../../../../collectors/fixtures/cse-lk/", $name))
    };
}

fn board() -> Fake {
    let fake = Fake::at(NOW);
    fake.set(
        "https://www.cse.lk/equity/daily-market-summary",
        fixture!("daily-market-summary.html"),
    );
    fake.set(
        "https://www.cse.lk/equity/gics-industry-group-summary",
        fixture!("gics.html"),
    );
    fake.set(
        "https://www.cse.lk/aspi-and-snp",
        fixture!("aspi-and-snp.html"),
    );
    fake
}

fn official() -> Collector {
    bundled::all()
        .iter()
        .find(|bundled| bundled.collector.id == "market.official.cse-lk")
        .expect("the cse collector is bundled")
        .collector
        .clone()
}

/// The same collector under a local id, expecting the records the fixtures hold.
fn for_fixtures() -> Collector {
    let mut collector = official();
    collector.id = "local.cse-fixture".into();
    collector.source.min_records = 1;
    collector
}

#[test]
fn the_crawl_reads_three_pages_and_builds_the_board() {
    let fake = board();
    let result = block_on(crawl(
        &official(),
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert_eq!(result.requests, 3, "one rendered page per step");
    assert!(result.complete);
    // 18 market indicators, 20 GICS groups and 18 distinct recently traded stocks.
    assert_eq!(result.records.len(), 56);
    assert_eq!(
        result.skipped, 10,
        "blank, CDS and bare domestic/foreign rows"
    );
    assert_eq!(
        result.duplicates, 2,
        "AEL and DIAL sit in both component tables"
    );
    let requested = fake.fetched.lock().unwrap().clone();
    assert!(
        requested
            .iter()
            .all(|url| url.starts_with("https://www.cse.lk/"))
    );
}

#[test]
fn indices_carry_levels_previous_day_and_turnover() {
    let result = block_on(crawl(
        &official(),
        &board(),
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    let find = |key: &str| {
        result
            .records
            .iter()
            .find(|record| record.key == key)
            .unwrap_or_else(|| panic!("missing {key}"))
    };
    let aspi = find("aspi");
    assert_eq!(aspi.values["kind"], Value::Text("index".into()));
    assert_eq!(aspi.values["value"], Value::Num(21_027.11));
    assert_eq!(aspi.values["prev"], Value::Num(21_106.40));
    let sl20 = find("sl20");
    assert_eq!(sl20.values["value"], Value::Num(6_026.42));
    assert_eq!(sl20.values["prev"], Value::Num(6_033.93));
    let turnover = find("turnover");
    assert_eq!(turnover.values["value"], Value::Num(922_660_740.0));
    let debt = find("debt");
    assert_eq!(debt.values["value"], Value::Num(103_483_312.0));
    assert_eq!(debt.values["prev"], Value::Num(768_219_330.0));
    let cap = find("market_cap");
    assert_eq!(cap.values["value"], Value::Num(7_597_468_594_296.0));
    // The page's blank spacer rows and bare DOMESTIC/FOREIGN rows never became records.
    assert!(!result.records.iter().any(|record| record.key.is_empty()));
}

#[test]
fn sectors_carry_names_valuations_and_company_counts() {
    let result = block_on(crawl(
        &official(),
        &board(),
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    let banks = result
        .records
        .iter()
        .find(|record| record.key == "SPCSEBP")
        .unwrap();
    assert_eq!(banks.values["kind"], Value::Text("sector".into()));
    assert_eq!(banks.values["name"], Value::Text("Banks".into()));
    assert_eq!(banks.values["value"], Value::Num(1_750.33));
    assert_eq!(banks.values["turnover"], Value::Num(94_577_705.0));
    assert_eq!(banks.values["per"], Value::Num(5.0));
    assert_eq!(banks.values["pbv"], Value::Num(0.8));
    assert_eq!(banks.values["dy"], Value::Num(3.9));
    assert_eq!(banks.values["traded"], Value::Num(17.0));
    assert_eq!(banks.values["listed"], Value::Num(17.0));
    let sectors: Vec<_> = result
        .records
        .iter()
        .filter(|record| record.values.get("kind") == Some(&Value::Text("sector".into())))
        .collect();
    assert_eq!(
        sectors.len(),
        20,
        "the name table on the same page never doubled them"
    );
    // A group without a PER keeps the record without the field.
    let transportation = sectors
        .iter()
        .find(|record| record.key == "SPCSETP")
        .unwrap();
    assert!(!transportation.values.contains_key("per"));
}

#[test]
fn stocks_carry_price_signed_change_and_volume() {
    let result = block_on(crawl(
        &official(),
        &board(),
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    let ael = result
        .records
        .iter()
        .find(|record| record.key == "AEL.N0000")
        .unwrap();
    assert_eq!(ael.values["kind"], Value::Text("stock".into()));
    assert_eq!(ael.values["price"], Value::Num(82.6));
    assert_eq!(ael.values["change"], Value::Num(-0.10));
    assert_eq!(ael.values["volume"], Value::Num(30_981.0));
    let cdb = result
        .records
        .iter()
        .find(|record| record.key == "CDB.N0000")
        .unwrap();
    assert_eq!(
        cdb.values["change"],
        Value::Num(1.0),
        "a plus sign is not a value"
    );
}

#[test]
fn a_run_builds_the_dashboard_and_the_widgets() {
    let collectors = Collectors::with(Store::in_memory().unwrap());
    let collector = for_fixtures();
    collectors.save_local(&collector, true).unwrap();
    collectors
        .set_enabled(&collector.id, true, true, NOW)
        .unwrap();
    let fake = board();
    block_on(collectors.run(&fake, &collector.id, true)).unwrap();

    // An hour later the ASPI moved and AEL traded up; everything else stayed.
    fake.tick(HOUR);
    let moved = fixture!("daily-market-summary.html").replacen("21,027.11", "21,250.00", 1);
    fake.set("https://www.cse.lk/equity/daily-market-summary", &moved);
    let traded = fixture!("aspi-and-snp.html").replacen("82.60", "84.60", 1);
    fake.set("https://www.cse.lk/aspi-and-snp", &traded);
    let report = block_on(collectors.run(&fake, &collector.id, true)).unwrap();
    assert_eq!((report.records, report.changed), (56, 2));

    let at = NOW + HOUR + 60;
    for page in &collector.dashboard.pages {
        let rendered = collectors
            .dashboard_page(&collector.id, Some(&page.id), true, at)
            .unwrap();
        assert!(!rendered.panels.is_empty());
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

    let mut snapshot = collectors.widget_snapshot(true, at).unwrap();
    snapshot
        .widgets
        .retain(|entry| entry.collector_id == collector.id);
    assert_eq!(snapshot.widgets.len(), 4);
    let aspi = snapshot
        .widgets
        .iter()
        .find(|entry| entry.widget_id == "aspi")
        .unwrap();
    assert_eq!(aspi.status, Status::Ok);
    assert_eq!(aspi.headline.as_ref().unwrap().value, "21,250");
    let summary = snapshot
        .widgets
        .iter()
        .find(|entry| entry.widget_id == "summary")
        .unwrap();
    assert_eq!(summary.tiles.as_ref().unwrap()[0].value, "21,250");
    let movers = snapshot
        .widgets
        .iter()
        .find(|entry| entry.widget_id == "movers")
        .unwrap();
    assert_eq!(movers.status, Status::Ok);
}

#[test]
fn the_official_collector_is_polite_cheap_and_hourly() {
    let collector = official();
    assert_eq!(collector.source.hosts, ["www.cse.lk"]);
    assert!(collector.source.delay_ms >= 250);
    assert_eq!(collector.source.max_requests, 4, "three pages and a spare");
    assert_eq!(
        collector.min_interval(),
        60,
        "more than three requests is a crawl"
    );
    assert_eq!(collector.schedule.every_minutes, 60);
    assert!(
        collector.has_render(),
        "the pages are client-rendered, so every step reads a rendered page"
    );
    assert!(collector.widgets.len() <= 4);
}
