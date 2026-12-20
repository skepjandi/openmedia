//! Reading the data a page already holds: embedded JSON, addresses built from ids, joined lists
//! and the marker that tells an empty result from a changed layout.

use serde_json::{Value as Json, json};

use super::{Fake, block_on, json_with};
use crate::collectors::engine::{Control, Crawl, Limits, crawl};
use crate::collectors::schema::Collector;
use crate::collectors::value::Value;

const PAGE: &str = "https://shop.example.com/list";

fn json_step(edit: impl FnOnce(&mut Json)) -> Collector {
    Collector::parse(&json_with(|c| {
        c["source"]["maxRequests"] = json!(10);
        let step = &mut c["source"]["steps"][0];
        step["format"] = json!("json");
        step["records"] = json!({
            "path": "[*]",
            "extract": {
                "id": { "path": "id" },
                "name": { "path": "name" },
                "price": { "path": "price" }
            }
        });
        edit(c);
    }))
    .unwrap()
}

fn run(collector: &Collector, fake: &Fake) -> Crawl {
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
    Collector::parse(&json_with(edit)).unwrap_err().to_string()
}

const NEXT_DATA: &str = r#"<html><head><script id="__NEXT_DATA__" type="application/json">
{"buildId":"b1","props":{"pageProps":{"items":[
  {"id":7,"name":"Seven","price":70},{"id":8,"name":"Eight","price":80}]}}}
</script></head><body><div id="__next"></div></body></html>"#;

#[test]
fn a_script_block_of_json_is_read_without_a_browser() {
    let collector = json_step(|c| {
        let step = &mut c["source"]["steps"][0];
        step["embedded"] = json!({ "css": "script#__NEXT_DATA__" });
        step["records"]["path"] = json!("props.pageProps.items[*]");
    });
    let fake = Fake::default();
    fake.set(PAGE, NEXT_DATA);
    let result = run(&collector, &fake);
    assert_eq!(result.records.len(), 2);
    assert_eq!(result.records[0].key, "7");
    assert_eq!(result.records[1].values["price"], Value::Num(80.0));
}

#[test]
fn a_pattern_reads_json_assigned_in_a_script() {
    let collector = json_step(|c| {
        let step = &mut c["source"]["steps"][0];
        step["embedded"] = json!({ "regex": r"(?s)window\.__STATE__ = (\{.*?\});\s*</script>" });
        step["records"]["path"] = json!("list[*]");
    });
    let fake = Fake::default();
    fake.set(
        PAGE,
        r#"<script>window.__STATE__ = {"list":[{"id":"a","name":"A","price":1}]};
</script><script>other()</script>"#,
    );
    let result = run(&collector, &fake);
    assert_eq!(result.records.len(), 1);
    assert_eq!(result.records[0].key, "a");
}

