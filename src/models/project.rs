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
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub environment: BelongsTo<Environment>,
}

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
