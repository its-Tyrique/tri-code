use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::Environment;
use crate::services::folders::{self, FolderListing};

#[laravel::query]
pub struct FolderFilters {
    /// Absolute on the Environment, or `~`-relative; its home folder when left out.
    pub path: Option<String>,
    /// Whether dot-folders are listed.
    #[default]
    pub hidden: bool,
}

pub async fn index(
    environment: Environment,
    Query(filters): Query<FolderFilters>,
) -> laravel::Result<Json<FolderListing>> {
    match folders::list(&environment, filters.path.as_deref(), filters.hidden).await {
        Ok(listing) => Ok(Json(listing)),
        Err(error) => invalid!(path => error.to_string()),
    }
}
