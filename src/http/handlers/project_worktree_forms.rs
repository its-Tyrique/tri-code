use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Environment, Project};
use crate::services::folder_copies;
use crate::services::worktrees::{self, IgnoredFile};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeForm {
    /// What the repo's last Worktree was made with.
    branch_prefix: Option<String>,
    setup: Option<String>,
    /// The ignored files ticked last time, by path.
    copy_ignored: Vec<String>,
    /// The ignored files worth copying that the repo has now.
    ignored: Vec<IgnoredFile>,
    /// The repo's local branches, to check out one that exists.
    branches: Vec<String>,
    /// Not a repo: the folder is copied, and these nested repos are checked out on the branch.
    copied_repos: Option<Vec<String>>,
}

/// What the New worktree dialog starts from: the repo's saved prefix, setup and ticks, its ignored
/// files and its branches.
pub async fn show(project: Project) -> laravel::Result<Json<WorktreeForm>> {
    if project.parent_id.is_some() {
        return Err(laravel::abort(404));
    }
    let environment = Environment::find_or_fail(project.environment_id).await?;
    let unprocessable = |message: String| laravel::abort_with(422, message);
    if worktrees::list(&environment, &project.path).await.is_err() {
        let repos = folder_copies::repos_in(&environment, &project.path)
            .await
            .map_err(unprocessable)?;
        return Ok(Json(WorktreeForm {
            branch_prefix: project.branch_prefix,
            setup: project.setup,
            copy_ignored: Vec::new(),
            ignored: Vec::new(),
            branches: Vec::new(),
            copied_repos: Some(repos),
        }));
    }
    let branches = worktrees::branches(&environment, &project.path)
        .await
        .map_err(unprocessable)?;
    let ignored = worktrees::ignored(&environment, &project.path)
        .await
        .map_err(unprocessable)?;

    Ok(Json(WorktreeForm {
        branch_prefix: project.branch_prefix,
        setup: project.setup,
        copy_ignored: project
            .copy_ignored
            .as_deref()
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect(),
        ignored,
        branches,
        copied_repos: None,
    }))
}
