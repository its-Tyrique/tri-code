use laravel::prelude::*;

use crate::models::{Environment, Project, Window, WindowKind};
use crate::services::files::{self, FileError, FolderListing};

#[laravel::query]
pub struct FolderFilters {
    /// The folder, relative to the Project's folder; the Project's folder itself without one.
    pub path: Option<String>,
}

/// The entries of one of the Project's folders, for the Editor Window's tree.
pub async fn index(window: Window, Query(filters): Query<FolderFilters>) -> laravel::Result<Json<FolderListing>> {
    let (environment, root) = project_folder(&window).await?;
    files::list(&environment, &root, filters.path.as_deref().unwrap_or_default())
        .await
        .map(Json)
        .map_err(refused)
}

/// Where an Editor Window's files are: its Project's Environment and folder. Any other kind of Window has none.
pub(super) async fn project_folder(window: &Window) -> laravel::Result<(Environment, String)> {
    if window.kind != WindowKind::Editor {
        return Err(laravel::abort(404));
    }
    let project = Project::find_or_fail(window.project_id).await?;
    let environment = Environment::find_or_fail(project.environment_id).await?;
    Ok((environment, project.path))
}

/// A path that isn't there is a 404; anything else the files service refused is a 422 saying why.
pub(super) fn refused(error: FileError) -> laravel::Error {
    match error {
        FileError::Missing(_) => laravel::abort_with(404, error.to_string()),
        error => laravel::abort_with(422, error.to_string()),
    }
}
