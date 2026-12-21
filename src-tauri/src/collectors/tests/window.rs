//! Lists that never end or rotate: `window`, `paginate.resume`, the page limit and `concat` keys.

use serde_json::{Value as Json, json};

use super::{Fake, block_on};
use crate::collectors::engine::{Control, Limits, crawl};
use crate::collectors::schema::Collector;
use crate::collectors::{Collectors, RunStatus, Store};

const NOW: i64 = 1_800_000_000;

fn base_json(edit: impl FnOnce(&mut Json)) -> Json {
    let mut collector = json!({
        "schema": 2, "id": "local.window-board", "name": "Window board", "version": "1.0.0",
        "meta": { "summary": "A list read in windows.", "homepage": "https://shop.example.com/" },
        "source": {
            "hosts": ["shop.example.com"], "maxRequests": 40, "minRecords": 1, "window": true,
            "steps": [
                { "id": "a", "from": "seed", "urls": ["https://shop.example.com/api?list=a"],
                  "format": "json",
                  "paginate": { "param": "offset", "start": 0, "maxPages": 3, "resume": { "wrapAt": 100 } },
                  "records": { "path": "data[*]", "extract": {
                      "key": { "concat": [ { "path": "list" }, { "path": "id" } ], "join": ":" },
                      "id": { "path": "id" },
                      "title": { "path": "title" } } } }
            ]
        },
        "record": { "key": "key", "title": "title", "fields": [
            { "name": "key", "type": "text" },
            { "name": "id", "type": "text", "label": "Id" },
            { "name": "title", "type": "text", "label": "Title" } ] },
        "schedule": { "everyMinutes": 60 },
        "metrics": [ { "id": "items", "label": "Items", "agg": "count" } ],
        "dashboard": { "pages": [ { "id": "overview", "title": "Overview", "panels": [
            { "id": "items", "type": "stat", "title": "Items", "metric": "items" } ] } ] }
    });
    edit(&mut collector);
    collector
}

fn base(edit: impl FnOnce(&mut Json)) -> Collector {
    Collector::parse(&base_json(edit).to_string()).unwrap_or_else(|error| panic!("{error}"))
}

fn rows(list: &str, ids: &[&str]) -> String {
    let data: Vec<Json> = ids
        .iter()
        .map(|id| json!({ "list": list, "id": id, "title": format!("{list} {id}") }))
        .collect();
    json!({ "data": data, "offset": 0 }).to_string()
}

fn page(list: &str, offset: Option<u32>) -> String {
    match offset {
        None => format!("https://shop.example.com/api?list={list}"),
        Some(offset) => format!("https://shop.example.com/api?list={list}&offset={offset}"),
    }
}

