use std::path::PathBuf;

use app::models::{Environment, Project, Window, WindowKind};
use app::services::execution::login_shell;
use laravel::model::create;
use laravel::testing::prelude::*;

/// A real repository on `main` with one changed file, in a folder no other test shares.
fn repository(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("tri-code-git-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let git = |args: &[&str]| {
        assert!(
            std::process::Command::new("git")
                .args(args)
                .current_dir(&folder)
                .status()
                .unwrap()
                .success()
        );
    };
    git(&["init", "-q", "-b", "main"]);
    std::fs::write(folder.join("notes.md"), "draft").unwrap();
    folder
}

async fn project_at(path: &str) -> laravel::Result<Project> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");
    create!(Project {
        environment: &local,
        name: "repo",
        path: path.to_owned(),
        opened_at: laravel::now(),
    })
    .await
}

#[laravel::test]
async fn opening_the_git_window_twice_leaves_one_and_focuses_it(app: Application) -> laravel::Result<()> {
    let project = project_at("/code/repo").await?;

    for _ in 0..2 {
        app.post(format!("/projects/{}/windows", project.id))
            .from("/")
            .json(json!({ "kind": "git" }))
            .await
            .assert_redirect_back_without_errors();
    }

    let git_windows = Window::query()
        .filter(Window::project_id.eq(project.id) & Window::kind.eq(WindowKind::Git))
        .count()
        .await?;
    assert_eq!(git_windows, 1);
    Ok(())
}

async fn open_git_window(app: &Application, project: &Project) -> laravel::Result<Window> {
    app.post(format!("/projects/{}/windows", project.id))
        .from("/")
        .json(json!({ "kind": "git", "command": "claude" }))
        .await
        .assert_redirect_back_without_errors();
    Ok(Window::query()
        .filter(Window::kind.eq(WindowKind::Git))
        .first()
        .await?
        .expect("the Git Window"))
}

#[laravel::test]
async fn a_git_window_has_no_command_and_no_terminal(app: Application) -> laravel::Result<()> {
    let project = project_at("/code/no-terminal").await?;
    let window = open_git_window(&app, &project).await?;

    assert_eq!(window.command, None);
    assert_eq!(window.terminal_key(), None);
    Ok(())
}

#[laravel::test]
async fn a_git_window_cannot_be_attached_as_a_terminal(app: Application) -> laravel::Result<()> {
    let project = project_at("/code/no-socket").await?;
    let window = open_git_window(&app, &project).await?;

    app.get(format!("/api/windows/{}/terminal", window.id))
        .header("host", "127.0.0.1:4000")
        .header("origin", "http://127.0.0.1:4000")
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn closing_a_git_window_ends_no_terminal(app: Application) -> laravel::Result<()> {
    let terminals = app.swap(app::testing::terminal_host());
    let project = project_at("/code/close-git").await?;
    let window = open_git_window(&app, &project).await?;
    // A Terminal under the key a Git Window would have, as the socket once let one start.
    let stray_key = format!("window-{}", window.id);
    terminals.attach(&stray_key, login_shell(None), 80, 24).await?;

    app.delete(format!("/windows/{}", window.id))
        .from("/")
        .await
        .assert_redirect_back();

    assert_eq!(Window::query().count().await?, 0);
    assert!(
        terminals.kill(&stray_key).await?,
        "closing the Git Window left it running"
    );
    Ok(())
}

#[laravel::test]
async fn at_startup_a_terminal_under_a_git_windows_key_is_ended(app: Application) -> laravel::Result<()> {
    let terminals = app.swap(app::testing::terminal_host());
    let project = project_at("/code/reap-git").await?;
    let window = open_git_window(&app, &project).await?;
    let stray_key = format!("window-{}", window.id);
    terminals.attach(&stray_key, login_shell(None), 80, 24).await?;

    let ended = app::services::terminals::reap_orphans(&terminals).await?;

    assert_eq!(ended, [stray_key]);
    Ok(())
}

#[laravel::test]
async fn a_git_window_reports_its_branch_and_changed_files(app: Application) -> laravel::Result<()> {
    let folder = repository("changes");
    let project = project_at(folder.to_str().unwrap()).await?;
    app.post(format!("/projects/{}/windows", project.id))
        .from("/")
        .json(json!({ "kind": "git" }))
        .await
        .assert_redirect_back_without_errors();
    let window = Window::query()
        .filter(Window::kind.eq(WindowKind::Git))
        .first()
        .await?
        .expect("the Git Window");

    app.get(format!("/windows/{}/git", window.id))
        .await
        .assert_ok()
        .assert_json_path("branch", "main")
        .assert_json_count_at("changes", 1)
        .assert_json_path("changes.0.path", "notes.md")
        .assert_json_path("changes.0.code", "??");
    Ok(())
}

#[laravel::test]
async fn a_terminal_window_has_no_git_status(app: Application) -> laravel::Result<()> {
    let project = project_at("/code/terminal-only").await?;
    app.post(format!("/projects/{}/windows", project.id))
        .from("/")
        .await
        .assert_redirect_back_without_errors();
    let window = Window::query().first().await?.expect("a terminal Window");

    app.get(format!("/windows/{}/git", window.id)).await.assert_not_found();
    Ok(())
}

#[laravel::test]
async fn a_folder_that_is_not_a_repository_says_so(app: Application) -> laravel::Result<()> {
    let folder = std::env::temp_dir().join(format!("tri-code-not-git-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let project = project_at(folder.to_str().unwrap()).await?;
    app.post(format!("/projects/{}/windows", project.id))
        .from("/")
        .json(json!({ "kind": "git" }))
        .await
        .assert_redirect_back_without_errors();
    let window = Window::query()
        .filter(Window::kind.eq(WindowKind::Git))
        .first()
        .await?
        .expect("the Git Window");

    app.get(format!("/windows/{}/git", window.id))
        .await
        .assert_unprocessable();
    Ok(())
}

#[laravel::test]
async fn a_kind_the_canvas_cannot_draw_is_refused(app: Application) -> laravel::Result<()> {
    let project = project_at("/code/unknown-kind").await?;

    app.post(format!("/projects/{}/windows", project.id))
        .from("/")
        .json(json!({ "kind": "browser" }))
        .await
        .assert_invalid(&["kind"]);

    assert_eq!(Window::query().count().await?, 0);
    Ok(())
}

#[laravel::test]
async fn the_status_line_reads_the_open_projects_branch(app: Application) -> laravel::Result<()> {
    let folder = repository("status-line");
    let project = project_at(folder.to_str().unwrap()).await?;

    app.get(format!("/projects/{}/git", project.id))
        .await
        .assert_ok()
        .assert_json_path("branch", "main")
        .assert_json_count_at("changes", 1);
    Ok(())
}

#[laravel::test]
async fn the_status_line_says_when_the_folder_is_not_a_repository(app: Application) -> laravel::Result<()> {
    let folder = std::env::temp_dir().join(format!("tri-code-plain-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let project = project_at(folder.to_str().unwrap()).await?;

    app.get(format!("/projects/{}/git", project.id))
        .await
        .assert_unprocessable();
    Ok(())
}
