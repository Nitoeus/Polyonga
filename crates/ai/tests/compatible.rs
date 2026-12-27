//! Talks to a stand-in for OpenAI-compatible services on this computer.

use polyonga_ai::chat::{AiSettings, Chat, ChatEvent, Protocol, Provider, list_models};
use polyonga_ai::{SharedSession, Toolbox};
use polyonga_render::headless;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

struct Request {
    path: String,
    key: Option<String>,
    body: Value,
}

/// Gives one answer after the other and reports what was asked.
fn serve(answers: Vec<(u16, Value)>) -> (String, Receiver<Request>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let (sender, requests) = channel();
    std::thread::spawn(move || {
        for (status, answer) in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let path = line.split(' ').nth(1).unwrap().to_owned();
            let (mut length, mut key) = (0, None);
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let Some((name, value)) = line.trim().split_once(": ") else { break };
                match name.to_lowercase().as_str() {
                    "content-length" => length = value.parse().unwrap(),
                    "authorization" => key = Some(value.to_owned()),
                    _ => {}
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            sender.send(Request { path, key, body: serde_json::from_slice(&body).unwrap_or_default() }).unwrap();
            let answer = answer.to_string();
            let head = format!("HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", answer.len());
            stream.write_all((head + &answer).as_bytes()).unwrap();
        }
    });
    (url, requests)
}

fn provider(base_url: String, protocol: Protocol) -> Provider {
    Provider { name: "Test".into(), base_url, protocol, model: "test-model".into(), ..Provider::default() }
}

fn start(provider: Provider) -> (Chat, SharedSession) {
    let session = SharedSession::default();
    // The chat already runs in a runtime, and a second one needs its own thread.
    let render = || tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(headless::renderer());
    let create = move || std::thread::spawn(render).join().unwrap();
    (Chat::start(provider, Toolbox::new(session.clone(), create), || {}).unwrap(), session)
}

fn ask(chat: &Chat, prompt: &str) -> Vec<ChatEvent> {
    chat.send(prompt).unwrap();
    let mut events = Vec::new();
    loop {
        let event = chat.events.recv_timeout(Duration::from_secs(30)).expect("the chat answers");
        let is_last = matches!(event, ChatEvent::Done | ChatEvent::Failed(_));
        events.push(event);
        if is_last {
            return events;
        }
    }
}

fn says(text: &str) -> (u16, Value) {
    let message = json!({ "role": "assistant", "content": text });
    (200, json!({ "choices": [{ "finish_reason": "stop", "message": message }] }))
}

fn calls(name: &str, arguments: &str) -> (u16, Value) {
    let call = json!({
        "id": "call_7", "type": "function", "function": { "name": name, "arguments": arguments },
        "extra_content": { "google": { "thought_signature": "abc" } },
    });
    let message = json!({ "role": "assistant", "content": null, "reasoning_content": "hm", "tool_calls": [call] });
    (200, json!({ "choices": [{ "finish_reason": "tool_calls", "message": message }] }))
}

const TOWER: &str = r#"{"objects":[{"name":"tower","shape":{"type":"cylinder"}}]}"#;

#[test]
fn builds_with_chat_completions() {
    let (url, requests) = serve(vec![calls("add_objects", TOWER), says("Kule hazır."), says("Rica ederim.")]);
    let (chat, session) = start(provider(url, Protocol::ChatCompletions));
    let expected = [ChatEvent::Tool("add_objects".into()), ChatEvent::Text("Kule hazır.".into()), ChatEvent::Done];
    assert_eq!(ask(&chat, "Bir kule yap"), expected);
    assert_eq!(session.lock().doc().objects()[0].name, "tower");
    ask(&chat, "Teşekkürler");

    let first = requests.recv().unwrap();
    assert_eq!((first.path.as_str(), first.key), ("/v1/chat/completions", None));
    let tools = first.body["tools"].to_string();
    assert!(tools.contains("add_objects") && !tools.contains("save_project"));
    assert!(!tools.contains("additionalProperties") && !tools.contains("\"null\""));
    let messages = requests.recv().unwrap().body["messages"].clone();
    // Fields of the service come back unchanged, but empty ones do not.
    assert_eq!(messages[2]["tool_calls"][0]["extra_content"]["google"]["thought_signature"], "abc");
    assert_eq!(messages[2]["reasoning_content"], "hm");
    assert!(messages[2].get("content").is_none());
    assert_eq!((&messages[3]["role"], &messages[3]["tool_call_id"]), (&json!("tool"), &json!("call_7")));
    let messages = requests.recv().unwrap().body["messages"].clone();
    assert_eq!(messages[4]["content"], "Kule hazır.");
    assert_eq!(messages[5]["content"], "Teşekkürler");
}

