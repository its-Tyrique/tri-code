use laravel::prelude::*;

use super::editor_folders::{project_folder, refused};
use crate::models::Window;
use crate::services::files::{self, FileContent};

#[laravel::query]
pub struct FileFilters {
    /// The file, relative to the Project's folder.
    pub path: String,
}

/// One of the Project's files, for the Editor Window to show: its text, or why it has none.
pub async fn show(window: Window, Query(filters): Query<FileFilters>) -> laravel::Result<Json<FileContent>> {
    let (environment, root) = project_folder(&window).await?;
    files::read(&environment, &root, &filters.path)
        .await
        .map(Json)
        .map_err(refused)
}
