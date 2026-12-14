use std::path::{Path, PathBuf};

use app::models::{Environment, Project, Window, WindowKind};
use laravel::model::create;
use laravel::testing::prelude::*;

/// A bare repository holding `main` with one commit, and a folder for clones, apart from other tests.
fn remote(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("tri-code-sync-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    git(&root, &["init", "-q", "--bare", "-b", "main", "origin.git"]);
    let seed = clone(&root, "seed");
    std::fs::write(seed.join("readme.md"), "hello\n").unwrap();
    git(&seed, &["add", "readme.md"]);
    git(&seed, &["commit", "-q", "-m", "First"]);
    git(&seed, &["push", "-q", "origin", "main"]);
    root
}

/// A clone of the remote on `main`, tracking `origin/main`, with a commit identity.
fn clone(root: &Path, name: &str) -> PathBuf {
    git(root, &["clone", "-q", "origin.git", name]);
    let folder = root.join(name);
    git(&folder, &["config", "user.name", "Test"]);
    git(&folder, &["config", "user.email", "test@example.com"]);
    folder
}

fn commit(folder: &Path, file: &str, text: &str) {
    std::fs::write(folder.join(file), text).unwrap();
    git(folder, &["add", file]);
    git(folder, &["commit", "-q", "-m", &format!("Write {file}")]);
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

async fn git_window(app: &Application, folder: &Path) -> laravel::Result<Window> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");
    let project = create!(Project {
        environment: &local,
        name: "repo",
        path: folder.to_str().unwrap().to_owned(),
        opened_at: laravel::now(),
    })
    .await?;
    app.post(format!("/projects/{}/windows", project.id))
        .from("/")
        .json(json!({ "kind": "git" }))
        .await
        .assert_redirect_back_without_errors();
    Ok(Window::query()
        .filter(Window::kind.eq(WindowKind::Git))
        .first()
        .await?
        .expect("the Git Window"))
}

#[laravel::test]
async fn a_new_branch_is_pushed_to_the_picked_remote_and_tracks_it(app: Application) -> laravel::Result<()> {
    let root = remote("push-new");
    let mine = clone(&root, "mine");
    git(&mine, &["switch", "-q", "-c", "feature"]);
    commit(&mine, "feature.md", "new\n");
    let window = git_window(&app, &mine).await?;

    app.get(format!("/windows/{}/git/remotes", window.id))
        .await
        .assert_ok()
        .assert_json_path("remotes.0.name", "origin")
        .assert_json_path("unpushed", 1);

    app.post(format!("/windows/{}/git/pushes", window.id))
        .json(json!({ "remote": "origin" }))
        .await
        .assert_ok()
        .assert_json_path("branch", "feature")
        .assert_json_path("upstream", "origin/feature")
        .assert_json_path("ahead", 0);

    assert!(git(&root.join("origin.git"), &["branch", "--list", "feature"]).contains("feature"));
    Ok(())
}

#[laravel::test]
async fn a_push_goes_to_the_upstream(app: Application) -> laravel::Result<()> {
    let root = remote("push-upstream");
    let mine = clone(&root, "mine");
    commit(&mine, "more.md", "more\n");
    let window = git_window(&app, &mine).await?;

    app.post(format!("/windows/{}/git/pushes", window.id))
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("ahead", 0);

    assert_eq!(
        git(&root.join("origin.git"), &["rev-list", "--count", "main"]).trim(),
        "2"
    );
    Ok(())
}

#[laravel::test]
async fn only_a_remote_the_repository_has_is_pushed_to(app: Application) -> laravel::Result<()> {
    let root = remote("push-unknown");
    let mine = clone(&root, "mine");
    let window = git_window(&app, &mine).await?;

    app.post(format!("/windows/{}/git/pushes", window.id))
        .json(json!({ "remote": "--mirror" }))
        .await
        .assert_invalid(&["remote"]);
    Ok(())
}

#[laravel::test]
async fn a_fetch_counts_and_a_pull_brings_in_the_upstreams_commits(app: Application) -> laravel::Result<()> {
    let root = remote("pull");
    let mine = clone(&root, "mine");
    let theirs = clone(&root, "theirs");
    commit(&theirs, "theirs.md", "from them\n");
    git(&theirs, &["push", "-q"]);
    std::fs::write(mine.join("readme.md"), "uncommitted\n").unwrap();
    let window = git_window(&app, &mine).await?;

    app.post(format!("/windows/{}/git/fetches", window.id))
        .await
        .assert_ok()
        .assert_json_path("behind", 1);

    app.post(format!("/windows/{}/git/pulls", window.id))
        .json(json!({ "mode": "rebase", "autostash": true }))
        .await
        .assert_ok()
        .assert_json_path("behind", 0)
        .assert_json_path("changes.0.path", "readme.md");

    assert!(mine.join("theirs.md").exists());
    assert_eq!(
        std::fs::read_to_string(mine.join("readme.md")).unwrap(),
        "uncommitted\n"
    );
    Ok(())
}

/// `mine` and the remote both changed `readme.md` since they parted, and `mine` has fetched.
fn diverged(name: &str) -> PathBuf {
    let root = remote(name);
    let mine = clone(&root, "mine");
    let theirs = clone(&root, "theirs");
    commit(&theirs, "readme.md", "theirs\n");
    git(&theirs, &["push", "-q"]);
    commit(&mine, "readme.md", "mine\n");
    git(&mine, &["fetch", "-q"]);
    mine
}

#[laravel::test]
async fn a_conflicting_pull_stops_and_abort_puts_the_branch_back(app: Application) -> laravel::Result<()> {
    let mine = diverged("abort");
    let window = git_window(&app, &mine).await?;

    app.post(format!("/windows/{}/git/pulls", window.id))
        .json(json!({}))
        .await
        .assert_unprocessable();
    app.get(format!("/windows/{}/git", window.id))
        .await
        .assert_ok()
        .assert_json_path("operation", "rebase")
        .assert_json_path("changes.0.path", "readme.md")
        .assert_json_path("changes.0.conflicted", true);

    app.delete(format!("/windows/{}/git/operation", window.id))
        .await
        .assert_ok()
        .assert_json_path("operation", serde_json::Value::Null);
    assert_eq!(std::fs::read_to_string(mine.join("readme.md")).unwrap(), "mine\n");
    Ok(())
}

#[laravel::test]
async fn a_resolved_merge_continues(app: Application) -> laravel::Result<()> {
    let mine = diverged("continue");
    let window = git_window(&app, &mine).await?;

    app.post(format!("/windows/{}/git/pulls", window.id))
        .json(json!({ "mode": "merge" }))
        .await
        .assert_unprocessable();
    std::fs::write(mine.join("readme.md"), "both\n").unwrap();
    app.post(format!("/windows/{}/git/staged", window.id))
        .json(json!({ "paths": ["readme.md"] }))
        .await
        .assert_ok()
        .assert_json_path("operation", "merge");

    app.patch(format!("/windows/{}/git/operation", window.id))
        .await
        .assert_ok()
        .assert_json_path("operation", serde_json::Value::Null)
        .assert_json_count_at("changes", 0)
        .assert_json_path("ahead", 2);
    Ok(())
}

#[laravel::test]
async fn fast_forward_only_refuses_a_diverged_branch_and_stops_nothing(app: Application) -> laravel::Result<()> {
    let mine = diverged("ff-only");
    let window = git_window(&app, &mine).await?;

    app.post(format!("/windows/{}/git/pulls", window.id))
        .json(json!({ "mode": "fast_forward_only" }))
        .await
        .assert_unprocessable();
    app.get(format!("/windows/{}/git", window.id))
        .await
        .assert_json_path("operation", serde_json::Value::Null);

    app.patch(format!("/windows/{}/git/operation", window.id))
        .await
        .assert_invalid(&["operation"]);
    Ok(())
}
