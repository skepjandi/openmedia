//! The operation vectors every platform's widget state reducer must agree on
//! (`shared/widget-state-vectors.json`): the Rust reducer here, the Swift one in `widget-core` and
//! the Kotlin one in the siteview plugin run the same cases.

use serde_json::Value as Json;

use crate::collectors::local_widgets::{LocalWidget, LocalWidgetAction, WidgetsState};

#[test]
fn the_shared_operation_vectors_hold() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../shared/widget-state-vectors.json"
    ))
    .unwrap();
    let vectors: Json = serde_json::from_str(&text).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert!(cases.len() >= 19);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let widget = LocalWidget::parse(&case["widget"].to_string())
            .unwrap_or_else(|error| panic!("{name}: widget: {error}"));
        let mut state: WidgetsState = serde_json::from_value(case["before"].clone()).unwrap();
        let action: LocalWidgetAction = serde_json::from_value(case["action"].clone()).unwrap();
        let now = case["now"].as_i64().unwrap();
        let result = state.apply(&widget, action, now);
        if case["after"].is_null() {
            assert!(result.is_err(), "{name}: should be refused");
        } else {
            result.unwrap_or_else(|error| panic!("{name}: {error}"));
            let expected: WidgetsState = serde_json::from_value(case["after"].clone()).unwrap();
            assert_eq!(state, expected, "{name}");
        }
    }
}
