use laravel::prelude::*;

use super::git_status::{after, repository};
use crate::models::Window;
use crate::services::git::{self, GitStatus, PullMode};

#[laravel::input]
#[validate(anyone)]
pub struct NewPull {
    /// Rebase when left out.
    pub mode: Option<PullMode>,
    /// On when left out.
    pub autostash: Option<bool>,
}

/// Pulls the upstream in, answering with the status after. A conflict stops the pull with git's
/// message; the status then says which operation waits for Continue or Abort.
pub async fn store(window: Window, Valid(input): Valid<NewPull>) -> laravel::Result<Json<GitStatus>> {
    let (environment, folder) = repository(&window).await?;
    let mode = input.mode.unwrap_or(PullMode::Rebase);
    let pulled = git::pull(&environment, &folder, mode, input.autostash.unwrap_or(true)).await;
    after(pulled, &environment, &folder).await
}
