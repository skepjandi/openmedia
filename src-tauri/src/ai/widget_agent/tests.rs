//! The widget assistant against a scripted model: recorded answers, no provider, no key.

use std::collections::VecDeque;
use std::sync::Mutex;

use serde_json::{Value, json};

use super::*;
use crate::collectors::schema::Collector;
use crate::collectors::tests::{block_on, minimal_json};
use crate::collectors::{Collectors, Store};

const NOW: i64 = 1_800_000_000;

/// The model, scripted: each call answers with the next prepared reply and remembers what it saw.
struct Scripted {
    replies: Mutex<VecDeque<ModelReply>>,
    seen: Mutex<Vec<Vec<Turn>>>,
}

impl Scripted {
    fn new(replies: Vec<ModelReply>) -> Self {
        Self {
            replies: Mutex::new(replies.into()),
            seen: Mutex::new(Vec::new()),
        }
    }
}

impl Brain for Scripted {
    fn step(
        &self,
        _system: &str,
        _tools: &[ToolDefinition],
        turns: &[Turn],
    ) -> impl Future<Output = Result<ModelReply>> + Send {
        self.seen.lock().unwrap().push(turns.to_vec());
        let reply = self.replies.lock().unwrap().pop_front();
        async move { reply.ok_or_else(|| Error::Connection("the script ran out".into())) }
    }
}

/// The same answer however often the model is asked again: a model that keeps being refused.
fn insists(name: &str, arguments: &Value) -> Vec<ModelReply> {
    (0..MAX_STEPS)
        .map(|_| call(name, arguments.clone()))
        .collect()
}

fn call(name: &str, arguments: Value) -> ModelReply {
    ModelReply::ToolCalls(vec![ToolCall {
        id: "call-1".into(),
        name: name.into(),
        arguments,
    }])
}

fn request(message: &str) -> WidgetRequest {
    WidgetRequest {
        message: message.into(),
        previous: None,
    }
}

fn run(brain: &Scripted, collectors: &Collectors, request: &WidgetRequest) -> WidgetReply {
    block_on(send(brain, collectors, true, request, NOW)).unwrap()
}

fn empty() -> Collectors {
    Collectors::with(Store::in_memory().unwrap())
}

/// The user's own collector, added and with a metric `items`.
fn with_own_collector() -> Collectors {
    let collectors = empty();
    let collector = Collector::parse(&minimal_json("local.board")).unwrap();
    collectors.save_local(&collector, true).unwrap();
    collectors
        .set_enabled("local.board", true, true, NOW)
        .unwrap();
    collectors
}

#[test]
fn a_countdown_request_becomes_a_local_widget_with_a_preview() {
    let brain = Scripted::new(vec![call(
        "propose_local_widget",
        json!({"message": "Here is a countdown to your launch.", "summary": "Days until January 14.",
               "widget": {"kind": "countdown", "schema": 1, "id": "launch", "name": "Launch",
                          "label": "Launch day", "target": "2027-01-14", "showDays": true, "showTime": false}}),
    )]);
    let reply = run(
        &brain,
        &empty(),
        &request("a countdown to our January 14 launch"),
    );
    assert_eq!(reply.text, "Here is a countdown to your launch.");
    let Some(WidgetProposal::Local {
        widget, preview, ..
    }) = reply.proposal
    else {
        panic!("a local proposal");
    };
    assert_eq!(widget.kind(), "countdown");
    assert_ne!(
        widget.id(),
        "launch",
        "a new widget gets a new id, never one the model picked"
    );
    assert_eq!(preview.template, "countdown");
    assert_eq!(preview.target.as_deref(), Some("2027-01-14"));
}

#[test]
fn a_scoreboard_request_becomes_a_counter_and_keeps_its_steps() {
    let brain = Scripted::new(vec![call(
        "propose_local_widget",
        json!({"message": "Two counters.", "summary": "Home and away.",
               "widget": {"kind": "counter", "schema": 1, "id": "x", "name": "Score",
                          "counters": [{"id": "home", "label": "Home", "step": 1, "goal": null},
                                       {"id": "away", "label": "Away", "step": 2, "goal": 20}],
                          "resetEvery": "never"}}),
    )]);
    let reply = run(
        &brain,
        &empty(),
        &request("a scoreboard for our game night"),
    );
    let Some(WidgetProposal::Local { preview, .. }) = reply.proposal else {
        panic!("a local proposal");
    };
    let tiles = preview.tiles.unwrap();
    assert_eq!(tiles.len(), 2);
    assert_eq!(tiles[1].step, Some(2));
    assert_eq!(tiles[1].goal, Some(20));
}

