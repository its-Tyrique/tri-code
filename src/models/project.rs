use laravel::db::Builder;
use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use super::{Choice, Environment};

/// A folder on one Environment, opened in tri-code.
#[model]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: u64,
    pub environment_id: u64,
    pub name: String,
    pub path: String,
    #[default]
    pub position: i64,
    /// When it was last opened: the open Project is the one opened last.
    pub opened_at: Option<Timestamp>,
    /// The logo the sidebar shows, a file in the Project's folder; empty for the Auto icon.
    pub logo: Option<String>,
    /// Its avatar's colour, and the app's primary colour while it is open (DESIGN.md).
    #[default]
    pub color: String,
    /// The workspace the Canvas shows, 0 to 3.
    #[default]
    pub workspace: i64,
    /// The Backdrop behind its Windows: a preset from `BACKDROPS`.
    #[default]
    pub background: String,
    /// How far the canvas colour covers the Backdrop, 0 to `PERCENT_MAX`.
    #[default]
    pub dim: i64,
    /// How much of the Backdrop shows through the Windows, 0 to `PERCENT_MAX`.
    #[default]
    pub transparency: i64,
    /// Whether the Windows blur what is behind them.
    #[default]
    pub frosted: bool,
    /// Whether the sidebar and bars are transparent too, at the same value.
    #[default]
    pub transparent_bars: bool,
    /// How the Git Window merges a pull request: the last way used.
    #[default]
    pub merge_method: MergeMethod,
    /// The repo's Project a Worktree is a checkout of; none for a Project of its own.
    pub parent_id: Option<u64>,
    /// The branch a Worktree was made for. git says which it is on now.
    pub branch: Option<String>,
    /// A Folder Copy (ADR 0003) rather than a git worktree.
    #[default]
    pub copy: bool,
    /// The user's name for a Worktree, shown with ◆ in place of its branch.
    pub title: Option<String>,
    /// On a repo's Project: the prefix a new Worktree's branch starts with, such as `waldo/`.
    pub branch_prefix: Option<String>,
    /// On a repo's Project: the setup script a new Worktree runs.
    pub setup: Option<String>,
    /// On a repo's Project: the ignored files a new Worktree copies, one pattern per line.
    pub copy_ignored: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub environment: BelongsTo<Environment>,
}

/// How a pull request is merged, as `gh pr merge` takes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MergeMethod {
    #[default]
    Merge,
    Squash,
    Rebase,
}

impl MergeMethod {
    /// gh's flag for it.
    pub fn flag(self) -> &'static str {
        match self {
            Self::Merge => "--merge",
            Self::Squash => "--squash",
            Self::Rebase => "--rebase",
        }
    }
}

/// How many workspaces each Project has, numbered from 0.
pub const WORKSPACES: i64 = 4;

/// The Backdrop presets, as the old app had them. The page draws each one from the Project's colour.
pub const BACKDROPS: [Choice; 5] = [
    Choice::new("none", "None"),
    Choice::new("aurora", "Aurora"),
    Choice::new("blueprint", "Blueprint"),
    Choice::new("rings", "Rings"),
    Choice::new("dusk", "Dusk"),
];

/// The most a Project's Dim and Transparency go to, in percent.
pub const PERCENT_MAX: i64 = 85;

/// The old app's project colours, given out in turn.
pub const COLORS: [&str; 8] = [
    "#7aa2f7", "#f7768e", "#9ece6a", "#bb9af7", "#7dcfff", "#ff9e64", "#f5a3d0", "#73daca",
];

impl Project {
    /// The open Project first: the one opened last.
    pub fn opened_last(query: Builder<Project>) -> Builder<Project> {
        query
            .filter(!Project::opened_at.is_null())
            .order_by(Project::opened_at.desc())
    }
}
