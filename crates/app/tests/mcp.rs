//! Runs `polyonga mcp` as Claude Code does, with and without an open editor.

use polyonga_ai::live::LiveServer;
use polyonga_ai::{SharedSession, Toolbox};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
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
    let tools = tools["result"]["tools"].as_array().unwrap().clone();
    assert_eq!(tools.len(), polyonga_ai::tools::definitions().len());

    let tower = |name: &str| json!({ "objects": [{ "name": name, "shape": { "type": "cylinder" } }] });
    let added = client.call("add_objects", tower("in memory"));
    assert_ne!(added["isError"], true, "{added}");
    let failed = client.call("get_object", json!({ "id": 99 }));
    assert_eq!(failed["isError"], true, "{failed}");
    let preview = client.call("render_preview", json!({}));
    assert_eq!(preview["content"][1]["type"], "image");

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
