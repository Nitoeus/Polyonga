//! The two request formats that services other than Claude understand. Answers go back into
//! the history exactly as they came, because some services add fields they want to see again.

use super::SYSTEM;
use crate::tools::{ToolOutput, definitions};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde_json::{Value, json};

const BLIND: &str = "(You cannot see the picture. Check the numbers with get_scene instead.)";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dialect {
    ChatCompletions,
    Responses,
}

#[derive(Debug)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    /// JSON text written by the model, which may be invalid.
    pub arguments: String,
}

#[derive(Debug, Default)]
pub struct Turn {
    pub text: String,
    pub calls: Vec<ToolCall>,
    /// What has to be added to the history.
    pub items: Vec<Value>,
    pub is_cut_off: bool,
    pub is_declined: bool,
}

/// Leaves out what some services do not accept in a schema, and names every type.
fn simplify(schema: &mut Value) {
    match schema {
        Value::Object(map) => {
            map.remove("additionalProperties");
            if let Some(Value::Array(types)) = map.get("type") {
                let main = types.iter().find(|t| *t != "null").cloned();
                map.insert("type".into(), main.unwrap_or_else(|| json!("string")));
            }
            if matches!(map.get("enum"), Some(Value::Array(_))) && !map.contains_key("type") {
                map.insert("type".into(), json!("string"));
            }
            map.values_mut().for_each(simplify);
        }
        Value::Array(items) => items.iter_mut().for_each(simplify),
        _ => {}
    }
}

fn string(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// Joins the texts of a list of content blocks.
fn joined(blocks: &Value) -> String {
    let texts = blocks.as_array().into_iter().flatten().filter_map(|b| b["text"].as_str());
    texts.collect()
}

fn picture(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", BASE64_STANDARD.encode(png))
}

impl Dialect {
    pub fn path(self) -> &'static str {
        match self {
            Self::ChatCompletions => "chat/completions",
            Self::Responses => "responses",
        }
    }

    pub fn tools(self) -> Value {
        let tools = definitions().into_iter().filter(|d| !d.uses_files).map(|def| {
            let (description, mut input) = def.announced();
            simplify(&mut input);
            let mut tool = json!({ "name": def.name, "description": description, "parameters": input });
            match self {
                Self::ChatCompletions => json!({ "type": "function", "function": tool }),
                Self::Responses => {
                    tool["type"] = json!("function");
                    tool["strict"] = json!(false);
                    tool
                }
            }
        });
        tools.collect()
    }

    pub fn body(self, model: &str, history: &[Value], tools: &Value) -> Value {
        match self {
            Self::ChatCompletions => {
                let mut messages = vec![json!({ "role": "system", "content": SYSTEM })];
                messages.extend_from_slice(history);
                json!({ "model": model, "messages": messages, "tools": tools })
            }
            // Nothing is stored at the service, so the reasoning has to travel along.
            Self::Responses => json!({
                "model": model, "instructions": SYSTEM, "input": history, "tools": tools,
                "store": false, "include": ["reasoning.encrypted_content"],
            }),
        }
    }

    pub fn read(self, reply: Value) -> Option<Turn> {
        match self {
            Self::ChatCompletions => read_completion(reply),
            Self::Responses => read_response(reply),
        }
    }

    /// History entries with the results of all calls of one turn.
    pub fn results(self, results: Vec<(ToolCall, Result<ToolOutput, String>)>, sees_pictures: bool) -> Vec<Value> {
        let mut items = Vec::new();
        let mut pictures = Vec::new();
        for (call, result) in results {
            let (mut text, png) = match result {
                Ok(out) => (out.text, out.png),
                Err(e) => (format!("Error: {e}"), None),
            };
            if png.is_some() && !sees_pictures {
                text = format!("{text}\n{BLIND}");
            }
            let png = png.filter(|_| sees_pictures);
            items.push(match (self, png) {
                (Self::ChatCompletions, png) => {
                    if let Some(png) = png {
                        pictures.push(json!({ "type": "image_url", "image_url": { "url": picture(&png) } }));
                    }
                    json!({ "role": "tool", "tool_call_id": call.id, "content": text })
                }
                (Self::Responses, Some(png)) => json!({
                    "type": "function_call_output", "call_id": call.id,
                    "output": [
                        { "type": "input_text", "text": text },
                        { "type": "input_image", "image_url": picture(&png) },
                    ],
                }),
                (Self::Responses, None) => {
                    json!({ "type": "function_call_output", "call_id": call.id, "output": text })
                }
            });
        }
        // This format has no pictures in results, so they follow as a message.
        if !pictures.is_empty() {
            pictures.insert(0, json!({ "type": "text", "text": "The preview:" }));
            items.push(json!({ "role": "user", "content": pictures }));
        }
        items
    }

    /// Removes all pictures for a model that cannot see. Returns false if there were none.
    pub fn remove_pictures(self, history: &mut Vec<Value>) -> bool {
        match self {
            Self::ChatCompletions => {
                let before = history.len();
                history.retain(|m| !(m["role"] == "user" && m["content"].is_array()));
                history.len() < before
            }
            Self::Responses => {
                let mut found = false;
                for item in history.iter_mut().filter(|i| i["output"].is_array()) {
                    item["output"] = json!(format!("{}\n{BLIND}", joined(&item["output"])));
                    found = true;
                }
                found
            }
        }
    }
}

fn read_completion(mut reply: Value) -> Option<Turn> {
    let choice = reply.get_mut("choices")?.get_mut(0)?;
    let reason = string(&choice["finish_reason"]);
    let mut message = choice.get_mut("message")?.take();
    let fields = message.as_object_mut()?;
    fields.retain(|_, value| !value.is_null());
    fields.insert("role".into(), json!("assistant"));
    let mut turn = Turn {
        is_cut_off: reason == "length",
        is_declined: reason == "content_filter" || fields.contains_key("refusal"),
        ..Turn::default()
    };
    for (index, call) in message["tool_calls"].as_array_mut().into_iter().flatten().enumerate() {
        // Some services leave out the id, but the result has to name it.
        if call["id"].as_str().is_none_or(str::is_empty) {
            call["id"] = json!(format!("call_{index}"));
        }
        let arguments = match &call["function"]["arguments"] {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        turn.calls.push(ToolCall { id: string(&call["id"]), name: string(&call["function"]["name"]), arguments });
    }
    let content = &message["content"];
    turn.text = content.as_str().map_or_else(|| joined(content), str::to_owned);
    // Reading a missing field of a mutable value adds it as null.
    if let Some(fields) = message.as_object_mut() {
        fields.retain(|_, value| !value.is_null());
    }
    turn.items.push(message);
    Some(turn)
}

fn read_response(mut reply: Value) -> Option<Turn> {
    let is_cut_off = reply["incomplete_details"]["reason"] == "max_output_tokens";
    let mut is_declined = reply["incomplete_details"]["reason"] == "content_filter";
    let Value::Array(items) = reply.get_mut("output")?.take() else { return None };
    let mut turn = Turn::default();
    for item in &items {
        match item["type"].as_str() {
            Some("message") => {
                turn.text.push_str(&joined(&item["content"]));
                is_declined |= item["content"].as_array().is_some_and(|c| c.iter().any(|b| b["type"] == "refusal"));
            }
            Some("function_call") => turn.calls.push(ToolCall {
                id: string(&item["call_id"]),
                name: string(&item["name"]),
                arguments: string(&item["arguments"]),
            }),
            _ => {}
        }
    }
    Some(Turn { items, is_cut_off, is_declined, ..turn })
}
