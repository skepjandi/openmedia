use std::time::Duration;

use serde_json::json;
use url::Url;

use super::{Fake, block_on, json_with, listing, minimal_json};
use crate::collectors::block::{Block, Kind, Vendor};
use crate::collectors::schema::Collector;
use crate::collectors::{
    Collectors, ExportFormat, ExportScope, Fetched, PRO_ACTIVE_CAP, RunStatus, Runtime, Store,
};
use crate::error::{Error, Result};

const LIST: &str = "https://shop.example.com/list";
const NOW: i64 = 1_800_000_000;

fn collectors() -> Collectors {
    Collectors::with(Store::in_memory().unwrap())
}

fn local(id: &str) -> Collector {
    Collector::parse(&minimal_json(id)).unwrap()
}

fn shop(fake: &Fake, prices: &[(&str, &str, &str)]) {
    fake.set(LIST, &listing(prices, None));
}

#[test]
fn local_collectors_need_pro_and_a_local_id() {
    let collectors = collectors();
    assert!(matches!(
        collectors.save_local(&local("local.board"), false),
        Err(Error::ProRequired)
    ));
    assert!(collectors.save_local(&local("market.board"), true).is_err());
    collectors.save_local(&local("local.board"), true).unwrap();
    let ids: Vec<String> = collectors
        .catalog()
        .unwrap()
        .into_iter()
        .map(|entry| entry.collector.id)
        .collect();
    assert!(ids.contains(&"local.board".to_owned()));
    let item = collectors
        .items(false, NOW)
        .unwrap()
        .into_iter()
        .find(|item| item.id == "local.board")
        .unwrap();
    assert!(
        !item.available,
        "a local collector is off limits without Pro"
    );
    assert!(matches!(
        collectors.set_enabled("local.board", true, false, NOW),
        Err(Error::ProRequired)
    ));
}

#[test]
fn the_active_cap_is_the_pro_cap() {
    let collectors = collectors();
    for index in 0..=PRO_ACTIVE_CAP {
        collectors
            .save_local(&local(&format!("local.board-{index}")), true)
            .unwrap();
    }
    for index in 0..PRO_ACTIVE_CAP {
        collectors
            .set_enabled(&format!("local.board-{index}"), true, true, NOW)
            .unwrap();
    }
    let error = collectors
        .set_enabled(&format!("local.board-{PRO_ACTIVE_CAP}"), true, true, NOW)
        .unwrap_err();
    assert!(error.to_string().contains("25"));
    collectors
        .set_enabled("local.board-0", true, true, NOW)
        .unwrap();
    collectors
        .set_enabled("local.board-0", false, true, NOW)
        .unwrap();
    collectors
        .set_enabled(&format!("local.board-{PRO_ACTIVE_CAP}"), true, true, NOW)
        .unwrap();
}

#[test]
fn a_free_profile_cannot_switch_on_any_collector() {
    let collectors = collectors();
    let library = crate::collectors::bundled::all()[0].collector.id.clone();
    collectors.save_local(&local("local.board"), true).unwrap();
    assert!(matches!(
        collectors.set_enabled(&library, true, false, NOW),
        Err(Error::ProRequired)
    ));
    assert!(matches!(
        collectors.set_enabled("local.board", true, false, NOW),
        Err(Error::ProRequired)
    ));
}

#[test]
fn intervals_respect_the_collectors_floor() {
    let collectors = collectors();
    collectors.save_local(&local("local.board"), true).unwrap();
    assert!(
        collectors
            .set_interval("local.board", 5, true, NOW)
            .is_err()
    );
    assert!(
        collectors
            .set_interval("local.board", 50_000, true, NOW)
            .is_err()
    );
    collectors
        .set_interval("local.board", 300, true, NOW)
        .unwrap();
    let item = collectors.item_for("local.board", true, NOW).unwrap();
    assert_eq!(
        (
            item.interval_minutes,
            item.default_minutes,
            item.min_minutes
        ),
        (300, 60, 15)
    );
}

#[test]
fn a_run_stores_the_records_and_schedules_the_next_one() {
    let collectors = collectors();
    collectors.save_local(&local("local.board"), true).unwrap();
    collectors
        .set_enabled("local.board", true, true, NOW)
        .unwrap();
    let fake = Fake::at(NOW);
    shop(&fake, &[("1", "Mouse", "Rs. 1,400"), ("2", "Pad", "500")]);
    let report = block_on(collectors.run(&fake, "local.board", true)).unwrap();
    assert_eq!(
        (report.status, report.records, report.new),
        (RunStatus::Ok, 2, 0)
    );
    let item = collectors.item_for("local.board", true, NOW).unwrap();
    assert_eq!(
        (item.item_count, item.run_count, item.last_status.as_deref()),
        (2, 1, Some("ok"))
    );
    assert_eq!(item.next_due, Some(NOW + 3_600));
    fake.tick(3_600);
    shop(&fake, &[("1", "Mouse", "1,200"), ("2", "Pad", "500")]);
    let report = block_on(collectors.run(&fake, "local.board", true)).unwrap();
    assert_eq!(report.changed, 1);
}

