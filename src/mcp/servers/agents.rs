use serde_json::{Value, json};

use crate::mcp::tools;
use crate::models::{Project, Window};

/// The name agents know the app by: `tri-code-next` while the old app keeps `tri-code`.
pub const NAME: &str = "tri-code-next";

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;

/// Answers one agent's MCP messages. The agent is its Window: every tool sees only that Window's
/// Project.
pub struct AgentServer {
    caller: Window,
}

impl AgentServer {
    pub fn new(caller: Window) -> Self {
        Self { caller }
    }

    /// The JSON-RPC answer to `message`, or `None` for a notification, which gets none.
    pub async fn answer(&self, message: &Value) -> laravel::Result<Option<Value>> {
        let (Some(id), Some(method)) = (message.get("id"), message["method"].as_str()) else {
            return Ok(None);
        };

        let answer = match method {
            "initialize" => result(id, self.initialized(&message["params"]).await?),
            "ping" => result(id, json!({})),
            "tools/list" => result(id, json!({ "tools": tools::specs() })),
            "tools/call" => result(id, self.call(&message["params"]).await?),
            other => error(id, METHOD_NOT_FOUND, &format!("no method {other}")),
        };
        Ok(Some(answer))
    }

    async fn initialized(&self, params: &Value) -> laravel::Result<Value> {
        let project = Project::find_or_fail(self.caller.project_id).await?;

        Ok(json!({
            "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": NAME, "version": env!("CARGO_PKG_VERSION") },
            "instructions": format!("This terminal is in the tri-code project \"{}\" at {}. When the user asks to create or work in a worktree, call create_worktree here first, not EnterWorktree with a name or git worktree add, then do what its answer says. That keeps the worktree in tri-code's sidebar with the repo's setup, and this window with it.", project.name, project.path),
        }))
    }

    /// A tool's outcome. A failed call is a result the agent can read, not a protocol error.
    async fn call(&self, params: &Value) -> laravel::Result<Value> {
        let name = params["name"].as_str().unwrap_or_default();
        let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));

        let (text, is_error) = match tools::call(name, arguments, &self.caller).await? {
            Ok(text) => (text, false),
            Err(problem) => (problem, true),
        };
        Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": is_error }))
    }
}

pub fn result(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

pub fn error(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}
