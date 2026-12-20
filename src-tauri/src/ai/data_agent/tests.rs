use std::collections::VecDeque;
use std::sync::Mutex;

use serde_json::{Value, json};

use super::*;
use crate::collectors::tests::block_on;
use crate::collectors::{Collectors, Store};

const NOW: i64 = 1_800_000_000;
const COLLECTOR: &str = "market.official.nanotek-lk";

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
        let reply = self
            .replies
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| Error::Connection("the script ended".into()));
        async move { reply }
    }
}

fn call(name: &str, arguments: Value) -> ModelReply {
    ModelReply::ToolCalls(vec![ToolCall {
        id: format!("call-{name}"),
        name: name.to_owned(),
        arguments,
    }])
}

struct Harness {
    collectors: Collectors,
    chats: DataChats,
    steps: Mutex<Vec<Step>>,
}

impl Harness {
    fn new() -> Self {
        Self {
            collectors: Collectors::with(Store::in_memory().unwrap()),
            chats: DataChats::default(),
            steps: Mutex::new(Vec::new()),
        }
    }

    fn ask(&self, brain: &Scripted, pro: bool, message: &str) -> Result<DataReply> {
        let record = |step: Step| self.steps.lock().unwrap().push(step);
        let ctx = Context {
            brain,
            collectors: &self.collectors,
            chats: &self.chats,
            pro,
            now: NOW,
            on_step: &record,
        };
        block_on(send(&ctx, &request(message)))
    }
}

fn request(message: &str) -> DataRequest {
    DataRequest {
        chat_id: "chat-1".into(),
        collector_id: COLLECTOR.into(),
        message: message.into(),
        session_data_ok: false,
    }
}

#[test]
fn data_read_with_the_signed_in_session_needs_the_users_word() {
    let harness = Harness::new();
    let mut asked = request("How is the market?");
    asked.collector_id = "market.official.tecroot-lk".into();
    let brain = Scripted::new(vec![ModelReply::Text("Calm.".into())]);
    let run = |asked: &DataRequest| {
        let record = |_: Step| {};
        let ctx = Context {
            brain: &brain,
            collectors: &harness.collectors,
            chats: &harness.chats,
            pro: true,
            now: NOW,
            on_step: &record,
        };
        block_on(send(&ctx, asked))
    };
    let refused = run(&asked).unwrap_err().to_string();
    assert!(refused.contains("signed-in session"), "{refused}");
    assert!(brain.seen.lock().unwrap().is_empty());
    assert!(preview_payload(&harness.chats, &harness.collectors, true, NOW, &asked).is_err());

    asked.session_data_ok = true;
    assert_eq!(run(&asked).unwrap().text, "Calm.");
    assert!(preview_payload(&harness.chats, &harness.collectors, true, NOW, &asked).is_ok());
}

fn tool_results(turns: &[Turn]) -> Vec<&ToolResult> {
    turns
        .iter()
        .filter_map(|turn| match turn {
            Turn::ToolResult(result) => Some(result),
            _ => None,
        })
        .collect()
}

#[test]
fn a_skill_result_reaches_the_model_and_its_answer_comes_back() {
    let harness = Harness::new();
    let brain = Scripted::new(vec![
        call("describe_collector", json!({})),
        ModelReply::Text("It reads Nanotek prices.".into()),
    ]);
    let reply = harness.ask(&brain, true, "What is this?").unwrap();
    assert_eq!(reply.text, "It reads Nanotek prices.");

    let seen = brain.seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    let results = tool_results(&seen[1]);
    assert_eq!(results.len(), 1);
    assert!(!results[0].is_error);
    assert!(results[0].content.contains("Nanotek"));
    assert!(results[0].content.contains("\"fields\""));

    let steps = harness.steps.lock().unwrap();
    let read: Vec<&Step> = steps.iter().filter(|step| step.kind == "read").collect();
    assert_eq!(read.len(), 2);
    assert_eq!(read[0].status, "running");
    assert_eq!(read[1].status, "done");
    assert!(read[1].detail.as_deref().unwrap().contains("bytes sent"));
    assert!(read.iter().all(|step| step.chat_id == "chat-1"));
}

