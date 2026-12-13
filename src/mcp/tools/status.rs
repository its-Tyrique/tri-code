use serde::Deserialize;
use serde_json::{Value, json};

use super::{Outcome, WindowId, opener, window_in_project, window_property};
use crate::models::Window;

pub const NAME: &str = "status";

#[derive(Deserialize)]
pub struct Input {
    window: WindowId,
}

pub fn spec() -> Value {
    super::spec(
        NAME,
        "Show one window's name and who opened it.",
        json!({ "type": "object", "properties": { "window": window_property() }, "required": ["window"] }),
        true,
        false,
    )
}

pub async fn handle(caller: &Window, input: Input) -> Outcome {
    let window = match window_in_project(caller, &input.window).await? {
        Ok(window) => window,
        Err(problem) => return Ok(Err(problem)),
    };

    Ok(Ok(format!(
        "{} · window {} · opened by {}",
        window.title(),
        window.id,
        opener(&window)
    )))
}
