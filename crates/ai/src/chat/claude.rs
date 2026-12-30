//! Conversation with Claude through the Claude API.

use super::{ChatEvent, Engine, Link, MAX_TURNS, SYSTEM, TOO_LONG, turn_limit};
use crate::tools::{ToolOutput, definitions};
use anthropic::Client;
use anthropic::types::beta::messages::{
    BetaBase64ImageSourceMediaType, BetaCacheControl, BetaContentBlock, BetaEffortLevel, BetaFallbacksParam,
    BetaImageBlockParam, BetaMessage, BetaMessageParam, BetaOutputConfig, BetaStopReason, BetaTextBlockParam, BetaTool,
    BetaToolInputSchema, BetaToolResultBlockParam, BetaToolResultBlockParamContentItem, BetaToolUseBlock,
    MessageCreateParams,
};
use polyonga_core::log;

pub const MODEL: &str = "claude-opus-5-6";
pub const KEY_NAME: &str = "ANTHROPIC_API_KEY";
const MAX_TOKENS: i64 = 64_000;
const DECLINED: &str = "Claude declined this request";

/// Uses the key, or a sign-in made with `ant auth login`.
pub fn client(key: Option<String>) -> Result<Client, String> {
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
        let (description, input) = def.announced();
        match BetaToolInputSchema::try_from(input) {
            Ok(schema) => {
                let tool = BetaTool::new(def.name, schema).description(description).eager_input_streaming(true);
                params = params.add_tool(tool);
            }
            Err(e) => log::write(format!("tool {} has an invalid schema: {e}", def.name)),
        }
    }
    params
}

pub struct Claude {
    client: Client,
    params: MessageCreateParams,
}

impl Claude {
    pub fn new(client: Client) -> Self {
        Self { client, params: request() }
    }

    async fn turns(&mut self, link: &mut Link) -> Result<(), String> {
        for _ in 0..MAX_TURNS {
            let stream = self.client.beta().messages().create_stream(&self.params).accumulate();
            let stream = stream.await.map_err(|e| e.to_string())?;
            let mut reply: BetaMessage = stream.final_message().await.map_err(|e| e.to_string())?;
            clean(&mut reply);
            let text = reply.text();
            if !text.trim().is_empty() {
                link.emit(ChatEvent::Text(text));
            }
            match &reply.stop_reason {
                Some(BetaStopReason::ToolUse) => {
                    let calls: Vec<BetaToolUseBlock> = reply.tool_uses().cloned().collect();
                    let mut results = Vec::new();
                    for call in &calls {
                        results.push(run_tool(call, link));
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
                Some(BetaStopReason::MaxTokens) => return Err(TOO_LONG.into()),
                other => return Err(format!("the answer stopped early: {other:?}")),
            }
        }
        Err(turn_limit())
    }
}

impl Engine for Claude {
    async fn answer(&mut self, prompt: String, link: &mut Link) -> Result<(), String> {
        let before = self.params.clone();
        self.params = self.params.clone().add_message(BetaMessageParam::user(prompt));
        let result = self.turns(link).await;
        if result == Err(DECLINED.into()) {
            // A declined request in the history would make the next one fail, too.
            self.params = before;
        }
        result
    }
}

fn run_tool(call: &BetaToolUseBlock, link: &mut Link) -> BetaToolResultBlockParam {
    let result = call
        .parse_input::<serde_json::Value>()
        .map_err(|e| format!("invalid arguments: {e}"))
        .and_then(|args| link.run_tool(&call.name, args));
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
