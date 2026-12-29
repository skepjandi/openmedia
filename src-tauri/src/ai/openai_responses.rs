//! ChatGPT plan answers through the Responses API. The plan's access token is accepted here only
//! as a streamed answer, so the answer is read from the server-sent events and the completed
//! response is what gets parsed.

use std::str;

use reqwest::Client;
use serde_json::{Value, json};
use zeroize::Zeroizing;

use super::{
    ProviderConfig,
    prompt::Prompt,
    provider::{
        ApiRequest, MAX_TOOL_CALLS, MSG_NETWORK, MSG_REFUSED, MSG_STRUCTURE, MSG_UNREADABLE,
        ModelReply, ToolCall, ToolDefinition, Turn, bounded_text, failure, model_of, status_error,
        text_args,
    },
};
use crate::error::{Error, Result};

const MAX_STREAM_BYTES: usize = 4 * 1024 * 1024;

const MSG_SHARED: &str = "This ChatGPT plan is already in use in another session. Try again later.";

pub(super) async fn complete(
    client: &Client,
    base: &str,
    config: &ProviderConfig,
    key: &str,
    prompt: &Prompt,
    schema: &Value,
) -> Result<String> {
    let text = json!({
        "format": {
            "type": "json_schema",
            "name": "openmedia_patch",
            "strict": true,
            "schema": schema,
        },
    });
    let input = vec![json!({ "role": "user", "content": prompt.user })];
    let request = build_request(base, config, key, &prompt.system, input, Some(text), None)?;
    let response = stream(client, &request).await?;
    let answer = answer(&response)?;
    if !answer.calls.is_empty() {
        return Err(failure(MSG_STRUCTURE));
    }
    Ok(answer.text)
}

pub(super) async fn complete_with_tools(
    client: &Client,
    base: &str,
    config: &ProviderConfig,
    key: &str,
    system: &str,
    tools: &[ToolDefinition],
    turns: &[Turn],
) -> Result<ModelReply> {
    let tool_defs = tools
        .iter()
        .map(|tool| {
            json!({
                "type": "function",
                "name": tool.name,
                "description": tool.description,
                "parameters": tool.input_schema,
            })
        })
        .collect::<Vec<_>>();
    let request = build_request(
        base,
        config,
        key,
        system,
        input_items(turns),
        None,
        Some(tool_defs),
    )?;
    let response = stream(client, &request).await?;
    let answer = answer(&response)?;
    if answer.calls.is_empty() {
        Ok(ModelReply::Text(answer.text))
    } else {
        Ok(ModelReply::ToolCalls(answer.calls))
    }
}

fn build_request(
    base: &str,
    config: &ProviderConfig,
    key: &str,
    instructions: &str,
    input: Vec<Value>,
    text: Option<Value>,
    tools: Option<Vec<Value>>,
) -> Result<ApiRequest> {
    let mut body = json!({
        "model": model_of(config)?,
        "instructions": instructions,
        "input": input,
        "store": false,
        "stream": true,
    });
    if let Some(text) = text {
        body["text"] = text;
    }
    if let Some(tools) = tools {
        body["tools"] = Value::Array(tools);
    }
    Ok(ApiRequest {
        url: format!("{base}/responses"),
        headers: vec![("authorization", Zeroizing::new(format!("Bearer {key}")))],
        body,
    })
}

/// The conversation as Responses input items: the user's and the model's words, the tool calls
/// the model made, and the answer to each.
fn input_items(turns: &[Turn]) -> Vec<Value> {
    let mut items: Vec<Value> = Vec::new();
    for turn in turns {
        match turn {
            Turn::User { text } => items.push(json!({ "role": "user", "content": text })),
            Turn::Assistant { text, tool_calls } => {
                if let Some(text) = text.as_deref().filter(|text| !text.trim().is_empty()) {
                    items.push(json!({ "role": "assistant", "content": text }));
                }
                for call in tool_calls {
                    items.push(json!({
                        "type": "function_call",
                        "call_id": call.id,
                        "name": call.name,
                        "arguments": serde_json::to_string(&call.arguments)
                            .unwrap_or_else(|_| "{}".to_owned()),
                    }));
                }
            }
            Turn::ToolResult(result) => items.push(json!({
                "type": "function_call_output",
                "call_id": result.call_id,
                "output": bounded_text(&result.content),
            })),
        }
    }
    items
}