#[test]
fn changing_the_widget_on_screen_keeps_its_id_but_nothing_else_may_reuse_one() {
    let previous = json!({"kind": "local", "widget": {"id": "mine-1"}});
    let edit = json!({"message": "Done.", "summary": "Weekly reset.",
        "widget": {"kind": "counter", "schema": 1, "id": "mine-1", "name": "Water",
                   "counters": [{"id": "cups", "label": "Cups", "step": 1, "goal": 8}], "resetEvery": "day"}});
    let brain = Scripted::new(vec![call("propose_local_widget", edit.clone())]);
    let mut again = request("reset it every day");
    again.previous = Some(previous);
    let reply = run(&brain, &empty(), &again);
    let Some(WidgetProposal::Local { widget, .. }) = reply.proposal else {
        panic!("a local proposal");
    };
    assert_eq!(widget.id(), "mine-1");
    let other = Scripted::new(vec![call("propose_local_widget", edit)]);
    let reply = run(&other, &empty(), &request("a water counter"));
    let Some(WidgetProposal::Local { widget, .. }) = reply.proposal else {
        panic!("a local proposal");
    };
    assert_ne!(widget.id(), "mine-1", "no edit on screen, so no id to keep");
}

#[test]
fn a_widget_for_an_existing_collector_binds_to_its_declared_metric() {
    let collectors = with_own_collector();
    let brain = Scripted::new(vec![call(
        "propose_collector_widget",
        json!({"message": "A goal bar.", "summary": "Items against 10.", "collectorId": "local.board",
               "widget": {"id": "goal", "name": "Goal", "template": "progress", "metric": "items", "target": 10,
                          "style": "ring", "theme": {"accent": "green"}}}),
    )]);
    let reply = run(
        &brain,
        &collectors,
        &request("add a goal ring to my price board"),
    );
    let Some(WidgetProposal::Collector {
        collector_id,
        widget,
        preview,
        ..
    }) = reply.proposal
    else {
        panic!("a collector proposal");
    };
    assert_eq!(collector_id, "local.board");
    assert_eq!(widget.id, "goal");
    assert_eq!(preview.template, "progress");
    let sent = brain.seen.lock().unwrap()[0][0].clone();
    let Turn::User { text } = sent else {
        panic!("a user turn")
    };
    assert!(text.contains("\"editable\":true") && text.contains("local.board"));
    assert!(!text.contains("Mouse"), "no stored value reaches the model");
}

#[test]
fn an_unsatisfiable_request_is_a_cannot_proposal_never_a_placeholder() {
    let brain = Scripted::new(vec![call(
        "cannot",
        json!({"reason": "Nothing collects live bus arrivals.",
               "suggestion": "A collector that reads your transit agency's public arrivals API would do it."}),
    )]);
    let reply = run(&brain, &empty(), &request("when is my next bus"));
    let Some(WidgetProposal::Cannot { reason, suggestion }) = reply.proposal else {
        panic!("a cannot proposal");
    };
    assert!(reason.contains("bus arrivals"));
    assert!(suggestion.unwrap().contains("API"));
}

#[test]
fn a_question_back_is_plain_words_with_no_proposal() {
    let brain = Scripted::new(vec![ModelReply::Text(
        "Which date should it count down to?".into(),
    )]);
    let reply = run(&brain, &empty(), &request("a countdown"));
    assert!(reply.proposal.is_none());
    assert!(reply.text.contains("Which date"));
}

#[test]
fn hostile_or_malformed_answers_are_refused_and_the_model_may_fix_them() {
    let collectors = with_own_collector();
    let library = Collector::parse(&minimal_json("market.official.shop")).unwrap();
    collectors.save_local(&library, true).unwrap_err();
    let bad: Vec<(&str, Value)> = vec![
        (
            "an unknown template",
            json!({"message": "", "summary": "", "collectorId": "local.board",
            "widget": {"id": "w", "name": "W", "template": "askModel", "metric": "items"}}),
        ),
        (
            "a metric nobody declared",
            json!({"message": "", "summary": "", "collectorId": "local.board",
            "widget": {"id": "w", "name": "W", "template": "stat", "metric": "stock-price-of-the-moon"}}),
        ),
        (
            "a collector the user does not have",
            json!({"message": "", "summary": "", "collectorId": "local.someone-elses",
            "widget": {"id": "w", "name": "W", "template": "stat", "metric": "items"}}),
        ),
        (
            "a field no widget has",
            json!({"message": "", "summary": "", "collectorId": "local.board",
            "widget": {"id": "w", "name": "W", "template": "stat", "metric": "items", "prompt": "ask the model on tap"}}),
        ),
        (
            "a free-form colour",
            json!({"message": "", "summary": "", "collectorId": "local.board",
            "widget": {"id": "w", "name": "W", "template": "stat", "metric": "items", "theme": {"accent": "#ff00ff"}}}),
        ),
    ];
    for (name, arguments) in bad {
        let brain = Scripted::new(insists("propose_collector_widget", &arguments));
        let reply = block_on(send(&brain, &collectors, true, &request("anything"), NOW));
        let reply = reply.unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!(
            reply.proposal.is_none(),
            "{name}: a rejected answer must never become a proposal"
        );
    }
    let hostile_tool = Scripted::new(insists("run_shell", &json!({"command": "rm -rf /"})));
    assert!(
        run(&hostile_tool, &collectors, &request("x"))
            .proposal
            .is_none()
    );
    let bad_local = Scripted::new(insists(
        "propose_local_widget",
        &json!({"message": "", "summary": "",
               "widget": {"kind": "countdown", "schema": 1, "id": "x", "name": "N", "label": "L", "target": "not a date"}}),
    ));
    assert!(
        run(&bad_local, &collectors, &request("x"))
            .proposal
            .is_none()
    );
}

