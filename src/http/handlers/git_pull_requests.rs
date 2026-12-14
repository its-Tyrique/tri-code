use laravel::prelude::*;
use serde::Serialize;

use super::git_status::repository;
use crate::models::{MergeMethod, Project, Window};
use crate::services::github::{self, PullRequest};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    /// The branch's pull request, open or the last; none when it never had one.
    pub pull_request: Option<PullRequest>,
    /// How the Project merged its last pull request, the way the drawer starts on.
    pub merge_method: MergeMethod,
}

impl Answer {
    pub async fn of(window: &Window, pull_request: Option<PullRequest>) -> laravel::Result<Json<Self>> {
        let project = Project::find_or_fail(window.project_id).await?;
        Ok(Json(Self {
            pull_request,
            merge_method: project.merge_method,
        }))
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct NewPullRequest {
    #[validate(required, max_length(256))]
    pub title: String,
    #[validate(max_length(65_536))]
    pub body: Option<String>,
    #[validate(required, max_length(255))]
    pub base: String,
    pub draft: Option<bool>,
}

/// The branch's pull request, with its checks.
pub async fn show(window: Window) -> laravel::Result<Json<Answer>> {
    let (environment, folder) = repository(&window).await?;
    let pull_request = github::view(&environment, &folder).await.map_err(unprocessable)?;
    Answer::of(&window, pull_request).await
}

/// Opens the branch's pull request in gh's default repo, answering with it.
pub async fn store(window: Window, Valid(input): Valid<NewPullRequest>) -> laravel::Result<Json<Answer>> {
    let (environment, folder) = repository(&window).await?;
    let body = input.body.unwrap_or_default();
    github::create(
        &environment,
        &folder,
        &input.title,
        &body,
        &input.base,
        input.draft.unwrap_or(false),
    )
    .await
    .map_err(unprocessable)?;

    show(window).await
}

pub(super) fn unprocessable(message: String) -> laravel::Error {
    laravel::abort_with(422, message)
}
