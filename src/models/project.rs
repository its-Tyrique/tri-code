use laravel::db::Builder;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use super::Environment;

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
    /// Its avatar's colour, and the app's primary colour while it is open (DESIGN.md).
    #[default]
    pub color: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub environment: BelongsTo<Environment>,
}

/// The old app's project colours, given out in turn.
pub const COLORS: [&str; 8] = [
    "#7aa2f7", "#f7768e", "#9ece6a", "#bb9af7", "#7dcfff", "#ff9e64", "#f5a3d0", "#73daca",
];

impl Project {
    /// The Terminal Key of the Project's Terminal: the same Project always reaches the same shell.
    pub fn terminal_key(&self) -> String {
        format!("project-{}", self.id)
    }

    /// The open Project first: the one opened last.
    pub fn opened_last(query: Builder<Project>) -> Builder<Project> {
        query
            .filter(!Project::opened_at.is_null())
            .order_by(Project::opened_at.desc())
    }
}
