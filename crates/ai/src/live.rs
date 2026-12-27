//! Connection between the open editor and a separate MCP process.
//!
//! The editor listens on a random local port and stores port and secret in the user's
//! data folder. Requests and answers are single JSON lines.

use crate::tools::{ToolOutput, Toolbox};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use polyonga_core::log;
use polyonga_core::paths::{data_dir, write_atomic};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const MAX_REQUEST: u64 = 32 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Serialize, Deserialize)]
struct Endpoint {
    port: u16,
    token: String,
}

#[derive(Serialize, Deserialize)]
struct Request {
    token: String,
    tool: String,
    args: Value,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Response {
    Ok { text: String, png: Option<String> },
    Error(String),
}

fn endpoint_file() -> PathBuf {
    data_dir().join("live.json")
}

/// 128 random bits; the standard library seeds its hashers from the operating system.
fn random_token() -> String {
    let part = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", part(), part())
}

/// Accepts tool calls while the editor is open.
pub struct LiveServer {
    token: String,
    port: u16,
    is_closed: Arc<AtomicBool>,
}

impl LiveServer {
    /// `on_change` runs after every call so that the editor can redraw.
    pub fn start(toolbox: Toolbox, on_change: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| format!("live connection: {e}"))?;
        let port = listener.local_addr().map_err(|e| format!("live connection: {e}"))?.port();
        let token = random_token();
        let endpoint = serde_json::to_vec(&Endpoint { port, token: token.clone() }).map_err(|e| e.to_string())?;
        write_atomic(&endpoint_file(), &endpoint)?;
        let toolbox = Arc::new(Mutex::new(toolbox));
        let on_change = Arc::new(on_change);
        let secret = token.clone();
        let is_closed = Arc::new(AtomicBool::new(false));
        let closed = is_closed.clone();
        std::thread::Builder::new()
            .name("live-server".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    if closed.load(Ordering::Acquire) {
                        return;
                    }
                    let (toolbox, on_change, secret) = (toolbox.clone(), on_change.clone(), secret.clone());
                    std::thread::spawn(move || {
                        if let Err(e) = answer(stream, &secret, &toolbox) {
                            log::write(format!("live connection: {e}"));
                        }
                        on_change();
                    });
                }
            })
            .map_err(|e| format!("live connection: {e}"))?;
        Ok(Self { token, port, is_closed })
    }
}

impl Drop for LiveServer {
    fn drop(&mut self) {
        self.is_closed.store(true, Ordering::Release);
        // The thread waits for a connection and only then sees that it has to end.
        if let Err(e) = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, self.port).into(), Duration::from_secs(1)) {
            log::write(format!("live connection: {e}"));
        }
        // Another editor window may have replaced the file in the meantime.
        if read_endpoint().is_some_and(|e| e.token == self.token)
            && let Err(e) = std::fs::remove_file(endpoint_file())
        {
            log::write(format!("live connection: {e}"));
        }
    }
}

fn answer(stream: TcpStream, secret: &str, toolbox: &Mutex<Toolbox>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let mut line = String::new();
    BufReader::new((&stream).take(MAX_REQUEST)).read_line(&mut line)?;
    let response = match serde_json::from_str::<Request>(&line) {
        Ok(request) if request.token == secret => {
            let result = toolbox.lock().unwrap_or_else(|p| p.into_inner()).call(&request.tool, request.args);
            match result {
                Ok(out) => Response::Ok { text: out.text, png: out.png.map(|p| BASE64_STANDARD.encode(p)) },
                Err(e) => Response::Error(e),
            }
        }
        Ok(_) => Response::Error("wrong token".into()),
        Err(e) => Response::Error(format!("invalid request: {e}")),
    };
    let mut bytes = serde_json::to_vec(&response)?;
    bytes.push(b'\n');
    (&stream).write_all(&bytes)
}

fn read_endpoint() -> Option<Endpoint> {
    serde_json::from_slice(&std::fs::read(endpoint_file()).ok()?).ok()
}

/// Runs a tool in the open editor. `None` when no editor is running.
pub fn call_editor(tool: &str, args: &Value) -> Option<Result<ToolOutput, String>> {
    let endpoint = read_endpoint()?;
    let address = (Ipv4Addr::LOCALHOST, endpoint.port).into();
    // A refused connection means that the file is left over from a crash.
    let stream = TcpStream::connect_timeout(&address, Duration::from_secs(2)).ok()?;
    Some(exchange(&stream, Request { token: endpoint.token, tool: tool.into(), args: args.clone() }))
}

fn exchange(mut stream: &TcpStream, request: Request) -> Result<ToolOutput, String> {
    let fail = |e: &dyn std::fmt::Display| format!("the editor did not answer: {e}");
    stream.set_read_timeout(Some(TIMEOUT)).map_err(|e| fail(&e))?;
    let mut bytes = serde_json::to_vec(&request).map_err(|e| fail(&e))?;
    bytes.push(b'\n');
    stream.write_all(&bytes).map_err(|e| fail(&e))?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).map_err(|e| fail(&e))?;
    match serde_json::from_str(&line).map_err(|e| fail(&e))? {
        Response::Ok { text, png } => {
            let png = png.map(|p| BASE64_STANDARD.decode(p)).transpose().map_err(|e| fail(&e))?;
            Ok(ToolOutput { text, png })
        }
        Response::Error(e) => Err(e),
    }
}
