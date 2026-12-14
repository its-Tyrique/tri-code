use laravel::prelude::*;

use super::git_status::{after, repository};
use crate::models::Window;
use crate::services::git::{self, GitStatus};

/// The files to stage or unstage; none means all of them.
#[laravel::input]
#[validate(anyone)]
pub struct ChangedFiles {
    #[validate(max_items(10_000), each(required, max_length(4096)))]
    pub paths: Option<Vec<String>>,
}

/// Stages the files, answering with the status after.
pub async fn store(window: Window, Valid(input): Valid<ChangedFiles>) -> laravel::Result<Json<GitStatus>> {
    let (environment, folder) = repository(&window).await?;
    let paths = input.paths.unwrap_or_default();
    after(git::stage(&environment, &folder, &paths).await, &environment, &folder).await
}

/// Unstages the files, answering with the status after; the working tree keeps their changes.
pub async fn destroy(window: Window, Valid(input): Valid<ChangedFiles>) -> laravel::Result<Json<GitStatus>> {
    let (environment, folder) = repository(&window).await?;
    let paths = input.paths.unwrap_or_default();
    after(git::unstage(&environment, &folder, &paths).await, &environment, &folder).await
}
