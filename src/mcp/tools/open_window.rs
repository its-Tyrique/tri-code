use serde::Deserialize;
use serde_json::{Value, json};

use super::Outcome;
use crate::actions;
use crate::config::commands::{self, COMMANDS};
use crate::models::{Project, Window, WindowKind, WindowOpener};
use crate::services::execution;
use crate::services::page_events::{PageEvent, PageEvents};
use crate::services::terminals::Terminals;

pub const NAME: &str = "open_window";

#[derive(Deserialize)]
pub struct Input {
    command: String,
}

pub fn spec() -> Value {
    let names: Vec<&str> = COMMANDS.iter().map(|command| command.name).collect();
    super::spec(
        NAME,
        &format!(
            "Open a terminal window in this project running one of its Commands, such as a dev server or another agent. Returns the window id. The window runs in the project folder. Commands: {}.",
            names.join(", ")
        ),
        json!({
            "type": "object",
            "properties": {
                "command": { "type": "string", "description": "The Command's name, as the New Window menu shows it." }
            },
            "required": ["command"]
        }),
        false,
        false,
    )
}

/// Opens the Window and starts its Terminal at once, so the agent can send to it and read it before
/// the user ever looks; then tells the page (ADR 0004).
pub async fn handle(caller: &Window, input: Input) -> Outcome {
    let Some(command) = command_named(&input.command) else {
        let names: Vec<&str> = COMMANDS.iter().map(|command| command.name).collect();
        return Ok(Err(format!(
            "no Command \"{}\" in this project; it has {}",
            input.command.trim(),
            names.join(", ")
        )));
    };
    let Some(project) = Project::find(caller.project_id).await? else {
        return Ok(Err("this window's project is gone".into()));
    };

    let window = actions::windows::open(
        &project,
        WindowKind::Terminal,
        Some(command.id.to_owned()),
        WindowOpener::Agent,
    )
    .await?;
    if let Err(problem) = start_terminal(&window).await {
        return Ok(Err(format!(
            "opened window {} but its terminal didn't start: {problem}",
            window.id
        )));
    }
    laravel::resolve::<PageEvents>().await?.tell(PageEvent::CanvasChanged {
        project_id: project.id,
        closing: None,
    });

    Ok(Ok(format!("opened {} as window {}", window.title(), window.id)))
}

/// The Command an agent named, by name or id, in any case.
fn command_named(name: &str) -> Option<&'static commands::Command> {
    let name = name.trim();
    COMMANDS
        .iter()
        .find(|command| command.name.eq_ignore_ascii_case(name) || command.id.eq_ignore_ascii_case(name))
}

/// Starts the Window's Terminal at the size a new one gets; the page resizes it when it attaches.
pub(super) async fn start_terminal(window: &Window) -> laravel::Result<()> {
    let key = window.terminal_key().expect("a terminal Window has a Terminal");
    let shell = execution::window_shell(window).await?;
    let terminals = laravel::resolve::<Terminals>().await?;
    terminals.attach(&key, shell, 80, 24).await?;

    Ok(())
}
