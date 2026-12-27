//! Registers the MCP server of Polyonga in other AI programs.

mod config;

use config::Launch;
use polyonga_core::paths::write_atomic;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Name of the entry in the settings of the other programs.
const SERVER: &str = "polyonga";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Format {
    /// `mcpServers` with nothing but the command.
    Json,
    /// The same with the type of the connection.
    TypedJson,
    /// Copilot also wants to know which tools are allowed.
    CopilotJson,
    Toml,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    NotInstalled,
    Off,
    On,
    /// Connected to a copy of Polyonga in another folder.
    Elsewhere,
}

/// A program that can use Polyonga.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub name: &'static str,
    file: PathBuf,
    format: Format,
    is_installed: bool,
}

/// All known programs. `home` is the user's folder and `roaming` the one in `APPDATA`.
/// `variable` reads the environment.
pub fn programs(home: &Path, roaming: &Path, variable: impl Fn(&str) -> Option<PathBuf>) -> Vec<Program> {
    let program = |name, file: PathBuf, format, is_installed| Program {
        name,
        is_installed: is_installed || file.exists(),
        file,
        format,
    };
    let claude = variable("CLAUDE_CONFIG_DIR").unwrap_or_else(|| home.to_owned());
    let codex = variable("CODEX_HOME").unwrap_or_else(|| home.join(".codex"));
    let copilot = variable("COPILOT_HOME").unwrap_or_else(|| home.join(".copilot"));
    let gemini = home.join(".gemini");
    let cursor = home.join(".cursor");
    let desktop = roaming.join("Claude");
    let has_code = copilot.exists() || roaming.join("Code/User").exists();
    let has_antigravity = gemini.join("config").exists() || gemini.join("antigravity").exists();
    vec![
        program("Claude Code", claude.join(".claude.json"), Format::TypedJson, home.join(".claude").exists()),
        program("Claude Desktop", desktop.join("claude_desktop_config.json"), Format::Json, desktop.exists()),
        program("ChatGPT, Codex", codex.join("config.toml"), Format::Toml, codex.exists()),
        program("Google Antigravity", gemini.join("config/mcp_config.json"), Format::Json, has_antigravity),
        // Shares its folder with Antigravity, so only its own file tells that it is there.
        program("Gemini CLI", gemini.join("settings.json"), Format::Json, false),
        program("Cursor", cursor.join("mcp.json"), Format::Json, cursor.exists()),
        program("VS Code (Copilot)", copilot.join("mcp-config.json"), Format::CopilotJson, has_code),
    ]
}

/// The known programs of this user.
pub fn find() -> Vec<Program> {
    let variable = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let Some(home) = variable("USERPROFILE").or_else(|| variable("HOME")) else { return Vec::new() };
    let roaming = variable("APPDATA").unwrap_or_else(|| home.join(".config"));
    programs(&home, &roaming, variable)
}

fn launch() -> Result<Launch, String> {
    let path = std::env::current_exe().map_err(|e| format!("could not find the program file: {e}"))?;
    Ok(Launch { command: path.to_string_lossy().into_owned() })
}

/// Entry for programs that Polyonga does not know, to be pasted into their settings.
pub fn snippet() -> Result<String, String> {
    let entry = json!({ "mcpServers": { SERVER: launch()?.entry() } });
    serde_json::to_string_pretty(&entry).map_err(|e| e.to_string())
}

impl Program {
    fn read(&self) -> Result<String, String> {
        match std::fs::read_to_string(&self.file) {
            Ok(text) => Ok(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
            Err(e) => Err(format!("could not read the settings of this program: {e}")),
        }
    }

    pub fn state(&self) -> Result<State, String> {
        if !self.is_installed {
            return Ok(State::NotInstalled);
        }
        let text = self.read()?;
        let command = match self.format {
            Format::Toml => config::toml_command(&text),
            _ => config::json_command(&text)?,
        };
        let own = launch()?.command;
        Ok(match command {
            None => State::Off,
            Some(command) if command.eq_ignore_ascii_case(&own) => State::On,
            Some(_) => State::Elsewhere,
        })
    }

    pub fn connect(&self) -> Result<(), String> {
        self.change(Some(&launch()?))
    }

    pub fn disconnect(&self) -> Result<(), String> {
        self.change(None)
    }

    fn change(&self, launch: Option<&Launch>) -> Result<(), String> {
        let text = self.read()?;
        let extra = match self.format {
            Format::Json | Format::Toml => Value::Null,
            Format::TypedJson => json!({ "type": "stdio" }),
            Format::CopilotJson => json!({ "type": "stdio", "tools": ["*"] }),
        };
        let changed = match self.format {
            Format::Toml => config::change_toml(&text, launch)?,
            _ => config::change_json(&text, launch, &extra)?,
        };
        // Replacing a link would cut it off from the file it points to.
        let file = std::fs::canonicalize(&self.file).unwrap_or_else(|_| self.file.clone());
        if file.exists() {
            let mut backup = file.as_os_str().to_owned();
            backup.push(".polyonga-backup");
            std::fs::copy(&file, backup).map_err(|e| format!("could not make a backup: {e}"))?;
        }
        write_atomic(&file, changed.as_bytes())
    }
}
