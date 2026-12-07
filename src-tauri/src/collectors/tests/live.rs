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

#[test]
#[ignore = "uses the network"]
fn the_finviz_collector_reads_the_live_movers_board() {
    let collectors = Collectors::with(Store::in_memory().unwrap());
    let id = "market.official.finviz";
    assert!(
        bundled::all()
            .iter()
            .any(|bundled| bundled.collector.id == id)
    );
    collectors.set_enabled(id, true, false, 1).unwrap();
    let report = block_on(collectors.run(&Live, id, false)).unwrap();
    eprintln!("first run: {report:?}");
    assert!(report.records > 20, "{report:?}");
    assert_eq!(report.requests, 1);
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
}
