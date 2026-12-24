use serde_json::json;

use super::{Fake, block_on, json_with, listing};
use crate::collectors::block::{Block, Kind, Vendor};
use crate::collectors::engine::{Control, Limits, crawl};
use crate::collectors::schema::Collector;

const LIST: &str = "https://shop.example.com/list";

fn paged(edit: impl FnOnce(&mut serde_json::Value)) -> Collector {
    Collector::parse(&json_with(|c| {
        c["source"]["steps"][0]["paginate"] =
            json!({"next": {"css": "a[rel=next]", "attr": "href"}, "maxPages": 10});
        edit(c);
    }))
    .unwrap()
}

#[test]
fn a_crawl_follows_next_links_until_there_are_none() {
    let collector = paged(|_| {});
    let fake = Fake::default();
    fake.set(LIST, &listing(&[("1", "A", "10")], Some("/list?page=2")));
    fake.set(
        "https://shop.example.com/list?page=2",
        &listing(&[("2", "B", "20")], Some("/list?page=3")),
    );
    fake.set(
        "https://shop.example.com/list?page=3",
        &listing(&[("3", "C", "30")], None),
    );
    let result = block_on(crawl(
        &collector,
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert_eq!(
        result
            .records
            .iter()
            .map(|r| r.key.as_str())
            .collect::<Vec<_>>(),
        ["1", "2", "3"]
    );
    assert_eq!(result.requests, 3);
    assert!(result.complete);
}

#[test]
fn counter_pagination_stops_at_a_page_without_records() {
    let collector = Collector::parse(&json_with(|c| {
        c["source"]["steps"][0]["paginate"] = json!({"param": "page", "start": 1, "maxPages": 10});
    }))
    .unwrap();
    let fake = Fake::default();
    fake.set(LIST, &listing(&[("1", "A", "10")], None));
    fake.set(
        "https://shop.example.com/list?page=2",
        &listing(&[("2", "B", "20")], None),
    );
    fake.set("https://shop.example.com/list?page=3", &listing(&[], None));
    let result = block_on(crawl(
        &collector,
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert_eq!(result.records.len(), 2);
    assert_eq!(result.requests, 3);
    assert!(result.complete);
}

#[test]
fn links_from_one_step_feed_the_next_and_duplicate_keys_are_counted() {
    let collector = Collector::parse(&json_with(|c| {
        c["source"]["maxRequests"] = json!(10);
        c["schedule"]["everyMinutes"] = json!(120);
        let seed = &mut c["source"]["steps"][0];
        let records = seed["records"].clone();
        seed.as_object_mut().unwrap().remove("records");
        seed["links"] = json!({"css": "a.cat", "attr": "href", "limit": 10});
        c["source"]["steps"].as_array_mut().unwrap().push(json!({
            "id": "products", "from": "items", "format": "html", "records": records
        }));
    }))
    .unwrap();
    let fake = Fake::default();
    fake.set(LIST, r#"<a class="cat" href="/c/a">a</a><a class="cat" href="/c/b">b</a><a class="cat" href="/c/a">dup</a>"#);
    fake.set(
        "https://shop.example.com/c/a",
        &listing(&[("1", "A", "10"), ("2", "B", "20")], None),
    );
    fake.set(
        "https://shop.example.com/c/b",
        &listing(&[("2", "B again", "20"), ("3", "C", "30")], None),
    );
    let result = block_on(crawl(
        &collector,
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert_eq!(result.records.len(), 3);
    assert_eq!(result.duplicates, 1);
    assert_eq!(result.requests, 3);
}

#[test]
fn the_request_budget_ends_the_crawl_and_marks_it_incomplete() {
    let collector = Collector::parse(&json_with(|c| {
        c["source"]["steps"][0]["paginate"] = json!({"param": "page", "start": 1, "maxPages": 50});
        c["source"]["maxRequests"] = json!(2);
    }))
    .unwrap();
    let fake = Fake::default();
    fake.set(LIST, &listing(&[("1", "A", "10")], None));
    fake.set(
        "https://shop.example.com/list?page=2",
        &listing(&[("2", "B", "20")], None),
    );
    fake.set(
        "https://shop.example.com/list?page=3",
        &listing(&[("3", "C", "30")], None),
    );
    let result = block_on(crawl(
        &collector,
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert_eq!(result.requests, 2);
    assert!(!result.complete);
    assert!(result.notes.iter().any(|note| note.contains("budget")));
    assert_eq!(fake.requests(), 2);
}

#[test]
fn a_failed_page_makes_the_crawl_partial_and_keeps_what_was_read() {
    let collector = paged(|_| {});
    let fake = Fake::default();
    fake.set(LIST, &listing(&[("1", "A", "10")], Some("/list?page=2")));
    fake.down
        .lock()
        .unwrap()
        .insert("https://shop.example.com/list?page=2".into());
    let result = block_on(crawl(
        &collector,
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert_eq!(result.records.len(), 1);
    assert_eq!(result.failed_requests, 1);
    assert!(!result.complete);
    assert!(!result.unreachable());
    assert!(result.notes[0].contains("did not answer"));
}

#[test]
fn a_site_that_never_answers_is_unreachable() {
    let collector = paged(|_| {});
    let fake = Fake::default();
    let result = block_on(crawl(
        &collector,
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert!(result.unreachable());
    assert!(result.records.is_empty());
}

#[test]
fn a_redirect_to_an_undeclared_host_is_refused() {
    let collector = paged(|_| {});
    let fake = Fake::default();
    fake.set(LIST, &listing(&[("1", "A", "10")], None));
    fake.redirects
        .lock()
        .unwrap()
        .insert(LIST.into(), "https://evil.example.org/list".into());
    let result = block_on(crawl(
        &collector,
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert!(result.records.is_empty());
    assert!(result.notes[0].contains("not in source.hosts"));
}

#[test]
fn test_runs_are_cut_short_by_their_own_limits() {
    let collector = Collector::parse(&json_with(|c| {
        c["source"]["steps"][0]["paginate"] = json!({"param": "page", "start": 1, "maxPages": 50});
        c["source"]["maxRequests"] = json!(100);
        c["schedule"]["everyMinutes"] = json!(120);
    }))
    .unwrap();
    let fake = Fake::default();
    fake.set(LIST, &listing(&[("1", "A", "10")], None));
    for page in 2..10 {
        fake.set(
            &format!("https://shop.example.com/list?page={page}"),
            &listing(&[(&page.to_string(), "X", "1")], None),
        );
    }
    let result = block_on(crawl(
        &collector,
        &fake,
        Limits::test(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert_eq!(result.requests, 3);
}

#[test]
fn layout_changes_are_suspected_when_most_elements_cannot_be_read() {
    let collector = paged(|_| {});
    let fake = Fake::default();
    fake.set(
        LIST,
        r#"<li class="item" data-id="1"><h2>A</h2><span class="price">1</span></li>
           <li class="item" data-id="2"><h2>B</h2></li><li class="item" data-id="3"><h2>C</h2></li>"#,
    );
    let result = block_on(crawl(
        &collector,
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert_eq!((result.records.len(), result.skipped), (1, 2));
    assert!(result.layout_suspect());
}

#[test]
fn progress_is_reported_for_every_request() {
    let collector = paged(|_| {});
    let fake = Fake::default();
    fake.set(LIST, &listing(&[("1", "A", "10")], Some("/list?page=2")));
    fake.set(
        "https://shop.example.com/list?page=2",
        &listing(&[("2", "B", "20")], None),
    );
    let seen = std::sync::Mutex::new(Vec::new());
    block_on(crawl(
        &collector,
        &fake,
        Limits::full(),
        &Control::new(),
        &|progress| seen.lock().unwrap().push(progress),
    ))
    .unwrap();
    let seen = seen.into_inner().unwrap();
    assert_eq!(seen.iter().map(|p| p.requests).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(seen[1].records, 1);
}

fn page(n: u32) -> String {
    format!("https://shop.example.com/p{n}")
}

fn many(pages: u32) -> Collector {
    let urls: Vec<String> = (1..=pages).map(page).collect();
    Collector::parse(&json_with(|c| {
        c["source"]["maxRequests"] = json!(20);
        c["source"]["steps"][0]["urls"] = json!(urls);
    }))
    .unwrap()
}

fn shop_pages(fake: &Fake, pages: u32) {
    for n in 1..=pages {
        let id = n.to_string();
        fake.set(&page(n), &listing(&[(id.as_str(), "Item", "10")], None));
    }
}

fn turn_away(fake: &Fake, pages: &[u32]) {
    for n in pages {
        fake.turned_away.lock().unwrap().insert(
            page(*n),
            Block {
                vendor: Vendor::Cloudflare,
                kind: Kind::Challenge,
                rendered: false,
            },
        );
    }
}

#[test]
fn a_page_that_is_turned_away_is_skipped_and_the_crawl_goes_on() {
    let fake = Fake::default();
    shop_pages(&fake, 3);
    turn_away(&fake, &[2]);
    let result = block_on(crawl(
        &many(3),
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert_eq!(result.records.len(), 2);
    assert_eq!((result.requests, result.failed_requests), (3, 1));
    assert!(!result.complete);
    assert_eq!(
        result.blocked.map(|block| block.vendor),
        Some(Vendor::Cloudflare)
    );
}

#[test]
fn three_turned_away_pages_in_a_row_end_the_crawl_and_keep_what_was_read() {
    let fake = Fake::default();
    shop_pages(&fake, 6);
    turn_away(&fake, &[2, 3, 4]);
    let result = block_on(crawl(
        &many(6),
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert_eq!(result.records.len(), 1);
    assert_eq!(fake.requests(), 4, "pages 5 and 6 are never asked for");
    assert!(!result.complete);
    assert!(
        result
            .notes
            .iter()
            .any(|note| note.contains("kept turning pages away"))
    );
}

#[test]
fn a_page_that_answers_resets_the_count_of_pages_turned_away() {
    let fake = Fake::default();
    shop_pages(&fake, 7);
    turn_away(&fake, &[1, 2, 4, 5]);
    let result = block_on(crawl(
        &many(7),
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert_eq!(fake.requests(), 7);
    assert_eq!(result.records.len(), 3);
}

#[test]
fn a_cancelled_run_reads_nothing_more() {
    let fake = Fake::default();
    shop_pages(&fake, 3);
    let control = Control::new();
    control.cancel();
    let result = block_on(crawl(&many(3), &fake, Limits::full(), &control, &|_| {})).unwrap();
    assert!(result.cancelled && !result.complete);
    assert_eq!(fake.requests(), 0);
}

#[test]
fn the_time_cap_ends_a_crawl_and_says_so() {
    let fake = Fake::default();
    shop_pages(&fake, 3);
    let limits = Limits {
        max_run: std::time::Duration::ZERO,
        ..Limits::full()
    };
    let result = block_on(crawl(&many(3), &fake, limits, &Control::new(), &|_| {})).unwrap();
    assert!(result.timed_out && !result.complete);
    assert!(
        result
            .notes
            .iter()
            .any(|note| note.contains("took too long"))
    );
}

#[test]
fn a_site_that_stops_answering_ends_the_crawl_instead_of_costing_every_page() {
    let fake = Fake::default();
    shop_pages(&fake, 8);
    for n in 3..=8 {
        fake.down.lock().unwrap().insert(page(n));
    }
    let result = block_on(crawl(
        &many(8),
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert_eq!(result.records.len(), 2);
    assert_eq!(fake.requests(), 5, "pages 6 to 8 are never asked for");
    assert!(
        result
            .notes
            .iter()
            .any(|note| note.contains("stopped answering"))
    );
}

#[test]
fn a_next_page_on_another_host_leaves_the_list_unread_instead_of_finished() {
    let collector = paged(|_| {});
    let fake = Fake::default();
    fake.set(
        LIST,
        &listing(
            &[("1", "A", "10")],
            Some("https://cdn.example.net/list?page=2"),
        ),
    );
    let result = block_on(crawl(
        &collector,
        &fake,
        Limits::full(),
        &Control::new(),
        &|_| {},
    ))
    .unwrap();
    assert_eq!(result.records.len(), 1);
    assert_eq!(result.requests, 1);
    assert!(
        !result.complete,
        "what was not read must not be marked gone"
    );
}
