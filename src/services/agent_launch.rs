//! What a Window's agent is started with, so a new process carries on where the last one was: when
//! the Terminal Host couldn't keep the process (a reboot, a power cut, a host from another version).
//! Ported from the old app's `agents/resume.rs`.
//!
//! claude's session id can change within a Window (`/clear`), so a `SessionStart` hook reports it
//! (`desktop --session-hook`, `POST /sessions`): `--settings` adds the hook to this launch only,
//! without touching the user's own settings, and neither a claude typed into a shell nor one an
//! agent starts inherits it. pi takes an id up front and creates or reopens that session.

use laravel::model::update;

use crate::config::commands::Command;
use crate::mcp::bridge;
use crate::models::{AgentSession, Window};
use crate::services::agent_listener::MCP_PATH;
use crate::services::agent_registration;
use crate::services::execution::quote;

/// The Command's line for `window`, with what resumes its agent. `connects`: a claude on Local with
/// an Agent Listener, which is given the app's MCP server and the session hook. A pi with no session
/// yet is given a new one, which its Window keeps.
pub async fn command_line(window: &Window, command: &Command, connects: bool) -> laravel::Result<String> {
    match command.id {
        "claude" if connects => Ok(claude_line(command.command, window.resumable_session().as_ref())),
        "pi" => {
            if let Some(from) = window.agent_fork.as_deref().and_then(AgentSession::parse) {
                return fork_line(window, command.command, &from).await;
            }
            let session = match window.resumable_session() {
                Some(session) => session,
                None => keep_new_session(window).await?,
            };
            Ok(format!("{} --session-id {}", command.command, session.as_str()))
        }
        _ => Ok(command.command.to_owned()),
    }
}

/// claude with the app's server and the hook, resuming `session` when there is one. `--mcp-config`
/// takes every word up to the next flag, so `--settings` follows it.
pub fn claude_line(claude: &str, session: Option<&AgentSession>) -> String {
    let mut line = format!(
        "{claude} --mcp-config {} --settings {}",
        quote(&mcp_config()),
        quote(&hook_settings()),
    );
    if let Some(session) = session {
        line.push_str(&format!(" --resume {}", session.as_str()));
    }
    line
}

/// The app's MCP server as claude reads it from `--mcp-config`, so a claude the app starts has the
/// tools without Agent Registration. claude fills in the Terminal's own address and token. Without
/// the timeout (ms) it gives up on a call after a minute; `wait_for` takes up to five.
pub fn mcp_config() -> String {
    serde_json::json!({
        "mcpServers": { agent_registration::NAME: {
            "type": "http",
            "url": format!("${{TRICODE_URL}}{MCP_PATH}"),
            "headers": { "Authorization": "Bearer ${TRICODE_TOKEN}" },
            "timeout": 400_000,
        } }
    })
    .to_string()
}

/// The settings that add the session hook: this executable and its flag apart, so claude starts it
/// with no shell in between.
pub fn hook_settings() -> String {
    let exe = std::env::current_exe()
        .map(|exe| exe.to_string_lossy().into_owned())
        .unwrap_or_default();
    serde_json::json!({
        "hooks": { "SessionStart": [{ "hooks": [{
            "type": "command",
            "command": exe,
            "args": [bridge::SESSION_HOOK_FLAG],
            "timeout": 5,
        }] }] }
    })
    .to_string()
}

/// What pi is told first when it restarts in a new Worktree on a fork of its conversation.
pub const FORK_NOTE: &str = "tri-code restarted you in the new worktree to continue this conversation: your working directory is now that worktree. Carry on with what you were doing there.";

/// pi on a fork of `from` under a new id, told why. Once: the fork is cleared, so the next launch
/// resumes the new session.
async fn fork_line(window: &Window, pi: &str, from: &AgentSession) -> laravel::Result<String> {
    let session = AgentSession::generate();
    let mut window = window.clone();
    update!(window {
        agent_session: Some(session.as_str().to_owned()),
        agent_fork: None::<String>,
    })
    .await?;
    Ok(format!(
        "{pi} --fork {} --session-id {} {}",
        from.as_str(),
        session.as_str(),
        crate::services::execution::quote(FORK_NOTE)
    ))
}

async fn keep_new_session(window: &Window) -> laravel::Result<AgentSession> {
    let session = AgentSession::generate();
    let mut window = window.clone();
    update!(window {
        agent_session: Some(session.as_str().to_owned()),
    })
    .await?;
    Ok(session)
}
