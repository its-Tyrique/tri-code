use serde::Deserialize;
use serde_json::{Value, json};

use super::read::{NOT_RUNNING, terminal_key};
use super::{Outcome, WindowId, window_property};
use crate::models::Window;
use crate::services::terminals::Terminals;

pub const NAME: &str = "send";

#[derive(Deserialize)]
pub struct Input {
    window: WindowId,
    text: String,
    enter: Option<bool>,
}

pub fn spec() -> Value {
    super::spec(
        NAME,
        "Type text into a window. Enter is pressed after it unless enter is false.",
        json!({
            "type": "object",
            "properties": {
                "window": window_property(),
                "text": { "type": "string" },
                "enter": { "type": "boolean", "description": "Press Enter after the text (default true)." }
            },
            "required": ["window", "text"]
        }),
        false,
        false,
    )
}

pub async fn handle(caller: &Window, input: Input) -> Outcome {
    let key = match terminal_key(caller, &input.window).await? {
        Ok(key) => key,
        Err(problem) => return Ok(Err(problem)),
    };
    let mut typed = input.text.into_bytes();
    if input.enter.unwrap_or(true) {
        typed.push(b'\r');
    }

    let terminals = laravel::resolve::<Terminals>().await?;
    Ok(match terminals.write(&key, &typed).await {
        Ok(true) => Ok("sent".into()),
        Ok(false) => Err(NOT_RUNNING.into()),
        Err(error) => Err(error.to_string()),
    })
}
