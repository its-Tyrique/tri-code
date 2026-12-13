use serde::Deserialize;
use serde_json::{Value, json};

use super::{Outcome, WindowId, window_in_project, window_property};
use crate::models::Window;
use crate::services::terminals::Terminals;

pub const NAME: &str = "read";

const DEFAULT_LINES: usize = 40;
const MAX_LINES: usize = 2000;

#[derive(Deserialize)]
pub struct Input {
    window: WindowId,
    /// A whole number an agent may write as 40 or 40.0.
    lines: Option<f64>,
}

pub fn spec() -> Value {
    super::spec(
        NAME,
        "Read the last lines of a window's output.",
        json!({
            "type": "object",
            "properties": {
                "window": window_property(),
                "lines": { "type": "integer", "description": "How many lines (default 40, max 2000)." }
            },
            "required": ["window"]
        }),
        true,
        false,
    )
}

pub async fn handle(caller: &Window, input: Input) -> Outcome {
    let window = match window_in_project(caller, &input.window).await? {
        Ok(window) => window,
        Err(problem) => return Ok(Err(problem)),
    };
    let Some(key) = window.terminal_key() else {
        return Ok(Err(format!(
            "window {} ({}) has no terminal output",
            window.id,
            window.title()
        )));
    };
    let lines = input
        .lines
        .map_or(DEFAULT_LINES, |lines| lines as usize)
        .clamp(1, MAX_LINES);

    let terminals = laravel::resolve::<Terminals>().await?;
    let snapshot = match terminals.snapshot(&key).await {
        Ok(Some(snapshot)) => snapshot,
        Ok(None) => {
            return Ok(Ok(
                "(its terminal isn't running: it starts when the window is shown)".into()
            ));
        }
        Err(error) => return Ok(Err(error.to_string())),
    };

    let text = last_lines(&plain(&snapshot.output), lines);
    Ok(Ok(if text.is_empty() {
        "(no output yet)".into()
    } else {
        text
    }))
}

/// Plain text from terminal bytes: CSI, OSC and two-character escapes removed, carriage returns
/// dropped. An agent reads text, not colours and cursor moves.
pub fn plain(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(char) = chars.next() {
        if char != '\x1b' {
            out.push(char);
            continue;
        }
        match chars.peek() {
            // CSI: parameters, then a final byte from @ to ~...
            Some('[') => {
                chars.next();
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
            // OSC: up to BEL or ESC \...
            Some(']') => {
                chars.next();
                while let Some(next) = chars.next() {
                    if next == '\x07' {
                        break;
                    }
                    if next == '\x1b' {
                        chars.next();
                        break;
                    }
                }
            }
            Some(_) => {
                chars.next();
            }
            None => {}
        }
    }
    out.retain(|char| char != '\r');
    out
}

/// The last `count` lines of `text`, without trailing blank lines.
pub fn last_lines(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.trim_end().split('\n').collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_titles_and_carriage_returns_are_stripped() {
        let bytes = b"\x1b]0;title\x07\x1b[1;32mready\x1b[0m on :5173\r\n";
        assert_eq!(plain(bytes), "ready on :5173\n");
    }

    #[test]
    fn the_last_lines_leave_out_trailing_blank_ones() {
        assert_eq!(last_lines("a\nb\nc\n\n", 2), "b\nc");
        assert_eq!(last_lines("a", 40), "a");
    }
}
