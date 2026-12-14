use std::time::Duration;

use laravel::model::update;
use serde::Deserialize;
use serde_json::{Value, json};

use super::Outcome;
use super::open_window::start_terminal;
use crate::actions;
use crate::actions::worktrees::Checkout;
use crate::models::{Environment, Project, Window};
use crate::services::execution;
use crate::services::page_events::{PageEvent, PageEvents};
use crate::services::terminals::Terminals;
use crate::services::worktrees;

pub const NAME: &str = "create_worktree";

/// How long a pi's terminal must stay quiet before it is restarted: its turn has ended.
const QUIET: Duration = Duration::from_secs(3);
/// The longest a pi is waited for; then it is restarted anyway.
const MOST: Duration = Duration::from_secs(120);

#[derive(Deserialize)]
pub struct Input {
    branch: String,
}

pub fn spec() -> Value {
    super::spec(
        NAME,
        "Make a tri-code Worktree of this project (its folder, sidebar row and saved setup script) and move this window to it. Use it instead of EnterWorktree's name option or git worktree add when the user asks for a worktree. Afterwards, switch your working directory to the path it returns.",
        json!({
            "type": "object",
            "properties": {
                "branch": { "type": "string", "description": "The branch name. A new branch gets the repo's branch prefix; an existing branch is checked out as it is." }
            },
            "required": ["branch"]
        }),
        false,
        false,
    )
}

/// Makes the Worktree with the repo's saved prefix, setup and ticks (a Folder Copy for a folder that
/// isn't a repo), and moves the caller's Window there. The view follows only when the caller's
/// Project was the one on screen. A pi is restarted there on a fork of its conversation once its
/// turn ends; any other agent is told to change folder itself.
pub async fn handle(caller: &Window, input: Input) -> Outcome {
    let typed = input.branch.trim();
    if typed.is_empty() {
        return Ok(Err("branch is empty".into()));
    }
    let Some(project) = Project::find(caller.project_id).await? else {
        return Ok(Err("this window's project is gone".into()));
    };
    let repo = match project.parent_id {
        Some(id) => Project::find_or_fail(id).await?,
        None => project.clone(),
    };
    let environment = Environment::find_or_fail(repo.environment_id).await?;
    let existing = worktrees::branches(&environment, &repo.path).await.unwrap_or_default();
    let branch = full_branch(typed, repo.branch_prefix.as_deref(), &existing);
    let is_shown = Project::query()
        .scope(Project::opened_last)
        .first()
        .await?
        .is_some_and(|open| open.id == project.id);

    let checkout = Checkout {
        is_new: !existing.contains(&branch),
        branch: branch.clone(),
        branch_prefix: repo.branch_prefix.clone(),
        setup: repo.setup.clone(),
        copy_ignored: repo
            .copy_ignored
            .as_deref()
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect(),
    };
    let worktree = match actions::worktrees::create(repo.clone(), checkout, is_shown).await? {
        Ok(worktree) => worktree,
        Err(refusal) => return Ok(Err(refusal.message)),
    };

    let mut moved = caller.clone();
    update!(moved {
        project_id: worktree.id,
        workspace: worktree.workspace,
        position: 0_i64,
        focused_at: laravel::now(),
    })
    .await?;
    let setup = actions::worktrees::open_setup(&repo, &worktree).await?;
    if let Some(setup) = &setup {
        start_terminal(setup).await?;
    }
    let restarts = moved.command.as_deref() == Some("pi") && moved.agent_session.is_some();
    if restarts {
        let fork = moved.agent_session.clone();
        update!(moved { agent_fork: fork }).await?;
        tokio::spawn(restart_when_quiet(moved.clone()));
    }
    laravel::resolve::<PageEvents>().await?.tell(PageEvent::WindowShown {
        project_id: worktree.id,
        window_id: moved.id,
    });

    Ok(Ok(answer(&worktree, &branch, restarts, setup.as_ref())))
}

/// What the agent is told to do next.
fn answer(worktree: &Project, branch: &str, restarts: bool, setup: Option<&Window>) -> String {
    let path = &worktree.path;
    let mut text = format!(
        "Worktree on branch {branch} at {path}. This window has moved there in tri-code, but your working directory has not.\n"
    );
    if restarts {
        text.push_str("tri-code restarts you in that folder, with this conversation, as soon as this turn ends. Don't call any more tools or edit anything: end your turn now with one short line.");
    } else {
        text.push_str(&format!("Claude: call EnterWorktree with path \"{path}\" now. If you already entered a worktree this session, call ExitWorktree with action \"keep\" first. Other agents: use that folder's full path for every file and command, because your process is still in the old folder."));
    }
    if let Some(setup) = setup {
        text.push_str(&format!(
            "\nIts setup script is running in window {}. The window closes when it succeeds and stays open if it fails.",
            setup.id
        ));
    }
    text
}

/// The branch an agent means: one the repo has, as typed; else a new one with the repo's prefix,
/// unless it is typed already.
pub fn full_branch(typed: &str, prefix: Option<&str>, existing: &[String]) -> String {
    let prefix = prefix.map(str::trim).unwrap_or_default();
    if existing.iter().any(|name| name == typed) || prefix.is_empty() || typed.starts_with(prefix) {
        return typed.to_owned();
    }
    format!("{prefix}{typed}")
}

/// Restarts the Window's pi once its terminal has gone quiet (its turn has ended), in the Worktree,
/// on a fork of its conversation (`agent_fork`).
async fn restart_when_quiet(window: Window) {
    let Ok(terminals) = laravel::resolve::<Terminals>().await else {
        return;
    };
    let Some(key) = window.terminal_key() else {
        return;
    };
    let started = tokio::time::Instant::now();
    let (mut written, mut since) = (None, started);
    while started.elapsed() < MOST {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let now = terminals
            .snapshot(&key)
            .await
            .ok()
            .flatten()
            .map(|snapshot| snapshot.written);
        if now != written {
            (written, since) = (now, tokio::time::Instant::now());
        } else if since.elapsed() >= QUIET {
            break;
        }
    }

    let _ = terminals.kill(&key).await;
    let Ok(Some(window)) = Window::find(window.id).await else {
        return;
    };
    if let Ok(shell) = execution::window_shell(&window).await {
        let _ = terminals.attach(&key, shell, 80, 24).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_branch_the_repo_has_is_taken_as_typed_and_a_new_one_gets_the_prefix() {
        let existing = ["main".to_owned(), "feature".to_owned()];
        assert_eq!(full_branch("feature", Some("waldo/"), &existing), "feature");
        assert_eq!(full_branch("fix", Some("waldo/"), &existing), "waldo/fix");
        assert_eq!(full_branch("waldo/fix", Some("waldo/"), &existing), "waldo/fix");
        assert_eq!(full_branch("fix", None, &existing), "fix");
    }
}