#[test]
fn only_due_collectors_run_on_a_tick_and_each_runs_once() {
    let collectors = collectors();
    for id in ["local.one", "local.two"] {
        collectors.save_local(&local(id), true).unwrap();
        collectors.set_enabled(id, true, true, NOW).unwrap();
    }
    collectors
        .set_enabled("local.one", false, true, NOW)
        .unwrap();
    let fake = Fake::at(NOW);
    shop(&fake, &[("1", "Mouse", "10")]);
    assert_eq!(
        block_on(collectors.run_due(&fake, true)).unwrap(),
        ["local.two"]
    );
    assert!(
        block_on(collectors.run_due(&fake, true))
            .unwrap()
            .is_empty(),
        "not due again until the interval passed"
    );
    fake.tick(3_601);
    assert_eq!(
        block_on(collectors.run_due(&fake, true)).unwrap(),
        ["local.two"]
    );
}

#[test]
fn failed_runs_explain_themselves_and_three_in_a_row_pause_the_collector() {
    let collectors = collectors();
    collectors.save_local(&local("local.board"), true).unwrap();
    collectors
        .set_enabled("local.board", true, true, NOW)
        .unwrap();
    let fake = Fake::at(NOW);
    let error = block_on(collectors.run(&fake, "local.board", true)).unwrap_err();
    assert!(error.to_string().contains("could not be read"), "{error}");
    for _ in 0..2 {
        fake.tick(10);
        let _ = block_on(collectors.run(&fake, "local.board", true));
    }
    let item = collectors.item_for("local.board", true, NOW).unwrap();
    assert!(item.paused);
    assert_eq!(item.failures, 3);
    assert!(item.last_error.is_some());
    shop(&fake, &[("1", "Mouse", "10")]);
    collectors.resume("local.board", true, NOW).unwrap();
    block_on(collectors.run(&fake, "local.board", true)).unwrap();
    assert!(
        !collectors
            .item_for("local.board", true, NOW)
            .unwrap()
            .paused
    );
}

#[test]
fn a_run_that_finds_too_few_items_or_a_changed_layout_fails_instead_of_storing_junk() {
    let collectors = collectors();
    let json = json_with(|c| c["source"]["minRecords"] = json!(3));
    collectors
        .save_local(&Collector::parse(&json).unwrap(), true)
        .unwrap();
    let fake = Fake::at(NOW);
    shop(&fake, &[("1", "Mouse", "10")]);
    let error = block_on(collectors.run(&fake, "local.price-board", true)).unwrap_err();
    assert!(error.to_string().contains("expected at least 3"), "{error}");
    assert_eq!(
        collectors.store().item_count("local.price-board").unwrap(),
        0
    );
    fake.set(
        LIST,
        r#"<li class="item" data-id="1"><h2>A</h2><span class="price">5</span></li>
           <li class="item" data-id="2"><h2>B</h2></li><li class="item" data-id="3"><h2>C</h2></li>"#,
    );
    let json = json_with(|_| {});
    collectors
        .save_local(&Collector::parse(&json).unwrap(), true)
        .unwrap();
    let error = block_on(collectors.run(&fake, "local.price-board", true)).unwrap_err();
    assert!(
        error.to_string().contains("layout may have changed"),
        "{error}"
    );
}

#[test]
fn a_collector_never_runs_twice_at_once() {
    let collectors = collectors();
    collectors.save_local(&local("local.board"), true).unwrap();
    let guard = block_on(collectors.begin("local.board", None)).unwrap();
    assert!(collectors.is_running("local.board"));
    let fake = Fake::at(NOW);
    shop(&fake, &[("1", "Mouse", "10")]);
    assert!(
        block_on(collectors.run(&fake, "local.board", true))
            .unwrap_err()
            .to_string()
            .contains("already running")
    );
    drop(guard);
    assert!(!collectors.is_running("local.board"));
}

/// A runtime whose every request hangs forever.
struct Hung;

impl Runtime for Hung {
    fn get(&self, _url: &Url) -> impl Future<Output = Result<Fetched>> + Send {
        std::future::pending()
    }

    fn render(
        &self,
        _url: &Url,
        _wait_for: Option<&str>,
        _timeout_ms: u32,
    ) -> impl Future<Output = Result<Fetched>> + Send {
        std::future::pending()
    }

    async fn pause(&self, _delay: Duration) {}
}

