use serde::Deserialize;
use serde_json::{Value, json};

use super::Outcome;
use crate::models::Window;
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

/// Shows the notice on every open page. With none open, the agent hears nobody saw it.
pub async fn handle(caller: &Window, input: Input) -> Outcome {
    let message = input.message.split_whitespace().collect::<Vec<_>>().join(" ");
    if message.is_empty() {
        return Ok(Err("message is empty".into()));
    }
    if message.chars().count() > MAX_CHARS {
        return Ok(Err(format!("message is longer than {MAX_CHARS} characters")));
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