fn crawl_of(collector: &Collector, fake: &Fake) -> crate::collectors::engine::Crawl {
    block_on(crawl(
        collector,
        fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap()
}

fn error_of(edit: impl FnOnce(&mut Json)) -> String {
    Collector::parse(&base_json(edit).to_string())
        .expect_err("the collector should be rejected")
        .to_string()
}

#[test]
fn a_key_built_from_a_list_and_an_id_keeps_the_same_id_of_two_lists_apart() {
    let collector = base(|c| {
        c["source"]["steps"][0]["urls"] = json!([
            "https://shop.example.com/api?list=a",
            "https://shop.example.com/api?list=b"
        ]);
        c["source"]["steps"][0]["paginate"] =
            json!({ "param": "offset", "start": 0, "maxPages": 1, "resume": { "wrapAt": 100 } });
    });
    let fake = Fake::at(NOW);
    fake.set(&page("a", None), &rows("a", &["7", "8"]));
    fake.set(&page("b", None), &rows("b", &["7"]));
    let result = crawl_of(&collector, &fake);
    let mut keys: Vec<&str> = result.records.iter().map(|r| r.key.as_str()).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["a:7", "a:8", "b:7"]);
    assert_eq!(result.duplicates, 0);
}

#[test]
fn concat_needs_two_to_four_parts_a_separator_and_a_record() {
    let one_part = error_of(|c| {
        c["source"]["steps"][0]["records"]["extract"]["key"] =
            json!({ "concat": [ { "path": "id" } ], "join": ":" });
    });
    assert!(one_part.contains("list 2 to 4 parts"), "{one_part}");
    let no_separator = error_of(|c| {
        c["source"]["steps"][0]["records"]["extract"]["key"] =
            json!({ "concat": [ { "path": "list" }, { "path": "id" } ] });
    });
    assert!(no_separator.contains("separator"), "{no_separator}");
    let nested = error_of(|c| {
        c["source"]["steps"][0]["records"]["extract"]["key"] = json!({
            "concat": [ { "path": "list" }, { "concat": [ { "path": "id" }, { "path": "id" } ], "join": "-" } ],
            "join": ":"
        });
    });
    assert!(nested.contains("cannot itself be a concat"), "{nested}");
    let beside_a_locator = error_of(|c| {
        c["source"]["steps"][0]["records"]["extract"]["key"] = json!({ "path": "id", "concat": [ { "path": "list" }, { "path": "id" } ], "join": ":" });
    });
    assert!(
        beside_a_locator.contains("cannot be combined"),
        "{beside_a_locator}"
    );
    let in_context = error_of(|c| {
        c["source"]["steps"][0]["context"] = json!({
            "both": { "concat": [ { "path": "list" }, { "path": "id" } ], "join": ":" }
        });
    });
    assert!(
        in_context.contains("only works inside records.extract"),
        "{in_context}"
    );
}

#[test]
fn a_part_without_a_value_leaves_the_record_without_a_key() {
    let collector = base(|_| {});
    let fake = Fake::at(NOW);
    fake.set(
        &page("a", None),
        r#"{"data":[{"id":"1","title":"no list"},{"list":"a","id":"2","title":"fine"}],"offset":0}"#,
    );
    fake.set(&page("a", Some(1)), r#"{"data":[],"offset":1}"#);
    let result = crawl_of(&collector, &fake);
    assert_eq!(result.records.len(), 1);
    assert_eq!(result.records[0].key, "a:2");
    assert_eq!(result.skipped, 1);
}

#[test]
fn resume_needs_a_window_a_param_and_seed_addresses_that_fit_the_budget() {
    let no_window = error_of(|c| c["source"]["window"] = json!(false));
    assert!(no_window.contains("window: true"), "{no_window}");
    let too_many = error_of(|c| c["source"]["maxRequests"] = json!(2));
    assert!(
        too_many.contains("must fit every step's pages"),
        "{too_many}"
    );
    let from_links = error_of(|c| {
        let steps = c["source"]["steps"].as_array_mut().unwrap();
        steps[0]["links"] = json!({ "path": "data[*].id", "limit": 5 });
        steps.push(json!({ "id": "b", "from": "a", "format": "json",
            "records": { "path": "data[*]", "extract": { "key": { "path": "id" }, "id": { "path": "id" }, "title": { "path": "title" } } } }));
    });
    assert!(from_links.contains("seed addresses only"), "{from_links}");
    let with_next = error_of(|c| {
        c["source"]["steps"][0]["paginate"] =
            json!({ "next": { "path": "next" }, "maxPages": 3, "resume": { "wrapAt": 10 } });
    });
    assert!(with_next.contains("only `param` pagination"), "{with_next}");
}

#[test]
fn a_list_longer_than_its_page_limit_is_a_partial_run_unless_the_source_is_a_window() {
    let fake = Fake::at(NOW);
    for offset in 0..6 {
        let ids = [format!("i{offset}")];
        let page_url = if offset == 0 {
            page("a", None)
        } else {
            page("a", Some(offset))
        };
        fake.set(&page_url, &rows("a", &[ids[0].as_str()]));
    }
    let strict = base(|c| {
        c["source"]["window"] = json!(false);
        c["source"]["steps"][0]["paginate"] =
            json!({ "param": "offset", "start": 0, "maxPages": 3 });
    });
    let result = crawl_of(&strict, &fake);
    assert!(!result.complete);
    assert_eq!(result.records.len(), 3);
    assert!(result.notes[0].contains("maxPages"), "{:?}", result.notes);

    let windowed = base(|c| {
        c["source"]["steps"][0]["paginate"] =
            json!({ "param": "offset", "start": 0, "maxPages": 3 });
    });
    assert!(crawl_of(&windowed, &fake).complete);
}

#[test]
fn a_window_never_marks_a_title_gone_and_stays_ok() {
    let collectors = Collectors::with(Store::in_memory().unwrap());
    let collector = base(|c| {
        c["source"]["steps"][0]["paginate"] =
            json!({ "param": "offset", "start": 0, "maxPages": 1 });
    });
    collectors.save_local(&collector, true).unwrap();
    collectors
        .set_enabled(&collector.id, true, true, NOW)
        .unwrap();
    let fake = Fake::at(NOW);
    fake.set(&page("a", None), &rows("a", &["1", "2", "3"]));
    block_on(collectors.run(&fake, &collector.id, true)).unwrap();
    fake.tick(3_600);
    fake.set(&page("a", None), &rows("a", &["3", "4"]));
    let report = block_on(collectors.run(&fake, &collector.id, true)).unwrap();
    assert_eq!(report.status, RunStatus::Ok);
    assert_eq!(report.gone, 0);
    assert_eq!(report.new, 1);
    let item = collectors
        .item_for(&collector.id, true, NOW + 4_000)
        .unwrap();
    assert_eq!(item.item_count, 4);
}

fn long_list(fake: &Fake, list: &str, pages: u32) {
    for offset in 0..pages {
        let first = format!("{list}{}", offset * 2);
        let second = format!("{list}{}", offset * 2 + 1);
        let url = if offset == 0 {
            page(list, None)
        } else {
            page(list, Some(offset))
        };
        fake.set(&url, &rows(list, &[first.as_str(), second.as_str()]));
    }
    fake.set(&page(list, Some(pages)), r#"{"data":[],"offset":0}"#);
}

#[test]
fn a_resuming_list_carries_on_from_where_the_last_run_stopped_and_starts_over_at_its_end() {
    let collectors = Collectors::with(Store::in_memory().unwrap());
    let collector = base(|_| {});
    collectors.save_local(&collector, true).unwrap();
    collectors
        .set_enabled(&collector.id, true, true, NOW)
        .unwrap();
    let fake = Fake::at(NOW);
    long_list(&fake, "a", 7);
    let run = |at: i64| {
        fake.clock
            .store(NOW + at, std::sync::atomic::Ordering::SeqCst);
        block_on(collectors.run(&fake, &collector.id, true)).unwrap()
    };
    assert_eq!(run(0).records, 6, "pages 0 to 2");
    assert_eq!(run(3_600).records, 6, "pages 3 to 5");
    assert_eq!(
        run(7_200).records,
        2,
        "page 6, then the empty page ends the list"
    );
    assert_eq!(run(10_800).records, 6, "back at page 0");
    let item = collectors
        .item_for(&collector.id, true, NOW + 12_000)
        .unwrap();
    assert_eq!(item.item_count, 14);
}

#[test]
fn addresses_listed_last_are_reached_even_when_every_run_is_cut_short() {
    let collectors = Collectors::with(Store::in_memory().unwrap());
    let collector = base(|c| {
        c["source"]["steps"][0]["urls"] = json!([
            "https://shop.example.com/api?list=a",
            "https://shop.example.com/api?list=b"
        ]);
        c["source"]["steps"][0]["paginate"] =
            json!({ "param": "offset", "start": 0, "maxPages": 4, "resume": { "wrapAt": 100 } });
        c["source"]["minRecords"] = json!(50);
    });
    collectors.save_local(&collector, true).unwrap();
    collectors
        .set_enabled(&collector.id, true, true, NOW)
        .unwrap();
    let fake = Fake::at(NOW);
    long_list(&fake, "a", 4);
    long_list(&fake, "b", 4);
    let cut_short = Limits {
        max_requests: 3,
        ..Limits::full()
    };
    let mut seen_b = false;
    for round in 0..6 {
        fake.clock
            .store(NOW + round * 3_600, std::sync::atomic::Ordering::SeqCst);
        let report = block_on(collectors.run_limited(&fake, &collector.id, true, None, cut_short))
            .expect("a run cut short still commits what it read");
        assert!(matches!(report.status, RunStatus::Ok | RunStatus::Partial));
        assert_eq!(report.gone, 0);
        seen_b |= collectors
            .item_for(&collector.id, true, NOW + round * 3_600 + 60)
            .unwrap()
            .item_count
            > 8;
    }
    assert!(seen_b, "list b was never read");
}

#[test]
fn a_run_that_reads_nothing_keeps_no_progress_but_lets_a_finished_list_start_over() {
    let collectors = Collectors::with(Store::in_memory().unwrap());
    let collector = base(|c| c["source"]["minRecords"] = json!(5));
    collectors.save_local(&collector, true).unwrap();
    collectors
        .set_enabled(&collector.id, true, true, NOW)
        .unwrap();
    let fake = Fake::at(NOW);
    long_list(&fake, "a", 7);
    block_on(collectors.run(&fake, &collector.id, true)).unwrap();
    let key = format!("cursors:{}", collector.id);
    let before = collectors.store().meta(&key).unwrap();
    assert!(before.is_some());

    fake.tick(3_600);
    fake.set(&page("a", Some(3)), r#"{"data":[],"offset":3}"#);
    let thin = block_on(collectors.run(&fake, &collector.id, true));
    assert!(thin.is_err());
    assert_eq!(
        collectors.store().meta(&key).unwrap(),
        None,
        "the list ended at once, so the next run starts it over; nothing was skipped"
    );
}

#[test]
fn a_run_that_finishes_an_address_on_its_last_request_moves_on_to_the_next_one() {
    let collectors = Collectors::with(Store::in_memory().unwrap());
    let collector = base(|c| {
        c["source"]["steps"][0]["urls"] = json!([
            "https://shop.example.com/api?list=a",
            "https://shop.example.com/api?list=b",
            "https://shop.example.com/api?list=c"
        ]);
        c["source"]["steps"][0]["paginate"] =
            json!({ "param": "offset", "start": 0, "maxPages": 1, "resume": { "wrapAt": 100 } });
        c["source"]["maxRequests"] = json!(3);
    });
    collectors.save_local(&collector, true).unwrap();
    collectors
        .set_enabled(&collector.id, true, true, NOW)
        .unwrap();
    let fake = Fake::at(NOW);
    for list in ["a", "b", "c"] {
        fake.set(&page(list, None), &rows(list, &["1"]));
    }
    let one_request = Limits {
        max_requests: 1,
        ..Limits::full()
    };
    let mut statuses = Vec::new();
    for round in 0..3 {
        fake.clock
            .store(NOW + round * 3_600, std::sync::atomic::Ordering::SeqCst);
        let report =
            block_on(collectors.run_limited(&fake, &collector.id, true, None, one_request))
                .unwrap();
        statuses.push(report.status);
    }
    assert_eq!(
        statuses,
        [RunStatus::Partial; 3],
        "a run that left addresses unread is partial"
    );
    let asked = fake.fetched.lock().unwrap().clone();
    assert_eq!(
        asked,
        [page("a", None), page("b", None), page("c", None)],
        "each run read the next address, not the first one again"
    );
}

fn broken_end(end_after_errors: Option<u32>) -> (Collectors, Collector, Fake) {
    let collectors = Collectors::with(Store::in_memory().unwrap());
    let collector = base(|c| {
        let mut resume = json!({ "wrapAt": 100 });
        if let Some(runs) = end_after_errors {
            resume["endAfterErrors"] = json!(runs);
        }
        c["source"]["steps"][0]["paginate"] =
            json!({ "param": "offset", "start": 0, "maxPages": 6, "resume": resume });
    });
    collectors.save_local(&collector, true).unwrap();
    collectors
        .set_enabled(&collector.id, true, true, NOW)
        .unwrap();
    let fake = Fake::at(NOW);
    long_list(&fake, "a", 3);
    fake.pages.lock().unwrap().remove(&page("a", Some(3)));
    fake.down.lock().unwrap().insert(page("a", Some(3)));
    (collectors, collector, fake)
}

fn reads_of(fake: &Fake, url: &str) -> usize {
    fake.fetched
        .lock()
        .unwrap()
        .iter()
        .filter(|asked| asked.as_str() == url)
        .count()
}

#[test]
fn a_page_that_fails_is_retried_by_the_next_run_and_progress_is_not_lost() {
    let (collectors, collector, fake) = broken_end(None);
    let first = block_on(collectors.run(&fake, &collector.id, true)).unwrap();
    assert_eq!(first.records, 6);
    assert_eq!(first.status, RunStatus::Partial, "the error is reported");
    for round in 1..4 {
        fake.tick(3_600);
        let _ = block_on(collectors.run(&fake, &collector.id, true));
        assert_eq!(reads_of(&fake, &page("a", None)), 1, "round {round}");
    }
    assert!(
        reads_of(&fake, &page("a", Some(3))) >= 4,
        "the same page again"
    );
}

#[test]
fn a_list_declared_to_end_in_an_error_starts_over_only_after_the_same_page_failed_twice() {
    let (collectors, collector, fake) = broken_end(Some(2));
    let first = block_on(collectors.run(&fake, &collector.id, true)).unwrap();
    assert_eq!(
        first.status,
        RunStatus::Ok,
        "a list the collector declares to end in an error is not a failed run"
    );
    assert_eq!(reads_of(&fake, &page("a", None)), 1);

    fake.tick(3_600);
    let _ = block_on(collectors.run(&fake, &collector.id, true));
    assert_eq!(
        reads_of(&fake, &page("a", None)),
        1,
        "one failed run is not the end: the page is retried"
    );

    fake.tick(3_600);
    block_on(collectors.run(&fake, &collector.id, true)).unwrap();
    assert_eq!(
        reads_of(&fake, &page("a", None)),
        2,
        "the list started over"
    );
}

#[test]
fn an_error_on_the_first_page_of_a_declared_error_ending_list_is_never_its_end() {
    let (collectors, collector, fake) = broken_end(Some(2));
    fake.pages.lock().unwrap().remove(&page("a", None));
    fake.down.lock().unwrap().insert(page("a", None));
    let report = block_on(collectors.run(&fake, &collector.id, true));
    let status = report.map(|report| report.status);
    assert!(
        !matches!(status, Ok(RunStatus::Ok)),
        "a list that could not be read at all is not a finished list: {status:?}"
    );
}

#[test]
fn a_concat_key_is_unambiguous_when_a_part_holds_the_separator() {
    let collector = base(|_| {});
    let fake = Fake::at(NOW);
    fake.set(
        &page("a", None),
        r#"{"data":[
            {"list":"a:b","id":"c","title":"first"},
            {"list":"a","id":"b:c","title":"second"},
            {"list":"a\\","id":"b","title":"third"},
            {"list":"a","id":"\\:b","title":"fourth"}
        ],"offset":0}"#,
    );
    fake.set(&page("a", Some(1)), r#"{"data":[],"offset":1}"#);
    let result = crawl_of(&collector, &fake);
    let keys: std::collections::HashSet<&str> =
        result.records.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys.len(), 4, "{keys:?}");
    assert_eq!(result.duplicates, 0);
    assert!(keys.contains("a\\:b:c") && keys.contains("a:b\\:c"));
}

#[test]
fn a_concat_separator_is_one_character_and_not_the_escape_character() {
    for join in ["\\", "aa", "::", " ", "\n", "\t"] {
        let error = error_of(|c| {
            c["source"]["steps"][0]["records"]["extract"]["key"] =
                json!({ "concat": [ { "path": "list" }, { "path": "id" } ], "join": join });
        });
        assert!(
            error.contains("separator of one character"),
            "{join}: {error}"
        );
    }
}

#[test]
fn a_concat_key_that_would_be_cut_short_is_refused_not_merged_with_another() {
    let collector = base(|_| {});
    let long = "x".repeat(499);
    let fake = Fake::at(NOW);
    fake.set(
        &page("a", None),
        &json!({ "data": [
            { "list": "a", "id": format!("{long}1"), "title": "long one" },
            { "list": "a", "id": format!("{long}2"), "title": "long two" },
            { "list": "a", "id": "short", "title": "short" }
        ], "offset": 0 })
        .to_string(),
    );
    fake.set(&page("a", Some(1)), r#"{"data":[],"offset":1}"#);
    let result = crawl_of(&collector, &fake);
    assert_eq!(result.records.len(), 1);
    assert_eq!(result.records[0].key, "a:short");
    assert_eq!(result.skipped, 2);
}
