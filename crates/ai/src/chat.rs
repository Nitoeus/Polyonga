//! Chat inside the editor. Talks to the Claude API and lets it use the modeling tools.

use crate::tools::{ToolOutput, Toolbox, definitions};
use anthropic::Client;
use anthropic::types::beta::messages::{
    BetaBase64ImageSourceMediaType, BetaCacheControl, BetaContentBlock, BetaEffortLevel, BetaFallbacksParam,
    BetaImageBlockParam, BetaMessage, BetaMessageParam, BetaOutputConfig, BetaStopReason, BetaTextBlockParam, BetaTool,
    BetaToolInputSchema, BetaToolResultBlockParam, BetaToolResultBlockParamContentItem, BetaToolUseBlock,
    MessageCreateParams,
};
use polyonga_core::log;
use polyonga_core::paths::data_dir;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender};

const MODEL: &str = "claude-opus-5-6";
const MAX_TOKENS: i64 = 64_000;
const MAX_TURNS: usize = 40;
const DECLINED: &str = "Claude declined this request";
const KEY_NAME: &str = "ANTHROPIC_API_KEY";

const SYSTEM: &str = "You are the modeling assistant inside Polyonga, a low poly 3D modeling program. You work on the \
project the user has open; they see every change live and can undo or edit it by hand. Call get_catalog before your \
first model and get_scene when you need to know what is there. Build models from several simple, named shapes, put \
the parts of one thing into one group, use palette colors, and place new things next to existing ones unless asked \
otherwise. Check your work with render_preview from more than one side and fix what looks wrong. Only change what \
the user asked for. Answer in the user's language, in one to three short sentences without technical details.";

#[derive(Clone, Debug, PartialEq)]
pub enum ChatEvent {
    Text(String),
    /// A tool is running; the name is a key such as `add_objects`.
    Tool(String),
    Done,
    Failed(String),
}

/// A conversation that runs on its own thread. Dropping it ends the thread.
pub struct Chat {
    prompts: tokio::sync::mpsc::UnboundedSender<Command>,
    pub events: Receiver<ChatEvent>,
}

enum Command {
    Prompt(String),
    Stop,
}

impl Chat {
    pub fn start(toolbox: Toolbox, notify: impl Fn() + Send + 'static) -> Result<Self, String> {
        let client = client()?;
        Self::with_client(client, toolbox, notify)
    }

    pub fn with_client(client: Client, toolbox: Toolbox, notify: impl Fn() + Send + 'static) -> Result<Self, String> {
        let (prompts, commands) = tokio::sync::mpsc::unbounded_channel();
        let (sender, events) = std::sync::mpsc::channel();
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
        std::thread::Builder::new()
            .name("ai-chat".into())
            .spawn(move || {
                let mut worker =
                    Worker { client, toolbox, params: request(), events: sender, notify: Box::new(notify) };
                runtime.block_on(worker.run(commands));
            })
            .map_err(|e| format!("could not start the chat: {e}"))?;
        Ok(Self { prompts, events })
    }

    pub fn send(&self, prompt: &str) -> Result<(), String> {
        self.prompts.send(Command::Prompt(prompt.into())).map_err(|_| "the chat has ended".into())
    }

    /// Stops the running answer. Finished edits stay and can be undone.
    pub fn stop(&self) {
        // A chat that already ended has nothing to stop.
        let _ = self.prompts.send(Command::Stop);
    }
}

/// Reads one variable from a `.env` file.
fn dotenv(path: &Path, name: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    text.lines().find_map(|line| {
        let (key, value) = line.trim().split_once('=')?;
        let value = value.trim().trim_matches(['"', '\'']);
        (key.trim() == name && !value.is_empty()).then(|| value.to_owned())
    })
}

/// Uses the environment, then `.env` next to the program's data or in the working
/// folder, then a sign-in made with `ant auth login`.
fn client() -> Result<Client, String> {
    let key = std::env::var(KEY_NAME).ok().filter(|k| !k.trim().is_empty());
    let key =
        key.or_else(|| dotenv(&data_dir().join(".env"), KEY_NAME)).or_else(|| dotenv(Path::new(".env"), KEY_NAME));
    match key {
        Some(key) => Client::new(key).map_err(|e| format!("could not use the API key: {e}")),
        None => Client::from_env().map_err(|e| format!("no Claude API sign-in found: {e}")),
    }
}

