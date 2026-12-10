use laravel::model::{BelongsTo, model, update};
use laravel::time::Timestamp;

use super::Project;

/// One tile on the Canvas, with its own Terminal.
#[model]
#[serde(rename_all = "camelCase")]
pub struct Window {
    pub id: u64,
    pub project_id: u64,
    /// Which of the Project's four workspaces it is on, 0 to 3.
    #[default]
    pub workspace: i64,
    /// Tiling order within the Project.
    pub position: i64,
    /// The Command its Terminal runs; `shell` is the login shell.
    #[default]
    pub command: String,
    /// What it shows: `terminal`, or `git` for the Git Window (ADR 0002).
    #[default]
    pub kind: String,
    pub label: Option<String>,
    /// A workspace's focused Window is the one on it focused last.
    pub focused_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub project: BelongsTo<Project>,
}

pub const KIND_TERMINAL: &str = "terminal";
pub const KIND_GIT: &str = "git";

impl Window {
    /// Whether this is the Project's Git Window.
    pub fn is_git(&self) -> bool {
        self.kind == KIND_GIT
    }

    /// The Terminal Key of the Window's Terminal: the same Window always reaches the same shell.
    pub fn terminal_key(&self) -> String {
        format!("window-{}", self.id)
    }

    /// The Windows on one of a Project's workspaces, in tiling order.
    pub async fn on_workspace(project_id: u64, workspace: i64) -> laravel::Result<Vec<Window>> {
        Window::query()
            .filter(Window::project_id.eq(project_id) & Window::workspace.eq(workspace))
            .order_by(Window::position)
            .order_by(Window::id)
            .get()
            .await
    }

    /// The focused Window among `windows`: the one focused last, else the first.
    pub fn focused(windows: &[Window]) -> Option<&Window> {
        windows
            .iter()
            .filter(|window| window.focused_at.is_some())
            .max_by_key(|window| (window.focused_at, window.id))
            .or_else(|| windows.first())
    }

    /// Hands on focus once a Window has left its workspace, closed or sent elsewhere. `windows` are
    /// that workspace's Windows as they were before it left: when it was the focused one, focus falls
    /// to the nearest Window before it, else the first.
    pub async fn refocus_after_leaving(windows: &[Window], leaving_id: u64) -> laravel::Result<()> {
        let was_focused = Window::focused(windows).is_some_and(|focused| focused.id == leaving_id);
        let index = windows.iter().position(|window| window.id == leaving_id);
        let (true, Some(index)) = (was_focused, index) else {
            return Ok(());
        };

        let fallback = if index > 0 {
            windows.get(index - 1)
        } else {
            windows.get(1)
        };
        if let Some(mut fallback) = fallback.cloned() {
            update!(fallback {
                focused_at: laravel::now()
            })
            .await?;
        }
        Ok(())
    }
}
