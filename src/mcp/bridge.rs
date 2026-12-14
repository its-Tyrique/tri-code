//! The stdio bridge: the app's own executable run with `--mcp` is an MCP server over stdio that
//! passes each message on to the Agent Listener, for agents that can't be given an address that
//! changes, such as pi, or claude typed into a shell. It reads the Terminal's `TRICODE_URL` and
//! `TRICODE_TOKEN`. Ported from the old app's `agents/bridge.rs`.

use std::io::Write;
use std::time::Duration;

// The framework's client only runs inside the booted app; the bridge is a small process of its own...
use laravel::http::client::reqwest::Client;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::task::JoinSet;

use crate::mcp::servers::agents::{self, NAME};
use crate::services::agent_listener::{MCP_PATH, SESSIONS_PATH};

pub const FLAG: &str = "--mcp";
/// claude's `SessionStart` hook: reports the session id to the app (`run_session_hook`).
pub const SESSION_HOOK_FLAG: &str = "--session-hook";

const OUTSIDE: &str = "Not in a tri-code terminal, so there are no tools here.";

/// Longer than the longest call, a `wait_for` of 300 seconds.
const CALL_TIMEOUT: Duration = Duration::from_secs(330);

/// Whether this process was started as the bridge.
pub fn requested() -> bool {
    std::env::args_os().nth(1).is_some_and(|arg| arg == FLAG)
}

/// Whether this process was started as claude's session hook.
pub fn hook_requested() -> bool {
    std::env::args_os().nth(1).is_some_and(|arg| arg == SESSION_HOOK_FLAG)
}

/// `--session-hook`: reads the `SessionStart` event claude gives on stdin and reports its session id
/// to the app as this Terminal's Window. A failure must never get in claude's way, so it is quiet.
pub fn run_session_hook() {
    let mut event = String::new();
    let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut event);
    let (Some(terminal), Some(id)) = (Terminal::from_env(), session_id_in(&event)) else {
        return;
    };

    let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
        return;
    };
    runtime.block_on(async {
        let Some(http) = client(Duration::from_secs(3)) else {
            return;
        };
        let body = json!({ "id": id }).to_string();
        let _ = terminal.send(&http, SESSIONS_PATH, body).await;
    });
}

fn session_id_in(event: &str) -> Option<String> {
    let event = serde_json::from_str::<Value>(event).ok()?;
    event.get("session_id")?.as_str().map(str::to_owned)
}

/// The client both run on: never through a proxy, since the address is this machine's and the token
/// is no one else's.
fn client(timeout: Duration) -> Option<Client> {
    // reqwest is built without a crypto provider, and won't build a client, even for plain HTTP,
    // until one is installed: the booted app installs this one...
    // ...deprecated only for lacking post-quantum key exchange, which plain HTTP on loopback never uses.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    Client::builder()
        .timeout(timeout)
        .connect_timeout(Duration::from_secs(2).min(timeout))
        .no_proxy()
        .build()
        .ok()
}

/// Runs the bridge until the agent closes stdin. Each message gets a task, so a long `wait_for`
/// doesn't hold up the others.
pub fn run() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("the bridge needs a runtime");
    runtime.block_on(relay());
}

async fn relay() {
    let terminal = Terminal::from_env();
    if terminal.is_none() {
        eprintln!("tri-code: {OUTSIDE} TRICODE_URL and TRICODE_TOKEN are only set in a tri-code terminal.");
    }
    let http = client(CALL_TIMEOUT).expect("the bridge needs an HTTP client");

    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut calls = JoinSet::new();
    while let Ok(Some(line)) = lines.next_line().await {
        if line.trim().is_empty() {
            continue;
        }
        let (terminal, http) = (terminal.clone(), http.clone());
        calls.spawn(async move {
            let send = |body: String| async {
                match &terminal {
                    Some(terminal) => terminal.post(&http, body).await,
                    None => Err(OUTSIDE.to_string()),
                }
            };
            if let Some(answer) = reply(&line, terminal.is_some(), send).await {
                let mut stdout = std::io::stdout().lock();
                let _ = writeln!(stdout, "{answer}").and_then(|()| stdout.flush());
            }
        });
    }
    while calls.join_next().await.is_some() {}
}

/// Where this Terminal's agent reaches the app.
#[derive(Clone)]
struct Terminal {
    url: String,
    token: String,
}

