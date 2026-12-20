//! Runs a bundled collector against the real site. Ignored by default (it uses the network and is
//! slow); run it to find out whether a site changed its layout:
//! `cargo test --lib collectors::tests::live -- --ignored --nocapture`.

use std::time::{Duration, Instant};

use url::Url;

use super::block_on;
use crate::collectors::{Collectors, Fetched, Runtime, Store, bundled, fetch};
use crate::error::{Error, Result};

struct Live;

impl Runtime for Live {
    fn get(&self, url: &Url) -> impl Future<Output = Result<Fetched>> + Send {
        let url = url.clone();
        async move { fetch::get(&url).await }
    }

    async fn render(
        &self,
        _url: &Url,
        _wait_for: Option<&str>,
        _timeout_ms: u32,
    ) -> Result<Fetched> {
        Err(Error::Collector("no browser in this test".into()))
    }

    async fn pause(&self, delay: Duration) {
        tokio::time::sleep(delay).await;
    }

    fn progress(&self, _id: &str, progress: crate::collectors::engine::Progress) {
        if progress.requests.is_multiple_of(25) {
            eprintln!(
                "  {} / {} requests, {} items so far",
                progress.requests, progress.max_requests, progress.records
            );
        }
    }
}

#[test]
#[ignore = "uses the network"]
fn the_nanotek_collector_reads_the_whole_live_catalogue() {
    let collectors = Collectors::with(Store::in_memory().unwrap());
    let id = "market.official.nanotek-lk";
    assert!(
        bundled::all()
            .iter()
            .any(|bundled| bundled.collector.id == id)
    );
    collectors.set_enabled(id, true, false, 1).unwrap();
    let started = Instant::now();
    let report = block_on(collectors.run(&Live, id, false)).unwrap();
    eprintln!("first run: {report:?} in {:?}", started.elapsed());
    assert!(report.records > 1_500, "{report:?}");
    assert!(report.requests < 260, "{report:?}");
    let item = collectors
        .item_for(id, false, crate::collectors::now())
        .unwrap();
    eprintln!(
        "items {} / runs {} / headline {:?}",
        item.item_count, item.run_count, item.headline
    );
    for panel_id in [
        "by-category",
        "price-by-category",
        "price-spread",
        "all-products",
    ] {
        let panel = collectors
            .dashboard_panel(
                id,
                panel_id,
                &Default::default(),
                false,
                crate::collectors::now(),
            )
            .unwrap();
        eprintln!(
            "{panel_id}: {}",
            serde_json::to_string(&panel.result)
                .unwrap()
                .chars()
                .take(700)
                .collect::<String>()
        );
    }
    let again = block_on(collectors.run(&Live, id, false)).unwrap();
    eprintln!("second run: {again:?}");
    assert_eq!(
        again.gone, 0,
        "a second run right after the first must not lose products: {again:?}"
    );
    assert!(
        again.changed < 25,
        "prices do not move by themselves in minutes: {again:?}"
    );
    for page in &item.pages {
        let rendered = collectors
            .dashboard_page(id, Some(&page.id), false, crate::collectors::now())
            .unwrap();
        for panel in rendered.panels {
            assert!(
                !matches!(
                    panel.result,
                    crate::collectors::dashboard::PanelResult::Error { .. }
                ),
                "{}: {:?}",
                panel.id,
                panel.result
            );
        }
    }
}

fn read_live_reelfren(
    id: &str,
    at_least: u32,
    max_requests: u32,
) -> (Collectors, crate::collectors::RunReport) {
    let collectors = Collectors::with(Store::in_memory().unwrap());
    collectors.set_enabled(id, true, false, 1).unwrap();
    let started = Instant::now();
    let report = block_on(collectors.run_limited(
        &Live,
        id,
        false,
        None,
        crate::collectors::engine::Limits {
            max_requests,
            ..crate::collectors::engine::Limits::full()
        },
    ))
    .unwrap();
    eprintln!("{id}: {report:?} in {:?}", started.elapsed());
    assert!(report.records >= at_least, "{report:?}");
    let item = collectors
        .item_for(id, false, crate::collectors::now())
        .unwrap();
    for page in &item.pages {
        let rendered = collectors
            .dashboard_page(id, Some(&page.id), false, crate::collectors::now())
            .unwrap();
        for panel in rendered.panels {
            assert!(
                !matches!(
                    panel.result,
                    crate::collectors::dashboard::PanelResult::Error { .. }
                ),
                "{}: {:?}",
                panel.id,
                panel.result
            );
        }
    }
    (collectors, report)
}

#[test]
#[ignore = "uses the network"]
fn the_reelfren_catalogue_reads_every_list_that_ends() {
    let (_, report) = read_live_reelfren("market.official.reelfren-net", 6_000, u32::MAX);
    assert_eq!(
        report.status,
        crate::collectors::RunStatus::Ok,
        "{report:?}"
    );
}

#[test]
#[ignore = "uses the network"]
fn the_reelfren_deep_collector_reads_a_stretch_and_the_next_run_carries_on() {
    let id = "market.official.reelfren-net-deep";
    let (collectors, first) = read_live_reelfren(id, 500, 250);
    let again = block_on(collectors.run_limited(
        &Live,
        id,
        false,
        None,
        crate::collectors::engine::Limits {
            max_requests: 150,
            ..crate::collectors::engine::Limits::full()
        },
    ))
    .unwrap();
    eprintln!("second run: {again:?}");
    assert!(again.new > 0 && again.gone == 0, "{first:?} then {again:?}");
}

#[test]
#[ignore = "uses the network"]
fn the_reelfren_dramabox_collector_reads_its_categories() {
    read_live_reelfren("market.official.reelfren-net-dramabox", 500, 250);
}

#[test]
#[ignore = "uses the network"]
fn the_reelfren_catalogue_crawl_says_why_it_was_not_complete() {
    let collector = bundled::all()
        .iter()
        .find(|bundled| bundled.collector.id == "market.official.reelfren-net")
        .unwrap()
        .collector
        .clone();
    let crawl = block_on(crate::collectors::engine::crawl(
        &collector,
        &Live,
        crate::collectors::engine::Limits::full(),
        &crate::collectors::engine::Control::new(),
        &|_| {},
    ))
    .unwrap();
    eprintln!(
        "complete {} requests {} failed {} records {} skipped {} duplicates {} notes {:#?}",
        crawl.complete,
        crawl.requests,
        crawl.failed_requests,
        crawl.records.len(),
        crawl.skipped,
        crawl.duplicates,
        crawl.notes
    );
}
