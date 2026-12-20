//! The ReelFren collector: one window over every provider list and category, resumed on each run.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use serde_json::{Value as Json, json};
use url::Url;

use super::{Fake, block_on};
use crate::collectors::dashboard::PanelResult;
use crate::collectors::engine::{Control, Limits, crawl};
use crate::collectors::schema::Collector;
use crate::collectors::{Collectors, Fetched, RunStatus, Runtime, Store, bundled};
use crate::error::Result;

const FIXTURE: &str = include_str!("../../../../collectors/fixtures/reelfren-catalogue/home.json");
const NOW: i64 = 1_800_000_000;
const HOUR: i64 = 3_600;

fn bundled_collector(id: &str) -> Collector {
    bundled::all()
        .iter()
        .find(|bundled| bundled.collector.id == id)
        .unwrap_or_else(|| panic!("{id} is bundled"))
        .collector
        .clone()
}

fn seed_urls(collector: &Collector) -> Vec<String> {
    collector
        .source
        .steps
        .iter()
        .flat_map(|step| step.urls.iter().cloned())
        .collect()
}

/// A site whose lists have `depth` pages of two titles each, then an empty page (or, with
/// `endless`, the same filler forever). Every title is named by the address it came from.
struct Lists {
    depth: u32,
    endless: bool,
    clock: AtomicI64,
    asked: Mutex<Vec<String>>,
}

impl Lists {
    fn new(depth: u32, endless: bool) -> Self {
        Self {
            depth,
            endless,
            clock: AtomicI64::new(NOW),
            asked: Mutex::new(Vec::new()),
        }
    }

    fn asked(&self) -> HashSet<String> {
        self.asked.lock().unwrap().iter().cloned().collect()
    }

    fn page(&self, url: &Url) -> String {
        let pairs: HashMap<String, String> = url.query_pairs().into_owned().collect();
        let offset: u32 = pairs
            .get("offset")
            .map_or(0, |value| value.parse().unwrap());
        let provider = pairs.get("provider").cloned().unwrap_or_default();
        let list = url
            .query_pairs()
            .filter(|(key, _)| key != "offset")
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join("&");
        if offset >= self.depth && !self.endless {
            return json!({ "data": [], "offset": offset }).to_string();
        }
        let page = offset % self.depth.max(1);
        let data: Vec<Json> = (0..2)
            .map(|index| {
                json!({
                    "id": format!("{page}-{index}"),
                    "provider": provider,
                    "title": format!("{list} #{page}-{index}"),
                    "episodes": 20 + page,
                })
            })
            .collect();
        json!({ "data": data, "offset": offset }).to_string()
    }
}

impl Runtime for Lists {
    fn get(&self, url: &Url) -> impl Future<Output = Result<Fetched>> + Send {
        self.asked.lock().unwrap().push(url.to_string());
        let fetched = Fetched {
            url: url.clone(),
            body: self.page(url),
        };
        async move { Ok(fetched) }
    }

    async fn render(&self, _: &Url, _: Option<&str>, _: u32) -> Result<Fetched> {
        unreachable!("these collectors never render")
    }

    async fn pause(&self, _: Duration) {}

    fn now(&self) -> i64 {
        self.clock.load(Ordering::SeqCst)
    }
}

fn enabled(collector: &Collector, id: &str) -> Collectors {
    let mut collector = collector.clone();
    collector.id = id.into();
    let collectors = Collectors::with(Store::in_memory().unwrap());
    collectors.save_local(&collector, true).unwrap();
    collectors.set_enabled(id, true, true, NOW).unwrap();
    collectors
}

fn catalogue() -> Collector {
    bundled_collector("market.official.reelfren-catalogue")
}

#[test]
fn there_is_one_reelfren_collector_and_its_budget_fits_one_run() {
    let collector = catalogue();
    assert!(collector.source.window);
    assert_eq!(seed_urls(&collector).len(), 181);
    assert!(collector.source.max_requests <= 1_000);
    let ids: Vec<_> = bundled::all()
        .iter()
        .map(|bundled| bundled.collector.id.as_str())
        .filter(|id| id.contains("reelfren"))
        .collect();
    assert_eq!(ids, ["market.official.reelfren-catalogue"]);
}

