use serde_json::{Value as Json, json};

use super::{json_with, minimal_json};
use crate::collectors::schema::Collector;

fn error_of(edit: impl FnOnce(&mut Json)) -> String {
    Collector::parse(&json_with(edit)).unwrap_err().to_string()
}

#[test]
fn the_minimal_collector_is_valid_and_round_trips() {
    let collector = Collector::parse(&minimal_json("local.price-board")).unwrap();
    assert_eq!(collector.record.key, "id");
    assert_eq!(collector.min_interval(), 15);
    let again = Collector::parse(&serde_json::to_string(&collector).unwrap()).unwrap();
    assert_eq!(collector, again);
}

#[test]
fn unknown_fields_are_refused_and_named_by_their_path() {
    let error =
        error_of(|c| c["source"]["steps"][0]["records"]["extract"]["id"]["cssx"] = json!("li"));
    assert!(
        error.contains("source.steps[0].records.extract.id"),
        "{error}"
    );
    assert!(error.contains("unknown field"), "{error}");
    assert!(error_of(|c| c["bogus"] = json!(1)).contains("unknown field"));
}

#[test]
fn ids_follow_the_three_tiers() {
    for id in ["market.official.shop", "market.shop", "local.shop"] {
        assert!(Collector::parse(&minimal_json(id)).is_ok(), "{id}");
    }
    for id in ["shop", "Local.shop", "local.Shop", "market.", "local.a b"] {
        assert!(Collector::parse(&minimal_json(id)).is_err(), "{id}");
    }
}

#[test]
fn hosts_must_be_public_names_and_every_url_must_be_on_one() {
    for host in [
        "127.0.0.1",
        "localhost",
        "printer.local",
        "[::1]",
        "Shop.Example.com",
        "shop",
        "shop.example.com:8080",
    ] {
        let error = error_of(|c| c["source"]["hosts"] = json!([host]));
        assert!(error.contains("source.hosts[0]"), "{host}: {error}");
    }
    let error =
        error_of(|c| c["source"]["steps"][0]["urls"] = json!(["http://shop.example.com/list"]));
    assert!(error.contains("https"), "{error}");
    let error =
        error_of(|c| c["source"]["steps"][0]["urls"] = json!(["https://other.example.com/list"]));
    assert!(error.contains("not listed in source.hosts"), "{error}");
    let error = error_of(|c| {
        c["source"]["steps"][0]["urls"] = json!(["https://user:pw@shop.example.com/list"])
    });
    assert!(error.contains("credentials"), "{error}");
}

#[test]
fn a_record_step_must_extract_the_key_and_only_declared_fields() {
    let error = error_of(|c| {
        c["source"]["steps"][0]["records"]["extract"]
            .as_object_mut()
            .unwrap()
            .remove("id");
    });
    assert!(error.contains("key field `id`"), "{error}");
    let error =
        error_of(|c| c["source"]["steps"][0]["records"]["extract"]["ghost"] = json!({"css": "p"}));
    assert!(error.contains("not declared in record.fields"), "{error}");
}

#[test]
fn an_extract_has_exactly_one_locator() {
    let error = error_of(|c| {
        c["source"]["steps"][0]["records"]["extract"]["name"] = json!({"css": "h2", "const": "x"})
    });
    assert!(error.contains("exactly one"), "{error}");
    let error = error_of(|c| {
        c["source"]["steps"][0]["records"]["extract"]["name"] = json!({"path": "a.b"})
    });
    assert!(error.contains("not `path`"), "{error}");
    let error =
        error_of(|c| c["source"]["steps"][0]["records"]["extract"]["name"] = json!({"css": "li["}));
    assert!(error.contains("CSS selector"), "{error}");
}

#[test]
fn the_interval_floor_depends_on_how_much_the_collector_requests() {
    let error = error_of(|c| c["schedule"]["everyMinutes"] = json!(10));
    assert!(error.contains("between 15"), "{error}");
    let error = error_of(|c| {
        c["source"]["maxRequests"] = json!(50);
        c["schedule"]["everyMinutes"] = json!(30);
    });
    assert!(error.contains("between 60"), "{error}");
    assert!(
        error_of(|c| c["schedule"]["everyMinutes"] = json!(50_000))
            .contains("schedule.everyMinutes")
    );
}

#[test]
fn steps_chain_only_through_earlier_steps_that_produce_links() {
    let error = error_of(|c| {
        c["source"]["steps"][0]["from"] = json!("nothing");
        c["source"]["steps"][0]
            .as_object_mut()
            .unwrap()
            .remove("urls");
    });
    assert!(
        error.contains("`seed` or the id of an earlier step"),
        "{error}"
    );
    let error = error_of(|c| {
        let mut second = c["source"]["steps"][0].clone();
        second["id"] = json!("more");
        second["from"] = json!("items");
        second.as_object_mut().unwrap().remove("urls");
        c["source"]["steps"].as_array_mut().unwrap().push(second);
    });
    assert!(error.contains("has no `links`"), "{error}");
}

