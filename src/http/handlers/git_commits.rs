use laravel::prelude::*;

use super::git_status::{after, repository};
use crate::models::Window;
use crate::services::git::{self, GitStatus};

#[laravel::input]
#[validate(anyone)]
pub struct NewCommit {
    #[validate(required, max_length(65_536))]
    pub message: String,
}

/// Commits what is staged, answering with the status after. git's refusal, such as nothing being
/// staged or a hook failing, comes back as its own message.
pub async fn store(window: Window, Valid(input): Valid<NewCommit>) -> laravel::Result<Json<GitStatus>> {
    let (environment, folder) = repository(&window).await?;
    after(
        git::commit(&environment, &folder, &input.message).await,
        &environment,
        &folder,
    )
    .await
}