#[test]
fn the_same_id_under_two_providers_is_two_titles() {
    let collector = catalogue();
    let fake = Fake::at(NOW);
    let first = &seed_urls(&collector)[0];
    fake.set(first, FIXTURE);
    let result = block_on(crawl(
        &collector,
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert_eq!(result.records.len(), 8);
    assert_eq!(result.duplicates, 0);
    let keys: HashSet<&str> = result.records.iter().map(|r| r.key.as_str()).collect();
    assert!(keys.contains("vibeshort:100003") && keys.contains("storyreel:100003"));
    assert!(keys.contains("dramabox:100001"));
    let unknown = result
        .records
        .iter()
        .find(|record| record.key == "sixthshort:100004")
        .unwrap();
    assert!(!unknown.values.contains_key("episodes"));
    assert!(!unknown.values.contains_key("intro"));
}

#[test]
fn each_run_reads_a_stretch_of_every_list_and_the_next_run_carries_on() {
    let collector = catalogue();
    let collectors = enabled(&collector, "local.reelfren-window");
    let site = Lists::new(40, true);
    let first = block_on(collectors.run(&site, "local.reelfren-window", true)).unwrap();
    assert_eq!(first.status, RunStatus::Ok);
    assert_eq!(first.requests, collector.source.max_requests);
    let after_first = site.asked();

    site.clock.store(NOW + 24 * HOUR, Ordering::SeqCst);
    let second = block_on(collectors.run(&site, "local.reelfren-window", true)).unwrap();
    assert_eq!(second.gone, 0);
    assert!(
        second.new > 0,
        "the second run read pages the first did not"
    );
    assert!(site.asked().len() > after_first.len());
}

#[test]
fn a_list_that_ends_starts_over_and_nothing_is_marked_gone() {
    let collector = catalogue();
    let collectors = enabled(&collector, "local.reelfren-ends");
    let site = Lists::new(3, false);
    let first = block_on(collectors.run(&site, "local.reelfren-ends", true)).unwrap();
    assert!(first.records > 0);
    let shrunk = Lists::new(2, false);
    shrunk.clock.store(NOW + 24 * HOUR, Ordering::SeqCst);
    let second = block_on(collectors.run(&shrunk, "local.reelfren-ends", true)).unwrap();
    assert_eq!(second.gone, 0, "a title missing from a window is not gone");
    let first_url = &seed_urls(&collector)[0];
    assert_eq!(
        shrunk
            .asked()
            .iter()
            .filter(|url| *url == first_url)
            .count(),
        1,
        "the first list started over from its first page"
    );
}

#[test]
fn the_last_list_is_reached_when_every_run_is_cut_short() {
    let collector = catalogue();
    let collectors = enabled(&collector, "local.reelfren-cut");
    let site = Lists::new(40, true);
    let last = seed_urls(&collector).pop().unwrap();
    let cut = Limits {
        max_requests: 120,
        ..Limits::full()
    };
    let mut reached = false;
    for round in 0..12 {
        site.clock.store(NOW + round * 24 * HOUR, Ordering::SeqCst);
        let report =
            block_on(collectors.run_limited(&site, "local.reelfren-cut", true, None, cut)).unwrap();
        assert_eq!(report.gone, 0);
        reached |= site.asked().iter().any(|asked| asked.starts_with(&last));
    }
    assert!(reached, "the last address was never read in 12 runs");
}

#[test]
fn every_dashboard_panel_and_widget_works_and_a_thin_answer_fails_the_run() {
    let collector = catalogue();
    let collectors = enabled(&collector, "local.reelfren-panels");
    let site = Lists::new(40, true);
    block_on(collectors.run(&site, "local.reelfren-panels", true)).unwrap();
    site.clock.store(NOW + 24 * HOUR, Ordering::SeqCst);
    block_on(collectors.run(&site, "local.reelfren-panels", true)).unwrap();
    let later = NOW + 24 * HOUR + 60;
    for page in &collector.dashboard.pages {
        let rendered = collectors
            .dashboard_page("local.reelfren-panels", Some(&page.id), true, later)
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
    assert_eq!(
        snapshot
            .widgets
            .iter()
            .filter(|entry| entry.collector_id == "local.reelfren-panels")
            .count(),
        4
    );

    let empty = Fake::at(NOW + 48 * HOUR);
    for url in seed_urls(&collector) {
        empty.set(&url, r#"{"data":[],"offset":0}"#);
    }
    assert!(block_on(collectors.run(&empty, "local.reelfren-panels", true)).is_err());
}
