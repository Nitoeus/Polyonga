//! MCP server for any AI program that supports it, started with `polyonga mcp`.

use crate::tools::{ToolOutput, Toolbox, definitions};
use crate::{SharedSession, live};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use polyonga_render::headless;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation, ListToolsResult,
    PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool, ToolAnnotations,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
use serde_json::Value;
use std::sync::{Arc, Mutex};

pub const INSTRUCTIONS: &str = "Polyonga is a low poly 3D modeling program. When its window is open, your changes \
appear there live and the user can edit them. Without a window you work on a project in memory; save it with \
save_project. Start with get_catalog. Build models from several simple named shapes, keep the parts of one thing in \
one group, use the palette colors, and check the result with render_preview, which shows several sides. \
    Paths are absolute.";

struct Server {
    /// Used while no editor window is open.
    local: Arc<Mutex<Toolbox>>,
}

fn run(local: &Mutex<Toolbox>, name: &str, args: Value) -> Result<ToolOutput, String> {
    if let Some(result) = live::call_editor(name, &args) {
        return result;
    }
    local.lock().unwrap_or_else(|p| p.into_inner()).call(name, args)
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("polyonga", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let tools = definitions().into_iter().map(|def| {
            let (description, input) = def.announced();
            let schema = match input {
                Value::Object(map) => map,
                _ => Default::default(),
            };
            // Without a hint, clients expect that a tool can destroy something.
            let hints = ToolAnnotations::new();
            let tool = Tool::new(def.name, description, Arc::new(schema));
            match def.name == "delete_objects" || def.uses_files {
                true => tool,
                false if def.read_only => tool.with_annotations(hints.read_only(true)),
                false => tool.with_annotations(hints.destructive(false)),
            }
        });
        Ok(ListToolsResult::with_all_items(tools.collect()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let local = self.local.clone();
        let args = request.arguments.map_or(Value::Null, Value::Object);
        // Rendering and the connection to the editor block, so they run on their own thread.
        let result = tokio::task::spawn_blocking(move || run(&local, &request.name, args))
            .await
            .unwrap_or_else(|e| Err(format!("the tool crashed: {e}")));
        Ok(match result {
            Ok(out) => {
                let mut content = vec![ContentBlock::text(out.text)];
                content.extend(out.png.map(|p| ContentBlock::image(BASE64_STANDARD.encode(p), "image/png")));
                CallToolResult::success(content).into()
            }
            Err(e) => CallToolResult::error(vec![ContentBlock::text(e)]).into(),
        })
    }
}

/// Serves MCP on standard input and output until the client disconnects.
pub fn serve() -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    let create_renderer = || {
        let runtime = tokio::runtime::Builder::new_current_thread().build().map_err(|e| e.to_string())?;
        runtime.block_on(headless::renderer())
    };
    let local = Arc::new(Mutex::new(Toolbox::new(SharedSession::default(), create_renderer)));
    runtime.block_on(async {
        let service = Server { local }.serve(rmcp::transport::stdio()).await.map_err(|e| format!("MCP: {e}"))?;
        service.waiting().await.map_err(|e| format!("MCP: {e}"))?;
        Ok(())
    })
}