#[test]
fn fields_have_limits_on_tracking_and_formats() {
    let error = error_of(|c| c["record"]["fields"][1]["format"] = json!("money"));
    assert!(
        error.contains("only number fields have a format"),
        "{error}"
    );
    let error = error_of(|c| {
        c["record"]["fields"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": "link", "type": "url", "track": true}));
    });
    assert!(error.contains("cannot be tracked"), "{error}");
    let error = error_of(|c| c["record"]["key"] = json!("missing"));
    assert!(error.contains("missing"), "{error}");
    let error = error_of(|c| {
        c["record"]["fields"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": "Bad Name", "type": "text"}))
    });
    assert!(error.contains("record.fields[3].name"), "{error}");
}

#[test]
fn metrics_need_real_fields_of_the_right_type() {
    let error = error_of(|c| {
        c["metrics"] = json!([{"id": "m", "label": "M", "agg": "avg", "field": "name"}])
    });
    assert!(error.contains("not allowed here"), "{error}");
    let error = error_of(|c| c["metrics"] = json!([{"id": "m", "label": "M", "agg": "avg"}]));
    assert!(error.contains("needs a field"), "{error}");
    let error = error_of(
        |c| c["metrics"] = json!([{"id": "m", "label": "M", "agg": "count", "where": [{"field": "price", "op": "contains", "value": "x"}]}]),
    );
    assert!(error.contains("text field"), "{error}");
    let error = error_of(|c| {
        c["metrics"] = json!([{"id": "m", "label": "M", "agg": "count", "groupLimit": 3}])
    });
    assert!(error.contains("needs groupBy"), "{error}");
}

#[test]
fn panels_accept_only_the_fields_of_their_type_and_real_references() {
    let error = error_of(|c| c["dashboard"]["pages"][0]["panels"][0]["limit"] = json!(5));
    assert!(error.contains("not valid for a stat panel"), "{error}");
    let error = error_of(|c| c["dashboard"]["pages"][0]["panels"][0]["metric"] = json!("nope"));
    assert!(error.contains("not a metric"), "{error}");
    let error = error_of(|c| {
        c["dashboard"]["pages"][0]["panels"][0] = json!({"id": "t", "type": "table", "title": "T", "columns": [{"kind": "trend", "field": "name"}]});
    });
    assert!(
        error.contains("not allowed here") || error.contains("track"),
        "{error}"
    );
    let error = error_of(|c| {
        c["dashboard"]["pages"][0]["panels"][0] =
            json!({"id": "t", "type": "ranking", "title": "T", "field": "price"});
    });
    assert!(error.contains("rank"), "{error}");
    let error = error_of(|c| {
        let panel = c["dashboard"]["pages"][0]["panels"][0].clone();
        c["dashboard"]["pages"][0]["panels"]
            .as_array_mut()
            .unwrap()
            .push(panel);
    });
    assert!(error.contains("unique"), "{error}");
}

#[test]
fn every_panel_type_validates_when_well_formed() {
    let panels = json!([
        {"id": "a", "type": "stat", "title": "A", "agg": "avg", "field": "price"},
        {"id": "b", "type": "chart", "title": "B", "kind": "area", "metrics": ["items"], "range": "7d"},
        {"id": "c", "type": "bars", "title": "C", "groupBy": "name", "agg": "avg", "field": "price", "limit": 5, "order": "label", "dir": "asc"},
        {"id": "d", "type": "histogram", "title": "D", "field": "price", "bins": 8},
        {"id": "e", "type": "table", "title": "E", "columns": ["name", {"kind": "trend", "field": "price"}, {"kind": "lastSeen"}], "sort": {"field": "price", "dir": "desc"}, "facets": ["name"]},
        {"id": "f", "type": "ranking", "title": "F", "field": "price", "rank": "atLow", "window": "30d"},
        {"id": "g", "type": "events", "title": "G", "kinds": ["new", "changed"], "field": "price", "direction": "down"},
        {"id": "h", "type": "runs", "title": "H"},
        {"id": "i", "type": "info", "title": "I"},
        {"id": "j", "type": "text", "title": "J", "body": "Hello"}
    ]);
    assert!(
        Collector::parse(&json_with(|c| c["dashboard"]["pages"][0]["panels"] = panels)).is_ok()
    );
}

#[test]
fn widgets_are_checked_against_their_template() {
    let ok = |widget: Json| Collector::parse(&json_with(|c| c["widgets"] = json!([widget])));
    assert!(ok(json!({"id": "w", "name": "W", "template": "stat", "metric": "items"})).is_ok());
    assert!(
        ok(json!({"id": "w", "name": "W", "template": "spark", "metric": "items", "range": "30d"}))
            .is_ok()
    );
    assert!(ok(json!({"id": "w", "name": "W", "template": "metrics", "tiles": [{"metric": "items"}, {"metric": "_new"}]})).is_ok());
    assert!(ok(json!({"id": "w", "name": "W", "template": "list", "source": {"ranking": {"field": "price", "rank": "dropPct"}}})).is_ok());
    assert!(
        ok(json!({"id": "w", "name": "W", "template": "watchlist", "field": "price", "limit": 4}))
            .is_ok()
    );
    assert!(
        ok(json!({"id": "w", "name": "W", "template": "metrics", "tiles": [{"metric": "items"}]}))
            .is_err()
    );
    assert!(
        ok(json!({"id": "w", "name": "W", "template": "stat", "metric": "items", "limit": 3}))
            .is_err()
    );
    assert!(ok(json!({"id": "w", "name": "W", "template": "list", "source": {}})).is_err());
    assert!(ok(json!({"id": "w", "name": "W", "template": "watchlist", "field": "name"})).is_err());
}

#[test]
fn a_widget_theme_is_a_closed_choice_not_a_style_sheet() {
    let ok = |theme: Json| {
        Collector::parse(&json_with(|c| {
            c["widgets"] = json!([{"id": "w", "name": "W", "template": "stat", "metric": "items", "theme": theme}]);
        }))
    };
    assert!(ok(json!({})).is_ok(), "every part has a default");
    assert!(
        ok(json!({"accent": "teal", "density": "compact", "background": "transparent"})).is_ok()
    );
    assert!(ok(json!({"accent": "auto"})).is_ok());
    assert!(
        ok(json!({"accent": "#ff00ff"})).is_err(),
        "no free-form colours"
    );
    assert!(
        ok(json!({"accent": "magenta"})).is_err(),
        "an unknown accent"
    );
    assert!(ok(json!({"density": "huge"})).is_err());
    assert!(ok(json!({"background": "image"})).is_err());
    assert!(ok(json!({"font": "serif"})).is_err(), "no fonts or layout");
    assert!(ok(json!({"cornerRadius": 4})).is_err());
}

#[test]
fn progress_and_status_widgets_are_checked_against_their_template() {
    let ok = |widget: Json| Collector::parse(&json_with(|c| c["widgets"] = json!([widget])));
    let progress = |extra: Json| {
        let mut widget = json!({"id": "w", "name": "W", "template": "progress", "metric": "items", "target": 10});
        for (key, value) in extra.as_object().unwrap() {
            widget[key] = value.clone();
        }
        ok(widget)
    };
    assert!(progress(json!({})).is_ok());
    assert!(progress(json!({"style": "ring"})).is_ok());
    assert!(
        progress(json!({"target": 0})).is_err(),
        "a zero target never fills"
    );
    assert!(progress(json!({"target": -3})).is_err());
    assert!(progress(json!({"target": 1e13})).is_err());
    assert!(progress(json!({"metric": "nope"})).is_err());
    assert!(progress(json!({"limit": 3})).is_err());
    assert!(
        ok(json!({"id": "w", "name": "W", "template": "progress", "metric": "items"})).is_err(),
        "a progress widget needs a target"
    );
    assert!(
        ok(json!({"id": "w", "name": "W", "template": "stat", "metric": "items", "target": 5}))
            .is_err(),
        "target belongs to progress only"
    );
    let status = |levels: Json| {
        ok(
            json!({"id": "w", "name": "W", "template": "status", "metric": "items", "levels": levels}),
        )
    };
    let level = |at: f64, label: &str| json!({"at": at, "label": label, "tone": "good"});
    assert!(status(json!([level(0.0, "Low"), level(5.0, "Fine")])).is_ok());
    assert!(status(json!([])).is_err());
    assert!(
        status(json!([
            level(0.0, "a"),
            level(1.0, "b"),
            level(2.0, "c"),
            level(3.0, "d"),
            level(4.0, "e")
        ]))
        .is_err()
    );
    assert!(
        status(json!([level(5.0, "High"), level(1.0, "Low")])).is_err(),
        "levels ascend"
    );
    assert!(status(json!([level(1.0, "A"), level(1.0, "B")])).is_err());
    assert!(status(json!([level(0.0, "")])).is_err());
    assert!(status(json!([level(0.0, "A label that is far too long to fit")])).is_err());
    assert!(
        ok(json!({"id": "w", "name": "W", "template": "stat", "metric": "items", "levels": [level(0.0, "x")]}))
            .is_err(),
        "levels belong to status only"
    );
}

#[test]
fn sharing_needs_a_community_id_summary_and_homepage() {
    let ok = Collector::parse(&minimal_json("market.price-board")).unwrap();
    assert!(ok.validate_for_share().is_ok());
    assert!(
        Collector::parse(&minimal_json("local.price-board"))
            .unwrap()
            .validate_for_share()
            .is_err()
    );
    assert!(
        Collector::parse(&minimal_json("market.official.price-board"))
            .unwrap()
            .validate_for_share()
            .is_err()
    );
    let mut no_summary = ok.clone();
    no_summary.meta.summary = None;
    assert!(no_summary.validate_for_share().is_err());
}
