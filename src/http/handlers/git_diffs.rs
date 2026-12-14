use laravel::prelude::*;

use super::git_status::repository;
use crate::models::Window;
use crate::services::git::{self, FileDiff, Side};

#[laravel::query]
pub struct DiffFilters {
    pub path: String,
    pub side: Side,
    /// Where a staged rename came from.
    pub from: Option<String>,
}

/// One file's diff in the Git Window, parsed into hunks; git's refusal comes back as a 422.
pub async fn show(window: Window, Query(filters): Query<DiffFilters>) -> laravel::Result<Json<FileDiff>> {
    let (environment, folder) = repository(&window).await?;
    git::diff(
        &environment,
        &folder,
        &filters.path,
        filters.from.as_deref(),
        filters.side,
    )
    .await
    .map(Json)
    .map_err(|message| laravel::abort_with(422, message))
}
