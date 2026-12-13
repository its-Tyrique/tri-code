use serde_json::{Value, json};

use super::{Outcome, opener};
use crate::models::Window;

pub const NAME: &str = "list_windows";

pub fn spec() -> Value {
    super::spec(
        NAME,
        "List the windows of this project, including this one, with who opened each.",
        json!({ "type": "object", "properties": {} }),
        true,
        false,
    )
}

/// Every Window of the caller's Project, on every workspace, oldest first.
pub async fn handle(caller: &Window) -> Outcome {
    let windows = Window::query()
        .filter(Window::project_id.eq(caller.project_id))
        .order_by(Window::id)
        .get()
        .await?;

    let lines: Vec<String> = windows
        .iter()
        .map(|window| {
            let this = if window.id == caller.id { "  (this window)" } else { "" };
            format!("{}  {}  opened by {}{this}", window.id, window.title(), opener(window))
        })
        .collect();
    Ok(Ok(lines.join("\n")))
}
