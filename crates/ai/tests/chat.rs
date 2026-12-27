//! Talks to a stand-in for the Claude API. Nothing leaves the computer.

use anthropic::Client;
use anthropic::transport::mock::{InstantSleep, MockHttpClient};
use polyonga_ai::chat::{Chat, ChatEvent};
use polyonga_ai::{SharedSession, Toolbox};
use serde_json::{Value, json};
use std::time::Duration;

fn start(mock: &MockHttpClient) -> (Chat, SharedSession) {
    let client = Client::builder().api_key("test-key").max_retries(0).http_client(mock.clone());
    let client = client.async_sleep(InstantSleep::new()).build().unwrap();
    let session = SharedSession::default();
    let toolbox = Toolbox::new(session.clone(), || Err("no graphics in this test".into()));
    (Chat::with_client(client, toolbox, || {}).unwrap(), session)
}

/// One streamed answer with a single block.
fn answer(mock: &MockHttpClient, block: Value, deltas: &[Value], stop_reason: &str) {
    let message = json!({
        "id": "msg_1", "type": "message", "role": "assistant", "model": "claude-opus-5-6", "content": [],
        "stop_reason": null, "stop_sequence": null, "usage": { "input_tokens": 1, "output_tokens": 1 },
    });
    let mut events = vec![("message_start", json!({ "type": "message_start", "message": message }))];
    events.push(("content_block_start", json!({ "type": "content_block_start", "index": 0, "content_block": block })));
    for delta in deltas {
        events.push(("content_block_delta", json!({ "type": "content_block_delta", "index": 0, "delta": delta })));
    }
    events.push(("content_block_stop", json!({ "type": "content_block_stop", "index": 0 })));
    let delta = json!({ "stop_reason": stop_reason, "stop_sequence": null });
    events.push(("message_delta", json!({ "type": "message_delta", "delta": delta, "usage": { "output_tokens": 5 } })));
    events.push(("message_stop", json!({ "type": "message_stop" })));
    mock.push_events(events);
}

fn text(mock: &MockHttpClient, text: &str, stop_reason: &str) {
    answer(mock, json!({ "type": "text", "text": "" }), &[json!({ "type": "text_delta", "text": text })], stop_reason);
}

fn until_finished(chat: &Chat) -> Vec<ChatEvent> {
    let mut events = Vec::new();
    loop {
        let event = chat.events.recv_timeout(Duration::from_secs(20)).expect("the chat answers");
        let is_last = matches!(event, ChatEvent::Done | ChatEvent::Failed(_));
        events.push(event);
        if is_last {
            return events;
        }
    }
}

fn body(mock: &MockHttpClient) -> String {
    format!("{:?}", mock.last_request())
}

#[test]
fn builds_with_tools() {
    let mock = MockHttpClient::new();
    let arguments = r#"{"objects":[{"name":"tower","shape":{"type":"cylinder"}}]}"#;
    let (first, second) = arguments.split_at(20);
    let deltas = [first, second].map(|part| json!({ "type": "input_json_delta", "partial_json": part }));
    let block = json!({ "type": "tool_use", "id": "toolu_1", "name": "add_objects", "input": {} });
    answer(&mock, block, &deltas, "tool_use");
    text(&mock, "Kule hazır.", "end_turn");

    let (chat, session) = start(&mock);
    chat.send("Bir kule yap").unwrap();
    let events = until_finished(&chat);
    let expected = [ChatEvent::Tool("add_objects".into()), ChatEvent::Text("Kule hazır.".into()), ChatEvent::Done];
    assert_eq!(events, expected);
    assert_eq!(session.lock().doc().objects()[0].name, "tower");
    assert_eq!(mock.requests().len(), 2);
    assert_eq!(mock.remaining(), 0);
}

#[test]
fn never_offers_file_tools() {
    let mock = MockHttpClient::new();
    text(&mock, "Hi", "end_turn");
    let (chat, _) = start(&mock);
    chat.send("Hello").unwrap();
    until_finished(&chat);
    let request = body(&mock);
    assert!(!request.contains("save_project") && !request.contains("open_project"));
}

#[test]
fn survives_refusals_and_errors() {
    let mock = MockHttpClient::new();
    text(&mock, "", "refusal");
    mock.push_json(
        400,
        json!({ "type": "error", "error": { "type": "invalid_request_error", "message": "bad" } }).to_string(),
    );
    text(&mock, "Still here", "end_turn");
    let (chat, _) = start(&mock);
    chat.send("one").unwrap();
    assert_eq!(until_finished(&chat), [ChatEvent::Failed("Claude declined this request".into())]);
    chat.send("two").unwrap();
    assert!(matches!(&until_finished(&chat)[..], [ChatEvent::Failed(_)]));
    chat.send("three").unwrap();
    assert_eq!(until_finished(&chat), [ChatEvent::Text("Still here".into()), ChatEvent::Done]);
}

#[test]
fn stops_on_request() {
    let mock = MockHttpClient::new();
    // Never answers, and the timer has to be real for that.
    mock.push_stall();
    let client = Client::builder().api_key("test-key").max_retries(0).http_client(mock.clone()).build().unwrap();
    let toolbox = Toolbox::new(SharedSession::default(), || Err("no graphics in this test".into()));
    let chat = Chat::with_client(client, toolbox, || {}).unwrap();
    chat.send("wait").unwrap();
    std::thread::sleep(Duration::from_millis(100));
    chat.stop();
    assert_eq!(until_finished(&chat), [ChatEvent::Done]);
}
