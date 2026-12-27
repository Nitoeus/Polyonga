//! Changes the entry of Polyonga in the settings of other programs and nothing else.

use super::SERVER;
use serde_json::{Map, Value, json};

/// Command that starts the MCP server.
#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    pub command: String,
}

impl Launch {
    pub fn entry(&self) -> Value {
        json!({ "command": self.command, "args": ["mcp"] })
    }
}

fn parse(text: &str) -> Result<Map<String, Value>, String> {
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str(text) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err("the settings of this program have an unknown format".into()),
        // Comments would get lost, so such a file stays as it is.
        Err(e) => Err(format!("the settings of this program cannot be changed automatically: {e}")),
    }
}

/// Command in the entry, if there is one.
pub fn json_command(text: &str) -> Result<Option<String>, String> {
    let root = parse(text)?;
    let entry = root.get("mcpServers").and_then(|s| s.get(SERVER));
    Ok(entry.map(|e| e["command"].as_str().unwrap_or_default().to_owned()))
}

/// Adds the entry, or removes it without `launch`. `extra` holds fields only this program needs.
pub fn change_json(text: &str, launch: Option<&Launch>, extra: &Value) -> Result<String, String> {
    let mut root = parse(text)?;
    let servers = root.entry("mcpServers").or_insert_with(|| json!({}));
    let Value::Object(servers) = servers else {
        return Err("the settings of this program have an unknown format".into());
    };
    if let Some(launch) = launch {
        let entry = servers.entry(SERVER).or_insert_with(|| json!({}));
        if !entry.is_object() {
            *entry = json!({});
        }
        for fields in [extra, &launch.entry()] {
            for (key, value) in fields.as_object().into_iter().flatten() {
                entry[key] = value.clone();
            }
        }
    } else {
        servers.shift_remove(SERVER);
    }
    serde_json::to_string_pretty(&root).map(|t| t + "\n").map_err(|e| e.to_string())
}

/// Name in a line such as `[mcp_servers.polyonga]`.
fn header(line: &str) -> Option<String> {
    let line = line.trim().strip_prefix('[')?;
    Some(line.split(']').next()?.replace(['"', '\'', ' '], ""))
}

fn main_table() -> String {
    format!("mcp_servers.{SERVER}")
}

/// Lines of the tables that `is_wanted` accepts, and all others.
fn split(text: &str, is_wanted: impl Fn(&str) -> bool) -> (String, String) {
    let (mut wanted, mut others) = (String::new(), String::new());
    let mut inside = false;
    for line in text.split_inclusive('\n') {
        if let Some(name) = header(line) {
            inside = is_wanted(&name);
        }
        if inside { &mut wanted } else { &mut others }.push_str(line);
    }
    (wanted, others)
}

pub fn toml_command(text: &str) -> Option<String> {
    let (table, _) = split(text, |name| name == main_table());
    if table.is_empty() {
        return None;
    }
    let command = table.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        let value = value.trim();
        let literal = || value.strip_prefix('\'')?.split('\'').next().map(str::to_owned);
        // A normal string of TOML is written like one of JSON.
        (key.trim() == "command").then(|| serde_json::from_str(value).ok().or_else(literal).unwrap_or_default())
    });
    Some(command.unwrap_or_default())
}

pub fn change_toml(text: &str, launch: Option<&Launch>) -> Result<String, String> {
    // The same settings can be written without tables, which would clash with a new one.
    if text.lines().any(|l| l.trim_start().starts_with("mcp_servers")) {
        return Err("the settings of this program have an unknown format".into());
    }
    let table = main_table();
    let Some(launch) = launch else {
        // Tables below it, such as `env`, are useless and invalid on their own.
        let below = format!("{table}.");
        return Ok(split(text, |name| name == table || name.starts_with(&below)).1);
    };
    let (_, mut text) = split(text, |name| name == table);
    if !text.is_empty() {
        text.truncate(text.trim_end().len());
        text.push_str("\n\n");
    }
    let command = serde_json::to_string(&launch.command).map_err(|e| e.to_string())?;
    text.push_str(&format!("[{table}]\ncommand = {command}\nargs = [\"mcp\"]\n"));
    Ok(text)
}
