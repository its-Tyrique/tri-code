//! Tells open pages what changed on the server, such as an agent opening a Window or asking for the
//! user's attention (ADR 0004). A page that isn't open misses nothing it needs: the next one to load
//! reads the Windows from the database. Only a notice can go unseen, and `tell` says so.

use laravel::container::singleton;
use serde::Serialize;
use tokio::sync::broadcast;

/// What a page hears, as JSON tagged by `type`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum PageEvent {
    /// A Project's Canvas changed. `closing` comes first when the server is about to close a Window:
    /// the page lets its Terminal end without a word, as when the user closes it, and reloads on the
    /// change that follows.
    CanvasChanged {
        project_id: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        closing: Option<u64>,
    },
    /// An agent in a Window wants the user to read `message`; `from` is that Window's title.
    Notice {
        project_id: u64,
        window_id: u64,
        from: String,
        message: String,
    },
    /// The server put a Window in front, opening its Project when another was open: the page shows
    /// what the server now holds.
    WindowShown { project_id: u64, window_id: u64 },
    /// Files were dropped on tri-code's window at `x`, `y` (CSS pixels from its top left): a
    /// Terminal there types their paths, as in other terminals. Only the desktop binary hears drops.
    FilesDropped { x: f64, y: f64, paths: Vec<String> },
    /// The user quit tri-code with unsaved files in an Editor Window: the page asks about each,
    /// then quits or cancels (`Quitting`).
    QuitRequested,
}

pub struct PageEvents {
    sender: broadcast::Sender<PageEvent>,
}

#[singleton]
async fn page_events() -> laravel::Result<PageEvents> {
    Ok(PageEvents::new())
}

impl PageEvents {
    pub fn new() -> Self {
        Self {
            sender: broadcast::channel(64).0,
        }
    }

    /// Tells every page listening, answering how many were.
    pub fn tell(&self, event: PageEvent) -> usize {
        self.sender.send(event).unwrap_or(0)
    }

    pub fn listen(&self) -> broadcast::Receiver<PageEvent> {
        self.sender.subscribe()
    }
}

impl Default for PageEvents {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drop_reaches_the_page_as_its_point_and_paths() {
        let event = PageEvent::FilesDropped {
            x: 120.5,
            y: 40.0,
            paths: vec!["/Users/me/Screen Shot.png".to_owned()],
        };

        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            serde_json::json!({
                "type": "filesDropped",
                "x": 120.5,
                "y": 40.0,
                "paths": ["/Users/me/Screen Shot.png"]
            })
        );
    }
}