#[test]
fn every_json_ld_block_can_be_read_as_one_list() {
    let collector = json_step(|c| {
        let step = &mut c["source"]["steps"][0];
        step["embedded"] = json!({ "css": "script[type='application/ld+json']", "all": true });
    });
    let fake = Fake::default();
    fake.set(
        PAGE,
        r#"<script type="application/ld+json">{"id":"x","name":"X","price":5}</script>
<script type="application/ld+json">{ not json</script>
<script type="application/ld+json">{"id":"y","name":"Y","price":6}</script>"#,
    );
    let result = run(&collector, &fake);
    assert_eq!(
        result
            .records
            .iter()
            .map(|record| record.key.as_str())
            .collect::<Vec<_>>(),
        ["x", "y"]
    );
}

#[test]
fn embedded_data_that_is_missing_or_broken_fails_the_page_not_the_crawl() {
    let collector = json_step(|c| {
        c["source"]["steps"][0]["embedded"] = json!({ "css": "script#__NEXT_DATA__" });
    });
    for body in [
        "<html><body>no data</body></html>",
        r#"<script id="__NEXT_DATA__">{broken</script>"#,
    ] {
        let fake = Fake::default();
        fake.set(PAGE, body);
        let result = run(&collector, &fake);
        assert!(result.records.is_empty());
        assert!(result.unreachable(), "{body}");
        assert!(result.notes[0].contains("embedded"), "{:?}", result.notes);
    }
}

#[test]
fn only_a_json_step_has_embedded_data_and_a_rendered_one_may_use_it() {
    let html = error_of(|c| {
        c["source"]["steps"][0]["embedded"] = json!({ "css": "script" });
    });
    assert!(html.contains("only a json step"), "{html}");
    let both = error_of(|c| {
        let step = &mut c["source"]["steps"][0];
        step["format"] = json!("json");
        step["records"] = json!({ "path": "[*]", "extract": { "id": { "path": "id" }, "name": { "path": "n" }, "price": { "path": "p" } } });
        step["embedded"] = json!({ "css": "script", "regex": "(x)" });
    });
    assert!(both.contains("exactly one of css or regex"), "{both}");
    let no_group = error_of(|c| {
        let step = &mut c["source"]["steps"][0];
        step["format"] = json!("json");
        step["records"] = json!({ "path": "[*]", "extract": { "id": { "path": "id" }, "name": { "path": "n" }, "price": { "path": "p" } } });
        step["embedded"] = json!({ "regex": "x=.*" });
    });
    assert!(no_group.contains("capture group"), "{no_group}");
    let rendered = Collector::parse(&json_with(|c| {
        let step = &mut c["source"]["steps"][0];
        step["format"] = json!("json");
        step["records"] = json!({ "path": "[*]", "extract": { "id": { "path": "id" }, "name": { "path": "n" }, "price": { "path": "p" } } });
        step["embedded"] = json!({ "css": "script#__NEXT_DATA__" });
        step["render"] = json!({ "waitFor": "script#__NEXT_DATA__", "timeoutMs": 10000 });
    }));
    assert!(rendered.is_ok(), "{rendered:?}");
    let plain_json_render = error_of(|c| {
        let step = &mut c["source"]["steps"][0];
        step["format"] = json!("json");
        step["records"] = json!({ "path": "[*]", "extract": { "id": { "path": "id" }, "name": { "path": "n" }, "price": { "path": "p" } } });
        step["render"] = json!({ "timeoutMs": 10000 });
    });
    assert!(
        plain_json_render.contains("only html steps render"),
        "{plain_json_render}"
    );
}

fn fan_out(template: &str) -> Collector {
    Collector::parse(&json_with(|c| {
        c["source"]["maxRequests"] = json!(10);
        c["schedule"]["everyMinutes"] = json!(120);
        c["source"]["steps"] = json!([
            { "id": "index", "from": "seed", "urls": [PAGE], "format": "json",
              "links": { "path": "ids[*]", "template": template, "limit": 10 } },
            { "id": "detail", "from": "index", "format": "json",
              "records": { "path": "item", "extract": {
                  "id": { "path": "id" }, "name": { "path": "name" }, "price": { "path": "price" } } } }
        ]);
    }))
    .unwrap()
}

#[test]
fn a_list_of_ids_becomes_the_addresses_of_their_detail_pages() {
    let collector = fan_out("https://shop.example.com/api/items/{value}.json");
    let fake = Fake::default();
    fake.set(PAGE, r#"{"ids":[1,"two words",3]}"#);
    fake.set(
        "https://shop.example.com/api/items/1.json",
        r#"{"item":{"id":1,"name":"One","price":10}}"#,
    );
    fake.set(
        "https://shop.example.com/api/items/two%20words.json",
        r#"{"item":{"id":"two","name":"Two","price":20}}"#,
    );
    fake.set(
        "https://shop.example.com/api/items/3.json",
        r#"{"item":{"id":3,"name":"Three","price":30}}"#,
    );
    let result = run(&collector, &fake);
    assert_eq!(result.records.len(), 3);
    assert_eq!(result.requests, 4);
    assert!(result.complete);
}

#[test]
fn a_value_cannot_break_out_of_its_template() {
    let collector = fan_out("/api/items/{value}");
    let fake = Fake::default();
    fake.set(PAGE, r#"{"ids":["../admin?x=1#y"]}"#);
    fake.set(
        "https://shop.example.com/api/items/..%2Fadmin%3Fx%3D1%23y",
        r#"{"item":{"id":"z","name":"Z","price":1}}"#,
    );
    let result = run(&collector, &fake);
    assert_eq!(result.records.len(), 1);
    assert_eq!(
        fake.fetched.lock().unwrap().last().unwrap(),
        "https://shop.example.com/api/items/..%2Fadmin%3Fx%3D1%23y"
    );
}

#[test]
fn an_html_attribute_can_feed_a_template_too() {
    let collector = Collector::parse(&json_with(|c| {
        c["source"]["maxRequests"] = json!(10);
        c["schedule"]["everyMinutes"] = json!(120);
        let records = c["source"]["steps"][0]["records"].clone();
        c["source"]["steps"] = json!([
            { "id": "index", "from": "seed", "urls": [PAGE], "format": "html",
              "links": { "css": "li.item", "attr": "data-id", "template": "/item/{value}", "limit": 10 } },
            { "id": "detail", "from": "index", "format": "html", "records": records }
        ]);
    }))
    .unwrap();
    let fake = Fake::default();
    fake.set(PAGE, r#"<li class="item" data-id="5"></li>"#);
    fake.set(
        "https://shop.example.com/item/5",
        r#"<li class="item" data-id="5"><h2>Five</h2><span class="price">5</span></li>"#,
    );
    let result = run(&collector, &fake);
    assert_eq!(result.records[0].key, "5");
}

#[test]
fn a_template_needs_one_value_and_a_declared_host() {
    for (template, needle) in [
        ("https://shop.example.com/api/items", "exactly once"),
        ("https://shop.example.com/{value}/{value}", "exactly once"),
        (
            "https://other.example.com/api/{value}",
            "not listed in source.hosts",
        ),
        ("http://shop.example.com/api/{value}", "https"),
        ("//other.example.com/{value}", "not a valid URL"),
    ] {
        let error = error_of(|c| {
            let step = &mut c["source"]["steps"][0];
            step["format"] = json!("json");
            step["links"] = json!({ "path": "ids[*]", "template": template, "limit": 5 });
            step["records"] = json!({ "path": "[*]", "extract": { "id": { "path": "id" }, "name": { "path": "n" }, "price": { "path": "p" } } });
        });
        assert!(error.contains(needle), "{template}: {error}");
    }
}

#[test]
fn a_joined_extract_reads_every_match() {
    let collector = Collector::parse(&json_with(|c| {
        c["record"]["fields"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "name": "tags", "type": "text", "label": "Tags" }));
        c["source"]["steps"][0]["records"]["extract"]["tags"] =
            json!({ "css": "a.tag", "join": ", ", "optional": true });
    }))
    .unwrap();
    let fake = Fake::default();
    fake.set(
        PAGE,
        r#"<li class="item" data-id="1"><h2>A</h2><span class="price">1</span><a class="tag">red</a><a class="tag"> big
 one </a><a class="tag"></a></li>
<li class="item" data-id="2"><h2>B</h2><span class="price">2</span></li>"#,
    );
    let result = run(&collector, &fake);
    assert_eq!(
        result.records[0].values["tags"],
        Value::Text("red, big one".into())
    );
    assert!(!result.records[1].values.contains_key("tags"));
}

#[test]
fn a_joined_path_collects_strings_and_numbers_from_an_array() {
    let collector = json_step(|c| {
        c["record"]["fields"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "name": "labels", "type": "text", "label": "Labels" }));
        c["source"]["steps"][0]["records"]["extract"]["labels"] =
            json!({ "path": "labels[*].name", "join": " / ", "optional": true });
    });
    let fake = Fake::default();
    fake.set(
        PAGE,
        r#"[{"id":1,"name":"A","price":1,"labels":[{"name":"x"},{"name":"y"},{"name":3}]}]"#,
    );
    let result = run(&collector, &fake);
    assert_eq!(
        result.records[0].values["labels"],
        Value::Text("x / y / 3".into())
    );
}

