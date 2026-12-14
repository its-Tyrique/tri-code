use laravel::prelude::*;
use laravel::validation::invalid;

use super::git_status::repository;
use crate::models::Window;
use crate::services::github::{self, PullRequestForm};

#[laravel::input]
#[validate(anyone)]
pub struct DefaultRepo {
    #[validate(required, max_length(255))]
    pub repo: String,
}

/// What the Open a pull request drawer starts from: the repo it goes to, a title and a base.
pub async fn show(window: Window) -> laravel::Result<Json<PullRequestForm>> {
    let (environment, folder) = repository(&window).await?;
    github::form(&environment, &folder)
        .await
        .map(Json)
        .map_err(|message| laravel::abort_with(422, message))
}

/// Saves which of the remotes' repos gets this folder's PRs, as gh's default; answers with the form.
pub async fn update(window: Window, Valid(input): Valid<DefaultRepo>) -> laravel::Result<Json<PullRequestForm>> {
    let (environment, folder) = repository(&window).await?;
    let form = github::form(&environment, &folder)
        .await
        .map_err(|message| laravel::abort_with(422, message))?;
    if !form.repos.contains(&input.repo) {
        invalid!(repo => "Pick one of the remotes' repos.");
    }

    github::set_default(&environment, &folder, &input.repo)
        .await
        .map_err(|message| laravel::abort_with(422, message))?;
    show(window).await
}
