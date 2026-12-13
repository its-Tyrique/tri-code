//! Tells open pages that a Project's Canvas changed on the server, such as when an agent opens or
//! closes a Window, so they reload it (ADR 0004). A page that isn't open misses nothing: the next one
//! to load reads the Windows from the database.

use laravel::container::singleton;
use serde::Serialize;
use tokio::sync::broadcast;

/// One change to a Project's Canvas. `closing` comes first when the server is about to close a Window:
/// the page lets its Terminal end without a word, as when the user closes it, and reloads on the change
/// that follows.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasChange {
    pub project_id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closing: Option<u64>,
}

pub struct CanvasChanges {
    sender: broadcast::Sender<CanvasChange>,
}

#[singleton]
async fn canvas_changes() -> laravel::Result<CanvasChanges> {
    Ok(CanvasChanges::new())
}

impl CanvasChanges {
    pub fn new() -> Self {
        Self {
            sender: broadcast::channel(64).0,
        }
    }

    /// Tells every page listening. With none listening, nothing is lost.
    pub fn tell(&self, change: CanvasChange) {
        let _ = self.sender.send(change);
    }

    pub fn listen(&self) -> broadcast::Receiver<CanvasChange> {
        self.sender.subscribe()
    }
}

impl Default for CanvasChanges {
    fn default() -> Self {
        Self::new()
    }
}
