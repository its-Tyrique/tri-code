use serde::Deserialize;
use serde_json::{Value, json};

use super::{Outcome, WindowId, window_in_project, window_property};
use crate::actions;
use crate::models::{Window, WindowOpener};
use crate::services::page_events::{PageEvent, PageEvents};
use crate::services::terminals::Terminals;

pub const NAME: &str = "close_window";

#[derive(Deserialize)]
pub struct Input {
    window: WindowId,
}

pub fn spec() -> Value {
    super::spec(
        NAME,
        "Close a window that an agent opened, ending what runs in it. Windows the user opened are not closed by agents.",
        json!({
            "type": "object",
            "properties": { "window": window_property() },
            "required": ["window"]
        }),
        false,
        true,
    )
}

pub async fn handle(caller: &Window, input: Input) -> Outcome {
    let window = match window_in_project(caller, &input.window).await? {
        Ok(window) => window,
        Err(problem) => return Ok(Err(problem)),
    };
    if window.opened_by == WindowOpener::User {
        return Ok(Err(format!(
            "the user opened window {} ({}); an agent can only close windows an agent opened",
            window.id,
            window.title()
        )));
    }

    let events = laravel::resolve::<PageEvents>().await?;
    let project_id = window.project_id;
    let closed = format!("closed window {} ({})", window.id, window.title());
    events.tell(PageEvent::CanvasChanged {
        project_id,
        closing: Some(window.id),
    });
    actions::windows::close(window, &*laravel::resolve::<Terminals>().await?).await?;
    events.tell(PageEvent::CanvasChanged {
        project_id,
        closing: None,
    });

    Ok(Ok(closed))
}