impl Terminal {
    fn from_env() -> Option<Self> {
        let get = |key: &str| std::env::var(key).ok().filter(|value| !value.is_empty());
        Some(Self {
            url: get("TRICODE_URL")?,
            token: get("TRICODE_TOKEN")?,
        })
    }

    async fn post(&self, http: &Client, body: String) -> Result<String, String> {
        self.send(http, MCP_PATH, body).await
    }

    async fn send(&self, http: &Client, path: &str, body: String) -> Result<String, String> {
        let response = http
            .post(format!("{}{path}", self.url))
            .bearer_auth(&self.token)
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await
            .map_err(|error| format!("tri-code isn't answering: {error}"))?;

        if response.status() == 401 {
            return Err("tri-code doesn't know this terminal's token; was its Window closed?".into());
        }
        response
            .text()
            .await
            .map_err(|error| format!("tri-code's answer was cut off: {error}"))
    }
}

/// The answer to one line from the agent, or `None` for a notification, which gets none.
async fn reply<F, Fut>(line: &str, is_inside: bool, send: F) -> Option<String>
where
    F: FnOnce(String) -> Fut,
    Fut: Future<Output = Result<String, String>>,
{
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return Some(agents::error(&Value::Null, agents::PARSE_ERROR, "parse error").to_string());
    };
    let id = message.get("id")?;
    if !is_inside {
        return Some(without_tools(&message).to_string());
    }

    match send(line.to_string()).await {
        // The answer must be one line, so it is written out again from its JSON...
        Ok(body) => match serde_json::from_str::<Value>(&body) {
            Ok(answer) => Some(answer.to_string()),
            Err(_) if body.trim().is_empty() => None,
            Err(_) => Some(agents::error(id, INTERNAL_ERROR, "tri-code's answer wasn't JSON").to_string()),
        },
        Err(problem) => Some(agents::error(id, INTERNAL_ERROR, &problem).to_string()),
    }
}

const INTERNAL_ERROR: i64 = -32603;

/// Outside a tri-code terminal: a working server with no tools, rather than one that failed to start,
/// since an agent set up for every folder starts it everywhere.
fn without_tools(message: &Value) -> Value {
    let id = &message["id"];
    match message["method"].as_str().unwrap_or_default() {
        "initialize" => agents::result(
            id,
            json!({
                "protocolVersion": message["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": NAME, "version": env!("CARGO_PKG_VERSION") },
                "instructions": OUTSIDE,
            }),
        ),
        "ping" => agents::result(id, json!({})),
        "tools/list" => agents::result(id, json!({ "tools": [] })),
        _ => agents::error(id, agents::METHOD_NOT_FOUND, OUTSIDE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"{"jsonrpc":"2.0","id":7,"method":"tools/list"}"#;

    fn json_of(answer: Option<String>) -> Value {
        serde_json::from_str(&answer.unwrap()).unwrap()
    }

    async fn unsent(_: String) -> Result<String, String> {
        panic!("nothing is sent outside a terminal")
    }

    #[tokio::test]
    async fn outside_a_terminal_it_is_a_server_with_no_tools() {
        let list = json_of(reply(LIST, false, unsent).await);
        assert_eq!((&list["id"], &list["result"]["tools"]), (&json!(7), &json!([])));

        let call = r#"{"id":8,"method":"tools/call","params":{"name":"read"}}"#;
        assert_eq!(json_of(reply(call, false, unsent).await)["error"]["message"], OUTSIDE);
    }

    #[tokio::test]
    async fn an_answer_is_passed_back_on_one_line() {
        let answer = reply(LIST, true, |_| async {
            Ok("{\n \"id\": 7,\n \"result\": {}\n}".to_string())
        })
        .await;
        assert!(!answer.unwrap().contains('\n'));
    }

    #[tokio::test]
    async fn an_app_that_is_gone_is_an_error_for_that_call() {
        let answer = json_of(reply(LIST, true, |_| async { Err("gone".to_string()) }).await);
        assert_eq!(
            (&answer["id"], &answer["error"]["message"]),
            (&json!(7), &json!("gone"))
        );
    }

    #[tokio::test]
    async fn notifications_get_no_answer_and_noise_gets_a_parse_error() {
        let notification = r#"{"method":"notifications/initialized"}"#;
        assert!(
            reply(notification, true, |_| async { Ok(String::new()) })
                .await
                .is_none()
        );
        assert_eq!(
            json_of(reply("nope", true, unsent).await)["error"]["code"],
            agents::PARSE_ERROR
        );
    }
}
