//! The Finviz official collector against a saved copy of the real homepage (the movers tables
//! and, as a decoy, the earnings table).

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
    () => {
        include_str!("../../../../collectors/fixtures/finviz/home.html")
    };
}

fn board() -> Fake {
    let fake = Fake::at(NOW);
    fake.set("https://finviz.com/", fixture!());
    fake
}

fn official() -> Collector {
    bundled::all()
        .iter()
        .find(|bundled| bundled.collector.id == "market.official.finviz")
        .expect("the finviz collector is bundled")
        .collector
        .clone()
}

/// The same collector under a local id, expecting the few rows the fixture holds.
fn for_fixtures() -> Collector {
    let mut collector = official();
    collector.id = "local.finviz-fixture".into();
    collector.source.min_records = 1;
    collector
}

#[test]
fn one_request_reads_both_movers_tables_and_nothing_else() {
    let fake = board();
    let result = block_on(crawl(
        &official(),
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert_eq!(
        fake.fetched.lock().unwrap().as_slice(),
        ["https://finviz.com/"]
    );
    assert!(result.complete);
    assert_eq!(result.records.len(), 15);
    assert_eq!(result.skipped, 0);
    assert_eq!(result.duplicates, 1, "ZYN is on the board twice");
    assert!(
        !result
            .records
            .iter()
            .any(|record| record.key == "MOMO" || record.key == "VIRC"),
        "the earnings table on the same page is not read"
    );
}

#[test]
fn rows_carry_prices_changes_signals_and_absolute_addresses() {
    let result = block_on(crawl(
        &official(),
        &board(),
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    let find = |ticker: &str| {
        result
            .records
            .iter()
            .find(|record| record.key == ticker)
            .unwrap_or_else(|| panic!("{ticker} missing"))
    };
    let gainer = find("POAS");
    assert_eq!(gainer.values["price"], Value::Num(2.61));
    assert_eq!(gainer.values["change_pct"], Value::Num(78.75));
    assert_eq!(gainer.values["signal"], Value::Text("Top Gainers".into()));
    assert_eq!(
        gainer.values["company"],
        Value::Text("Phaos Technology (Cayman) Holdings Ltd".into())
    );
    assert_eq!(
        gainer.values["industry"],
        Value::Text("Medical Devices".into())
    );
    assert_eq!(gainer.values["country"], Value::Text("Singapore".into()));
    assert_eq!(gainer.values["volume"], Value::Text("44.07M".into()));
    assert_eq!(gainer.values["market_cap"], Value::Text("2.87M".into()));
    let Value::Text(url) = &gainer.values["url"] else {
        panic!("url")
    };
    assert_eq!(url, "https://finviz.com/stock?t=POAS");

    let loser = find("NEWC");
    assert_eq!(loser.values["change_pct"], Value::Num(-21.93));
    assert_eq!(loser.values["signal"], Value::Text("Top Losers".into()));

    // A ticker on two signals is kept once, with the first signal it was listed under.
    let twice = find("ZYN");
    assert_eq!(twice.values["signal"], Value::Text("Top Gainers".into()));
}

#[test]
fn a_run_builds_the_dashboard_the_rankings_and_the_widgets() {
    let collectors = Collectors::with(Store::in_memory().unwrap());
    let collector = for_fixtures();
    collectors.save_local(&collector, true).unwrap();
    collectors
        .set_enabled(&collector.id, true, true, NOW)
        .unwrap();
    let fake = board();
    block_on(collectors.run(&fake, &collector.id, true)).unwrap();

    // A day later POAS doubled (its price and its move both changed), NVAX left the board.
    fake.tick(DAY);
    let without_nvax = without_row(fixture!(), "NVAX");
    let doubled = without_nvax
        .replacen("2.61", "3.05", 1)
        .replacen("78.75%", "157.50%", 1);
    fake.set("https://finviz.com/", &doubled);
    let report = block_on(collectors.run(&fake, &collector.id, true)).unwrap();
    assert_eq!((report.records, report.changed, report.gone), (14, 2, 1));

    let at = NOW + DAY + 60;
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
    let gains = collectors
        .dashboard_panel(&collector.id, "gainers-week", &Default::default(), true, at)
        .unwrap();
    let PanelResult::Ranking { rows, .. } = gains.result else {
        panic!("ranking")
    };
    assert_eq!(rows[0].title, "POAS");
    assert_eq!(rows[0].delta_text.as_deref(), Some("+78.8%"));
    assert_eq!(rows[0].value, "157.5%");

    let mut snapshot = collectors.widget_snapshot(true, at).unwrap();
    snapshot
        .widgets
        .retain(|entry| entry.collector_id == collector.id);
    assert_eq!(snapshot.widgets.len(), 4);
    let gainers = snapshot
        .widgets
        .iter()
        .find(|entry| entry.widget_id == "gainers")
        .unwrap();
    assert_eq!(gainers.status, Status::Ok);
    assert_eq!(gainers.rows.as_ref().unwrap()[0].title, "POAS");
    assert_eq!(gainers.rows.as_ref().unwrap()[0].value, "157.5%");
    let summary = snapshot
        .widgets
        .iter()
        .find(|entry| entry.widget_id == "summary")
        .unwrap();
    assert_eq!(summary.tiles.as_ref().unwrap()[0].value, "14");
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
    assert_eq!(collector.source.hosts, ["finviz.com"]);
    assert!(collector.source.delay_ms >= 250);
    assert_eq!(collector.source.max_requests, 1, "one page per run");
    assert_eq!(collector.min_interval(), 15);
    assert_eq!(collector.schedule.every_minutes, 1_440);
    assert!(
        !collector.has_render(),
        "the homepage serves complete HTML, no browser needed"
    );
    assert_eq!(collector.widgets.len(), 4);
}

/// Removes the `<tr>` carrying `ticker` from a saved page.
fn without_row(page: &str, ticker: &str) -> String {
    let marker = format!("data-boxover-ticker=\"{ticker}\"");
    let at = page.find(&marker).unwrap_or_else(|| panic!("{ticker} row"));
    let start = page[..at].rfind("<tr").unwrap();
    let end = at + page[at..].find("</tr>").unwrap() + "</tr>".len();
    format!("{}{}", &page[..start], &page[end..])
}
