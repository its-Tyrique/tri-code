use std::num::NonZeroU16;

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

    let screen = screen_lines(&snapshot.output, snapshot.rows, snapshot.cols);
    let text = last_lines(&screen, lines);
    Ok(Ok(if text.is_empty() {
        "(no output yet)".into()
    } else {
        text
    }))
}

/// The lines a terminal of `rows` by `cols` shows after printing `output`: its scrollback, then its
/// screen, as plain text. A program that draws with cursor moves (Claude, pi) reads as its screen
/// does, not as the stream of moves that drew it.
pub fn screen_lines(output: &[u8], rows: u16, cols: u16) -> Vec<String> {
    let rows = NonZeroU16::new(rows).unwrap_or(NonZeroU16::new(24).expect("24 is not zero"));
    let cols = NonZeroU16::new(cols).unwrap_or(NonZeroU16::new(80).expect("80 is not zero"));
    let mut parser = vt100::Parser::new(rows, cols, MAX_LINES);
    parser.process(output);

    let screen = parser.screen_mut();
    screen.set_scrollback(usize::MAX);
    let above = screen.scrollback();
    let height = usize::from(rows.get());
    let mut lines = vec![String::new(); above + height];
    // Scrolled back by `offset`, the screen shows lines `above - offset` onwards, a screenful at a time...
    let mut offset = above;
    loop {
        screen.set_scrollback(offset);
        for (row, text) in screen.rows(0, cols.get()).enumerate() {
            lines[above - offset + row] = text.trim_end().to_owned();
        }
        if offset == 0 {
            break;
        }
        offset = offset.saturating_sub(height);
    }

    lines
}

/// The last `count` of `lines`, without trailing blank ones.
pub fn last_lines(lines: &[String], count: usize) -> String {
    let filled = lines
        .iter()
        .rposition(|line| !line.is_empty())
        .map_or(0, |last| last + 1);
    lines[filled.saturating_sub(count)..filled].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_titles_and_carriage_returns_leave_only_the_text() {
        let lines = screen_lines(b"\x1b]0;title\x07\x1b[1;32mready\x1b[0m on :5173\r\n", 24, 80);
        assert_eq!(last_lines(&lines, 40), "ready on :5173");
    }

    #[test]
    fn a_program_that_redraws_reads_as_its_screen() {
        // Draws a box, then moves the cursor up to overwrite its middle line: a stream of moves.
        let drawn = b"+------+\r\n|      |\r\n+------+\x1b[1A\r|  hi  |\x1b[1B\r\n";
        assert_eq!(
            last_lines(&screen_lines(drawn, 5, 20), 40),
            "+------+\n|  hi  |\n+------+"
        );
    }

    #[test]
    fn output_scrolled_above_the_screen_still_comes_back() {
        let printed: String = (1..=30).map(|line| format!("line {line}\r\n")).collect();
        let lines = screen_lines(printed.as_bytes(), 5, 20);

        assert_eq!(last_lines(&lines, 30).lines().count(), 30);
        assert_eq!(last_lines(&lines, 3), "line 28\nline 29\nline 30");
        assert!(last_lines(&lines, 30).starts_with("line 1\n"));
    }

    #[test]
    fn the_last_lines_leave_out_trailing_blank_ones() {
        let lines: Vec<String> = ["a", "b", "c", "", ""].map(String::from).to_vec();
        assert_eq!(last_lines(&lines, 2), "b\nc");
        assert_eq!(last_lines(&lines, 40), "a\nb\nc");
    }
}
