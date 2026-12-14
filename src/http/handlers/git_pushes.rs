use laravel::prelude::*;
use laravel::validation::invalid;

use super::git_status::{after, repository};
use crate::models::Window;
use crate::services::git::{self, GitStatus};

#[laravel::input]
#[validate(anyone)]
pub struct NewPush {
    /// The remote a branch with no upstream goes to, and tracks after; none pushes to the upstream.
    #[validate(max_length(255))]
    pub remote: Option<String>,
}

/// Pushes the branch, answering with the status after.
pub async fn store(window: Window, Valid(input): Valid<NewPush>) -> laravel::Result<Json<GitStatus>> {
    let (environment, folder) = repository(&window).await?;
    if let Some(remote) = &input.remote {
        let known = git::remotes(&environment, &folder)
            .await
            .map_err(|message| laravel::abort_with(422, message))?;
        if !known.remotes.iter().any(|known| &known.name == remote) {
            invalid!(remote => "Pick one of this repository's remotes.");
        }
    }

    let pushed = git::push(&environment, &folder, input.remote.as_deref()).await;
    after(pushed, &environment, &folder).await
}