#[test]
fn a_bad_skill_call_is_returned_to_the_model_not_raised() {
    let harness = Harness::new();
    let brain = Scripted::new(vec![
        call("drop_tables", json!({})),
        call(
            "search_items",
            json!({"where": [{"field": "nope", "op": "eq", "value": 1}]}),
        ),
        ModelReply::Text("I could not look that up.".into()),
    ]);
    let reply = harness.ask(&brain, true, "anything").unwrap();
    assert_eq!(reply.text, "I could not look that up.");
    let seen = brain.seen.lock().unwrap();
    let results = tool_results(&seen[2]);
    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|result| result.is_error));
    assert!(results[0].content.contains("no skill named"));
    let steps = harness.steps.lock().unwrap();
    assert!(
        steps
            .iter()
            .any(|step| step.kind == "read" && step.status == "failed")
    );
}

#[test]
fn earlier_questions_are_carried_into_the_next_turn() {
    let harness = Harness::new();
    let brain = Scripted::new(vec![
        ModelReply::Text("Six items.".into()),
        ModelReply::Text("Two of them.".into()),
    ]);
    harness.ask(&brain, true, "How many items?").unwrap();
    harness.ask(&brain, true, "And in stock?").unwrap();
    let seen = brain.seen.lock().unwrap();
    let Turn::User { text } = &seen[1][0] else {
        panic!("the first turn is the user's");
    };
    assert!(text.contains("How many items?") && text.contains("Six items."));
    assert!(text.contains("And in stock?"));
    harness.chats.reset("chat-1");
    assert!(harness.chats.history("chat-1").is_empty());
}

#[test]
fn only_pro_may_ask_and_a_blank_question_is_refused() {
    let harness = Harness::new();
    let brain = Scripted::new(Vec::new());
    assert!(matches!(
        harness.ask(&brain, false, "How many?"),
        Err(Error::ProRequired)
    ));
    assert!(harness.ask(&brain, true, "   ").is_err());
    assert!(brain.seen.lock().unwrap().is_empty());
}

#[test]
fn an_unknown_collector_is_an_error() {
    let harness = Harness::new();
    let brain = Scripted::new(Vec::new());
    let record = |_: Step| {};
    let ctx = Context {
        brain: &brain,
        collectors: &harness.collectors,
        chats: &harness.chats,
        pro: true,
        now: NOW,
        on_step: &record,
    };
    let mut asked = request("How many?");
    asked.collector_id = "local.missing".into();
    assert!(block_on(send(&ctx, &asked)).is_err());
}

#[test]
fn a_model_that_never_stops_asking_is_ended() {
    let harness = Harness::new();
    let replies = (0..40).map(|_| call("runs", json!({}))).collect();
    let brain = Scripted::new(replies);
    let reply = harness.ask(&brain, true, "loop").unwrap();
    assert!(reply.text.contains("more steps than one question may use"));
    assert_eq!(brain.seen.lock().unwrap().len(), MAX_TOOL_CALLS);
}

#[test]
fn a_big_result_is_cut_before_it_goes_to_the_provider() {
    let big = json!({"items": vec!["é".repeat(500); 200]});
    let text = capped(&big);
    assert!(text.len() < RESULT_CAP + 100);
    assert!(text.ends_with("ask for fewer rows or fields]"));
    assert_eq!(capped(&json!({"a": 1})), "{\"a\":1}");
}

#[test]
fn every_skill_is_offered_to_the_model_and_described() {
    let offered: Vec<String> = tool_definitions()
        .into_iter()
        .map(|tool| tool.name)
        .collect();
    assert_eq!(offered, ask::SKILLS);
    for tool in tool_definitions() {
        assert!(tool.description.len() > 20, "{}", tool.name);
        assert!(tool.input_schema["type"] == "object");
        assert_ne!(step_label(&tool.name), "Using a skill", "{}", tool.name);
    }
}

#[test]
fn the_preview_shows_the_question_and_the_skills_but_no_data() {
    let harness = Harness::new();
    let payload = preview_payload(
        &harness.chats,
        &harness.collectors,
        true,
        NOW,
        &request("What dropped?"),
    )
    .unwrap();
    assert!(payload.contains("What dropped?"));
    assert!(payload.contains("Nanotek"));
    assert!(payload.contains("search_items"));
    assert!(payload.contains("sensitive"));
}
