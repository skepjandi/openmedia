//! The three ReelFren collectors: the catalogue of lists that end (complete runs), and the deep and
//! DramaBox collectors for lists that never end (windows that resume).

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

const FIXTURE: &str = include_str!("../../../../collectors/fixtures/reelfren-net/home.json");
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

    fn requests(&self) -> usize {
        self.asked.lock().unwrap().len()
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

#[test]
fn the_three_collectors_are_bundled_and_their_budgets_fit() {
    let catalogue = bundled_collector("market.official.reelfren-net");
    assert_eq!(seed_urls(&catalogue).len(), 36);
    assert!(!catalogue.source.window);
    for id in [
        "market.official.reelfren-net-deep",
        "market.official.reelfren-net-dramabox",
    ] {
        let collector = bundled_collector(id);
        assert!(collector.source.window, "{id}");
        assert!(collector.source.max_requests <= 1_000, "{id}");
    }
    assert_eq!(
        seed_urls(&bundled_collector("market.official.reelfren-net-dramabox")).len(),
        60
    );
}

#[test]
fn the_same_id_under_two_providers_is_two_titles() {
    let collector = bundled_collector("market.official.reelfren-net");
    let fake = Fake::at(NOW);
    for url in seed_urls(&collector) {
        fake.set(&url, r#"{"data":[],"offset":0}"#);
        let with_offset = format!("{url}&offset=1");
        fake.set(&with_offset, r#"{"data":[],"offset":1}"#);
    }
    let first = &seed_urls(&collector)[0];
    fake.set(first, FIXTURE);
    fake.set(&format!("{first}&offset=1"), r#"{"data":[],"offset":1}"#);
    let result = block_on(crawl(
        &collector,
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert!(result.complete);
    assert_eq!(result.records.len(), 8);
    assert_eq!(result.duplicates, 0);
    let mut keys: Vec<&str> = result.records.iter().map(|r| r.key.as_str()).collect();
    keys.sort_unstable();
    assert!(keys.contains(&"vibeshort:100003") && keys.contains(&"storyreel:100003"));
    assert!(keys.contains(&"dramabox:100001"));
    let unknown = result
        .records
        .iter()
        .find(|record| record.key == "sixthshort:100004")
        .unwrap();
    assert!(!unknown.values.contains_key("episodes"));
    assert!(!unknown.values.contains_key("intro"));
}

#[test]
fn a_catalogue_run_that_reads_every_list_to_its_end_marks_missing_titles_gone() {
    let mut catalogue = bundled_collector("market.official.reelfren-net");
    catalogue.source.min_records = 10;
    let collectors = enabled(&catalogue, "local.reelfren-complete");
    let site = Lists::new(3, false);
    let first = block_on(collectors.run(&site, "local.reelfren-complete", true)).unwrap();
    assert_eq!(first.status, RunStatus::Ok);
    assert_eq!(first.records, 36 * 6);
    assert_eq!(first.requests, 36 * 4, "three pages and the empty one");

    let shrunk = Lists::new(2, false);
    shrunk.clock.store(NOW + 4 * HOUR, Ordering::SeqCst);
    let second = block_on(collectors.run(&shrunk, "local.reelfren-complete", true)).unwrap();
    assert_eq!(second.status, RunStatus::Ok);
    assert_eq!(second.gone, 36 * 2, "the third page of every list left");
}

#[test]
fn a_list_that_does_not_end_makes_a_catalogue_run_partial_and_marks_nothing_gone() {
    let mut catalogue = bundled_collector("market.official.reelfren-net");
    catalogue.source.min_records = 10;
    catalogue.source.max_requests = 1_000;
    let collectors = enabled(&catalogue, "local.reelfren-endless");
    let ends = Lists::new(2, false);
    block_on(collectors.run(&ends, "local.reelfren-endless", true)).unwrap();

    let endless = Lists::new(2, true);
    endless.clock.store(NOW + 4 * HOUR, Ordering::SeqCst);
    let run = block_on(collectors.run_limited(
        &endless,
        "local.reelfren-endless",
        true,
        None,
        Limits {
            max_requests: u32::MAX,
            max_pages_per_step: 5,
            ..Limits::full()
        },
    ))
    .unwrap();
    assert_eq!(run.status, RunStatus::Partial);
    assert_eq!(run.gone, 0);
}

#[test]
fn a_thin_answer_fails_the_catalogue_run_instead_of_emptying_it() {
    let collector = bundled_collector("market.official.reelfren-net");
    let collectors = enabled(&collector, "local.reelfren-thin");
    let fake = Fake::at(NOW);
    for url in seed_urls(&collector) {
        fake.set(&url, FIXTURE);
        fake.set(&format!("{url}&offset=1"), r#"{"data":[],"offset":1}"#);
    }
    assert!(block_on(collectors.run(&fake, "local.reelfren-thin", true)).is_err());
}

#[test]
fn the_deep_collector_reads_every_list_each_run_and_carries_on_where_it_stopped() {
    let deep = bundled_collector("market.official.reelfren-net-deep");
    let collectors = enabled(&deep, "local.reelfren-deep");
    let site = Lists::new(40, true);
    let first = block_on(collectors.run(&site, "local.reelfren-deep", true)).unwrap();
    assert_eq!(first.status, RunStatus::Ok);
    assert_eq!(first.requests, 12 * 24 + 3 * 9 + 70 * 9);
    let after_first = site.asked();
    assert!(after_first.len() > 400);

    site.clock.store(NOW + 48 * HOUR, Ordering::SeqCst);
    let second = block_on(collectors.run(&site, "local.reelfren-deep", true)).unwrap();
    assert_eq!(second.gone, 0);
    assert!(
        second.new > 0,
        "the second run read pages the first one did not"
    );
    let asked_twice = site.requests();
    assert_eq!(asked_twice, 2 * first.requests as usize);
    assert!(site.asked().len() > after_first.len());
}

#[test]
fn the_list_at_the_end_of_the_deep_collector_is_reached_when_every_run_is_cut_short() {
    let deep = bundled_collector("market.official.reelfren-net-deep");
    let collectors = enabled(&deep, "local.reelfren-cut");
    let site = Lists::new(40, true);
    let last = seed_urls(&deep).pop().unwrap();
    let cut = Limits {
        max_requests: 120,
        ..Limits::full()
    };
    let mut reached = None;
    for round in 0..12 {
        site.clock.store(NOW + round * 48 * HOUR, Ordering::SeqCst);
        let report =
            block_on(collectors.run_limited(&site, "local.reelfren-cut", true, None, cut)).unwrap();
        assert_eq!(report.gone, 0);
        if reached.is_none() && site.asked().iter().any(|asked| asked.starts_with(&last)) {
            reached = Some(round);
        }
    }
    assert!(
        reached.is_some(),
        "the last address was never read in 12 runs of 120 requests"
    );
}

#[test]
fn the_dramabox_collector_reads_its_sixty_categories_and_every_dashboard_panel_works() {
    let dramabox = bundled_collector("market.official.reelfren-net-dramabox");
    let collectors = enabled(&dramabox, "local.reelfren-dramabox");
    let site = Lists::new(30, true);
    let first = block_on(collectors.run(&site, "local.reelfren-dramabox", true)).unwrap();
    assert_eq!(first.requests, 60 * 16);
    site.clock.store(NOW + 48 * HOUR, Ordering::SeqCst);
    block_on(collectors.run(&site, "local.reelfren-dramabox", true)).unwrap();
    let later = NOW + 48 * HOUR + 60;
    for page in &dramabox.dashboard.pages {
        let rendered = collectors
            .dashboard_page("local.reelfren-dramabox", Some(&page.id), true, later)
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
            .filter(|entry| entry.collector_id == "local.reelfren-dramabox")
            .count(),
        4
    );
}
