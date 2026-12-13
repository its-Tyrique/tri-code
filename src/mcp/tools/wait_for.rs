use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use super::read::{DEFAULT_LINES, NOT_RUNNING, screen_lines, shown, terminal_key};
use super::{Outcome, WindowId, window_property};
use crate::models::Window;
use crate::services::terminals::{Snapshot, Terminals};

pub const NAME: &str = "wait_for";

const DEFAULT_TIMEOUT: f64 = 60.0;
const MAX_TIMEOUT: f64 = 300.0;
const POLL: Duration = Duration::from_millis(250);

#[derive(Deserialize)]
pub struct Input {
    window: WindowId,
    pattern: String,
    timeout_secs: Option<f64>,
}

pub fn spec() -> Value {
    super::spec(
        NAME,
        "Wait until a window prints text containing a pattern, or the timeout. Only output after the call counts. Answers \"matched\" or \"timed out without a match\", then the window's last lines.",
        json!({
            "type": "object",
            "properties": {
                "window": window_property(),
                "pattern": { "type": "string", "description": "Text to look for." },
                "timeout_secs": { "type": "number", "description": "Seconds to wait (default 60, max 300)." }
            },
            "required": ["window", "pattern"]
        }),
        true,
        false,
    )
}

pub async fn handle(caller: &Window, input: Input) -> Outcome {
    if input.pattern.is_empty() {
        return Ok(Err("pattern is empty".into()));
    }
    let key = match terminal_key(caller, &input.window).await? {
        Ok(key) => key,
        Err(problem) => return Ok(Err(problem)),
    };
    let timeout = input.timeout_secs.unwrap_or(DEFAULT_TIMEOUT).clamp(0.0, MAX_TIMEOUT);

    let terminals = laravel::resolve::<Terminals>().await?;
    let start = match terminals.snapshot(&key).await {
        Ok(Some(snapshot)) => snapshot.written,
        Ok(None) => return Ok(Err(NOT_RUNNING.into())),
        Err(error) => return Ok(Err(error.to_string())),
    };

    let deadline = tokio::time::Instant::now() + Duration::from_secs_f64(timeout);
    loop {
        let snapshot = match terminals.snapshot(&key).await {
            Ok(Some(snapshot)) => snapshot,
            Ok(None) => return Ok(Err("its terminal ended before the pattern appeared".into())),
            Err(error) => return Ok(Err(error.to_string())),
        };
        let matched = contains(since(&snapshot, start), &input.pattern, &snapshot);
        if matched || tokio::time::Instant::now() >= deadline {
            let verdict = if matched {
                "matched"
            } else {
                "timed out without a match"
            };
            let screen = screen_lines(&snapshot.output, snapshot.rows, snapshot.cols);
            return Ok(Ok(format!("{verdict}\n{}", shown(&screen, DEFAULT_LINES))));
        }
        tokio::time::sleep(POLL).await;
    }
}

/// The bytes `snapshot` holds that the terminal printed after it had printed `start` in all.
fn since(snapshot: &Snapshot, start: u64) -> &[u8] {
    let fresh = usize::try_from(snapshot.written.saturating_sub(start)).unwrap_or(usize::MAX);
    &snapshot.output[snapshot.output.len().saturating_sub(fresh)..]
}

/// Whether `pattern` shows in `fresh` output, laid out as the terminal's screen would lay it out.
fn contains(fresh: &[u8], pattern: &str, snapshot: &Snapshot) -> bool {
    !fresh.is_empty()
        && screen_lines(fresh, snapshot.rows, snapshot.cols)
            .iter()
            .any(|line| line.contains(pattern))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(output: &[u8], written: u64) -> Snapshot {
        Snapshot {
            output: output.to_vec(),
            written,
            rows: 24,
            cols: 80,
        }
    }

    #[test]
    fn only_bytes_printed_after_the_start_are_fresh() {
        let now = snapshot(b"old ready\r\nnew ready\r\n", 1_000);
        assert_eq!(since(&now, 989), b"new ready\r\n");
        assert_eq!(since(&now, 1_000), b"");
    }

    #[test]
    fn more_fresh_output_than_the_scrollback_holds_is_all_of_it() {
        let now = snapshot(b"tail", 1_000_000);
        assert_eq!(since(&now, 0), b"tail");
    }

    #[test]
    fn a_pattern_matches_text_drawn_with_colours_and_cursor_moves() {
        let now = snapshot(b"", 0);
        assert!(contains(b"\x1b[2K\r\x1b[32mtests passed\x1b[0m", "tests passed", &now));
        assert!(!contains(b"tests failed", "tests passed", &now));
    }
}