#[test]
fn builds_with_responses() {
    let call = json!({ "type": "function_call", "call_id": "c1", "name": "render_preview", "arguments": "{}" });
    let reasoning = json!({ "type": "reasoning", "id": "rs_1", "encrypted_content": "xyz", "summary": [] });
    let add = json!({ "type": "function_call", "call_id": "c0", "name": "add_objects", "arguments": TOWER });
    let text =
        json!({ "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "Done." }] });
    let answers = vec![(200, json!({ "output": [reasoning, add, call] })), (200, json!({ "output": [text] }))];
    let (url, requests) = serve(answers);
    let (chat, session) = start(provider(url, Protocol::Responses));
    let events = ask(&chat, "A tower");
    assert_eq!(events[2..], [ChatEvent::Text("Done.".into()), ChatEvent::Done]);
    assert_eq!(session.lock().doc().objects().len(), 1);

    let first = requests.recv().unwrap();
    assert_eq!((first.path.as_str(), &first.body["store"]), ("/v1/responses", &json!(false)));
    assert_eq!(first.body["tools"][0]["type"], "function");
    let input = requests.recv().unwrap().body["input"].clone();
    assert_eq!(input[1]["encrypted_content"], "xyz");
    assert_eq!((&input[4]["type"], &input[4]["call_id"]), (&json!("function_call_output"), &json!("c0")));
    assert!(input[5]["output"][1]["image_url"].as_str().unwrap().starts_with("data:image/png;base64,"));
}

#[test]
fn goes_on_without_pictures() {
    let refusal = (400, json!([{ "error": { "message": "no image support" } }]));
    let answers = vec![calls("add_objects", TOWER), calls("render_preview", "{}"), refusal, says("Fine.")];
    let (url, requests) = serve(answers);
    let (chat, _) = start(provider(url, Protocol::ChatCompletions));
    assert_eq!(ask(&chat, "A tower").last(), Some(&ChatEvent::Done));
    let bodies: Vec<String> = requests.iter().take(4).map(|r| r.body.to_string()).collect();
    assert!(bodies[2].contains("data:image/png"));
    assert!(!bodies[3].contains("data:image/png"));
}

#[test]
fn only_runs_offered_tools() {
    let path = std::env::temp_dir().join("polyonga-must-not-exist.polyonga");
    let arguments = json!({ "path": path }).to_string();
    let broken = calls("add_objects", "{\"objects\":[");
    let (url, requests) = serve(vec![calls("save_project", &arguments), broken, says("Sorry.")]);
    let (chat, _) = start(provider(url, Protocol::ChatCompletions));
    assert_eq!(ask(&chat, "Save"), [ChatEvent::Text("Sorry.".into()), ChatEvent::Done]);
    assert!(!path.exists());
    let last = requests.iter().nth(2).unwrap().body["messages"].to_string();
    assert!(last.contains("unknown tool") && last.contains("invalid arguments"));
}

#[test]
fn survives_errors() {
    let answers = vec![
        (401, json!({ "error": { "message": "wrong key sk-12" } })),
        (429, json!({ "error": { "message": "slow down" } })),
        (400, json!({ "error": { "message": "bad word" } })),
        (200, json!({ "error": { "message": "model is gone" } })),
        (200, json!({ "hello": 1 })),
        says("Back."),
    ];
    let (url, requests) = serve(answers);
    let (chat, _) = start(provider(url, Protocol::ChatCompletions));
    let expected = [
        "the AI did not accept the key",
        "the AI is busy or your limit is used up: slow down",
        "the AI reported an error: 400 Bad Request bad word",
        "the AI reported an error: model is gone",
        "the AI sent an unexpected answer",
    ];
    for (index, text) in expected.into_iter().enumerate() {
        assert_eq!(ask(&chat, &format!("prompt {index}")), [ChatEvent::Failed(text.into())]);
    }
    assert_eq!(ask(&chat, "again"), [ChatEvent::Text("Back.".into()), ChatEvent::Done]);
    let last = requests.iter().nth(5).unwrap().body;
    let messages = last["messages"].as_array().unwrap();
    // The refused prompt is gone, and the others still take turns.
    assert!(!last.to_string().contains("prompt 2") && last.to_string().contains("prompt 1"));
    assert!(messages.windows(2).all(|m| m[0]["role"] != m[1]["role"]));
}

#[test]
fn stops_on_request() {
    // Accepts connections in the background but never answers.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (chat, _) = start(provider(url, Protocol::ChatCompletions));
    chat.send("wait").unwrap();
    std::thread::sleep(Duration::from_millis(200));
    chat.stop();
    assert_eq!(chat.events.recv_timeout(Duration::from_secs(5)), Ok(ChatEvent::Done));
}

#[test]
fn lists_models_with_the_key() {
    let models = json!({ "data": [{ "id": "models/b" }, { "id": "a" }] });
    let (url, requests) = serve(vec![(200, models)]);
    // Cargo sets this variable for every test.
    let provider = Provider { key_name: "CARGO_PKG_NAME".into(), ..provider(url, Protocol::ChatCompletions) };
    assert_eq!(list_models(&provider).unwrap(), ["a", "b"]);
    let request = requests.recv().unwrap();
    assert_eq!((request.path.as_str(), request.key.as_deref()), ("/v1/models", Some("Bearer polyonga-ai")));
}

#[test]
fn keeps_own_services() {
    let mut settings = AiSettings::default();
    assert_eq!(settings.current().name, "Claude");
    let all = settings.all();
    assert!(all.iter().all(|p| p.check().is_ok()), "all built-in services are valid");
    assert!(all.iter().any(|p| p.name == "Ollama" && p.is_local() && p.has_access()));

    settings.provider = "gemini".into();
    settings.set_model(" other ");
    assert_eq!(settings.current().model, "other");
    settings.set_model("");
    assert!(settings.current().model.starts_with("gemini"));

    let own = provider(" http://localhost:1234/v1/ ".into(), Protocol::ChatCompletions);
    settings.add(&own).unwrap();
    settings.add(&own).unwrap();
    assert_eq!((settings.custom[0].id.as_str(), settings.custom[1].id.as_str()), ("custom-1", "custom-2"));
    assert_eq!(settings.current().base_url, "http://localhost:1234/v1");
    let text = serde_json::to_string(&settings).unwrap();
    assert_eq!(serde_json::from_str::<AiSettings>(&text).unwrap(), settings);
    settings.remove_current();
    assert_eq!((settings.custom.len(), settings.current().name.as_str()), (1, "Claude"));

    let wrong = |change: fn(&mut Provider)| {
        let mut provider = own.clone();
        provider.base_url = "https://example.com/v1".into();
        change(&mut provider);
        AiSettings::default().add(&provider).is_err()
    };
    assert!(!wrong(|_| {}));
    assert!(wrong(|p| p.name.clear()));
    assert!(wrong(|p| p.base_url = "example.com".into()));
    assert!(wrong(|p| p.base_url = "file:///C:/x".into()));
    assert!(wrong(|p| p.key_name = "sk-abc123".into()), "a key must not be saved");
    assert!(wrong(|p| {
        p.base_url = "http://example.com".into();
        p.key_name = "MY_KEY".into();
    }));
}
