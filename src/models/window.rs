use laravel::db;
use laravel::model::{BelongsTo, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use super::{Environment, Project};

/// What a Window shows (ADR 0002). Only a terminal Window has a Command and a Terminal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WindowKind {
    #[default]
    Terminal,
    Git,
    /// The Editor Window: the Project's files in a tree, and the file shown.
    Editor,
}

/// Who opened a Window. An agent may close only Windows an agent opened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WindowOpener {
    #[default]
    User,
    Agent,
}

/// One tile on the Canvas: a Terminal, the Project's Git Window, or an Editor Window.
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
    /// The Command its Terminal runs; `shell` is the login shell. A Git Window has none.
    pub command: Option<String>,
    #[default]
    pub kind: WindowKind,
    #[default]
    pub opened_by: WindowOpener,
    pub label: Option<String>,
    /// The conversation of the agent its Terminal runs: claude's, as its hook reports it, or the id pi
    /// was started with. Read it through `resumable_session()`, never straight into a command line.
    pub agent_session: Option<String>,
    /// The pi session its next launch forks from, once (create_worktree).
    pub agent_fork: Option<String>,
    /// A workspace's focused Window is the one on it focused last.
    pub focused_at: Option<Timestamp>,
    /// Minimised: off the Canvas since then, keeping its place in tiling order.
    pub minimized_at: Option<Timestamp>,
    /// Maximised: fills the Canvas while it is its workspace's focused Window.
    #[default]
    pub is_maximized: bool,
    /// What an Editor Window has open, kept across restarts. None for other kinds, and for an
    /// Editor Window that never opened a file.
    pub editor_state: Option<EditorState>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub project: BelongsTo<Project>,
}

/// What an Editor Window has open: its tabs, the one shown, its Preview Tab and the tree's open
/// folders. Paths are relative to the Project's folder; unsaved edits are never kept.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, db::Json)]
#[serde(rename_all = "camelCase")]
pub struct EditorState {
    pub open_paths: Vec<String>,
    pub active_path: Option<String>,
    pub preview_path: Option<String>,
    pub expanded_folders: Vec<String>,
}

impl EditorState {
    /// At most this many tabs and open folders are kept, so a runaway page can't grow the row.
    const LIMIT: usize = 200;

    /// The state as kept: each list capped, duplicates and paths that climb out of the Project
    /// dropped, and the shown and Preview Tab's files only when they are open.
    pub fn new(
        open_paths: Vec<String>,
        active_path: Option<String>,
        preview_path: Option<String>,
        expanded_folders: Vec<String>,
    ) -> Self {
        let keep = |paths: Vec<String>| {
            let mut kept: Vec<String> = Vec::new();
            for path in paths {
                let Ok(path) = crate::services::files::relative_path(&path) else {
                    continue;
                };
                if !path.is_empty() && !kept.contains(&path) && kept.len() < Self::LIMIT {
                    kept.push(path);
                }
            }
            kept
        };
        let open_paths = keep(open_paths);
        let is_open = |path: &Option<String>| path.as_ref().filter(|path| open_paths.contains(path)).cloned();
        EditorState {
            active_path: is_open(&active_path),
            preview_path: is_open(&preview_path),
            expanded_folders: keep(expanded_folders),
            open_paths,
        }
    }
}

/// An agent's session id, safe on a command line: what claude and pi use (letters, digits, `-` and
/// `_`), and nothing a shell reads. The database is a file anyone with the account can edit, so an id
/// is checked on the way out as well as on the way in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentSession(String);

impl AgentSession {
    pub fn parse(id: &str) -> Option<Self> {
        let is_safe = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_';
        (!id.is_empty() && id.len() <= 128 && id.bytes().all(is_safe)).then(|| Self(id.to_owned()))
    }

    /// A new id, for an agent that takes one up front (pi).
    pub fn generate() -> Self {
        Self(laravel::str::uuid().to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Window {
    /// The agent session it keeps, if it is still a safe one.
    pub fn resumable_session(&self) -> Option<AgentSession> {
        self.agent_session.as_deref().and_then(AgentSession::parse)
    }

    /// The Terminal Key of the Window's Terminal: the same Window always reaches the same shell.
    /// A Window that shows something else has no Terminal, so nothing can attach to or end one.
    pub fn terminal_key(&self) -> Option<String> {
        match self.kind {
            WindowKind::Terminal => Some(format!("window-{}", self.id)),
            WindowKind::Git | WindowKind::Editor => None,
        }
    }

    /// The name its title bar shows: the label it was given, else its kind's, which for a terminal is
    /// its Command's name. Mirrors `windowTitle` in `resources/js/lib/windowKinds.ts`.
    pub fn title(&self) -> String {
        if let Some(label) = &self.label {
            return label.clone();
        }

        match self.kind {
            WindowKind::Git => "Git".to_owned(),
            WindowKind::Editor => "Editor".to_owned(),
            WindowKind::Terminal => {
                let command = self.command.as_deref().unwrap_or(crate::config::commands::SHELL.id);
                crate::config::commands::find(command).map_or_else(|| command.to_owned(), |found| found.name.to_owned())
            }
        }
    }

    /// Where the Window's Project lives: its Environment, and its folder there.
    pub async fn project_folder(&self) -> laravel::Result<(Environment, String)> {
        let project = Project::find_or_fail(self.project_id).await?;
        let environment = Environment::find_or_fail(project.environment_id).await?;
        Ok((environment, project.path))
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

    /// The focused Window among `windows`: the one on the Canvas focused last, else the first on it.
    /// A Minimised Window is never focused.
    pub fn focused(windows: &[Window]) -> Option<&Window> {
        let shown = || windows.iter().filter(|window| window.minimized_at.is_none());
        shown()
            .filter(|window| window.focused_at.is_some())
            .max_by_key(|window| (window.focused_at, window.id))
            .or_else(|| shown().next())
    }

    /// Focuses the Window, bringing it back when it was Minimised. Another Window on its workspace
    /// stops being Maximised, so the one focused is the one shown.
    pub async fn focus(&mut self) -> laravel::Result<()> {
        update!(self {
            focused_at: laravel::now(),
            minimized_at: None
        })
        .await?;
        Window::query()
            .filter(
                Window::project_id.eq(self.project_id)
                    & Window::workspace.eq(self.workspace)
                    & Window::id.ne(self.id)
                    & Window::is_maximized.eq(true),
            )
            .update_values(laravel::db::values! { is_maximized: false })
            .await?;
        Ok(())
    }

    /// Hands on focus once a Window has left its workspace, closed or sent elsewhere. `windows` are
    /// that workspace's Windows as they were before it left: when it was the focused one, focus falls
    /// to the nearest Window before it, else the first.
    pub async fn refocus_after_leaving(windows: &[Window], leaving_id: u64) -> laravel::Result<()> {
        let was_focused = Window::focused(windows).is_some_and(|focused| focused.id == leaving_id);
        let windows: Vec<&Window> = windows
            .iter()
            .filter(|window| window.minimized_at.is_none() || window.id == leaving_id)
            .collect();
        let index = windows.iter().position(|window| window.id == leaving_id);
        let (true, Some(index)) = (was_focused, index) else {
            return Ok(());
        };

        let fallback = if index > 0 {
            windows.get(index - 1)
        } else {
            windows.get(1)
        };
        if let Some(mut fallback) = fallback.map(|window| (*window).clone()) {
            update!(fallback {
                focused_at: laravel::now()
            })
            .await?;
        }
        Ok(())
    }
}
