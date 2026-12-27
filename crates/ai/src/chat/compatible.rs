//! Conversation with any service that speaks one of the formats of OpenAI.

use super::dialect::Dialect;
use super::providers::{Protocol, Provider};
use super::{ChatEvent, Engine, Link, MAX_TURNS, TOO_LONG, turn_limit};
use polyonga_core::log;
use reqwest::{RequestBuilder, StatusCode};
use serde_json::{Value, json};
use std::time::Duration;

/// Large models think for minutes, and local ones are slow.
const TIMEOUT: Duration = Duration::from_secs(600);
const MAX_DETAILS: usize = 300;

struct Failure {
    text: String,
    /// The service refused the content, so sending the same again cannot work.
    is_rejected: bool,
}

impl Failure {
    fn passing(text: impl Into<String>) -> Self {
        Self { text: text.into(), is_rejected: false }
    }

    fn rejected(text: impl Into<String>) -> Self {
        Self { text: text.into(), is_rejected: true }
    }
}

fn client() -> Result<reqwest::Client, String> {
    let builder = reqwest::Client::builder()
        .user_agent("polyonga")
        .connect_timeout(Duration::from_secs(15))
        .timeout(TIMEOUT)
        // A key must not follow to another address.
        .redirect(reqwest::redirect::Policy::none());
    builder.build().map_err(|e| format!("could not start the connection: {}", with_causes(&e)))
}

/// The outer error only says that a request failed, not why.
fn with_causes(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text = format!("{text}: {cause}");
        source = cause.source();
    }
    text
}

fn details(body: &Value) -> Option<&str> {
    let body = body.get(0).unwrap_or(body);
    let error = body.get("error").filter(|e| !e.is_null()).unwrap_or(body);
    error.as_str().or_else(|| error["message"].as_str())
}

fn failure(status: StatusCode, body: &str) -> Failure {
    let json: Value = serde_json::from_str(body).unwrap_or_default();
    let text: String = details(&json).unwrap_or(body).trim().chars().take(MAX_DETAILS).collect();
    match status.as_u16() {
        // The details may repeat a part of the key.
        401 => Failure::passing("the AI did not accept the key"),
        402 | 429 => Failure::passing(format!("the AI is busy or your limit is used up: {text}")),
        // Some local programs report unsupported pictures as their own mistake.
        400..=500 => Failure::rejected(format!("the AI reported an error: {status} {text}")),
        _ => Failure::passing(format!("the AI reported an error: {status} {text}")),
    }
}

async fn send(request: RequestBuilder, key: Option<&str>) -> Result<Value, Failure> {
    let request = if let Some(key) = key { request.bearer_auth(key) } else { request };
    let offline = |e: reqwest::Error| Failure::passing(format!("could not reach the AI: {}", with_causes(&e)));
    let response = request.send().await.map_err(offline)?;
    let status = response.status();
    let body = response.text().await.map_err(offline)?;
    if !status.is_success() {
        return Err(failure(status, &body));
    }
    let json: Value =
        serde_json::from_str(&body).map_err(|e| Failure::passing(format!("the AI sent an unexpected answer: {e}")))?;
    // Some services report problems of the model behind them like this.
    if json.get("error").is_some_and(|e| !e.is_null()) {
        let text: String = details(&json).unwrap_or_default().chars().take(MAX_DETAILS).collect();
        return Err(Failure::passing(format!("the AI reported an error: {text}")));
    }
    Ok(json)
}

fn url(provider: &Provider, path: &str) -> String {
    format!("{}/{path}", provider.base_url.trim_end_matches('/'))
}

fn access(provider: &Provider) -> Result<Option<String>, String> {
    provider.check()?;
    let key = provider.key();
    if key.is_none() && !provider.key_name.is_empty() {
        return Err(format!("the API key is missing: {}", provider.key_name));
    }
    Ok(key)
}

