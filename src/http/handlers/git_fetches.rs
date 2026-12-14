use laravel::prelude::*;

use super::git_status::{after, repository};
use crate::models::Window;
use crate::services::git::{self, GitStatus};

/// Fetches from the remote, answering with the status after, so the count to pull is current.
pub async fn store(window: Window) -> laravel::Result<Json<GitStatus>> {
    let (environment, folder) = repository(&window).await?;
    after(git::fetch(&environment, &folder).await, &environment, &folder).await
}