#[test]
fn run_now_replaces_a_stuck_run_but_leaves_a_busy_one_alone() {
    let collectors = collectors();
    collectors.save_local(&local("local.board"), true).unwrap();
    let fake = Fake::at(NOW);
    shop(&fake, &[("1", "Mouse", "10")]);
    let (stuck, replacement) = block_on(async {
        let stuck = collectors.run(&Hung, "local.board", true);
        let replacement = async {
            while !collectors.is_running("local.board") {
                tokio::task::yield_now().await;
            }
            let busy = collectors
                .run_as(&fake, "local.board", true, Some(Duration::from_secs(3_600)))
                .await;
            assert!(busy.unwrap_err().to_string().contains("already running"));
            collectors
                .run_as(&fake, "local.board", true, Some(Duration::ZERO))
                .await
        };
        tokio::join!(stuck, replacement)
    });
    assert!(stuck.unwrap_err().to_string().contains("stopped"));
    assert_eq!(replacement.unwrap().records, 1);
    let item = collectors.item_for("local.board", true, NOW).unwrap();
    assert_eq!(item.failures, 0, "a stopped run is not a failure");
    assert!(!collectors.is_running("local.board"));
}

#[test]
fn a_failed_run_is_tried_again_soon_and_a_block_waits_a_full_interval() {
    let collectors = collectors();
    collectors.save_local(&local("local.board"), true).unwrap();
    collectors
        .set_enabled("local.board", true, true, NOW)
        .unwrap();
    let fake = Fake::at(NOW);
    let _ = block_on(collectors.run(&fake, "local.board", true));
    let due = |collectors: &Collectors| {
        collectors
            .item_for("local.board", true, NOW)
            .unwrap()
            .next_due
            .unwrap()
    };
    assert_eq!(due(&collectors), NOW + 15 * 60);
    fake.tick(15 * 60);
    let _ = block_on(collectors.run(&fake, "local.board", true));
    assert_eq!(due(&collectors), NOW + 15 * 60 + 45 * 60);

    collectors.resume("local.board", true, NOW).unwrap();
    fake.turned_away.lock().unwrap().insert(
        LIST.to_owned(),
        Block {
            vendor: Vendor::Cloudflare,
            kind: Kind::Challenge,
            rendered: false,
        },
    );
    fake.tick(10);
    let error = block_on(collectors.run(&fake, "local.board", true)).unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("Cloudflare showed a browser check"),
        "{error}"
    );
    assert_eq!(due(&collectors), NOW + 15 * 60 + 10 + 60 * 60);
}

#[test]
fn a_failed_run_is_never_tried_again_sooner_than_the_collectors_floor() {
    let collectors = collectors();
    let json = json_with(|c| c["source"]["maxRequests"] = json!(4));
    collectors
        .save_local(&Collector::parse(&json).unwrap(), true)
        .unwrap();
    collectors
        .set_enabled("local.price-board", true, true, NOW)
        .unwrap();
    let fake = Fake::at(NOW);
    let _ = block_on(collectors.run(&fake, "local.price-board", true));
    let item = collectors.item_for("local.price-board", true, NOW).unwrap();
    assert_eq!(item.min_minutes, 60);
    assert_eq!(item.next_due, Some(NOW + 60 * 60));
}

#[test]
fn a_partly_blocked_crawl_keeps_what_it_read_and_a_fully_blocked_one_names_the_block() {
    let collectors = collectors();
    let json = json_with(|c| {
        c["source"]["maxRequests"] = json!(6);
        c["source"]["steps"][0]["urls"] = json!([
            "https://shop.example.com/a",
            "https://shop.example.com/b",
            "https://shop.example.com/c"
        ]);
    });
    collectors
        .save_local(&Collector::parse(&json).unwrap(), true)
        .unwrap();
    let fake = Fake::at(NOW);
    fake.set(
        "https://shop.example.com/a",
        &listing(&[("1", "Mouse", "10")], None),
    );
    fake.set(
        "https://shop.example.com/c",
        &listing(&[("2", "Pad", "5")], None),
    );
    let limited = Block {
        vendor: Vendor::Unknown,
        kind: Kind::RateLimited,
        rendered: false,
    };
    fake.turned_away
        .lock()
        .unwrap()
        .insert("https://shop.example.com/b".to_owned(), limited);
    let report = block_on(collectors.run(&fake, "local.price-board", true)).unwrap();
    assert_eq!((report.status, report.records), (RunStatus::Partial, 2));

    for url in ["a", "b", "c"] {
        fake.turned_away
            .lock()
            .unwrap()
            .insert(format!("https://shop.example.com/{url}"), limited);
    }
    let error = block_on(collectors.run(&fake, "local.price-board", true)).unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("The site is limiting how fast"),
        "{error}"
    );
}

