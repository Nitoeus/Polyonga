//! Runs `polyonga mcp` as Claude Code does, with and without an open editor.

use polyonga_ai::live::LiveServer;
use polyonga_ai::{SharedSession, Toolbox};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Client {
    process: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    id: u64,
}

impl Client {
    fn start(data_dir: &PathBuf) -> Self {
        let mut process = Command::new(env!("CARGO_BIN_EXE_polyonga"))
            .arg("mcp")
            .env("POLYONGA_DATA_DIR", data_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = process.stdin.take().unwrap();
        let output = BufReader::new(process.stdout.take().unwrap());
        let mut client = Self { process, input, output, id: 0 };
        let info = json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } });
        let answer = client.request("initialize", info);
        assert_eq!(answer["result"]["serverInfo"]["name"], "polyonga", "{answer}");
        client.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        client
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.input, "{message}").unwrap();
        self.input.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": self.id, "method": method, "params": params }));
        loop {
            let mut line = String::new();
            assert!(self.output.read_line(&mut line).unwrap() > 0, "the server ended");
            let message: Value = serde_json::from_str(&line).unwrap();
            if message["id"] == self.id {
                return message;
            }
        }
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.request("tools/call", json!({ "name": tool, "arguments": arguments }))["result"].clone()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // It may have ended by itself already.
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// What an AI does for "make a lamp for my game".
fn builds_checks_and_exports(client: &mut Client, folder: &Path) {
    let mut tell = |tool: &str, args: Value| {
        let answer = client.call(tool, args);
        assert_ne!(answer["isError"], true, "{tool}: {answer}");
        answer["content"][0]["text"].as_str().unwrap().to_owned()
    };
    tell("new_project", json!({ "discard_changes": true }));
    let smooth = json!([{ "type": "bevel", "width": 0.02 }]);
    let lamp = json!({ "name": "lamp", "children": [
        { "name": "foot", "shape": { "type": "cylinder", "radius": 0.3, "height": 0.08 }, "color": "metal", "modifiers": smooth },
        { "name": "pole", "shape": { "type": "cylinder", "radius": 0.04, "top_radius": 0.04, "height": 1.2 }, "position": [0, 0.08, 0], "color": "metal" },
        { "name": "shade", "shape": { "type": "tube", "radius": 0.35, "thickness": 0.03, "height": 0.4 }, "position": [0, 1.1, 0], "color": "red" },
        { "name": "bulb", "shape": { "type": "icosphere", "radius": 0.12 }, "position": [0, 1.18, 0], "color": "light" },
    ] });
    let added: Value = serde_json::from_str(&tell("add_objects", json!({ "objects": [lamp] }))).unwrap();
    let id = added["objects"][0]["id"].clone();
    tell("arrange_objects", json!({ "ids": [id], "to": "ground" }));
    let sheet = tell("render_preview", json!({}));
    assert!(sheet.contains("back_corner"), "{sheet}");
    let checked: Value = serde_json::from_str(&tell("check_mesh", json!({}))).unwrap();
    assert_eq!((&checked["checked"], &checked["problems"]), (&json!(4), &json!([])), "{checked}");
    let (project, model) = (folder.join("lamp.polyonga"), folder.join("lamp.glb"));
    tell("save_project", json!({ "path": project }));
    let exported = tell("export_model", json!({ "path": model, "engine": "godot" }));
    assert!(exported.contains(&format!("exported {} triangles", checked["triangles"])), "{exported}");
    assert!(exported.contains("4 collision shapes"), "{exported}");
    // The file is a model again, without any loss.
    tell("new_project", json!({}));
    tell("import_model", json!({ "path": model }));
    let again: Value = serde_json::from_str(&tell("check_mesh", json!({}))).unwrap();
    assert_eq!((&again["triangles"], &again["problems"]), (&checked["triangles"], &json!([])), "{again}");
    tell("open_project", json!({ "path": project, "discard_changes": true }));
    let scene = tell("get_scene", json!({}));
    assert!(["foot", "pole", "shade", "bulb"].iter().all(|name| scene.contains(name)), "{scene}");
    tell("new_project", json!({}));
    tell("add_objects", json!({ "objects": [{ "name": "in memory", "shape": { "type": "box" } }] }));
}

#[test]
fn serves_claude_code() {
    let data_dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mcp");
    if data_dir.exists() {
        std::fs::remove_dir_all(&data_dir).unwrap();
    }
    std::fs::create_dir_all(&data_dir).unwrap();
    // SAFETY: this is the only test of this process, and no other thread runs yet.
    unsafe { std::env::set_var("POLYONGA_DATA_DIR", &data_dir) };

    let mut client = Client::start(&data_dir);
    let tools = client.request("tools/list", json!({}));
    // Every conversation starts with this list, so it stays shorter than the first one was with 22 tools.
    let length = tools.to_string().len();
    assert!(length < 12_947, "the list of tools has {length} characters");
    let catalog = client.call("get_catalog", json!({}))["content"][0]["text"].as_str().unwrap().len();
    assert!(catalog < 4_968, "the catalog has {catalog} characters");
    println!("tools/list: {length} characters, get_catalog: {catalog}");
    let tools = tools["result"]["tools"].as_array().unwrap().clone();
    assert_eq!(tools.len(), polyonga_ai::tools::definitions().len());

    let tower = |name: &str| json!({ "objects": [{ "name": name, "shape": { "type": "cylinder" } }] });
    let added = client.call("add_objects", tower("in memory"));
    assert_ne!(added["isError"], true, "{added}");
    let failed = client.call("get_object", json!({ "id": 99 }));
    assert_eq!(failed["isError"], true, "{failed}");
    let preview = client.call("render_preview", json!({}));
    assert_eq!(preview["content"][1]["type"], "image");
    let strokes = json!([{ "tool": "fill", "color": "blue", "everything": true }]);
    let painted = client.call("paint", json!({ "id": 1, "strokes": strokes }));
    assert_ne!(painted["isError"], true, "{painted}");
    assert_ne!(client.call("render_preview", json!({}))["content"][1]["data"], preview["content"][1]["data"]);

    builds_checks_and_exports(&mut client, &data_dir);

    // As soon as an editor is open, the same connection works on its project.
    let session = SharedSession::default();
    let toolbox = Toolbox::new(session.clone(), || Err("not needed".into()));
    let server = LiveServer::start(toolbox, || {}).unwrap();
    client.call("add_objects", tower("in the editor"));
    assert_eq!(session.lock().doc().objects()[0].name, "in the editor");
    drop(server);
    assert!(!data_dir.join("live.json").exists());
    let scene = client.call("get_scene", json!({})).to_string();
    assert!(scene.contains("in memory") && !scene.contains("in the editor"), "{scene}");
}
