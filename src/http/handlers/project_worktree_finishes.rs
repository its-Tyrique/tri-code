use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Environment, Project, Window};
use crate::services::terminals::{self, Terminals};
use crate::services::worktrees;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    branch: Option<String>,
    /// What finishing would throw away, by path.
    uncommitted: Vec<String>,
    /// The checkout's folder is gone already: finishing only forgets it.
    is_missing: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct NewFinish {
    /// Finish even though the checkout has uncommitted changes.
    #[serde(default)]
    pub discard: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finished {
    branch: Option<String>,
    /// Deleted because it was merged; an unmerged branch is kept.
    is_branch_deleted: bool,
}

/// What finishing the Worktree would do: its branch, and what it would throw away.
pub async fn show(worktree: Project) -> laravel::Result<Json<Preview>> {
    let (environment, _) = repo_of(&worktree).await?;
    let is_missing = !exists(&environment, &worktree.path).await;
    let uncommitted = if is_missing {
        Vec::new()
    } else {
        worktrees::uncommitted(&environment, &worktree.path)
            .await
            .map_err(|message| laravel::abort_with(422, message))?
    };

    Ok(Json(Preview {
        branch: worktree.branch,
        uncommitted,
        is_missing,
    }))
}

/// Removes the checkout, deletes its branch when it is merged, and forgets the Worktree: its
/// Terminals end and its row and Windows go. Uncommitted changes stop it unless they are discarded.
pub async fn store(
    worktree: Project,
    terminals: Inject<Terminals>,
    Valid(input): Valid<NewFinish>,
) -> laravel::Result<Json<Finished>> {
    let (environment, mut repo) = repo_of(&worktree).await?;
    let is_missing = !exists(&environment, &worktree.path).await;
    if !is_missing && !input.discard {
        let uncommitted = worktrees::uncommitted(&environment, &worktree.path)
            .await
            .map_err(|message| laravel::abort_with(422, message))?;
        if !uncommitted.is_empty() {
            return Err(laravel::abort_with(
                422,
                format!("{} has uncommitted changes.", worktree.name),
            ));
        }
    }

    let windows = Window::query().filter(Window::project_id.eq(worktree.id)).get().await?;
    terminals::end_terminals_of(&terminals, &windows).await?;
    worktrees::remove(&environment, &repo.path, &worktree.path, is_missing)
        .await
        .map_err(|message| laravel::abort_with(422, message))?;
    let is_branch_deleted = match worktree.branch.as_deref() {
        Some(branch) => worktrees::delete_if_merged(&environment, &repo.path, branch).await,
        None => false,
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

/// The Worktree's Environment and repo; a repo Project has nothing to finish.
async fn repo_of(worktree: &Project) -> laravel::Result<(Environment, Project)> {
    let Some(repo_id) = worktree.parent_id else {
        return Err(laravel::abort(404));
    };
    let repo = Project::find_or_fail(repo_id).await?;
    let environment = Environment::find_or_fail(repo.environment_id).await?;
    Ok((environment, repo))
}

async fn exists(environment: &Environment, folder: &str) -> bool {
    crate::services::git::read(environment, folder, &["rev-parse", "--git-dir"], false)
        .await
        .is_ok()
}