#[test]
fn join_needs_a_locator_and_a_short_separator() {
    let no_locator = error_of(|c| {
        c["source"]["steps"][0]["records"]["extract"]["price"] = json!({ "const": 1, "join": "," });
    });
    assert!(
        no_locator.contains("only works with css or path"),
        "{no_locator}"
    );
    let long = error_of(|c| {
        c["source"]["steps"][0]["records"]["extract"]["name"] =
            json!({ "css": "a", "join": "123456789" });
    });
    assert!(long.contains("1 to 8 characters"), "{long}");
    let wildcard = error_of(|c| {
        let step = &mut c["source"]["steps"][0];
        step["format"] = json!("json");
        step["records"] = json!({ "path": "[*]", "extract": { "id": { "path": "id" }, "name": { "path": "tags[*]" }, "price": { "path": "p" } } });
    });
    assert!(wildcard.contains("wildcard"), "{wildcard}");
}

fn feed(empty_path: Option<&str>) -> Collector {
    json_step(|c| {
        let records = &mut c["source"]["steps"][0]["records"];
        records["path"] = json!("results[*]");
        if let Some(path) = empty_path {
            records["empty"] = json!({ "path": path });
        }
    })
}

fn verdict(collector: &Collector, body: &str) -> Option<String> {
    let fake = Fake::default();
    fake.set(PAGE, body);
    let crawl = run(collector, &fake);
    crate::collectors::failure_reason(&crawl, collector.source.min_records)
}

