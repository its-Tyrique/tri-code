#[allow(dead_code, reason = "each test file uses only some of the stand-in ssh helpers")]
mod support;

use std::path::{Path, PathBuf};

use app::models::{Environment, Project, Window};
use laravel::model::create;
use laravel::testing::prelude::*;
use support::{last_ssh_call, stub_ssh};

/// A real repository on `main` with one commit, in a folder no other test shares. Its real path,
/// as git reports it (macOS's temp folder is behind a symlink).
fn repository(name: &str) -> PathBuf {
    let parent = std::env::temp_dir().join(format!("tri-code-worktrees-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    let folder = parent.join("app");
    std::fs::create_dir_all(&folder).unwrap();
    let folder = folder.canonicalize().unwrap();
    git(&folder, &["init", "-q", "-b", "main"]);
    git(&folder, &["config", "user.name", "Test"]);
    git(&folder, &["config", "user.email", "test@example.com"]);
    std::fs::write(folder.join("readme.md"), "hello").unwrap();
    git(&folder, &["add", "readme.md"]);
    git(&folder, &["commit", "-q", "-m", "First"]);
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

fn sibling(repo: &Path, name: &str) -> String {
    format!("{}.worktrees/{name}", repo.to_str().unwrap())
}

async fn project_for(folder: &Path) -> laravel::Result<Project> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");
    create!(Project {
        environment: &local,
        name: "app",
        path: folder.to_str().unwrap().to_owned(),
        color: "#7aa2f7",
        opened_at: laravel::now(),
    })
    .await
}

#[laravel::test]
async fn checkouts_in_the_worktrees_folder_become_rows_under_the_repo(app: Application) -> laravel::Result<()> {
    let repo = repository("adopt");
    git(
        &repo,
        &["worktree", "add", "-q", "-b", "waldo/fix", &sibling(&repo, "fix")],
    );
    let elsewhere = repo.parent().unwrap().join("elsewhere");
    git(
        &repo,
        &["worktree", "add", "-q", "-b", "other", elsewhere.to_str().unwrap()],
    );
    let project = project_for(&repo).await?;

    app.post(format!("/projects/{}/worktree-scans", project.id))
        .await
        .assert_ok()
        .assert_json_path("branch", "main")
        .assert_json_path("adopted", 1)
        .assert_json_path("worktrees.0.branch", "waldo/fix")
        .assert_json_path("worktrees.0.missing", false);

    let rows = Project::query().filter(Project::parent_id.eq(project.id)).get().await?;
    assert_eq!(rows.len(), 1, "only the checkout in app.worktrees/ is the repo's");
    assert_eq!(rows[0].path, sibling(&repo, "fix"));
    assert_eq!(rows[0].branch.as_deref(), Some("waldo/fix"));
    assert_eq!(rows[0].color, project.color);

    app.post(format!("/projects/{}/worktree-scans", project.id))
        .await
        .assert_ok()
        .assert_json_path("adopted", 0);
    Ok(())
}

#[laravel::test]
async fn a_checkout_whose_folder_is_gone_shows_as_missing(app: Application) -> laravel::Result<()> {
    let repo = repository("missing");
    git(&repo, &["worktree", "add", "-q", "-b", "gone", &sibling(&repo, "gone")]);
    let project = project_for(&repo).await?;
    app.post(format!("/projects/{}/worktree-scans", project.id))
        .await
        .assert_ok();

    std::fs::remove_dir_all(sibling(&repo, "gone")).unwrap();

    app.post(format!("/projects/{}/worktree-scans", project.id))
        .await
        .assert_ok()
        .assert_json_path("worktrees.0.missing", true);
    Ok(())
}

#[laravel::test]
async fn a_folder_that_isnt_a_repo_has_no_worktrees(app: Application) -> laravel::Result<()> {
    let folder = std::env::temp_dir().join(format!("tri-code-worktrees-plain-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let project = project_for(&folder.canonicalize().unwrap()).await?;

    app.post(format!("/projects/{}/worktree-scans", project.id))
        .await
        .assert_ok()
        .assert_json_path("branch", serde_json::Value::Null)
        .assert_json_count_at("worktrees", 0);
    Ok(())
}

#[laravel::test]
async fn a_worktree_has_no_worktrees_of_its_own(app: Application) -> laravel::Result<()> {
    let repo = repository("nested");
    git(&repo, &["worktree", "add", "-q", "-b", "fix", &sibling(&repo, "fix")]);
    let project = project_for(&repo).await?;
    app.post(format!("/projects/{}/worktree-scans", project.id))
        .await
        .assert_ok();
    let worktree = Project::first_where(Project::parent_id.eq(project.id)).await?.unwrap();

    app.post(format!("/projects/{}/worktree-scans", worktree.id))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn removing_a_repo_removes_its_worktrees_rows_and_windows(app: Application) -> laravel::Result<()> {
    let repo = repository("remove");
    git(&repo, &["worktree", "add", "-q", "-b", "fix", &sibling(&repo, "fix")]);
    let project = project_for(&repo).await?;
    app.post(format!("/projects/{}/worktree-scans", project.id))
        .await
        .assert_ok();
    let worktree = Project::first_where(Project::parent_id.eq(project.id)).await?.unwrap();
    app.post(format!("/projects/{}/windows", worktree.id))
        .from("/")
        .json(json!({ "kind": "git" }))
        .await
        .assert_redirect_back_without_errors();

    app.delete(format!("/projects/{}", project.id))
        .from("/")
        .await
        .assert_redirect_back_without_errors();

    assert!(Project::find(worktree.id).await?.is_none());
    assert_eq!(Window::query().count().await?, 0);
    assert!(Path::new(&sibling(&repo, "fix")).exists(), "the folder stays");
    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn a_remote_repos_checkouts_are_read_over_ssh(app: Application) -> laravel::Result<()> {
    let repo = repository("remote");
    git(&repo, &["worktree", "add", "-q", "-b", "fix", &sibling(&repo, "fix")]);
    let remote = create!(Environment {
        name: "pi@git.lan",
        destination: "pi@git.lan",
        position: 1
    })
    .await?;
    let project = create!(Project {
        environment: &remote,
        name: "app",
        path: repo.to_str().unwrap().to_owned(),
    })
    .await?;

    app.post(format!("/projects/{}/worktree-scans", project.id))
        .await
        .assert_ok()
        .assert_json_path("adopted", 1);

    assert!(
        last_ssh_call("pi@git.lan").contains("worktree list --porcelain"),
        "git ran on the Environment"
    );
    let worktree = Project::first_where(Project::parent_id.eq(project.id)).await?.unwrap();
    assert_eq!(worktree.environment_id, remote.id);
    Ok(())
}

#[laravel::test]
async fn a_worktree_takes_a_title_and_drops_it_to_follow_its_branch(app: Application) -> laravel::Result<()> {
    let repo = repository("title");
    git(&repo, &["worktree", "add", "-q", "-b", "fix", &sibling(&repo, "fix")]);
    let project = project_for(&repo).await?;
    app.post(format!("/projects/{}/worktree-scans", project.id))
        .await
        .assert_ok();
    let worktree = Project::first_where(Project::parent_id.eq(project.id)).await?.unwrap();

    app.patch(format!("/projects/{}", worktree.id))
        .from("/")
        .json(json!({ "title": "Sync fix" }))
        .await
        .assert_redirect_back_without_errors();
    assert_eq!(
        Project::find_or_fail(worktree.id).await?.title.as_deref(),
        Some("Sync fix")
    );

    app.patch(format!("/projects/{}", worktree.id))
        .from("/")
        .json(json!({ "title": null }))
        .await
        .assert_redirect_back_without_errors();
    assert_eq!(Project::find_or_fail(worktree.id).await?.title, None);
    Ok(())
}

/// The repo with ignored files: an env file and a data file worth copying, and one in node_modules
/// that never is.
fn repository_with_ignored(name: &str) -> PathBuf {
    let repo = repository(name);
    std::fs::write(repo.join(".gitignore"), ".env\n*.csv\nnode_modules/\n").unwrap();
    git(&repo, &["add", ".gitignore"]);
    git(&repo, &["commit", "-q", "-m", "Ignore"]);
    std::fs::write(repo.join(".env"), "SECRET=1").unwrap();
    std::fs::write(repo.join("people.csv"), "a,b").unwrap();
    std::fs::create_dir_all(repo.join("node_modules/x")).unwrap();
    std::fs::write(repo.join("node_modules/x/.env"), "no").unwrap();
    repo
}

#[laravel::test]
async fn the_form_offers_the_branches_and_the_ignored_files_worth_copying(app: Application) -> laravel::Result<()> {
    let repo = repository_with_ignored("form");
    git(&repo, &["branch", "feature"]);
    let project = project_for(&repo).await?;

    app.get(format!("/projects/{}/worktree-form", project.id))
        .await
        .assert_ok()
        .assert_json_path("branches", json!(["feature", "main"]))
        .assert_json_count_at("ignored", 2)
        .assert_json_path("ignored.0.path", ".env")
        .assert_json_path("ignored.0.size", 8)
        .assert_json_path("ignored.1.path", "people.csv")
        .assert_json_path("copyIgnored", json!([]));
    Ok(())
}

#[laravel::test]
async fn a_new_branch_gets_a_checkout_with_the_ticked_files_and_its_setup_window(
    app: Application,
) -> laravel::Result<()> {
    let repo = repository_with_ignored("create");
    let project = project_for(&repo).await?;

    app.post(format!("/projects/{}/worktrees", project.id))
        .from("/")
        .json(json!({
            "branch": "waldo/fix-sync",
            "isNew": true,
            "branchPrefix": "waldo/",
            "setup": "bun install",
            "copyIgnored": [".env"],
        }))
        .await
        .assert_redirect_back_without_errors();

    let folder = sibling(&repo, "fix-sync");
    assert_eq!(
        git(Path::new(&folder), &["branch", "--show-current"]).trim(),
        "waldo/fix-sync"
    );
    assert_eq!(std::fs::read_to_string(format!("{folder}/.env")).unwrap(), "SECRET=1");
    assert!(
        !Path::new(&format!("{folder}/people.csv")).exists(),
        "only ticked files are copied"
    );

    let repo_row = Project::find_or_fail(project.id).await?;
    assert_eq!(repo_row.branch_prefix.as_deref(), Some("waldo/"));
    assert_eq!(repo_row.setup.as_deref(), Some("bun install"));
    assert_eq!(repo_row.copy_ignored.as_deref(), Some(".env"));

    let worktree = Project::first_where(Project::parent_id.eq(project.id)).await?.unwrap();
    assert_eq!(worktree.path, folder);
    assert!(worktree.opened_at.is_some(), "the new Worktree is the open Project");
    let commands: Vec<Option<String>> = Window::query()
        .filter(Window::project_id.eq(worktree.id))
        .order_by(Window::position)
        .get()
        .await?
        .into_iter()
        .map(|window| window.command)
        .collect();
    assert_eq!(commands, [Some("shell".to_owned()), Some("setup".to_owned())]);
    Ok(())
}

#[laravel::test]
async fn an_existing_branch_is_checked_out_and_nothing_extra_opens(app: Application) -> laravel::Result<()> {
    let repo = repository("existing");
    git(&repo, &["branch", "feature"]);
    let project = project_for(&repo).await?;

    app.post(format!("/projects/{}/worktrees", project.id))
        .from("/")
        .json(json!({ "branch": "feature", "isNew": false }))
        .await
        .assert_redirect_back_without_errors();

    assert_eq!(
        git(Path::new(&sibling(&repo, "feature")), &["branch", "--show-current"]).trim(),
        "feature"
    );
    let worktree = Project::first_where(Project::parent_id.eq(project.id)).await?.unwrap();
    assert_eq!(
        Window::query()
            .filter(Window::project_id.eq(worktree.id))
            .count()
            .await?,
        1
    );
    Ok(())
}

#[laravel::test]
async fn a_branch_git_wont_take_or_that_clashes_is_invalid(app: Application) -> laravel::Result<()> {
    let repo = repository("invalid");
    let project = project_for(&repo).await?;
    let url = format!("/projects/{}/worktrees", project.id);

    app.post(&url)
        .json(json!({ "branch": "bad..name", "isNew": true }))
        .await
        .assert_invalid(&["branch"]);
    app.post(&url)
        .json(json!({ "branch": "main", "isNew": true }))
        .await
        .assert_invalid(&["branch"]);
    app.post(&url)
        .json(json!({ "branch": "nope", "isNew": false }))
        .await
        .assert_invalid(&["branch"]);
    app.post(&url)
        .json(json!({ "branch": "ok", "isNew": true, "copyIgnored": ["../outside"] }))
        .await
        .assert_invalid(&["copyIgnored"]);
    assert!(!Path::new(&sibling(&repo, "ok")).exists(), "nothing is checked out");
    Ok(())
}

#[laravel::test]
async fn the_setup_window_runs_the_repos_script_with_its_paths_filled_in(app: Application) -> laravel::Result<()> {
    let repo = repository("setup");
    let project = project_for(&repo).await?;
    app.post(format!("/projects/{}/worktrees", project.id))
        .from("/")
        .json(json!({ "branch": "fix", "isNew": true, "setup": "cp {repo}/a {worktree}/a" }))
        .await
        .assert_redirect_back_without_errors();
    let setup = Window::first_where(Window::command.eq("setup")).await?.unwrap();

    let shell = app::services::execution::window_shell(&setup).await?;

    let line = shell.args.last().unwrap();
    assert!(
        line.starts_with(&format!(
            "{{ cp {}/a {}/a; }} ||",
            repo.display(),
            sibling(&repo, "fix")
        )),
        "{line}"
    );
    Ok(())
}

/// A repo with a Worktree on `branch` made through the app, and that Worktree's row.
async fn with_worktree(app: &Application, name: &str, branch: &str) -> laravel::Result<(PathBuf, Project)> {
    let repo = repository(name);
    let project = project_for(&repo).await?;
    app.post(format!("/projects/{}/worktrees", project.id))
        .from("/")
        .json(json!({ "branch": branch, "isNew": true }))
        .await
        .assert_redirect_back_without_errors();
    let worktree = Project::first_where(Project::parent_id.eq(project.id)).await?.unwrap();
    Ok((repo, worktree))
}

#[laravel::test]
async fn finishing_a_merged_worktree_removes_its_folder_branch_row_and_windows(
    app: Application,
) -> laravel::Result<()> {
    let (repo, worktree) = with_worktree(&app, "finish-merged", "done").await?;

    app.get(format!("/projects/{}/finish", worktree.id))
        .await
        .assert_ok()
        .assert_json_path("branch", "done")
        .assert_json_path("uncommitted", json!([]))
        .assert_json_path("isMissing", false);
    app.post(format!("/projects/{}/finish", worktree.id))
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("isBranchDeleted", true);

    assert!(!Path::new(&worktree.path).exists());
    assert_eq!(git(&repo, &["branch", "--list", "done"]).trim(), "");
    assert!(Project::find(worktree.id).await?.is_none());
    assert_eq!(
        Window::query()
            .filter(Window::project_id.eq(worktree.id))
            .count()
            .await?,
        0
    );
    let repo_row = Project::find_or_fail(worktree.parent_id.unwrap()).await?;
    assert!(
        repo_row.opened_at.is_some(),
        "the repo is open after its open Worktree is finished"
    );
    Ok(())
}

#[laravel::test]
async fn an_unmerged_branch_is_kept(app: Application) -> laravel::Result<()> {
    let (repo, worktree) = with_worktree(&app, "finish-unmerged", "wip").await?;
    std::fs::write(Path::new(&worktree.path).join("new.txt"), "x").unwrap();
    git(Path::new(&worktree.path), &["add", "new.txt"]);
    git(Path::new(&worktree.path), &["commit", "-q", "-m", "Work"]);

    app.post(format!("/projects/{}/finish", worktree.id))
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("isBranchDeleted", false);

    assert!(!Path::new(&worktree.path).exists());
    assert_eq!(git(&repo, &["branch", "--list", "wip"]).trim(), "wip");
    Ok(())
}

#[laravel::test]
async fn uncommitted_changes_stop_it_until_they_are_discarded(app: Application) -> laravel::Result<()> {
    let (_, worktree) = with_worktree(&app, "finish-dirty", "dirty").await?;
    std::fs::write(Path::new(&worktree.path).join("draft.txt"), "x").unwrap();

    app.get(format!("/projects/{}/finish", worktree.id))
        .await
        .assert_json_path("uncommitted", json!(["draft.txt"]));
    app.post(format!("/projects/{}/finish", worktree.id))
        .json(json!({}))
        .await
        .assert_unprocessable();
    assert!(
        Path::new(&worktree.path).join("draft.txt").exists(),
        "nothing was removed"
    );

    app.post(format!("/projects/{}/finish", worktree.id))
        .json(json!({ "discard": true }))
        .await
        .assert_ok();
    assert!(!Path::new(&worktree.path).exists());
    Ok(())
}

#[laravel::test]
async fn a_worktree_whose_folder_is_gone_is_forgotten(app: Application) -> laravel::Result<()> {
    let (repo, worktree) = with_worktree(&app, "finish-gone", "gone").await?;
    std::fs::remove_dir_all(&worktree.path).unwrap();

    app.get(format!("/projects/{}/finish", worktree.id))
        .await
        .assert_json_path("isMissing", true);
    app.post(format!("/projects/{}/finish", worktree.id))
        .json(json!({}))
        .await
        .assert_ok();

    assert!(Project::find(worktree.id).await?.is_none());
    assert_eq!(
        git(&repo, &["worktree", "list"]).lines().count(),
        1,
        "git forgot it too"
    );
    Ok(())
}

#[laravel::test]
async fn a_repo_has_nothing_to_finish(app: Application) -> laravel::Result<()> {
    let project = project_for(&repository("finish-repo")).await?;

    app.get(format!("/projects/{}/finish", project.id))
        .await
        .assert_not_found();
    app.post(format!("/projects/{}/finish", project.id))
        .json(json!({}))
        .await
        .assert_not_found();
    Ok(())
}
