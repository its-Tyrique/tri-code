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
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub environment: BelongsTo<Environment>,
}
