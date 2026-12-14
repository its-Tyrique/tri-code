use laravel::prelude::*;

use crate::models::{Environment, Project, Window, WindowKind};
use crate::services::git::{self, GitStatus};

/// The Git Window's branch and changed files, read from its Project's folder on the Project's Environment.
pub async fn show(window: Window) -> laravel::Result<Json<GitStatus>> {
    let (environment, folder) = repository(&window).await?;
    read(&environment, &folder).await
}

/// The Project's branch and changed files, for the status line under the Canvas.
pub async fn project(project: Project) -> laravel::Result<Json<GitStatus>> {
    let environment = Environment::find_or_fail(project.environment_id).await?;
    read(&environment, &project.path).await
}

/// Where a Git Window's git runs: its Project's Environment and folder. Any other kind of Window has none.
pub(super) async fn repository(window: &Window) -> laravel::Result<(Environment, String)> {
    if window.kind != WindowKind::Git {
        return Err(laravel::abort(404));
    }
    let project = Project::find_or_fail(window.project_id).await?;
    let environment = Environment::find_or_fail(project.environment_id).await?;
    Ok((environment, project.path))
}

/// The status after an action, or git's message as a 422 when the action failed.
pub(super) async fn after(
    action: Result<(), String>,
    environment: &Environment,
    folder: &str,
) -> laravel::Result<Json<GitStatus>> {
    action.map_err(|message| laravel::abort_with(422, message))?;
    read(environment, folder).await
}

async fn read(environment: &Environment, folder: &str) -> laravel::Result<Json<GitStatus>> {
    match git::status(environment, folder).await {
        Ok(status) => Ok(Json(status)),
        Err(message) => Err(laravel::abort_with(422, message)),
    }
}
