//! Changes settings of other programs in a temporary folder.

use polyonga_ai::connect::{Program, State, programs, snippet};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("connect").join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn find(home: &Path, name: &str) -> Program {
    programs(home, &home.join("roaming"), |_| None).into_iter().find(|p| p.name == name).unwrap()
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn connects_every_program() {
    let home = folder("all");
    let all = programs(&home, &home.join("roaming"), |_| None);
    assert!(all.iter().all(|p| p.state() == Ok(State::NotInstalled)));
    for program in &all {
        program.connect().unwrap();
    }
    for program in programs(&home, &home.join("roaming"), |_| None) {
        assert_eq!(program.state(), Ok(State::On), "{}", program.name);
        program.disconnect().unwrap();
        assert_eq!(program.state(), Ok(State::Off), "{}", program.name);
    }
}

#[test]
fn keeps_other_json_settings() {
    let home = folder("json");
    let file = home.join(".claude.json");
    let old = r#"{"zoo":1.5,"mcpServers":{"other":{"command":"x"},"polyonga":{"command":"C:\\old.exe","env":{"A":"b"}}},"apple":[]}"#;
    write(&file, old);
    let program = find(&home, "Claude Code");
    assert_eq!(program.state(), Ok(State::Elsewhere));
    program.connect().unwrap();
    assert_eq!(program.state(), Ok(State::On));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.find("zoo") < text.find("apple"), "the order stays");
    let new: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(new["mcpServers"]["other"], json!({ "command": "x" }));
    assert_eq!(new["mcpServers"]["polyonga"]["env"]["A"], "b");
    assert_eq!(new["mcpServers"]["polyonga"]["args"], json!(["mcp"]));
    assert_eq!(std::fs::read_to_string(home.join(".claude.json.polyonga-backup")).unwrap(), old);
}

#[test]
fn leaves_unknown_files_alone() {
    let home = folder("unknown");
    let file = home.join(".gemini/settings.json");
    for text in ["{ // comment\n}", "[]", "{\"mcpServers\": 3}"] {
        write(&file, text);
        assert!(find(&home, "Gemini CLI").connect().is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    }
    // Antigravity creates an empty file.
    let file = home.join(".gemini/config/mcp_config.json");
    write(&file, "");
    let program = find(&home, "Google Antigravity");
    assert_eq!(program.state(), Ok(State::Off));
    program.connect().unwrap();
    assert_eq!(program.state(), Ok(State::On));
}

#[test]
fn keeps_other_toml_settings() {
    let home = folder("toml");
    let file = home.join(".codex/config.toml");
    let old = "# mine\nmodel = \"x\"\n\n[mcp_servers.polyonga]\ncommand = 'C:\\old.exe'\nargs = [\"mcp\"]\n\n\
        [mcp_servers.polyonga.env]\nA = \"b\"\n\n[mcp_servers.other]\ncommand = \"y\"\n";
    write(&file, old);
    let program = find(&home, "ChatGPT, Codex");
    assert_eq!(program.state(), Ok(State::Elsewhere));
    program.connect().unwrap();
    assert_eq!(program.state(), Ok(State::On));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("# mine\nmodel = \"x\"\n") && text.contains("[mcp_servers.other]\ncommand = \"y\""));
    assert_eq!(text.matches("[mcp_servers.polyonga]").count(), 1);
    program.connect().unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text, "a second time changes nothing");
    program.disconnect().unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("polyonga") && text.contains("[mcp_servers.other]"));

    write(&file, "mcp_servers = { a = { command = \"b\" } }\n");
    assert!(program.connect().is_err());
}

#[test]
fn copies_an_entry() {
    let entry: Value = serde_json::from_str(&snippet().unwrap()).unwrap();
    assert_eq!(entry["mcpServers"]["polyonga"]["args"], json!(["mcp"]));
}
