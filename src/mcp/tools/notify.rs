use serde::Deserialize;
use serde_json::{Value, json};

use super::Outcome;
use crate::actions;
use crate::models::Window;
use crate::services::app_window::AppWindow;
use crate::services::page_events::{PageEvent, PageEvents};

pub const NAME: &str = "notify";

const MAX_CHARS: usize = 300;

#[derive(Deserialize)]
pub struct Input {
    message: String,
}

pub fn spec() -> Value {
    super::spec(
        NAME,
        "Show the user a short message in tri-code, such as that you are done or need them. It names this window.",
        json!({
            "type": "object",
            "properties": {
                "message": { "type": "string", "description": "What to tell the user, in one line (at most 300 characters)." }
            },
            "required": ["message"]
        }),
        false,
        false,
    )
}

/// With tri-code in the background, shows the notice as a notification from the OS, whose click puts the
/// Window in front. Otherwise shows it on every open page; with none open, the agent hears nobody saw it.
pub async fn handle(caller: &Window, input: Input) -> Outcome {
    let message = input.message.split_whitespace().collect::<Vec<_>>().join(" ");
    if message.is_empty() {
        return Ok(Err("message is empty".into()));
    }
    if message.chars().count() > MAX_CHARS {
        return Ok(Err(format!("message is longer than {MAX_CHARS} characters")));
    }

    if let Some(shell) = laravel::resolve::<AppWindow>().await?.in_background() {
        let clicked = shell.notify(&caller.title(), &message);
        let window_id = caller.id;
        laravel::task::spawn(async move {
            if clicked.await.is_ok() {
                shell.bring_forward();
                if let Err(error) = actions::windows::show(window_id).await {
                    tracing::warn!(%error, window_id, "could not show the Window a notification named");
                }
            }
        });
        return Ok(Ok("shown as a notification".into()));
    }

    let seen_by = laravel::resolve::<PageEvents>().await?.tell(PageEvent::Notice {
        project_id: caller.project_id,
        window_id: caller.id,
        from: caller.title(),
        message,
    });

    Ok(Ok(if seen_by > 0 {
        "shown".into()
    } else {
        "tri-code isn't open, so nobody saw it".into()
    }))
}
