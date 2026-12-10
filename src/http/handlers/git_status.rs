use laravel::prelude::*;

use crate::models::{Environment, Project, Window, WindowKind};
use crate::services::git::{self, GitStatus};

/// The Git Window's branch and changed files, read from its Project's folder on the Project's Environment.
pub async fn show(window: Window) -> laravel::Result<Json<GitStatus>> {
    if window.kind != WindowKind::Git {
        return Err(laravel::abort(404));
    }
    let project = Project::find_or_fail(window.project_id).await?;
    read(&project).await
}

/// The Project's branch and changed files, for the status line under the Canvas.
pub async fn project(project: Project) -> laravel::Result<Json<GitStatus>> {
    read(&project).await
}

async fn read(project: &Project) -> laravel::Result<Json<GitStatus>> {
    let environment = Environment::find_or_fail(project.environment_id).await?;
    // Only a local folder for now: an ssh Environment's git comes with ssh git.
    if environment.destination.is_some() {
        return Err(laravel::abort_with(501, "Git reads local folders for now."));
    }

    match git::status(project.path.clone().into()).await {
        Ok(status) => Ok(Json(status)),
        Err(message) => Err(laravel::abort_with(422, message)),
    }
}
