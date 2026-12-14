use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions;
use crate::actions::worktrees::{Checkout, Refusal};
use crate::config::commands;
use crate::models::{Project, WindowKind, WindowOpener};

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

/// Makes the Worktree (`actions::worktrees::create`) and opens it with a shell, and its setup script
/// in a window of its own.
pub async fn store(repo: Project, Valid(input): Valid<NewWorktree>) -> laravel::Result<Redirect> {
    if repo.parent_id.is_some() {
        return Err(laravel::abort(404));
    }
    let checkout = Checkout {
        branch: input.branch,
        is_new: input.is_new,
        branch_prefix: input.branch_prefix,
        setup: input.setup,
        copy_ignored: input.copy_ignored.unwrap_or_default(),
    };
    let worktree = match actions::worktrees::create(repo.clone(), checkout, true).await? {
        Ok(worktree) => worktree,
        Err(Refusal { field, message }) => invalid!(field.to_owned() => message),
    };

    actions::windows::open(
        &worktree,
        WindowKind::Terminal,
        Some(commands::SHELL.id.to_owned()),
        WindowOpener::User,
    )
    .await?;
    let repo = Project::find_or_fail(repo.id).await?;
    actions::worktrees::open_setup(&repo, &worktree).await?;
    Ok(Redirect::back())
}
