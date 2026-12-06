use serde_json::json;
use url::Url;

use super::{json_with, listing, minimal_json};
use crate::collectors::read::read_page;
use crate::collectors::schema::Collector;
use crate::collectors::value::Value;

fn collector() -> Collector {
    Collector::parse(&minimal_json("local.price-board")).unwrap()
}

fn page_url() -> Url {
    Url::parse("https://shop.example.com/list").unwrap()
}

#[test]
fn html_records_are_read_with_selectors_and_parsed_into_typed_fields() {
    let collector = collector();
    let html = listing(
        &[
            ("a1", "Mouse", "Rs. 1,400"),
            ("a2", "Keyboard", "5,500 LKR"),
        ],
        None,
    );
    let read = read_page(&collector, &collector.source.steps[0], &page_url(), &html).unwrap();
    assert_eq!(read.records.len(), 2);
    assert_eq!(read.skipped, 0);
    let mouse = &read.records[0];
    assert_eq!(mouse.key, "a1");
    assert_eq!(mouse.values["name"], Value::Text("Mouse".into()));
    assert_eq!(mouse.values["price"], Value::Num(1_400.0));
}

#[test]
fn an_element_without_its_key_or_a_required_value_is_skipped_and_counted() {
    let collector = collector();
    let html = r#"<ul>
      <li class="item" data-id="ok"><h2>Fine</h2><span class="price">10</span></li>
      <li class="item" data-id="no-price"><h2>No price</h2></li>
      <li class="item"><h2>No key</h2><span class="price">5</span></li>
    </ul>"#;
    let read = read_page(&collector, &collector.source.steps[0], &page_url(), html).unwrap();
    assert_eq!(read.records.len(), 1);
    assert_eq!(read.skipped, 2);
}

#[test]
fn optional_values_may_be_missing_and_defaults_fill_them() {
    let json = json_with(|c| {
        let extract = &mut c["source"]["steps"][0]["records"]["extract"];
        extract["price"]["optional"] = json!(true);
        extract["name"] = json!({"css": ".missing", "default": "Unnamed"});
    });
    let collector = Collector::parse(&json).unwrap();
    let html = r#"<li class="item" data-id="x"></li>"#;
    let read = read_page(&collector, &collector.source.steps[0], &page_url(), html).unwrap();
    let record = &read.records[0];
    assert_eq!(record.values["name"], Value::Text("Unnamed".into()));
    assert!(!record.values.contains_key("price"));
}

#[test]
fn links_are_resolved_filtered_and_stripped_of_fragments() {
    let json = json_with(|c| {
        c["source"]["maxRequests"] = json!(3);
        let step = &mut c["source"]["steps"][0];
        step["links"] = json!({"css": "a", "attr": "href", "match": "/cat/[a-z]+$", "limit": 10});
        step.as_object_mut().unwrap().remove("records");
        let mut second = step.clone();
        second["id"] = json!("second");
        second["from"] = json!("items");
        second.as_object_mut().unwrap().remove("urls");
        second.as_object_mut().unwrap().remove("links");
        second["records"] = json!({"css": "li.item", "extract": {"id": {"attr": "data-id"}, "name": {"css": "h2"}, "price": {"css": ".price"}}});
        c["source"]["steps"].as_array_mut().unwrap().push(second);
    });
    let collector = Collector::parse(&json).unwrap();
    let html = r##"<a href="/cat/mice#top">1</a><a href="/cat/mice">dup</a><a href="/cat/Bad1">no</a>
        <a href="http://shop.example.com/cat/plain">http</a><a href="https://shop.example.com/cat/keys">2</a>"##;
    let read = read_page(&collector, &collector.source.steps[0], &page_url(), html).unwrap();
    let links: Vec<&str> = read.links.iter().map(Url::as_str).collect();
    assert_eq!(
        links,
        [
            "https://shop.example.com/cat/mice",
            "https://shop.example.com/cat/mice",
            "https://shop.example.com/cat/keys"
        ]
    );
}

#[test]
fn the_next_page_link_and_context_values_come_from_the_page() {
    let json = json_with(|c| {
        let step = &mut c["source"]["steps"][0];
        step["paginate"] = json!({"next": {"css": "a[rel=next]", "attr": "href"}, "maxPages": 5});
        step["context"] = json!({"heading": {"css": "h1"}});
        step["records"]["extract"]["name"] = json!({"context": "heading"});
    });
    let collector = Collector::parse(&json).unwrap();
    let html = r#"<h1> Mice </h1><li class="item" data-id="a"><span class="price">3</span></li><a rel="next" href="?page=2">n</a>"#;
    let read = read_page(&collector, &collector.source.steps[0], &page_url(), html).unwrap();
    assert_eq!(
        read.next.unwrap().as_str(),
        "https://shop.example.com/list?page=2"
    );
    assert_eq!(read.records[0].values["name"], Value::Text("Mice".into()));
}

#[test]
fn json_records_come_from_an_array_path_with_relative_value_paths() {
    let json = json_with(|c| {
        let step = &mut c["source"]["steps"][0];
        step["format"] = json!("json");
        step["records"] = json!({
            "path": "data.items[*]",
            "extract": {"id": {"path": "sku"}, "name": {"path": "title"}, "price": {"path": "pricing.amount"}}
        });
        step["paginate"] = json!({"next": {"path": "meta.next"}, "maxPages": 3});
    });
    let collector = Collector::parse(&json).unwrap();
    let body = r#"{"data":{"items":[
        {"sku": 101, "title": "Mouse", "pricing": {"amount": 1400.5}},
        {"sku": 102, "title": "Keyboard", "pricing": {"amount": "5,500"}},
        {"title": "No sku", "pricing": {"amount": 1}}]},
      "meta": {"next": "/list?cursor=2"}}"#;
    let read = read_page(&collector, &collector.source.steps[0], &page_url(), body).unwrap();
    assert_eq!(read.records.len(), 2);
    assert_eq!(read.skipped, 1);
    assert_eq!(read.records[0].key, "101");
    assert_eq!(read.records[0].values["price"], Value::Num(1_400.5));
    assert_eq!(read.records[1].values["price"], Value::Num(5_500.0));
    assert_eq!(
        read.next.unwrap().as_str(),
        "https://shop.example.com/list?cursor=2"
    );
}

#[test]
fn json_that_is_not_json_is_an_error_not_a_crash() {
    let json = json_with(|c| {
        let step = &mut c["source"]["steps"][0];
        step["format"] = json!("json");
        step["records"] = json!({"path": "[*]", "extract": {"id": {"path": "id"}, "name": {"path": "n"}, "price": {"path": "p"}}});
    });
    let collector = Collector::parse(&json).unwrap();
    let error = read_page(
        &collector,
        &collector.source.steps[0],
        &page_url(),
        "<html>",
    )
    .unwrap_err();
    assert!(error.to_string().contains("not valid JSON"));
}
