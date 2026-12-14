use laravel::model::update;
use laravel::prelude::*;

use super::git_pull_requests::{Answer, unprocessable};
use super::git_status::repository;
use crate::models::{MergeMethod, Project, Window};
use crate::services::github;

#[laravel::input]
#[validate(anyone)]
pub struct NewMerge {
    pub method: MergeMethod,
    #[serde(rename = "deleteBranch")]
    pub delete_branch: Option<bool>,
}

/// Merges the branch's open pull request the way picked, which the Project remembers.
pub async fn store(window: Window, Valid(input): Valid<NewMerge>) -> laravel::Result<Json<Answer>> {
    let (environment, folder) = repository(&window).await?;
    let merged = github::merge(
        &environment,
        &folder,
        input.method,
        input.delete_branch.unwrap_or(false),
    )
    .await
    .map_err(unprocessable)?;

    let mut project = Project::find_or_fail(window.project_id).await?;
    update!(project {
        merge_method: input.method,
    })
    .await?;
    Answer::of(&window, Some(merged)).await
}
