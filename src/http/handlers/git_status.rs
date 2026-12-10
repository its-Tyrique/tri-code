use laravel::prelude::*;

use crate::models::{Environment, Project, Window};
use crate::services::git::{self, GitStatus};

/// The Git Window's branch and changed files, read from its Project's folder on the Project's Environment.
pub async fn show(window: Window) -> laravel::Result<Json<GitStatus>> {
    if !window.is_git() {
        return Err(laravel::abort(404));
    }
    let project = Project::find_or_fail(window.project_id).await?;
    let environment = Environment::find_or_fail(project.environment_id).await?;
    // Only a local folder for now: an ssh Environment's Git Window comes with ssh git.
    if environment.destination.is_some() {
        return Err(laravel::abort_with(
            501,
            "The Git Window only reads local folders for now.",
        ));
    }

    match git::status(project.path.into()).await {
        Ok(status) => Ok(Json(status)),
        Err(message) => Err(laravel::abort_with(422, message)),
    }
}
