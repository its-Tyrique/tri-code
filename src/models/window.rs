use laravel::model::{BelongsTo, model};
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
    pub label: Option<String>,
    /// A workspace's focused Window is the one on it focused last.
    pub focused_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub project: BelongsTo<Project>,
}

impl Window {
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
}
