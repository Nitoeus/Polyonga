//! The services the chat can talk to. The user can add others without any code.

use super::claude;
use polyonga_core::paths::data_dir;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How a service expects its requests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    Claude,
    /// `/chat/completions`, which almost every service and local program understands.
    #[default]
    ChatCompletions,
    /// `/responses`, which the newer models of OpenAI need for tools.
    Responses,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub protocol: Protocol,
    pub base_url: String,
    pub model: String,
    /// Name of the variable with the API key, never the key itself. Empty when none is needed.
    pub key_name: String,
}

const CUSTOM: &str = "custom-";

fn built_in() -> Vec<Provider> {
    use Protocol::{ChatCompletions, Claude, Responses};
    let provider = |id: &str, name: &str, protocol, base_url: &str, model: &str, key_name: &str| Provider {
        id: id.into(),
        name: name.into(),
        protocol,
        base_url: base_url.into(),
        model: model.into(),
        key_name: key_name.into(),
    };
    let gemini = "https://generativelanguage.googleapis.com/v1beta/openai";
    vec![
        provider("claude", "Claude", Claude, "https://api.anthropic.com", claude::MODEL, claude::KEY_NAME),
        provider("gemini", "Gemini", ChatCompletions, gemini, "gemini-3.8-flash", "GEMINI_API_KEY"),
        provider("chatgpt", "ChatGPT", Responses, "https://api.openai.com/v1", "gpt-6.3-astra", "OPENAI_API_KEY"),
        provider(
            "openrouter",
            "OpenRouter",
            ChatCompletions,
            "https://openrouter.ai/api/v1",
            "openrouter/auto",
            "OPENROUTER_API_KEY",
        ),
        provider(
            "deepseek",
            "DeepSeek",
            ChatCompletions,
            "https://api.deepseek.com",
            "deepseek-flash",
            "DEEPSEEK_API_KEY",
        ),
        provider(
            "mistral",
            "Mistral",
            ChatCompletions,
            "https://api.mistral.ai/v1",
            "mistral-large-4-0",
            "MISTRAL_API_KEY",
        ),
        // Which models exist depends on what the user downloaded.
        provider("ollama", "Ollama", ChatCompletions, "http://localhost:11434/v1", "", ""),
    ]
}

impl Provider {
    pub fn is_custom(&self) -> bool {
        self.id.starts_with(CUSTOM)
    }

    /// Computer that receives the messages.
    pub fn host(&self) -> String {
        let url = reqwest::Url::parse(&self.base_url).ok();
        url.and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_default()
    }

    pub fn is_local(&self) -> bool {
        let host = self.host();
        let address = host.trim_matches(['[', ']']).parse::<std::net::IpAddr>();
        host == "localhost" || address.is_ok_and(|a| a.is_loopback())
    }

    /// Looks for mistakes before anything is sent.
    pub fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("the AI needs a name".into());
        }
        let url = reqwest::Url::parse(&self.base_url).map_err(|e| format!("the address is not valid: {e}"))?;
        if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
            return Err("the address must start with http:// or https://".into());
        }
        // Also catches a key that was typed in here by mistake and would be saved.
        let is_name = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
        if !self.key_name.chars().all(is_name) {
            return Err("enter the name of the variable such as MY_API_KEY, not the key itself".into());
        }
        if !self.key_name.is_empty() && url.scheme() == "http" && !self.is_local() {
            return Err("a key is only sent over https or to this computer".into());
        }
        Ok(())
    }

    /// Looks in the environment, then in `.env` next to the program's data, then in the
    /// working folder.
    pub fn key(&self) -> Option<String> {
        if self.key_name.is_empty() {
            return None;
        }
        let key = std::env::var(&self.key_name).ok().map(|k| k.trim().to_owned()).filter(|k| !k.is_empty());
        key.or_else(|| dotenv(&key_file(), &self.key_name)).or_else(|| dotenv(Path::new(".env"), &self.key_name))
    }

    pub fn has_access(&self) -> bool {
        self.key_name.is_empty()
            || self.key().is_some()
            || (self.protocol == Protocol::Claude && claude::client(None).is_ok())
    }
}

/// The user's file for API keys.
pub fn key_file() -> PathBuf {
    data_dir().join(".env")
}

/// Makes sure that the key file has a line for this variable, so that only the key is missing.
pub fn prepare_key_file(name: &str) -> Result<PathBuf, String> {
    let path = key_file();
    let mut text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("could not read the key file: {e}")),
    };
    let has_line = text.lines().any(|l| l.split_once('=').is_some_and(|(key, _)| key.trim() == name));
    if !has_line {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("{name}=\n"));
        polyonga_core::paths::write_atomic(&path, text.as_bytes())?;
    }
    Ok(path)
}

/// Reads one variable from a `.env` file.
fn dotenv(path: &Path, name: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    text.trim_start_matches('\u{feff}').lines().find_map(|line| {
        let (key, value) = line.trim().split_once('=')?;
        let value = value.trim().trim_matches(['"', '\'']);
        (key.trim() == name && !value.is_empty()).then(|| value.to_owned())
    })
}

/// What the user chose; part of the settings file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiSettings {
    pub provider: String,
    /// Models that replace the standard one of a built-in service.
    pub models: BTreeMap<String, String>,
    pub custom: Vec<Provider>,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self { provider: "claude".into(), models: BTreeMap::new(), custom: Vec::new() }
    }
}

impl AiSettings {
    pub fn all(&self) -> Vec<Provider> {
        let mut all = built_in();
        for provider in &mut all {
            if let Some(model) = self.models.get(&provider.id) {
                provider.model.clone_from(model);
            }
        }
        all.extend(self.custom.iter().cloned());
        all
    }

    /// Falls back to the first service when the chosen one no longer exists.
    pub fn current(&self) -> Provider {
        let mut all = self.all();
        let index = all.iter().position(|p| p.id == self.provider).unwrap_or(0);
        all.swap_remove(index)
    }

    pub fn set_model(&mut self, model: &str) {
        let model = model.trim();
        if let Some(custom) = self.custom.iter_mut().find(|p| p.id == self.provider) {
            custom.model = model.into();
        } else if model.is_empty() {
            self.models.remove(&self.provider);
        } else {
            self.models.insert(self.provider.clone(), model.into());
        }
    }

    /// Adds a service of the user and chooses it.
    pub fn add(&mut self, provider: &Provider) -> Result<(), String> {
        let trim = |text: &str| text.trim().to_owned();
        let mut new = Provider {
            name: trim(&provider.name),
            base_url: trim(&provider.base_url).trim_end_matches('/').to_owned(),
            model: trim(&provider.model),
            key_name: trim(&provider.key_name),
            ..provider.clone()
        };
        new.check()?;
        let is_free = |id: &String| self.custom.iter().all(|p| p.id != *id);
        new.id = (1..).map(|n| format!("{CUSTOM}{n}")).find(is_free).unwrap_or_default();
        self.provider.clone_from(&new.id);
        self.custom.push(new);
        Ok(())
    }

    /// Removes the chosen service if the user added it.
    pub fn remove_current(&mut self) {
        self.custom.retain(|p| p.id != self.provider);
        self.provider = Self::default().provider;
    }
}
