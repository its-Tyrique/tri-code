use std::path::{Path, PathBuf};

use app::models::{Environment, Project, Window, WindowKind};
use laravel::model::create;
use laravel::testing::prelude::*;

/// A real repository on `main` with a committed `readme.md`, in a folder no other test shares.
fn repository(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("tri-code-changes-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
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
async fn staging_a_file_answers_with_it_staged(app: Application) -> laravel::Result<()> {
    let folder = repository("stage-one");
    std::fs::write(folder.join("readme.md"), "changed").unwrap();
    std::fs::write(folder.join("notes.md"), "new").unwrap();
    let window = git_window(&app, &folder).await?;

    app.post(format!("/windows/{}/git/staged", window.id))
        .json(json!({ "paths": ["readme.md"] }))
        .await
        .assert_ok()
        .assert_json_count_at("changes", 2)
        .assert_json_path("changes.0.path", "readme.md")
        .assert_json_path("changes.0.staged", true)
        .assert_json_path("changes.0.unstaged", false)
        .assert_json_path("changes.1.path", "notes.md")
        .assert_json_path("changes.1.staged", false);
    Ok(())
}

#[laravel::test]
async fn staging_with_no_paths_stages_every_change(app: Application) -> laravel::Result<()> {
    let folder = repository("stage-all");
    std::fs::remove_file(folder.join("readme.md")).unwrap();
    std::fs::write(folder.join("notes.md"), "new").unwrap();
    let window = git_window(&app, &folder).await?;

    app.post(format!("/windows/{}/git/staged", window.id))
        .json(json!({}))
        .await
        .assert_ok();

    assert_eq!(
        git(&folder, &["diff", "--cached", "--name-status"]),
        "A\tnotes.md\nD\treadme.md\n"
    );
    Ok(())
}

#[laravel::test]
async fn a_path_like_an_option_is_staged_as_a_path(app: Application) -> laravel::Result<()> {
    let folder = repository("stage-dash");
    std::fs::write(folder.join("-n"), "odd name").unwrap();
    let window = git_window(&app, &folder).await?;

    app.post(format!("/windows/{}/git/staged", window.id))
        .json(json!({ "paths": ["-n"] }))
        .await
        .assert_ok()
        .assert_json_path("changes.0.path", "-n")
        .assert_json_path("changes.0.staged", true);
    Ok(())
}

#[laravel::test]
async fn unstaging_a_file_keeps_its_change(app: Application) -> laravel::Result<()> {
    let folder = repository("unstage");
    std::fs::write(folder.join("readme.md"), "changed").unwrap();
    git(&folder, &["add", "readme.md"]);
    let window = git_window(&app, &folder).await?;

    app.delete(format!("/windows/{}/git/staged", window.id))
        .json(json!({ "paths": ["readme.md"] }))
        .await
        .assert_ok()
        .assert_json_path("changes.0.staged", false)
        .assert_json_path("changes.0.unstaged", true);

    assert_eq!(std::fs::read_to_string(folder.join("readme.md")).unwrap(), "changed");
    Ok(())
}

#[laravel::test]
async fn unstaging_works_before_the_first_commit(app: Application) -> laravel::Result<()> {
    let folder = std::env::temp_dir().join(format!("tri-code-changes-unborn-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    git(&folder, &["init", "-q", "-b", "main"]);
    std::fs::write(folder.join("first.md"), "new").unwrap();
    git(&folder, &["add", "first.md"]);
    let window = git_window(&app, &folder).await?;

    app.delete(format!("/windows/{}/git/staged", window.id))
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("changes.0.code", "??");
    Ok(())
}

#[laravel::test]
async fn committing_commits_what_is_staged_with_the_message(app: Application) -> laravel::Result<()> {
    let folder = repository("commit");
    std::fs::write(folder.join("readme.md"), "changed").unwrap();
    std::fs::write(folder.join("notes.md"), "left out").unwrap();
    git(&folder, &["add", "readme.md"]);
    let window = git_window(&app, &folder).await?;

    app.post(format!("/windows/{}/git/commits", window.id))
        .json(json!({ "message": "Change the readme\n\nWith a body; and $HOME 'quotes'." }))
        .await
        .assert_ok()
        .assert_json_count_at("changes", 1)
        .assert_json_path("changes.0.path", "notes.md");

    assert_eq!(
        git(&folder, &["log", "-1", "--format=%B"]).trim_end(),
        "Change the readme\n\nWith a body; and $HOME 'quotes'."
    );
    assert_eq!(
        git(&folder, &["show", "--name-only", "--format=", "HEAD"]),
        "readme.md\n"
    );
    Ok(())
}

#[laravel::test]
async fn a_commit_needs_a_message(app: Application) -> laravel::Result<()> {
    let folder = repository("no-message");
    let window = git_window(&app, &folder).await?;

    app.post(format!("/windows/{}/git/commits", window.id))
        .json(json!({ "message": "" }))
        .await
        .assert_invalid(&["message"]);
    Ok(())
}

#[laravel::test]
async fn a_commit_with_nothing_staged_gives_gits_reason(app: Application) -> laravel::Result<()> {
    let folder = repository("nothing-staged");
    std::fs::write(folder.join("readme.md"), "changed").unwrap();
    let window = git_window(&app, &folder).await?;

    app.post(format!("/windows/{}/git/commits", window.id))
        .json(json!({ "message": "Nothing" }))
        .await
        .assert_unprocessable();

    assert_eq!(git(&folder, &["rev-list", "--count", "HEAD"]).trim(), "1");
    Ok(())
}

#[laravel::test]
async fn only_a_git_window_stages_or_commits(app: Application) -> laravel::Result<()> {
    let folder = repository("terminal");
    let window = git_window(&app, &folder).await?;
    app.post(format!("/projects/{}/windows", window.project_id))
        .from("/")
        .await
        .assert_redirect_back_without_errors();
    let terminal = Window::query()
        .filter(Window::kind.eq(WindowKind::Terminal))
        .first()
        .await?
        .expect("a terminal Window");

    app.post(format!("/windows/{}/git/staged", terminal.id))
        .json(json!({}))
        .await
        .assert_not_found();
    app.post(format!("/windows/{}/git/commits", terminal.id))
        .json(json!({ "message": "No" }))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn a_changed_file_shows_its_working_tree_diff(app: Application) -> laravel::Result<()> {
    let folder = repository("diff-unstaged");
    std::fs::write(folder.join("readme.md"), "hello\nworld").unwrap();
    let window = git_window(&app, &folder).await?;

    app.get(format!("/windows/{}/git/diff?path=readme.md&side=unstaged", window.id))
        .await
        .assert_ok()
        .assert_json_path("binary", false)
        .assert_json_path("added", 2)
        .assert_json_path("removed", 1)
        .assert_json_path("hunks.0.lines.0.kind", "removed")
        .assert_json_path("hunks.0.lines.0.text", "hello")
        .assert_json_path("hunks.0.lines.2.kind", "added")
        .assert_json_path("hunks.0.lines.2.new", 2);
    Ok(())
}

#[laravel::test]
async fn a_staged_file_shows_what_is_staged(app: Application) -> laravel::Result<()> {
    let folder = repository("diff-staged");
    std::fs::write(folder.join("readme.md"), "staged").unwrap();
    git(&folder, &["add", "readme.md"]);
    std::fs::write(folder.join("readme.md"), "staged and more").unwrap();
    let window = git_window(&app, &folder).await?;

    app.get(format!("/windows/{}/git/diff?path=readme.md&side=staged", window.id))
        .await
        .assert_ok()
        .assert_json_path("hunks.0.lines.1.text", "staged");
    Ok(())
}

#[laravel::test]
async fn an_untracked_file_is_all_new(app: Application) -> laravel::Result<()> {
    let folder = repository("diff-untracked");
    std::fs::write(folder.join("new file.md"), "one\ntwo\n").unwrap();
    let window = git_window(&app, &folder).await?;

    app.get(format!(
        "/windows/{}/git/diff?path=new%20file.md&side=untracked",
        window.id
    ))
    .await
    .assert_ok()
    .assert_json_path("added", 2)
    .assert_json_path("removed", 0)
    .assert_json_path("hunks.0.lines.1.text", "two");
    Ok(())
}

#[laravel::test]
async fn a_staged_rename_diffs_against_where_it_came_from(app: Application) -> laravel::Result<()> {
    let folder = repository("diff-rename");
    git(&folder, &["mv", "readme.md", "about.md"]);
    let window = git_window(&app, &folder).await?;

    app.get(format!(
        "/windows/{}/git/diff?path=about.md&from=readme.md&side=staged",
        window.id
    ))
    .await
    .assert_ok()
    .assert_json_path("added", 0)
    .assert_json_path("removed", 0);
    Ok(())
}

#[laravel::test]
async fn a_binary_file_says_so(app: Application) -> laravel::Result<()> {
    let folder = repository("diff-binary");
    std::fs::write(folder.join("icon.bin"), [0u8, 159, 146, 150, 0, 1]).unwrap();
    let window = git_window(&app, &folder).await?;

    app.get(format!("/windows/{}/git/diff?path=icon.bin&side=untracked", window.id))
        .await
        .assert_ok()
        .assert_json_path("binary", true)
        .assert_json_count_at("hunks", 0);
    Ok(())
}

/// Discards `path` in the Window and gives back what Undo needs.
async fn discard(app: &Application, window: &Window, path: &str) -> serde_json::Value {
    let response = app
        .post(format!("/windows/{}/git/discards", window.id))
        .json(json!({ "path": path }))
        .await;
    response.assert_ok();
    response.json()["saved"].clone()
}

#[laravel::test]
async fn a_discarded_edit_comes_back_with_undo(app: Application) -> laravel::Result<()> {
    let folder = repository("discard-edit");
    std::fs::write(folder.join("readme.md"), "my work").unwrap();
    let window = git_window(&app, &folder).await?;

    let saved = discard(&app, &window, "readme.md").await;
    assert_eq!(std::fs::read_to_string(folder.join("readme.md")).unwrap(), "hello");

    app.delete(format!("/windows/{}/git/discards", window.id))
        .json(saved)
        .await
        .assert_ok()
        .assert_json_path("changes.0.path", "readme.md");
    assert_eq!(std::fs::read_to_string(folder.join("readme.md")).unwrap(), "my work");
    Ok(())
}

#[laravel::test]
async fn a_staged_file_is_discarded_back_to_head(app: Application) -> laravel::Result<()> {
    let folder = repository("discard-staged");
    std::fs::write(folder.join("readme.md"), "staged").unwrap();
    git(&folder, &["add", "readme.md"]);
    std::fs::write(folder.join("readme.md"), "staged and more").unwrap();
    let window = git_window(&app, &folder).await?;

    discard(&app, &window, "readme.md").await;

    assert_eq!(std::fs::read_to_string(folder.join("readme.md")).unwrap(), "hello");
    assert_eq!(git(&folder, &["status", "--porcelain"]), "");
    Ok(())
}

#[laravel::test]
async fn an_untracked_file_is_deleted_and_undo_brings_it_back(app: Application) -> laravel::Result<()> {
    let folder = repository("discard-untracked");
    std::fs::create_dir_all(folder.join("notes")).unwrap();
    std::fs::write(folder.join("notes/idea.md"), "keep me").unwrap();
    let window = git_window(&app, &folder).await?;

    // git lists the untracked folder, not the file in it.
    let saved = discard(&app, &window, "notes/").await;
    assert!(!folder.join("notes").exists());
    assert_eq!(saved["blob"], serde_json::Value::Null);

    std::fs::create_dir_all(folder.join("notes")).unwrap();
    std::fs::write(folder.join("notes/idea.md"), "keep me").unwrap();
    std::fs::write(folder.join("new.md"), "new").unwrap();
    let saved = discard(&app, &window, "new.md").await;
    assert!(!folder.join("new.md").exists());

    app.delete(format!("/windows/{}/git/discards", window.id))
        .json(saved)
        .await
        .assert_ok();
    assert_eq!(std::fs::read_to_string(folder.join("new.md")).unwrap(), "new");
    Ok(())
}

#[laravel::test]
async fn a_file_new_in_the_index_is_removed(app: Application) -> laravel::Result<()> {
    let folder = repository("discard-added");
    std::fs::write(folder.join("added.md"), "added").unwrap();
    git(&folder, &["add", "added.md"]);
    let window = git_window(&app, &folder).await?;

    discard(&app, &window, "added.md").await;

    assert!(!folder.join("added.md").exists());
    assert_eq!(git(&folder, &["status", "--porcelain"]), "");
    Ok(())
}

#[laravel::test]
async fn undoing_a_deletion_deletes_the_restored_file(app: Application) -> laravel::Result<()> {
    let folder = repository("discard-deleted");
    std::fs::remove_file(folder.join("readme.md")).unwrap();
    let window = git_window(&app, &folder).await?;

    let saved = discard(&app, &window, "readme.md").await;
    assert!(folder.join("readme.md").exists());

    app.delete(format!("/windows/{}/git/discards", window.id))
        .json(saved)
        .await
        .assert_ok();
    assert!(!folder.join("readme.md").exists());
    Ok(())
}

#[laravel::test]
async fn a_file_with_no_changes_is_not_discarded(app: Application) -> laravel::Result<()> {
    let folder = repository("discard-clean");
    let window = git_window(&app, &folder).await?;

    app.post(format!("/windows/{}/git/discards", window.id))
        .json(json!({ "path": "readme.md" }))
        .await
        .assert_invalid(&["path"]);
    Ok(())
}

#[laravel::test]
async fn undo_never_writes_outside_the_folder(app: Application) -> laravel::Result<()> {
    let folder = repository("discard-escape");
    let window = git_window(&app, &folder).await?;

    for path in ["../outside.md", "/tmp/outside.md"] {
        app.delete(format!("/windows/{}/git/discards", window.id))
            .json(json!({ "path": path, "blob": null }))
            .await
            .assert_invalid(&["path"]);
    }
    app.delete(format!("/windows/{}/git/discards", window.id))
        .json(json!({ "path": "readme.md", "blob": "$(touch x)" }))
        .await
        .assert_invalid(&["blob"]);
    Ok(())
}
