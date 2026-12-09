use laravel::model::{HasMany, model};
use laravel::time::Timestamp;

use super::Project;

/// Where Projects run: Local, or an ssh destination.
#[model]
#[serde(rename_all = "camelCase")]
pub struct Environment {
    pub id: u64,
    pub name: String,
    /// The ssh destination; `None` is Local.
    pub destination: Option<String>,
    #[default]
    pub position: i64,
    #[default]
    pub collapsed: bool,
    /// Why the last connection test failed; `None` when it passed or never ran.
    pub problem: Option<String>,
    pub checked_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[has_many]
    pub projects: HasMany<Project>,
}