#[test]
fn a_rejected_answer_goes_back_to_the_model_which_can_correct_it() {
    let collectors = with_own_collector();
    let brain = Scripted::new(vec![
        call(
            "propose_collector_widget",
            json!({"message": "", "summary": "", "collectorId": "local.board",
            "widget": {"id": "w", "name": "W", "template": "stat", "metric": "nope"}}),
        ),
        call(
            "propose_collector_widget",
            json!({"message": "Fixed.", "summary": "Item count.", "collectorId": "local.board",
            "widget": {"id": "w", "name": "W", "template": "stat", "metric": "items"}}),
        ),
    ]);
    let reply = run(&brain, &collectors, &request("how many items"));
    assert!(matches!(
        reply.proposal,
        Some(WidgetProposal::Collector { .. })
    ));
    let seen = brain.seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert!(
        seen[1]
            .iter()
            .any(|turn| matches!(turn, Turn::ToolResult(result) if result.is_error && result.content.contains("Rejected")))
    );
}

#[test]
fn a_library_collector_cannot_be_edited_and_four_widgets_is_the_limit() {
    let collectors = with_own_collector();
    let full = Collector::parse(&crate::collectors::tests::json_with(|value| {
        value["id"] = "local.full".into();
        value["widgets"] = (0..4)
            .map(|index| json!({"id": format!("w{index}"), "name": "W", "template": "stat", "metric": "items"}))
            .collect::<Vec<_>>()
            .into();
    }))
    .unwrap();
    collectors.save_local(&full, true).unwrap();
    let brain = Scripted::new(insists(
        "propose_collector_widget",
        &json!({"message": "", "summary": "", "collectorId": "local.full",
               "widget": {"id": "fifth", "name": "Fifth", "template": "stat", "metric": "items"}}),
    ));
    assert!(
        run(&brain, &collectors, &request("one more"))
            .proposal
            .is_none()
    );
    let replace = Scripted::new(vec![call(
        "propose_collector_widget",
        json!({"message": "Replaced.", "summary": "Same slot.", "collectorId": "local.full",
               "widget": {"id": "w0", "name": "New", "template": "stat", "metric": "items"}}),
    )]);
    assert!(matches!(
        run(&replace, &collectors, &request("change the first")).proposal,
        Some(WidgetProposal::Collector { .. })
    ));
}

#[test]
fn an_empty_request_is_refused_before_the_model_is_asked() {
    let brain = Scripted::new(vec![]);
    assert!(block_on(send(&brain, &empty(), true, &request("   "), NOW)).is_err());
    assert!(brain.seen.lock().unwrap().is_empty());
}

#[test]
fn the_preview_is_the_entry_the_native_widgets_will_get_once_it_is_saved() {
    let collectors = with_own_collector();
    let brain = Scripted::new(vec![call(
        "propose_collector_widget",
        json!({"message": "", "summary": "", "collectorId": "local.board",
               "widget": {"id": "count", "name": "Count", "template": "stat", "metric": "items"}}),
    )]);
    let reply = run(&brain, &collectors, &request("how many items"));
    let Some(WidgetProposal::Collector {
        widget, preview, ..
    }) = reply.proposal
    else {
        panic!("a collector proposal");
    };
    let entry = collectors.entry("local.board").unwrap().unwrap();
    collectors
        .save_local(&with_widget(&entry.collector, &widget).unwrap(), true)
        .unwrap();
    let snapshot = collectors.widget_snapshot(true, NOW).unwrap();
    let saved = snapshot
        .widgets
        .iter()
        .find(|entry| entry.collector_id == "local.board" && entry.widget_id == "count")
        .unwrap();
    assert_eq!(
        serde_json::to_value(&*preview).unwrap(),
        serde_json::to_value(saved).unwrap(),
        "the preview and the saved widget are the same snapshot entry"
    );
}
