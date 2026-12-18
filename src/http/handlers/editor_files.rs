use laravel::prelude::*;

use super::editor_folders::{project_folder, refused};
use crate::models::Window;
use crate::services::files::{self, FileContent, Saved};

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

#[laravel::input]
#[validate(anyone)]
pub struct SaveFile {
    /// The file, relative to the Project's folder.
    #[validate(required, max_length(4096))]
    pub path: String,
    /// The file's whole new text, as sent: the default middleware leave this field alone
    /// (`app::SAVED_CONTENTS`). Its size is checked against what the Editor Window may save.
    pub contents: String,
    /// The file's Stamp when it was read; none overwrites it whatever changed.
    #[validate(max_length(64))]
    pub stamp: Option<String>,
}

/// Saves a file from the Editor Window. When it changed on disk since it was read, the save is
/// refused with a 409, so the page can ask before overwriting.
pub async fn update(window: Window, Valid(input): Valid<SaveFile>) -> laravel::Result<Json<Saved>> {
    let (environment, root) = project_folder(&window).await?;
    files::write(
        &environment,
        &root,
        &input.path,
        &input.contents,
        input.stamp.as_deref(),
    )
    .await
    .map(Json)
    .map_err(refused)
}
