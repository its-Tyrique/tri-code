use laravel::prelude::*;
use laravel::validation::invalid;

use super::git_status::{after, repository};
use crate::models::{Environment, Window};
use crate::services::git::{self, GitStatus, Operation};

/// Continues the rebase or merge a pull stopped, answering with the status after.
pub async fn update(window: Window) -> laravel::Result<Json<GitStatus>> {
    let (environment, folder) = repository(&window).await?;
    let operation = stopped(&environment, &folder).await?;
    after(
        git::continue_operation(&environment, &folder, operation).await,
        &environment,
        &folder,
    )
    .await
}

/// Aborts the rebase or merge a pull stopped, answering with the status after.
pub async fn destroy(window: Window) -> laravel::Result<Json<GitStatus>> {
    let (environment, folder) = repository(&window).await?;
    let operation = stopped(&environment, &folder).await?;
    after(
        git::abort_operation(&environment, &folder, operation).await,
        &environment,
        &folder,
    )
    .await
}

async fn stopped(environment: &Environment, folder: &str) -> laravel::Result<Operation> {
    let status = git::status(environment, folder)
        .await
        .map_err(|message| laravel::abort_with(422, message))?;
    match status.operation {
        Some(operation) => Ok(operation),
        None => invalid!(operation => "No rebase or merge is stopped."),
    }
}
