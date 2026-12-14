//! The tools agents call, one file each: a typed `Input`, a `spec()` with its JSON schema and hints
//! (`readOnlyHint`, `destructiveHint`), and `handle`, which acts for the calling Window.

pub mod close_window;
pub mod create_worktree;
pub mod list_windows;
pub mod notify;
pub mod open_window;
pub mod read;
pub mod send;
pub mod status;
pub mod wait_for;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::models::{Window, WindowOpener};

/// What a tool answers: text the agent reads, or a failure it reads (bad arguments, a Window it
/// can't see). The outer `laravel::Result` is the app's own failure.
pub type Outcome = laravel::Result<Result<String, String>>;

/// Every tool, as `tools/list` shows them.
pub fn specs() -> Vec<Value> {
    vec![
        list_windows::spec(),
        status::spec(),
        read::spec(),
        wait_for::spec(),
        open_window::spec(),
        send::spec(),
        close_window::spec(),
        notify::spec(),
        create_worktree::spec(),
    ]
}

/// Runs the tool `name` for `caller`.
pub async fn call(name: &str, arguments: Value, caller: &Window) -> Outcome {
    match name {
        list_windows::NAME => list_windows::handle(caller).await,
        status::NAME => match input(arguments) {
            Ok(input) => status::handle(caller, input).await,
            Err(problem) => Ok(Err(problem)),
        },
        read::NAME => match input(arguments) {
            Ok(input) => read::handle(caller, input).await,
            Err(problem) => Ok(Err(problem)),
        },
        wait_for::NAME => match input(arguments) {
            Ok(input) => wait_for::handle(caller, input).await,
            Err(problem) => Ok(Err(problem)),
        },
        open_window::NAME => match input(arguments) {
            Ok(input) => open_window::handle(caller, input).await,
            Err(problem) => Ok(Err(problem)),
        },
        send::NAME => match input(arguments) {
            Ok(input) => send::handle(caller, input).await,
            Err(problem) => Ok(Err(problem)),
        },
        close_window::NAME => match input(arguments) {
            Ok(input) => close_window::handle(caller, input).await,
            Err(problem) => Ok(Err(problem)),
        },
        notify::NAME => match input(arguments) {
            Ok(input) => notify::handle(caller, input).await,
            Err(problem) => Ok(Err(problem)),
        },
        create_worktree::NAME => match input(arguments) {
            Ok(input) => create_worktree::handle(caller, input).await,
            Err(problem) => Ok(Err(problem)),
        },
        other => Ok(Err(format!("unknown tool {other}"))),
    }
}

/// A tool's typed input, or why the agent's arguments don't fit it.
pub fn input<T: DeserializeOwned>(arguments: Value) -> Result<T, String> {
    serde_json::from_value(arguments).map_err(|error| format!("invalid arguments: {error}"))
}

/// A tool's entry in `tools/list`.
fn spec(name: &str, description: &str, input_schema: Value, read_only: bool, destructive: bool) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": input_schema,
        "annotations": { "readOnlyHint": read_only, "destructiveHint": destructive },
    })
}

/// The schema of the `window` argument most tools take.
fn window_property() -> Value {
    json!({ "type": "integer", "description": "The window id, from list_windows or open_window." })
}

/// A window id as an agent sends it: a number, or a number written as a string.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum WindowId {
    Number(u64),
    Text(String),
}

impl WindowId {
    fn value(&self) -> Option<u64> {
        match self {
            WindowId::Number(id) => Some(*id),
            WindowId::Text(text) => text.trim().parse().ok(),
        }
    }
}

/// The Window `id` names, when it is in the caller's Project. Another Project's Window is answered
/// as missing, so a token can't even learn that it exists.
async fn window_in_project(caller: &Window, id: &WindowId) -> laravel::Result<Result<Window, String>> {
    let missing = || {
        let shown = match id {
            WindowId::Number(id) => id.to_string(),
            WindowId::Text(text) => text.clone(),
        };
        format!("no window {shown} in this project")
    };
    let Some(id) = id.value() else {
        return Ok(Err(missing()));
    };

    Ok(match Window::find(id).await? {
        Some(window) if window.project_id == caller.project_id => Ok(window),
        _ => Err(missing()),
    })
}

/// "you" or "an agent", as the agent reads who opened a Window.
fn opener(window: &Window) -> &'static str {
    match window.opened_by {
        WindowOpener::User => "you",
        WindowOpener::Agent => "an agent",
    }
}
