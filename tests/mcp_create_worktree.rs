//! create_worktree: an agent makes a Worktree and its Window moves there.

use std::path::{Path, PathBuf};

use app::models::{Environment, Project, Window, WindowOpener, WindowToken};
use app::services::execution;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::Value;

/// A real repository on `main` with one commit, in a folder no other test shares.
fn repository(name: &str) -> PathBuf {
    let parent = std::env::temp_dir().join(format!("tri-code-mcp-worktree-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    let folder = parent.join("app");
    std::fs::create_dir_all(&folder).unwrap();
    let folder = folder.canonicalize().unwrap();
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["config", "user.name", "Test"],
        &["config", "user.email", "test@example.com"],
        &["commit", "-q", "--allow-empty", "-m", "First"],
    ] {
        git(&folder, args);
    }
    folder
}

fn git(folder: &Path, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .args(args)
        .current_dir(folder)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

/// The repo as the open Project, with an agent Window running `command` in it.
async fn agent_in(repo: &Path, command: &str) -> laravel::Result<(Project, Window)> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .unwrap();
    let project = create!(Project {
        environment: &local,
        name: "app",
        path: repo.to_str().unwrap().to_owned(),
        color: "#7aa2f7",
        branch_prefix: Some("waldo/".to_owned()),
        opened_at: laravel::now(),
    })
    .await?;
    let window = create!(Window {
        project: &project,
        position: 0_i64,
        command: Some(command.to_owned()),
        opened_by: WindowOpener::User,
    })
    .await?;
    Ok((project, window))
}

async fn call(app: &Application, window: &Window, branch: &str) -> laravel::Result<(String, bool)> {
    let token = WindowToken::for_window(window).await?;
    let response = app
        .post("/mcp")
        .token(&token)
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "create_worktree", "arguments": { "branch": branch } }
        }))
        .await;
    response.assert_ok();
    let body: Value = response.json();
    Ok((
        body["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        body["result"]["isError"] == json!(true),
    ))
}

#[laravel::test]
async fn the_worktree_is_made_with_the_prefix_and_the_agents_window_moves_there(
    app: Application,
) -> laravel::Result<()> {
    let repo = repository("claude");
    let (project, window) = agent_in(&repo, "claude").await?;

    let (text, is_error) = call(&app, &window, "fix-sync").await?;

    assert!(!is_error, "{text}");
    let worktree = Project::first_where(Project::parent_id.eq(project.id)).await?.unwrap();
    let folder = format!("{}.worktrees/fix-sync", repo.display());
    assert_eq!(worktree.path, folder);
    assert_eq!(worktree.branch.as_deref(), Some("waldo/fix-sync"));
    assert_eq!(
        git(Path::new(&folder), &["branch", "--show-current"]).trim(),
        "waldo/fix-sync"
    );
    assert_eq!(Window::find_or_fail(window.id).await?.project_id, worktree.id);
    let shown = Project::query().scope(Project::opened_last).first().await?.unwrap();
    assert_eq!(
        shown.id, worktree.id,
        "the view follows: the agent's project was on screen"
    );
    assert!(
        text.contains(&format!("EnterWorktree with path \"{folder}\"")),
        "{text}"
    );
    Ok(())
}

#[laravel::test]
async fn the_view_stays_when_the_agents_project_wasnt_on_screen(app: Application) -> laravel::Result<()> {
    let repo = repository("hidden");
    let (project, window) = agent_in(&repo, "claude").await?;
    let (other, _) = agent_in(&repository("other"), "shell").await?;
    let mut other = other;
    update!(other {
        opened_at: laravel::now() + 1.minutes()
    })
    .await?;

    call(&app, &window, "quiet").await?;

    let worktree = Project::first_where(Project::parent_id.eq(project.id)).await?.unwrap();
    assert_eq!(Window::find_or_fail(window.id).await?.project_id, worktree.id);
    assert_eq!(
        Project::query().scope(Project::opened_last).first().await?.unwrap().id,
        other.id
    );
    Ok(())
}

#[laravel::test]
async fn a_branch_the_repo_has_is_checked_out_as_typed_with_the_saved_setup(app: Application) -> laravel::Result<()> {
    // The setup script runs in a Terminal: on a host of the test's own, never the running app's...
    app.swap(app::testing::terminal_host());
    let repo = repository("existing");
    git(&repo, &["branch", "feature"]);
    let (mut project, window) = agent_in(&repo, "claude").await?;
    update!(project {
        setup: Some("true".to_owned())
    })
    .await?;

    let (text, is_error) = call(&app, &window, "feature").await?;

    assert!(!is_error, "{text}");
    let worktree = Project::first_where(Project::parent_id.eq(project.id)).await?.unwrap();
    assert_eq!(worktree.branch.as_deref(), Some("feature"));
    let setup = Window::first_where(Window::command.eq("setup")).await?.unwrap();
    assert_eq!(setup.project_id, worktree.id);
    assert!(
        text.contains(&format!("setup script is running in window {}", setup.id)),
        "{text}"
    );
    Ok(())
}

#[laravel::test]
async fn a_pi_restarts_in_the_worktree_on_a_fork_of_its_conversation(app: Application) -> laravel::Result<()> {
    let repo = repository("pi");
    let (_, mut window) = agent_in(&repo, "pi").await?;
    update!(window {
        agent_session: Some("old-session".to_owned())
    })
    .await?;

    let (text, _) = call(&app, &window, "fork").await?;

    assert!(text.contains("end your turn now"), "{text}");
    let moved = Window::find_or_fail(window.id).await?;
    assert_eq!(moved.agent_fork.as_deref(), Some("old-session"));
    let shell = execution::window_shell(&moved).await?;
    let line = shell.args.join(" ");
    assert!(line.contains("--fork old-session --session-id "), "{line}");
    let relaunched = Window::find_or_fail(window.id).await?;
    assert_eq!(relaunched.agent_fork, None, "the fork happens once");
    assert_ne!(relaunched.agent_session.as_deref(), Some("old-session"));
    Ok(())
}

#[laravel::test]
async fn a_name_git_wont_take_is_a_failure_the_agent_reads(app: Application) -> laravel::Result<()> {
    let (project, window) = agent_in(&repository("bad"), "claude").await?;

    let (text, is_error) = call(&app, &window, "bad..name").await?;

    assert!(is_error);
    assert!(text.contains("isn't a name git takes"), "{text}");
    assert!(Project::first_where(Project::parent_id.eq(project.id)).await?.is_none());
    Ok(())
}
