//! The chat panel with a stand-in for the Claude API.

mod common;

use anthropic::Client;
use anthropic::transport::mock::MockHttpClient;
use common::*;
use eframe::egui::{Key, Role, vec2};
use egui_kittest::kittest::Queryable;
use polyonga::dialogs::Dialog;
use polyonga::dialogs::ai::{AiDialog, AiTab};
use polyonga::editor::LeftTab;
use polyonga::panels::chat::ChatPanel;
use polyonga_ai::Toolbox;
use polyonga_ai::chat::Chat;
use polyonga_ai::connect::programs;
use polyonga_core::geometry::Shape;
use polyonga_core::{Lang, Object, Session};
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

#[test]
fn chooses_and_adds_an_ai() {
    let mut ui = open();
    ui.state_mut().editor.left_tab = LeftTab::Chat;
    ui.state_mut().editor.settings.ai.provider = "ollama".into();
    ui.run();
    // Without a model there is nobody to ask.
    let field = ui.get_by_role_and_label(Role::MultilineTextInput, "What should I build?");
    field.focus();
    field.type_text("Build a house");
    ui.run();
    ui.key_press(Key::Enter);
    ui.run();
    ui.get_by_label_contains("Choose a model first");
    shot(&mut ui, "ai_not_ready");

    ui.state_mut().editor.dialog = Some(Dialog::Ai(Box::new(AiDialog::with_programs(AiTab::Assistant, Vec::new()))));
    ui.run();
    ui.get_by_label_contains("Runs on this computer");
    ui.state_mut().editor.settings.ai.provider = "gemini".into();
    ui.run();
    ui.get_by_label_contains("generativelanguage.googleapis.com");
    shot(&mut ui, "ai_assistant");

    click(&mut ui, "Add another AI");
    for (label, text) in [("Name", "My server"), ("Address", "http://localhost:1234/v1"), ("Key variable", "sk-1")] {
        let field = ui.get_by_role_and_label(Role::TextInput, label);
        field.focus();
        field.type_text(text);
        ui.run();
    }
    shot(&mut ui, "ai_add");
    click(&mut ui, "Add");
    assert!(ui.state().editor.settings.ai.custom.is_empty(), "a key is not a name");
    let field = ui.get_by_role_and_label(Role::TextInput, "Key variable");
    field.focus();
    for _ in 0..4 {
        ui.key_press(Key::Backspace);
    }
    ui.run();
    click(&mut ui, "Add");
    assert_eq!(ui.state().editor.settings.ai.current().name, "My server");
    click(&mut ui, "Remove this AI");
    assert_eq!(ui.state().editor.settings.ai.current().name, "Claude");
}

#[test]
fn undoes_a_whole_answer() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let shared = ui.state().shared.clone();
    let add = |session: &mut Session, name: &str, x: f32| {
        let mut object = Object::new(name, Some(Shape::all().remove(1)));
        object.transform.position.x = x;
        session.edit(|doc| doc.add(object)).unwrap()
    };
    let own = add(&mut shared.lock(), "Kule", 0.0);
    ui.state_mut().editor.left_tab = LeftTab::Chat;
    let tools = ["get_scene", "add_objects", "render_preview"];
    ui.state_mut().chat.replay("Yanına iki kule ekle", &tools, &mut shared.lock(), |session| {
        add(session, "Kule 2", 2.0);
        add(session, "Kule 3", 4.0);
    });
    ui.run();
    click(&mut ui, "Göster");
    assert_eq!(shared.lock().selection.len(), 2);
    ui.state_mut().editor.connected = vec!["Claude Code"];
    ui.run();
    ui.get_by_label("Claude Code bağlı");
    assert_eq!(ui.get_all_by_label("Seçili: 2").count(), 2, "above the field and in the status bar");
    shot(&mut ui, "answer");

    // Later changes of the user are not lost with it.
    let later = add(&mut shared.lock(), "Kule 4", 6.0);
    ui.run();
    assert!(ui.query_by_label("Göster").is_none());
    shared.lock().undo();
    assert!(shared.lock().doc().get(later).is_none());
    ui.run();
    let undo = ui.get_all_by_label("Geri al").find(|n| n.rect().top() > 60.0).unwrap();
    undo.click();
    ui.run();
    assert_eq!(object_count(&ui), 1);
    assert!(shared.lock().doc().get(own).is_some());
}

#[test]
fn connects_programs() {
    let home = data_dir().join("home");
    for folder in [".claude", ".cursor", ".gemini/config"] {
        std::fs::create_dir_all(home.join(folder)).unwrap();
    }
    std::fs::write(home.join(".cursor/mcp.json"), "{ // mine\n}").unwrap();
    let list = programs(&home, &home.join("roaming"), |_| None);
    let mut ui = start(vec2(1360.0, 840.0), Lang::En, false);
    ui.state_mut().editor.dialog = Some(Dialog::Ai(Box::new(AiDialog::with_programs(AiTab::Programs, list.clone()))));
    ui.run();
    click(&mut ui, "Claude Code: Connect");
    ui.get_by_label("Claude Code: Disconnect");
    assert_eq!(ui.state().editor.connected, ["Claude Code"]);
    assert!(std::fs::read_to_string(home.join(".claude.json")).unwrap().contains("polyonga"));
    shot(&mut ui, "ai_programs");
    drop(ui);
    let mut ui = start(vec2(800.0, 540.0), Lang::Tr, true);
    ui.state_mut().editor.dialog = Some(Dialog::Ai(Box::new(AiDialog::with_programs(AiTab::Programs, list))));
    ui.run();
    shot(&mut ui, "ai_programs_small");
}
