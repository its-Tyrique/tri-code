use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use super::git_status::repository;
use crate::models::Window;
use crate::services::git::{self, GitStatus, Saved};

#[laravel::input]
#[validate(anyone)]
pub struct Discard {
    #[validate(required, max_length(4096))]
    pub path: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct Undo {
    #[validate(required, max_length(4096))]
    pub path: String,
    /// The saved content's object id; none puts back a file that wasn't there.
    #[validate(regex(r"\A[0-9a-f]{40}([0-9a-f]{24})?\z"))]
    pub blob: Option<String>,
}

#[derive(Serialize)]
pub struct Discarded {
    status: GitStatus,
    /// What Undo sends back to put the file as it was.
    saved: Saved,
}

/// Discards a file's changes, after saving its content; answers with the status and what was saved.
pub async fn store(window: Window, Valid(input): Valid<Discard>) -> laravel::Result<Json<Discarded>> {
    let (environment, folder) = repository(&window).await?;
    let status = git::status(&environment, &folder)
        .await
        .map_err(|message| laravel::abort_with(422, message))?;
    let Some(change) = status.changes.iter().find(|change| change.path == input.path) else {
        invalid!(path => "That file has no changes to discard.");
    };

    let saved = git::discard(&environment, &folder, change)
        .await
        .map_err(|message| laravel::abort_with(422, message))?;
    let status = git::status(&environment, &folder)
        .await
        .map_err(|message| laravel::abort_with(422, message))?;
    Ok(Json(Discarded { status, saved }))
}

/// Undoes a discard, answering with the status after. The path stays inside the Project's folder.
pub async fn destroy(window: Window, Valid(input): Valid<Undo>) -> laravel::Result<Json<GitStatus>> {
    if !is_inside(&input.path) {
        invalid!(path => "The file must be inside the Project's folder.");
    }
    let (environment, folder) = repository(&window).await?;
    let saved = Saved {
        path: input.path,
        blob: input.blob,
    };

    super::git_status::after(
        git::restore_saved(&environment, &folder, &saved).await,
        &environment,
        &folder,
    )
    .await
}

/// A relative path with no `..`, so writing it can't reach outside the folder.
fn is_inside(path: &str) -> bool {
    !path.starts_with('/') && !path.split('/').any(|part| part == "..")
}
