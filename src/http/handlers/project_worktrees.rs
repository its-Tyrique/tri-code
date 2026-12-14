use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions;
use crate::config::commands;
use crate::models::{Environment, Project, WindowKind, WindowOpener};
use crate::services::{folder_copies, worktrees};

#[laravel::input]
#[validate(anyone)]
pub struct NewWorktree {
    /// The whole branch name, prefix included.
    #[validate(required, max_length(255))]
    pub branch: String,
    /// A new branch from HEAD, or one the repo has.
    #[serde(rename = "isNew")]
    pub is_new: bool,
    /// Saved on the repo for next time; it only shapes the folder's name here.
    #[serde(rename = "branchPrefix")]
    #[validate(max_length(255))]
    pub branch_prefix: Option<String>,
    #[validate(max_length(65_536))]
    pub setup: Option<String>,
    /// The ignored files to copy, paths in the repo.
    #[serde(rename = "copyIgnored")]
    pub copy_ignored: Option<Vec<String>>,
}

/// Checks the branch out into `<repo>.worktrees/<name>` and copies the ticked ignored files there;
/// a folder that isn't a repo is copied there instead, its nested repos checked out on the branch
/// (a Folder Copy, ADR 0003). Saves the prefix, setup and ticks on the repo, and opens the new
/// Worktree with a shell, and its setup script in a window of its own.
pub async fn store(repo: Project, Valid(input): Valid<NewWorktree>) -> laravel::Result<Redirect> {
    if repo.parent_id.is_some() {
        return Err(laravel::abort(404));
    }
    let environment = Environment::find_or_fail(repo.environment_id).await?;
    let branch = input.branch.trim();
    if !worktrees::is_branch_name(&environment, &repo.path, branch).await {
        invalid!(branch => "That isn't a name git takes for a branch.");
    }
    let is_repo = worktrees::list(&environment, &repo.path).await.is_ok();
    let existing = worktrees::branches(&environment, &repo.path).await.unwrap_or_default();
    if is_repo && input.is_new && existing.iter().any(|name| name == branch) {
        invalid!(branch => "The repo has that branch already: check it out instead.");
    }
    if is_repo && !input.is_new && !existing.iter().any(|name| name == branch) {
        invalid!(branch => "The repo has no such branch.");
    }

    let copy = input.copy_ignored.unwrap_or_default();
    if let Some(file) = copy.iter().find(|file| worktrees::leaves(file)) {
        invalid!("copyIgnored" => format!("{file} is not inside the repo."));
    }

    let prefix = input
        .branch_prefix
        .as_deref()
        .map(str::trim)
        .filter(|prefix| !prefix.is_empty());
    let folder = worktrees::folder_for(&repo.path, branch, prefix);
    if !is_repo {
        if let Err(message) = folder_copies::make(&environment, &repo.path, &folder, branch).await {
            invalid!(branch => message);
        }
    } else if let Err(message) = worktrees::add(&environment, &repo.path, &folder, branch, input.is_new).await {
        invalid!(branch => message);
    } else if let Err(message) = worktrees::copy_files(&environment, &repo.path, &folder, &copy).await {
        invalid!("copyIgnored" => format!("The checkout was made, but copying failed: {message}"));
    }

    let setup = input.setup.filter(|setup| !setup.trim().is_empty());
    let mut repo = repo;
    update!(repo {
        branch_prefix: prefix.map(str::to_owned),
        setup: setup.clone(),
        copy_ignored: (!copy.is_empty()).then(|| copy.join("\n")),
    })
    .await?;

    let worktree = open(&repo, &environment, folder, branch, !is_repo).await?;
    actions::windows::open(
        &worktree,
        WindowKind::Terminal,
        Some(commands::SHELL.id.to_owned()),
        WindowOpener::User,
    )
    .await?;
    if setup.is_some() {
        actions::windows::open(
            &worktree,
            WindowKind::Terminal,
            Some(commands::SETUP.to_owned()),
            WindowOpener::User,
        )
        .await?;
    }
    Ok(Redirect::back())
}

/// The Worktree's row, opened: the sidebar lists it under its repo and the Canvas shows it.
async fn open(
    repo: &Project,
    environment: &Environment,
    folder: String,
    branch: &str,
    is_copy: bool,
) -> laravel::Result<Project> {
    let last_position: Option<i64> = Project::query()
        .filter(Project::parent_id.eq(repo.id))
        .max(Project::position)
        .await?;
    let name = folder.rsplit('/').next().unwrap_or(branch).to_owned();

    create!(Project {
        environment,
        name,
        path: folder,
        position: last_position.map_or(0, |position| position + 1),
        color: repo.color.clone(),
        parent_id: Some(repo.id),
        branch: Some(branch.to_owned()),
        copy: is_copy,
        opened_at: laravel::now(),
    })
    .await
}