#[test]
fn an_empty_list_beside_its_marker_is_a_result_and_without_it_a_broken_page() {
    let marked = feed(Some("meta"));
    assert_eq!(
        verdict(&marked, r#"{"meta":{"count":0},"results":[]}"#),
        None
    );
    let reason = verdict(&marked, r#"{"error":"moved","results":[]}"#).unwrap();
    assert!(reason.contains("found 0 items"), "{reason}");
    let unmarked = feed(None);
    assert!(verdict(&unmarked, r#"{"meta":{"count":0},"results":[]}"#).is_some());
}

#[test]
fn the_empty_marker_never_excuses_records_that_could_not_be_read() {
    let marked = feed(Some("meta"));
    let reason = verdict(
        &marked,
        r#"{"meta":{},"results":[{"id":1},{"id":2},{"id":3}]}"#,
    )
    .unwrap();
    assert!(
        reason.contains("found 0 items") || reason.contains("layout"),
        "{reason}"
    );
}

#[test]
fn an_html_empty_marker_is_an_element_the_site_shows_instead_of_the_list() {
    let collector = Collector::parse(&json_with(|c| {
        c["source"]["steps"][0]["records"]["empty"] = json!({ "css": "p.no-results" });
    }))
    .unwrap();
    assert_eq!(
        verdict(&collector, r#"<p class="no-results">Nothing found</p>"#),
        None
    );
    assert!(verdict(&collector, "<html><body>Access denied</body></html>").is_some());
}

#[test]
fn the_empty_marker_uses_the_step_format() {
    let wrong = error_of(|c| {
        c["source"]["steps"][0]["records"]["empty"] = json!({ "path": "meta" });
    });
    assert!(wrong.contains("uses `css`"), "{wrong}");
    let wrong = error_of(|c| {
        let step = &mut c["source"]["steps"][0];
        step["format"] = json!("json");
        step["records"] = json!({ "path": "[*]", "empty": { "css": "p" }, "extract": { "id": { "path": "id" }, "name": { "path": "n" }, "price": { "path": "p" } } });
    });
    assert!(wrong.contains("uses `path`"), "{wrong}");
}

#[test]
fn one_marked_empty_page_does_not_excuse_another_that_is_empty_without_its_marker() {
    let collector = Collector::parse(&json_with(|c| {
        c["source"]["maxRequests"] = json!(10);
        c["schedule"]["everyMinutes"] = json!(120);
        let mut records = c["source"]["steps"][0]["records"].clone();
        records["empty"] = json!({ "css": "p.no-results" });
        c["source"]["steps"] = json!([
            { "id": "index", "from": "seed", "urls": [PAGE], "format": "html",
              "links": { "css": "a.cat", "attr": "href", "limit": 10 } },
            { "id": "items", "from": "index", "format": "html", "records": records }
        ]);
    }))
    .unwrap();
    let index = r#"<a class="cat" href="/c/a">a</a><a class="cat" href="/c/b">b</a>"#;
    let verdict_of = |first: &str, second: &str| {
        let fake = Fake::default();
        fake.set(PAGE, index);
        fake.set("https://shop.example.com/c/a", first);
        fake.set("https://shop.example.com/c/b", second);
        let crawl = run(&collector, &fake);
        crate::collectors::failure_reason(&crawl, collector.source.min_records)
    };
    let marked = r#"<p class="no-results">none</p>"#;
    assert_eq!(verdict_of(marked, marked), None);
    let reason = verdict_of(marked, "<html><body>layout changed</body></html>").unwrap();
    assert!(reason.contains("found 0 items"), "{reason}");
}
