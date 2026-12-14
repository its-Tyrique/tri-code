//! Making a Worktree, for New worktree and for an agent's create_worktree alike.

use laravel::model::{create, update};

use crate::actions;
use crate::config::commands;
use crate::models::{Environment, Project, Window, WindowKind, WindowOpener};
use crate::services::{folder_copies, worktrees};

/// What to check out and how.
pub struct Checkout {
    /// The whole branch name, prefix included.
    pub branch: String,
    /// A new branch from HEAD, or one the repo has. A Folder Copy ignores it.
    pub is_new: bool,
    /// Saved on the repo for next time; it only shapes the folder's name here.
    pub branch_prefix: Option<String>,
    pub setup: Option<String>,
    /// The ignored files to copy, paths in the repo.
    pub copy_ignored: Vec<String>,
}

/// Why a Worktree wasn't made: the field at fault (as the dialog names it) and what to say.
pub struct Refusal {
    pub field: &'static str,
    pub message: String,
}

/// Checks the branch out into `<repo>.worktrees/<name>` and copies the ticked ignored files there;
/// a folder that isn't a repo is copied there instead, its nested repos checked out on the branch
/// (a Folder Copy, ADR 0003). Saves the prefix, setup and ticks on the repo, and adds the Worktree's
/// row, opened when `is_opened`.
pub async fn create(
    mut repo: Project,
    checkout: Checkout,
    is_opened: bool,
) -> laravel::Result<Result<Project, Refusal>> {
    let refuse = |field, message: String| Ok(Err(Refusal { field, message }));
    let environment = Environment::find_or_fail(repo.environment_id).await?;
    let branch = checkout.branch.trim();
    if !worktrees::is_branch_name(&environment, &repo.path, branch).await {
        return refuse("branch", "That isn't a name git takes for a branch.".into());
    }
    let is_repo = worktrees::list(&environment, &repo.path).await.is_ok();
    let existing = worktrees::branches(&environment, &repo.path).await.unwrap_or_default();
    let has_branch = existing.iter().any(|name| name == branch);
    if is_repo && checkout.is_new && has_branch {
        return refuse(
            "branch",
            "The repo has that branch already: check it out instead.".into(),
        );
    }
    if is_repo && !checkout.is_new && !has_branch {
        return refuse("branch", "The repo has no such branch.".into());
    }
    let copy = checkout.copy_ignored;
    if let Some(file) = copy.iter().find(|file| worktrees::leaves(file)) {
        return refuse("copyIgnored", format!("{file} is not inside the repo."));
    }

    let prefix = checkout
        .branch_prefix
        .as_deref()
        .map(str::trim)
        .filter(|prefix| !prefix.is_empty());
    let folder = worktrees::folder_for(&repo.path, branch, prefix);
    if !is_repo {
        if let Err(message) = folder_copies::make(&environment, &repo.path, &folder, branch).await {
            return refuse("branch", message);
        }
    } else if let Err(message) = worktrees::add(&environment, &repo.path, &folder, branch, checkout.is_new).await {
        return refuse("branch", message);
    } else if let Err(message) = worktrees::copy_files(&environment, &repo.path, &folder, &copy).await {
        return refuse(
            "copyIgnored",
            format!("The checkout was made, but copying failed: {message}"),
        );
    }

    let setup = checkout.setup.filter(|setup| !setup.trim().is_empty());
    update!(repo {
        branch_prefix: prefix.map(str::to_owned),
        setup: setup.clone(),
        copy_ignored: (!copy.is_empty()).then(|| copy.join("\n")),
    })
    .await?;

    let last_position: Option<i64> = Project::query()
        .filter(Project::parent_id.eq(repo.id))
        .max(Project::position)
        .await?;
    let name = folder.rsplit('/').next().unwrap_or(branch).to_owned();
    let worktree = create!(Project {
        environment: &environment,
        name,
        path: folder,
        position: last_position.map_or(0, |position| position + 1),
        color: repo.color.clone(),
        parent_id: Some(repo.id),
        branch: Some(branch.to_owned()),
        copy: !is_repo,
        opened_at: is_opened.then(laravel::now),
    })
    .await?;
    Ok(Ok(worktree))
}

/// The window that runs the repo's setup script once in the new Worktree, when it has one.
pub async fn open_setup(repo: &Project, worktree: &Project) -> laravel::Result<Option<Window>> {
    if repo.setup.as_deref().is_none_or(|setup| setup.trim().is_empty()) {
        return Ok(None);
    }
    let window = actions::windows::open(
        worktree,
        WindowKind::Terminal,
        Some(commands::SETUP.to_owned()),
        WindowOpener::User,
    )
    .await?;
    Ok(Some(window))
}
