use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Environment, Project, Window};
use crate::services::folder_copies::{self, Changes};
use crate::services::terminals::{self, Terminals};
use crate::services::worktrees;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    branch: Option<String>,
    /// What finishing would throw away, by path: in a Folder Copy, its nested worktrees' changes.
    uncommitted: Vec<String>,
    /// The checkout's folder is gone already: finishing only forgets it.
    is_missing: bool,
    /// A Folder Copy's: what goes back to the folder, and the files changed on both sides.
    changes: Option<Changes>,
}

#[laravel::input]
#[validate(anyone)]
pub struct NewFinish {
    /// Finish even though there are uncommitted changes.
    #[serde(default)]
    pub discard: bool,
    /// A Folder Copy's conflicting files whose copy wins; the folder's version wins for the rest.
    #[serde(default, rename = "copyWins")]
    pub copy_wins: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finished {
    branch: Option<String>,
    /// Deleted because it was merged (in every nested repo, for a Folder Copy); otherwise kept.
    is_branch_deleted: bool,
}

/// What finishing the Worktree would do: its branch, what it would throw away and, for a Folder
/// Copy, what would go back to the folder.
pub async fn show(worktree: Project) -> laravel::Result<Json<Preview>> {
    let (environment, repo) = repo_of(&worktree).await?;
    let is_missing = !folder_copies::exists(&environment, &worktree.path).await;
    if is_missing {
        return Ok(Json(Preview {
            branch: worktree.branch,
            uncommitted: Vec::new(),
            is_missing,
            changes: None,
        }));
    }

    let uncommitted = uncommitted(&environment, &repo, &worktree).await?;
    let changes = if worktree.copy {
        Some(
            folder_copies::changes(&environment, &repo.path, &worktree.path)
                .await
                .map_err(unprocessable)?,
        )
    } else {
        None
    };
    Ok(Json(Preview {
        branch: worktree.branch,
        uncommitted,
        is_missing,
        changes,
    }))
}

/// Removes the checkout, deletes its branch when it is merged, and forgets the Worktree: its
/// Terminals end and its row and Windows go. A Folder Copy first carries back what changed only in
/// it, and the copy's side of each conflict picked. Uncommitted changes stop it unless discarded.
pub async fn store(
    worktree: Project,
    terminals: Inject<Terminals>,
    Valid(input): Valid<NewFinish>,
) -> laravel::Result<Json<Finished>> {
    let (environment, mut repo) = repo_of(&worktree).await?;
    let is_missing = !folder_copies::exists(&environment, &worktree.path).await;
    if !is_missing && !input.discard && !uncommitted(&environment, &repo, &worktree).await?.is_empty() {
        return Err(unprocessable(format!("{} has uncommitted changes.", worktree.name)));
    }

    let windows = Window::query().filter(Window::project_id.eq(worktree.id)).get().await?;
    terminals::end_terminals_of(&terminals, &windows).await?;
    let branch = worktree.branch.clone().unwrap_or_default();
    let is_branch_deleted = if worktree.copy {
        finish_copy(&environment, &repo, &worktree, &branch, is_missing, &input.copy_wins).await?
    } else {
        worktrees::remove(&environment, &repo.path, &worktree.path, is_missing)
            .await
            .map_err(unprocessable)?;
        !branch.is_empty() && worktrees::delete_if_merged(&environment, &repo.path, &branch).await
    };

    if worktree.opened_at.is_some() {
        update!(repo {
            opened_at: laravel::now()
        })
        .await?;
    }
    let branch = worktree.branch.clone();
    worktree.delete().await?;

    Ok(Json(Finished {
        branch,
        is_branch_deleted,
    }))
}

/// Carries the copy's changes back, removes its nested worktrees, then deletes the copy. True when
/// the branch was deleted in every nested repo.
async fn finish_copy(
    environment: &Environment,
    repo: &Project,
    copy: &Project,
    branch: &str,
    is_missing: bool,
    copy_wins: &[String],
) -> laravel::Result<bool> {
    let changes = if is_missing {
        Changes::default()
    } else {
        folder_copies::changes(environment, &repo.path, &copy.path)
            .await
            .map_err(unprocessable)?
    };
    let is_deleted = folder_copies::remove_worktrees(environment, &repo.path, &copy.path, branch)
        .await
        .map_err(unprocessable)?;
    if is_missing {
        return Ok(is_deleted);
    }

    let files: Vec<String> = changes
        .changed
        .into_iter()
        .chain(changes.conflicts.into_iter().filter(|path| copy_wins.contains(path)))
        .collect();
    folder_copies::finish(environment, &repo.path, &copy.path, &files, &changes.deleted)
        .await
        .map_err(unprocessable)?;
    Ok(is_deleted)
}

async fn uncommitted(environment: &Environment, repo: &Project, worktree: &Project) -> laravel::Result<Vec<String>> {
    let found = if worktree.copy {
        folder_copies::uncommitted(environment, &repo.path, &worktree.path).await
    } else {
        worktrees::uncommitted(environment, &worktree.path).await
    };
    found.map_err(unprocessable)
}

/// The Worktree's Environment and repo; a repo Project has nothing to finish.
async fn repo_of(worktree: &Project) -> laravel::Result<(Environment, Project)> {
    let Some(repo_id) = worktree.parent_id else {
        return Err(laravel::abort(404));
    };
    let repo = Project::find_or_fail(repo_id).await?;
    let environment = Environment::find_or_fail(repo.environment_id).await?;
    Ok((environment, repo))
}

fn unprocessable(message: String) -> laravel::Error {
    laravel::abort_with(422, message)
}