/// Names of all models of a service. Blocks until the answer is there.
pub fn list_models(provider: &Provider) -> Result<Vec<String>, String> {
    let key = access(provider)?;
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    let reply = runtime.block_on(async {
        let request = client().map_err(Failure::passing)?.get(url(provider, "models"));
        send(request.timeout(Duration::from_secs(30)), key.as_deref()).await
    });
    let reply = reply.map_err(|e| e.text)?;
    let ids = reply["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str());
    let mut ids: Vec<String> = ids.map(|id| id.trim_start_matches("models/").to_owned()).collect();
    ids.sort();
    ids.dedup();
    if ids.is_empty() { Err("the AI lists no models".into()) } else { Ok(ids) }
}

pub struct Compatible {
    client: reqwest::Client,
    provider: Provider,
    key: Option<String>,
    dialect: Dialect,
    tools: Value,
    history: Vec<Value>,
    /// Becomes false when the service refuses a preview.
    sees_pictures: bool,
}

impl Compatible {
    pub fn new(provider: Provider) -> Result<Self, String> {
        let key = access(&provider)?;
        if provider.model.trim().is_empty() {
            return Err("choose a model first".into());
        }
        let dialect = match provider.protocol {
            Protocol::Responses => Dialect::Responses,
            Protocol::ChatCompletions | Protocol::Claude => Dialect::ChatCompletions,
        };
        let tools = dialect.tools();
        Ok(Self { client: client()?, provider, key, dialect, tools, history: Vec::new(), sees_pictures: true })
    }

    async fn post(&self) -> Result<Value, Failure> {
        let body = self.dialect.body(&self.provider.model, &self.history, &self.tools);
        let request = self.client.post(url(&self.provider, self.dialect.path())).json(&body);
        send(request, self.key.as_deref()).await
    }

    async fn request(&mut self) -> Result<Value, Failure> {
        let error = match self.post().await {
            Err(e) if e.is_rejected && self.sees_pictures => e,
            result => return result,
        };
        if !self.dialect.remove_pictures(&mut self.history) {
            return Err(error);
        }
        log::write(format!("{} gets no more previews: {}", self.provider.name, error.text));
        self.sees_pictures = false;
        self.post().await
    }

    async fn turns(&mut self, link: &mut Link) -> Result<(), Failure> {
        for _ in 0..MAX_TURNS {
            let reply = self.request().await?;
            let turn = self.dialect.read(reply).ok_or_else(|| Failure::passing("the AI sent an unexpected answer"))?;
            if turn.is_declined {
                return Err(Failure::rejected("the AI declined this request"));
            }
            if turn.is_cut_off {
                return Err(Failure::passing(TOO_LONG));
            }
            let is_silent = turn.text.trim().is_empty();
            if is_silent && turn.calls.is_empty() {
                return Err(Failure::passing("the AI sent an empty answer"));
            }
            if !is_silent {
                link.emit(ChatEvent::Text(turn.text));
            }
            let is_last = turn.calls.is_empty();
            let mut results = Vec::new();
            for call in turn.calls {
                let arguments = if call.arguments.trim().is_empty() { "{}" } else { &call.arguments };
                let result = serde_json::from_str(arguments)
                    .map_err(|e| format!("invalid arguments: {e}"))
                    .and_then(|args| link.run_tool(&call.name, args));
                results.push((call, result));
                // Gives a stop request the chance to arrive between two tools.
                tokio::task::yield_now().await;
            }
            // Added together, because a call without its result makes the next request fail.
            self.history.extend(turn.items);
            self.history.extend(self.dialect.results(results, self.sees_pictures));
            if is_last {
                return Ok(());
            }
        }
        Err(Failure::passing(turn_limit()))
    }
}

impl Engine for Compatible {
    async fn answer(&mut self, prompt: String, link: &mut Link) -> Result<(), String> {
        // After a stop, the last answer is missing, and some services insist on taking turns.
        if self.history.last().is_some_and(|m| m["role"] != "assistant") {
            self.history.push(json!({ "role": "assistant", "content": "(stopped)" }));
        }
        let before = self.history.len();
        self.history.push(json!({ "role": "user", "content": prompt }));
        self.turns(link).await.map_err(|e| {
            if e.is_rejected {
                // It would make the next request fail, too.
                self.history.truncate(before);
            }
            e.text
        })
    }
}