fn request() -> MessageCreateParams {
    let mut params = MessageCreateParams::new(MODEL, Vec::<BetaMessageParam>::new(), MAX_TOKENS)
        .system([BetaTextBlockParam::new(SYSTEM)])
        .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Medium))
        .cache_control(BetaCacheControl::ephemeral())
        // Another model answers when a safety filter stops the first one by mistake.
        .add_beta("server-side-fallback-2026-07-01")
        .fallbacks(BetaFallbacksParam::Default);
    for def in definitions().into_iter().filter(|d| !d.uses_files) {
        match BetaToolInputSchema::try_from(def.input) {
            Ok(schema) => {
                let tool = BetaTool::new(def.name, schema).description(def.description).eager_input_streaming(true);
                params = params.add_tool(tool);
            }
            Err(e) => log::write(format!("tool {} has an invalid schema: {e}", def.name)),
        }
    }
    params
}

struct Worker {
    client: Client,
    toolbox: Toolbox,
    params: MessageCreateParams,
    events: Sender<ChatEvent>,
    notify: Box<dyn Fn() + Send>,
}

impl Worker {
    fn emit(&self, event: ChatEvent) {
        // The receiver is gone when the window closes; the thread ends right after.
        let _ = self.events.send(event);
        (self.notify)();
    }

    async fn run(&mut self, mut commands: tokio::sync::mpsc::UnboundedReceiver<Command>) {
        while let Some(command) = commands.recv().await {
            let Command::Prompt(prompt) = command else { continue };
            let before = self.params.clone();
            self.params = self.params.clone().add_message(BetaMessageParam::user(prompt));
            let result = tokio::select! {
                result = self.answer() => result,
                () = stopped(&mut commands) => Ok(()),
            };
            if result == Err(DECLINED.into()) {
                // A declined request in the history would make the next one fail, too.
                self.params = before;
            }
            self.emit(match result {
                Ok(()) => ChatEvent::Done,
                Err(e) => ChatEvent::Failed(e),
            });
        }
    }

    async fn answer(&mut self) -> Result<(), String> {
        for _ in 0..MAX_TURNS {
            let stream = self.client.beta().messages().create_stream(&self.params).accumulate();
            let stream = stream.await.map_err(|e| e.to_string())?;
            let mut reply: BetaMessage = stream.final_message().await.map_err(|e| e.to_string())?;
            clean(&mut reply);
            let text = reply.text();
            if !text.trim().is_empty() {
                self.emit(ChatEvent::Text(text));
            }
            match &reply.stop_reason {
                Some(BetaStopReason::ToolUse) => {
                    let calls: Vec<BetaToolUseBlock> = reply.tool_uses().cloned().collect();
                    let mut results = Vec::new();
                    for call in &calls {
                        self.emit(ChatEvent::Tool(call.name.clone()));
                        results.push(self.run_tool(call));
                        // Gives a stop request the chance to arrive between two tools.
                        tokio::task::yield_now().await;
                    }
                    self.params = self.params.clone().add_message(reply).add_message(BetaMessageParam::user(results));
                }
                Some(BetaStopReason::EndTurn) => {
                    self.params = self.params.clone().add_message(reply);
                    return Ok(());
                }
                Some(BetaStopReason::Refusal) => return Err(DECLINED.into()),
                Some(BetaStopReason::MaxTokens) => {
                    return Err("the answer became too long; ask for a smaller step".into());
                }
                other => return Err(format!("the answer stopped early: {other:?}")),
            }
        }
        Err(format!("stopped after {MAX_TURNS} steps; write \"continue\" to go on"))
    }

    fn run_tool(&mut self, call: &BetaToolUseBlock) -> BetaToolResultBlockParam {
        let result = call
            .parse_input::<serde_json::Value>()
            .map_err(|e| format!("invalid arguments: {e}"))
            .and_then(|args| self.toolbox.call(&call.name, args));
        match result {
            Ok(ToolOutput { text, png: Some(png) }) => {
                let image = BetaImageBlockParam::from_bytes(png, BetaBase64ImageSourceMediaType::Png);
                let content: Vec<BetaToolResultBlockParamContentItem> = vec![text.into(), image.into()];
                call.result(content)
            }
            Ok(ToolOutput { text, png: None }) => call.result(text),
            Err(e) => call.error_result(e),
        }
    }
}

async fn stopped(commands: &mut tokio::sync::mpsc::UnboundedReceiver<Command>) {
    // Prompts sent while an answer runs are blocked in the interface, so they can be skipped.
    while let Some(command) = commands.recv().await {
        if matches!(command, Command::Stop) {
            return;
        }
    }
}

/// Removes blocks that must not be sent back: empty texts, and the thinking and tool
/// calls of a model that declined before a fallback took over.
fn clean(reply: &mut BetaMessage) {
    let fallback = reply.content.iter().rposition(|b| b.kind() == "fallback").unwrap_or(0);
    let mut index = 0;
    reply.content.retain(|block| {
        index += 1;
        let from_declined = index - 1 < fallback;
        match block {
            BetaContentBlock::Text(text) => !text.text.is_empty(),
            _ => !(from_declined && matches!(block.kind(), "thinking" | "redacted_thinking" | "tool_use")),
        }
    });
}
