//! Folder Copy (ADR 0003): a Worktree of a folder that isn't a repo, run for real in temp folders.

use std::path::{Path, PathBuf};

use app::models::{Environment, Project};
use laravel::model::create;
use laravel::testing::prelude::*;

/// A plain folder holding two repos, `api` and `web`, plus files of its own and a `node_modules`
/// that is never copied. Its real path (macOS's temp folder is behind a symlink).
fn suite(name: &str) -> PathBuf {
    let parent = std::env::temp_dir().join(format!("tri-code-copies-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    let folder = parent.join("suite");
    std::fs::create_dir_all(folder.join("node_modules/x")).unwrap();
    let folder = folder.canonicalize().unwrap();
    for repo in ["api", "web"] {
        let repo = folder.join(repo);
        std::fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["config", "user.name", "Test"]);
        git(&repo, &["config", "user.email", "test@example.com"]);
        std::fs::write(repo.join("readme.md"), "hello").unwrap();
        git(&repo, &["add", "readme.md"]);
        git(&repo, &["commit", "-q", "-m", "First"]);
    }
    for file in ["notes.md", "todo.md", "conflict.md", ".env"] {
        std::fs::write(folder.join(file), file).unwrap();
    }
    std::fs::write(folder.join("node_modules/x/index.js"), "x").unwrap();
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

fn read(path: impl AsRef<Path>) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// The suite as a Project, and its Folder Copy on `fix` made through the app.
async fn copied(app: &Application, name: &str) -> laravel::Result<(PathBuf, Project)> {
    let folder = suite(name);
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .unwrap();
    let project = create!(Project {
        environment: &local,
        name: "suite",
        path: folder.to_str().unwrap().to_owned(),
        color: "#7aa2f7",
        opened_at: laravel::now(),
    })
    .await?;
    app.post(format!("/projects/{}/worktrees", project.id))
        .from("/")
        .json(json!({ "branch": "fix", "isNew": true }))
        .await
        .assert_redirect_back_without_errors();
    let copy = Project::first_where(Project::parent_id.eq(project.id)).await?.unwrap();
    Ok((folder, copy))
}

#[laravel::test]
async fn a_folder_that_isnt_a_repo_is_copied_with_its_repos_checked_out_on_the_branch(
    app: Application,
) -> laravel::Result<()> {
    let (folder, copy) = copied(&app, "make").await?;

    let path = Path::new(&copy.path);
    assert_eq!(copy.path, format!("{}.worktrees/fix", folder.display()));
    assert!(copy.copy);
    assert_eq!(read(path.join("notes.md")), "notes.md");
    assert_eq!(read(path.join(".env")), ".env");
    assert!(
        !path.join("node_modules").exists(),
        "what an install makes again is skipped"
    );
    for repo in ["api", "web"] {
        assert_eq!(git(&path.join(repo), &["branch", "--show-current"]).trim(), "fix");
        assert!(
            path.join(repo).join(".git").is_file(),
            "{repo} is a git worktree, not a copy"
        );
    }
    assert!(Path::new(&format!("{}.worktrees/.fix.copy.json", folder.display())).exists());

    app.get(format!("/projects/{}/worktree-form", copy.parent_id.unwrap()))
        .await
        .assert_json_path("copiedRepos", json!(["api", "web"]));
    Ok(())
}

#[laravel::test]
async fn a_copy_is_on_its_repos_branch_mixed_when_they_differ_and_missing_when_gone(
    app: Application,
) -> laravel::Result<()> {
    let (_, copy) = copied(&app, "scan").await?;
    let scan = format!("/projects/{}/worktree-scans", copy.parent_id.unwrap());

    app.post(&scan)
        .await
        .assert_json_path("worktrees.0.branch", "fix")
        .assert_json_path("worktrees.0.isMixed", false)
        .assert_json_path("worktrees.0.missing", false);

    git(&Path::new(&copy.path).join("web"), &["switch", "-q", "-c", "other"]);
    app.post(&scan).await.assert_json_path("worktrees.0.isMixed", true);

    std::fs::rename(&copy.path, format!("{}-moved", copy.path)).unwrap();
    app.post(&scan).await.assert_json_path("worktrees.0.missing", true);
    Ok(())
}

#[laravel::test]
async fn finishing_a_copy_carries_its_changes_back_and_asks_about_conflicts(app: Application) -> laravel::Result<()> {
    let (folder, copy) = copied(&app, "finish").await?;
    let path = Path::new(&copy.path);
    std::fs::write(path.join("notes.md"), "edited in the copy").unwrap();
    std::fs::write(path.join("new.md"), "new").unwrap();
    std::fs::remove_file(path.join("todo.md")).unwrap();
    std::fs::write(path.join("conflict.md"), "the copy's").unwrap();
    std::fs::write(folder.join("conflict.md"), "the folder's").unwrap();

    app.get(format!("/projects/{}/finish", copy.id))
        .await
        .assert_ok()
        .assert_json_path("changes.changed", json!(["new.md", "notes.md"]))
        .assert_json_path("changes.deleted", json!(["todo.md"]))
        .assert_json_path("changes.conflicts", json!(["conflict.md"]));
    app.post(format!("/projects/{}/finish", copy.id))
        .json(json!({ "copyWins": ["conflict.md"] }))
        .await
        .assert_ok()
        .assert_json_path("isBranchDeleted", true);

    assert_eq!(read(folder.join("notes.md")), "edited in the copy");
    assert_eq!(read(folder.join("new.md")), "new");
    assert!(!folder.join("todo.md").exists());
    assert_eq!(read(folder.join("conflict.md")), "the copy's");
    assert!(!path.exists());
    assert!(!Path::new(&format!("{}.worktrees/.fix.copy.json", folder.display())).exists());
    for repo in ["api", "web"] {
        assert_eq!(git(&folder.join(repo), &["worktree", "list"]).lines().count(), 1);
        assert_eq!(git(&folder.join(repo), &["branch", "--list", "fix"]).trim(), "");
    }
    assert!(Project::find(copy.id).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn the_folders_side_of_a_conflict_wins_unless_the_copys_is_picked(app: Application) -> laravel::Result<()> {
    let (folder, copy) = copied(&app, "folder-wins").await?;
    std::fs::write(Path::new(&copy.path).join("conflict.md"), "the copy's").unwrap();
    std::fs::write(folder.join("conflict.md"), "the folder's").unwrap();

    app.post(format!("/projects/{}/finish", copy.id))
        .json(json!({}))
        .await
        .assert_ok();

    assert_eq!(read(folder.join("conflict.md")), "the folder's");
    Ok(())
}

#[laravel::test]
async fn uncommitted_work_in_a_nested_repo_stops_finish_until_discarded(app: Application) -> laravel::Result<()> {
    let (folder, copy) = copied(&app, "dirty").await?;
    std::fs::write(Path::new(&copy.path).join("api/draft.rs"), "x").unwrap();

    app.get(format!("/projects/{}/finish", copy.id))
        .await
        .assert_json_path("uncommitted", json!(["api/draft.rs"]));
    app.post(format!("/projects/{}/finish", copy.id))
        .json(json!({}))
        .await
        .assert_unprocessable();
    assert!(Path::new(&copy.path).exists(), "nothing was removed");

    app.post(format!("/projects/{}/finish", copy.id))
        .json(json!({ "discard": true }))
        .await
        .assert_ok();
    assert!(!Path::new(&copy.path).exists());
    assert!(
        !folder.join("api/draft.rs").exists(),
        "a nested repo's changes don't come back as files"
    );
    Ok(())
}
