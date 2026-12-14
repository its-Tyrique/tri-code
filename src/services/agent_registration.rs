//! Agent Registration: whether Claude Code and pi have the app's MCP server in their own configs,
//! and the Settings button that puts it there. A claude the app starts doesn't need it (it gets
//! `--mcp-config`, `claude_mcp_config`); pi, and a claude typed into a shell, do.
//!
//! The server is registered as `tri-code-next` (the app's executable run with `--mcp`, `mcp::bridge`),
//! beside the old app's `tri-code`, which is never touched. Ported from the old app's
//! `agents/agent_setup.rs`.

use std::path::{Path, PathBuf};

use laravel::process::Process;
use laravel::time::ExactDuration;
use serde::Serialize;
use serde_json::Value;

use crate::mcp::bridge;

/// The name the server is registered under, in both agents.
pub const NAME: &str = "tri-code-next";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent {
    Claude,
    Pi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Not registered.
    Missing,
    /// Registered, running this app's executable.
    Registered,
    /// Registered, but running another executable: an old checkout, or a moved app.
    Stale,
}

#[derive(Debug, Serialize)]
pub struct AgentRegistration {
    /// Whether the agent's command is on the login shell's PATH.
    pub present: bool,
    pub state: State,
}

#[derive(Debug, Serialize)]
pub struct Registrations {
    pub claude: AgentRegistration,
    pub pi: AgentRegistration,
}

impl Agent {
    pub const ALL: [Agent; 2] = [Agent::Claude, Agent::Pi];

    fn command(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Pi => "pi",
        }
    }

    /// The agent's own config, which keeps its servers under `mcpServers`.
    fn config(self, home: &Path) -> PathBuf {
        match self {
            Agent::Claude => home.join(".claude.json"),
            Agent::Pi => home.join(".pi").join("agent").join("mcp.json"),
        }
    }

    /// The command lines that register the server, run in order. Claude has no replace, so an
    /// entry at another path is removed first; its failure (nothing to remove) is ignored.
    fn register_lines(self, exe: &Path) -> Vec<String> {
        let exe = quote(&exe.to_string_lossy());
        match self {
            Agent::Claude => vec![
                format!("claude mcp remove --scope user {NAME}"),
                format!("claude mcp add --scope user {NAME} -- {exe} {}", bridge::FLAG),
            ],
            Agent::Pi => vec![format!("pi mcp add {NAME} --exposure direct -- {exe} {}", bridge::FLAG)],
        }
    }
}

/// Where Claude Code and pi stand, read from their own configs: the truth the agents see.
pub async fn status() -> laravel::Result<Registrations> {
    let exe = executable()?;
    let home = std::env::home_dir().unwrap_or_default();
    let of = async |agent: Agent| AgentRegistration {
        present: is_present(agent).await,
        state: state_in(&std::fs::read_to_string(agent.config(&home)).unwrap_or_default(), &exe),
    };

    Ok(Registrations {
        claude: of(Agent::Claude).await,
        pi: of(Agent::Pi).await,
    })
}

/// Registers the server with every agent that is installed, through the agent's own CLI.
pub async fn register() -> Result<(), String> {
    let exe = executable().map_err(|error| error.to_string())?;
    for agent in Agent::ALL {
        if !is_present(agent).await {
            continue;
        }
        let lines = agent.register_lines(Path::new(&exe));
        let (last, before) = lines.split_last().expect("at least one line");
        for line in before {
            let _ = login_shell(line).await;
        }
        login_shell(last).await?;
    }

    Ok(())
}

/// The server's entry in a config, as its command and arguments.
fn entry_in(config: &str) -> Option<(String, Vec<String>)> {
    let config = serde_json::from_str::<Value>(config).ok()?;
    let entry = config.get("mcpServers")?.get(NAME)?;
    let command = entry.get("command").and_then(Value::as_str).unwrap_or_default();
    let args = entry
        .get("args")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();

    Some((command.to_owned(), args))
}

pub fn state_in(config: &str, exe: &str) -> State {
    match entry_in(config) {
        None => State::Missing,
        Some((command, args)) if command == exe && args == [bridge::FLAG] => State::Registered,
        Some(_) => State::Stale,
    }
}

/// The executable agents run: this one, which serves `--mcp` too.
fn executable() -> laravel::Result<String> {
    let exe = std::env::current_exe()?;
    Ok(exe.to_string_lossy().into_owned())
}

async fn is_present(agent: Agent) -> bool {
    login_shell(&format!("command -v {}", agent.command())).await.is_ok()
}

/// Runs `line` in the user's login shell, so the agents are found on the PATH a Terminal has, even
/// when the app was opened from the Finder. The error is what the command said.
async fn login_shell(line: &str) -> Result<String, String> {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let result = Process::new([shell.as_str(), "-l", "-c", line])
        .timeout(ExactDuration::from(std::time::Duration::from_secs(30)))
        .run()
        .await
        .map_err(|error| error.to_string())?;
    if result.successful() {
        return Ok(result.output().into_owned());
    }
    let said = match result.error_output().trim() {
        "" => result.output().trim().to_owned(),
        error => error.to_owned(),
    };

    Err(said)
}

/// A path as one word of a shell line.
fn quote(path: &str) -> String {
    format!("'{}'", path.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = "/Applications/tri-code.app/Contents/MacOS/desktop";

    fn config(command: &str, arg: &str) -> String {
        serde_json::json!({ "mcpServers": { NAME: { "command": command, "args": [arg] } } }).to_string()
    }

    #[test]
    fn no_config_or_no_entry_is_missing() {
        assert_eq!(state_in("", EXE), State::Missing);
        assert_eq!(state_in("{}", EXE), State::Missing);
        assert_eq!(
            state_in(&config("node", "x.mjs").replace(NAME, "tri-code"), EXE),
            State::Missing
        );
    }

    #[test]
    fn an_entry_for_this_executable_is_registered() {
        assert_eq!(state_in(&config(EXE, "--mcp"), EXE), State::Registered);
    }

    #[test]
    fn an_entry_for_another_executable_is_stale() {
        assert_eq!(state_in(&config("/old/desktop", "--mcp"), EXE), State::Stale);
        assert_eq!(state_in(&config(EXE, "--other"), EXE), State::Stale);
    }

    #[test]
    fn the_path_is_one_shell_word() {
        let lines = Agent::Pi.register_lines(Path::new("/My Apps/it's/desktop"));
        assert_eq!(
            lines,
            [r"pi mcp add tri-code-next --exposure direct -- '/My Apps/it'\''s/desktop' --mcp"]
        );
        assert_eq!(Agent::Claude.register_lines(Path::new(EXE)).len(), 2);
    }
}