#[test]
fn forking_copies_the_data_under_a_new_local_id() {
    let collectors = collectors();
    collectors.save_local(&local("local.board"), true).unwrap();
    let fake = Fake::at(NOW);
    shop(&fake, &[("1", "Mouse", "10")]);
    block_on(collectors.run(&fake, "local.board", true)).unwrap();
    let copy = collectors.fork("local.board", true).unwrap();
    assert_eq!(copy, "local.board-2");
    assert_eq!(collectors.item_for(&copy, true, NOW).unwrap().item_count, 1);
    assert!(!collectors.item_for(&copy, true, NOW).unwrap().enabled);
    assert!(matches!(
        collectors.fork("local.board", false),
        Err(Error::ProRequired)
    ));
    collectors.remove(&copy, NOW).unwrap();
    assert!(collectors.entry(&copy).unwrap().is_none());
}

#[test]
fn a_library_collector_is_added_and_removed_without_losing_its_data() {
    let collectors = collectors();
    let id = "market.official.nanotek-lk";
    assert!(!collectors.item_for(id, true, NOW).unwrap().added);

    collectors.add(id, true, NOW).unwrap();
    let item = collectors.item_for(id, true, NOW).unwrap();
    assert!(item.added && !item.enabled);

    collectors.set_enabled(id, true, true, NOW).unwrap();
    collectors.remove(id, NOW).unwrap();
    let item = collectors.item_for(id, true, NOW).unwrap();
    assert!(!item.added && !item.enabled);
    assert!(collectors.remove("nope.unknown", NOW).is_err());
}

#[test]
fn a_free_profile_cannot_add_or_switch_on_a_library_collector() {
    let collectors = collectors();
    let id = "market.official.nanotek-lk";
    assert!(matches!(
        collectors.add(id, false, NOW),
        Err(Error::ProRequired)
    ));
    assert!(matches!(
        collectors.set_enabled(id, true, false, NOW),
        Err(Error::ProRequired)
    ));
    assert!(!collectors.item_for(id, false, NOW).unwrap().added);
}

#[test]
fn switching_a_collector_on_adds_it_and_your_own_are_always_added() {
    let collectors = collectors();
    let id = "market.official.nanotek-lk";
    collectors.set_enabled(id, true, true, NOW).unwrap();
    assert!(collectors.item_for(id, true, NOW).unwrap().added);

    collectors.save_local(&local("local.board"), true).unwrap();
    assert!(collectors.item_for("local.board", true, NOW).unwrap().added);
}

#[test]
fn export_needs_pro_neutralises_formulas_and_leaves_out_sensitive_fields() {
    let collectors = collectors();
    let json = json_with(|c| {
        c["record"]["fields"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": "note", "type": "text", "sensitive": true}))
    });
    collectors
        .save_local(&Collector::parse(&json).unwrap(), true)
        .unwrap();
    let fake = Fake::at(NOW);
    shop(
        &fake,
        &[
            ("1", "=HYPERLINK(\"x\")", "10"),
            ("2", "Plain, with comma", "20"),
        ],
    );
    block_on(collectors.run(&fake, "local.price-board", true)).unwrap();
    assert!(matches!(
        collectors.export(
            "local.price-board",
            ExportScope::Items,
            ExportFormat::Csv,
            false,
            false
        ),
        Err(Error::ProRequired)
    ));
    let csv = collectors
        .export(
            "local.price-board",
            ExportScope::Items,
            ExportFormat::Csv,
            false,
            true,
        )
        .unwrap();
    assert!(
        csv.starts_with("key,id,name,price,first_seen,last_seen\n"),
        "{csv}"
    );
    assert!(
        csv.contains("'=HYPERLINK(\"\"x\"\")") || csv.contains("\"'=HYPERLINK"),
        "{csv}"
    );
    assert!(csv.contains("\"Plain, with comma\""));
    let history = collectors
        .export(
            "local.price-board",
            ExportScope::History,
            ExportFormat::Json,
            false,
            true,
        )
        .unwrap();
    let rows: serde_json::Value = serde_json::from_str(&history).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert_eq!(rows[0]["field"], "price");
}

#[test]
fn a_dashboard_is_available_by_collector_id() {
    let collectors = collectors();
    collectors.save_local(&local("local.board"), true).unwrap();
    let page = collectors
        .dashboard_page("local.board", None, true, NOW)
        .unwrap();
    assert_eq!(page.collector_id, "local.board");
    assert!(
        collectors
            .dashboard_page("local.board", None, false, NOW)
            .is_err()
    );
    assert!(
        collectors
            .dashboard_page("market.nothing", None, true, NOW)
            .is_err()
    );
}