/// Sends the request and returns the completed response from the event stream. A non-2xx status
/// is mapped without ever showing the body.
async fn stream(client: &Client, request: &ApiRequest) -> Result<Value> {
    let mut builder = client.post(&request.url).json(&request.body);
    for (name, value) in &request.headers {
        builder = builder.header(*name, value.as_str());
    }
    let mut response = builder.send().await.map_err(|_| failure(MSG_NETWORK))?;
    let status = response.status().as_u16();
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| failure(MSG_NETWORK))? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX_STREAM_BYTES {
            return Err(failure(MSG_UNREADABLE));
        }
    }
    if !(200..300).contains(&status) {
        let code = serde_json::from_slice::<Value>(&bytes)
            .ok()
            .and_then(|body| {
                body.get("error")
                    .and_then(|error| error.get("code"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            });
        return Err(match code {
            Some(code) if is_shared(&code) => Error::Connection(MSG_SHARED.to_owned()),
            _ => status_error(status),
        });
    }
    completed_response(&bytes)
}

fn is_shared(code: &str) -> bool {
    code.starts_with("subscription_sharing")
}

/// The `response` of the `response.completed` event. A failed or errored stream never yields one.
fn completed_response(bytes: &[u8]) -> Result<Value> {
    let text = str::from_utf8(bytes).map_err(|_| failure(MSG_UNREADABLE))?;
    for line in text.lines() {
        let Some(data) = line.strip_prefix("data:").map(str::trim) else {
            continue;
        };
        let Ok(event) = serde_json::from_str::<Value>(data) else {
            continue;
        };
        match event.get("type").and_then(Value::as_str) {
            Some("response.completed") => {
                return event
                    .get("response")
                    .cloned()
                    .ok_or_else(|| failure(MSG_STRUCTURE));
            }
            Some("response.incomplete") => return Err(failure(MSG_STRUCTURE)),
            Some("response.failed") | Some("error") => {
                let code = event
                    .get("error")
                    .or_else(|| event.get("response").and_then(|r| r.get("error")))
                    .and_then(|error| error.get("code"))
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                return Err(if is_shared(code) {
                    Error::Connection(MSG_SHARED.to_owned())
                } else {
                    failure(MSG_UNREADABLE)
                });
            }
            _ => {}
        }
    }
    Err(failure(MSG_UNREADABLE))
}

struct Answer {
    text: String,
    calls: Vec<ToolCall>,
}

/// The model's words and tool calls from a completed response's `output` items.
fn answer(response: &Value) -> Result<Answer> {
    let items = response
        .get("output")
        .and_then(Value::as_array)
        .ok_or_else(|| failure(MSG_STRUCTURE))?;
    let mut text = String::new();
    let mut calls: Vec<ToolCall> = Vec::new();
    for item in items {
        match item.get("type").and_then(Value::as_str) {
            Some("message") => {
                let parts = item
                    .get("content")
                    .and_then(Value::as_array)
                    .ok_or_else(|| failure(MSG_STRUCTURE))?;
                for part in parts {
                    match part.get("type").and_then(Value::as_str) {
                        Some("output_text") => {
                            text.push_str(part.get("text").and_then(Value::as_str).unwrap_or(""));
                        }
                        Some("refusal") => return Err(failure(MSG_REFUSED)),
                        _ => {}
                    }
                }
            }
            Some("function_call") => {
                if calls.len() >= MAX_TOOL_CALLS {
                    return Err(failure(MSG_STRUCTURE));
                }
                let id = item
                    .get("call_id")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let name = item.get("name").and_then(Value::as_str).unwrap_or_default();
                if id.is_empty() || name.is_empty() {
                    return Err(failure(MSG_STRUCTURE));
                }
                calls.push(ToolCall {
                    id: id.to_owned(),
                    name: name.to_owned(),
                    arguments: text_args(item.get("arguments"))?,
                });
            }
            _ => {}
        }
    }
    if text.trim().is_empty() && calls.is_empty() {
        return Err(failure(MSG_STRUCTURE));
    }
    Ok(Answer { text, calls })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{
        ProviderKind,
        provider::test_server::{config, prompt, serve},
    };

    fn sse(events: &[Value]) -> String {
        events
            .iter()
            .map(|event| {
                format!(
                    "event: {}\ndata: {}\n\n",
                    event["type"].as_str().unwrap_or(""),
                    event
                )
            })
            .collect()
    }

    fn completed(output: Value) -> Value {
        json!({ "type": "response.completed", "response": { "output": output } })
    }

    #[tokio::test]
    async fn complete_reads_text_from_completed_response() {
        let body = sse(&[completed(json!([{
            "type": "message",
            "content": [{ "type": "output_text", "text": "{\"ok\":true}" }],
        }]))]);
        let server = serve(vec![(200, body)]);
        let cfg = config(ProviderKind::ChatGptPlan, &server.base, Some("gpt-5"));
        let text = complete(
            &Client::new(),
            &server.base,
            &cfg,
            "tok",
            &prompt(),
            &json!({}),
        )
        .await
        .unwrap();
        assert_eq!(text, "{\"ok\":true}");
        let seen = server.seen.lock().unwrap();
        let sent: Value = serde_json::from_str(&seen[0].body).unwrap();
        assert_eq!(sent["store"], json!(false));
        assert_eq!(sent["stream"], json!(true));
    }

    #[tokio::test]
    async fn shared_plan_error_gets_fixed_message() {
        let body = json!({ "error": { "code": "subscription_sharing_limit", "message": "x" } })
            .to_string();
        let server = serve(vec![(429, body)]);
        let cfg = config(ProviderKind::ChatGptPlan, &server.base, Some("gpt-5"));
        let err = complete(
            &Client::new(),
            &server.base,
            &cfg,
            "tok",
            &prompt(),
            &json!({}),
        )
        .await
        .unwrap_err();
        assert!(err.to_string().contains("already in use"));
    }

    #[tokio::test]
    async fn stream_without_completed_event_is_unreadable() {
        let body = sse(&[json!({ "type": "response.output_text.delta", "delta": "hi" })]);
        let server = serve(vec![(200, body)]);
        let cfg = config(ProviderKind::ChatGptPlan, &server.base, Some("gpt-5"));
        let result = complete(
            &Client::new(),
            &server.base,
            &cfg,
            "tok",
            &prompt(),
            &json!({}),
        )
        .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn tool_call_is_returned_with_parsed_arguments() {
        let body = sse(&[completed(json!([{
            "type": "function_call",
            "call_id": "call_1",
            "name": "read_page",
            "arguments": "{\"limit\":3}",
        }]))]);
        let server = serve(vec![(200, body)]);
        let cfg = config(ProviderKind::ChatGptPlan, &server.base, Some("gpt-5"));
        let reply = complete_with_tools(
            &Client::new(),
            &server.base,
            &cfg,
            "tok",
            "system",
            &[],
            &[Turn::User { text: "hi".into() }],
        )
        .await
        .unwrap();
        assert_eq!(
            reply,
            ModelReply::ToolCalls(vec![ToolCall {
                id: "call_1".into(),
                name: "read_page".into(),
                arguments: json!({ "limit": 3 }),
            }])
        );
    }
}
