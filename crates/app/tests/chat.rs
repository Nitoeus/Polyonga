//! The chat panel with a stand-in for the Claude API.

mod common;

use anthropic::Client;
use anthropic::transport::mock::MockHttpClient;
use common::*;
use eframe::egui::{Key, Role};
use egui_kittest::kittest::Queryable;
use polyonga::editor::LeftTab;
use polyonga::panels::chat::ChatPanel;
use polyonga_ai::Toolbox;
use polyonga_ai::chat::Chat;
use serde_json::json;
use std::time::Duration;

#[test]
fn shows_the_conversation() {
    let mock = MockHttpClient::new();
    let message = json!({
        "id": "msg_1", "type": "message", "role": "assistant", "model": "claude-opus-5-6", "content": [],
        "stop_reason": null, "stop_sequence": null, "usage": { "input_tokens": 1, "output_tokens": 1 },
    });
    let text = json!({ "type": "text_delta", "text": "The house is ready." });
    mock.push_events([
        ("message_start", json!({ "type": "message_start", "message": message })),
        ("content_block_start", json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "text", "text": "" } })),
        ("content_block_delta", json!({ "type": "content_block_delta", "index": 0, "delta": text })),
        ("content_block_stop", json!({ "type": "content_block_stop", "index": 0 })),
        (
            "message_delta",
            json!({ "type": "message_delta", "delta": { "stop_reason": "end_turn", "stop_sequence": null }, "usage": { "output_tokens": 5 } }),
        ),
        ("message_stop", json!({ "type": "message_stop" })),
    ]);
    let client = Client::builder().api_key("test-key").http_client(mock.clone()).build().unwrap();

    let mut ui = open();
    let toolbox = Toolbox::new(ui.state().shared.clone(), || Err("not needed".into()));
    ui.state_mut().chat = ChatPanel::with_chat(Chat::with_client(client, toolbox, || {}).unwrap());
    ui.state_mut().editor.left_tab = LeftTab::Chat;
    ui.run();
    let field = ui.get_by_role_and_label(Role::MultilineTextInput, "What should I build?");
    field.focus();
    field.type_text("Build a house");
    ui.run();
    ui.key_press(Key::Enter);
    // The spinner keeps the interface busy until the answer is there.
    for _ in 0..100 {
        ui.step();
        if ui.query_by_label("The house is ready.").is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    ui.run();
    ui.get_by_label("Build a house");
    ui.get_by_label("The house is ready.");
    shot(&mut ui, "conversation");
}
