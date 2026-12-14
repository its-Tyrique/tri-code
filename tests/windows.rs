use std::time::Duration;

use app::config::commands::Command;
use app::models::{Environment, Project, Window};
use app::services::execution::{self, login_shell};
use app::services::terminals::{Attachment, Event, Terminals};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

/// Closing a Window reaches the Terminal Host, so every test here swaps in one served in-process:
/// none ever launches the real host, or ends a Terminal in it.
fn with_terminal_host(app: &Application) -> std::sync::Arc<Terminals> {
    app.swap(app::testing::terminal_host())
}

async fn project(name: &str) -> laravel::Result<Project> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");
    create!(Project {
        environment: &local,
        name,
        path: format!("/code/{name}"),
        opened_at: laravel::now(),
    })
    .await
}

async fn open_window(app: &Application, project: &Project) -> Window {
    app.post(format!("/projects/{}/windows", project.id))
        .from("/")
        .await
        .assert_redirect_back_without_errors();

    Window::query()
        .order_by(Window::id.desc())
        .first()
        .await
        .unwrap()
        .expect("a Window was opened")
}

async fn focus(app: &Application, window: &Window) {
    app.patch(format!("/windows/{}", window.id))
        .from("/")
        .json(json!({ "focused": true }))
        .await
        .assert_redirect_back_without_errors();
}

async fn close(app: &Application, window: &Window) {
    app.delete(format!("/windows/{}", window.id))
        .from("/")
        .await
        .assert_redirect_back();
}

async fn exited(terminal: &mut Attachment) -> bool {
    let wait = async {
        loop {
            match terminal.events.recv().await {
                Some(Event::Exited(_)) | None => return,
                Some(Event::Output(_)) => {}
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), wait).await.is_ok()
}

#[laravel::test]
async fn an_open_project_with_no_windows_has_an_empty_canvas(app: Application) -> laravel::Result<()> {
    let project = project("empty").await?;

    app.get("/")
        .await
        .assert_inertia()
        .equals("openProjectId", project.id)
        .has_count("windows", 0)
        .equals("focusedWindowId", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn opening_a_window_appends_a_shell_and_focuses_it(app: Application) -> laravel::Result<()> {
    let project = project("tri-code").await?;

    let first = open_window(&app, &project).await;
    let second = open_window(&app, &project).await;

    app.get("/")
        .await
        .assert_inertia()
        .has_count("windows", 2)
        .equals("windows.0.id", first.id)
        .equals("windows.1.id", second.id)
        .equals("windows.1.command", "shell")
        .equals("windows.1.workspace", 0)
        .equals("windows.1.projectId", project.id)
        .equals("focusedWindowId", second.id);

    Ok(())
}

#[laravel::test]
async fn a_window_opens_on_the_projects_active_workspace(app: Application) -> laravel::Result<()> {
    let mut project = project("spaces").await?;
    update!(project { workspace: 2_i64 }).await?;

    let window = open_window(&app, &project).await;

    assert_eq!(window.workspace, 2);
    app.get("/")
        .await
        .assert_inertia()
        .has_count("windows", 1)
        .equals("focusedWindowId", window.id);

    Ok(())
}

#[laravel::test]
async fn only_the_active_workspaces_windows_are_on_the_canvas(app: Application) -> laravel::Result<()> {
    let project = project("spaces").await?;
    let shown = open_window(&app, &project).await;
    create!(Window {
        project: &project,
        workspace: 1_i64,
        position: 5_i64,
        focused_at: laravel::now(),
    })
    .await?;

    app.get("/")
        .await
        .assert_inertia()
        .has_count("windows", 1)
        .equals("windows.0.id", shown.id)
        .equals("focusedWindowId", shown.id);

    Ok(())
}

#[laravel::test]
async fn only_the_open_projects_windows_are_on_the_canvas(app: Application) -> laravel::Result<()> {
    let other = project("other").await?;
    open_window(&app, &other).await;
    let open = project("open").await?;
    let window = open_window(&app, &open).await;

    app.get("/")
        .await
        .assert_inertia()
        .equals("openProjectId", open.id)
        .has_count("windows", 1)
        .equals("windows.0.id", window.id);

    Ok(())
}

#[laravel::test]
async fn clicking_a_window_focuses_it_and_focus_survives_a_reload(app: Application) -> laravel::Result<()> {
    let project = project("tri-code").await?;
    let first = open_window(&app, &project).await;
    open_window(&app, &project).await;

    focus(&app, &first).await;

    app.get("/")
        .await
        .assert_inertia()
        .has_count("windows", 2)
        .equals("windows.0.id", first.id)
        .equals("focusedWindowId", first.id);

    Ok(())
}

#[laravel::test]
async fn focusing_a_missing_window_is_not_found(app: Application) {
    app.patch("/windows/999999")
        .from("/")
        .json(json!({ "focused": true }))
        .await
        .assert_not_found();
}

#[laravel::test]
async fn closing_a_window_ends_its_terminal_and_keeps_the_others(app: Application) -> laravel::Result<()> {
    let terminals = with_terminal_host(&app);
    let project = project("tri-code").await?;
    let doomed = open_window(&app, &project).await;
    let kept = open_window(&app, &project).await;
    let mut doomed_terminal = terminals
        .attach(&doomed.terminal_key().unwrap(), login_shell(None), 80, 24)
        .await?;
    let mut kept_terminal = terminals
        .attach(&kept.terminal_key().unwrap(), login_shell(None), 80, 24)
        .await?;

    close(&app, &doomed).await;

    app.assert_database_missing("windows", json!({ "id": doomed.id })).await;
    assert!(
        exited(&mut doomed_terminal).await,
        "the closed Window's Terminal still runs"
    );
    assert!(
        terminals.kill(&kept.terminal_key().unwrap()).await?,
        "another Window's Terminal was ended"
    );
    assert!(exited(&mut kept_terminal).await);

    Ok(())
}

#[laravel::test]
async fn closing_the_focused_window_focuses_the_one_before_it(app: Application) -> laravel::Result<()> {
    with_terminal_host(&app);
    let project = project("tri-code").await?;
    let first = open_window(&app, &project).await;
    let second = open_window(&app, &project).await;
    let third = open_window(&app, &project).await;
    focus(&app, &second).await;
    focus(&app, &third).await;

    close(&app, &third).await;

    app.get("/")
        .await
        .assert_inertia()
        .has_count("windows", 2)
        .equals("windows.0.id", first.id)
        .equals("focusedWindowId", second.id);

    Ok(())
}

#[laravel::test]
async fn closing_the_focused_first_window_focuses_the_new_first(app: Application) -> laravel::Result<()> {
    with_terminal_host(&app);
    let project = project("tri-code").await?;
    let first = open_window(&app, &project).await;
    let second = open_window(&app, &project).await;
    let third = open_window(&app, &project).await;
    focus(&app, &third).await;
    focus(&app, &first).await;

    close(&app, &first).await;

    app.get("/")
        .await
        .assert_inertia()
        .has_count("windows", 2)
        .equals("windows.0.id", second.id)
        .equals("focusedWindowId", second.id);

    Ok(())
}

#[laravel::test]
async fn closing_an_unfocused_window_keeps_focus_where_it_is(app: Application) -> laravel::Result<()> {
    with_terminal_host(&app);
    let project = project("tri-code").await?;
    let first = open_window(&app, &project).await;
    let second = open_window(&app, &project).await;
    let third = open_window(&app, &project).await;
    focus(&app, &first).await;

    close(&app, &second).await;

    app.get("/")
        .await
        .assert_inertia()
        .has_count("windows", 2)
        .equals("windows.1.id", third.id)
        .equals("focusedWindowId", first.id);

    Ok(())
}

#[laravel::test]
async fn closing_the_last_window_leaves_an_empty_canvas(app: Application) -> laravel::Result<()> {
    with_terminal_host(&app);
    let project = project("tri-code").await?;
    let window = open_window(&app, &project).await;

    close(&app, &window).await;

    app.get("/")
        .await
        .assert_inertia()
        .has_count("windows", 0)
        .equals("focusedWindowId", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn a_new_window_is_appended_after_a_closed_ones_place(app: Application) -> laravel::Result<()> {
    with_terminal_host(&app);
    let project = project("tri-code").await?;
    let first = open_window(&app, &project).await;
    let second = open_window(&app, &project).await;
    close(&app, &first).await;

    let third = open_window(&app, &project).await;

    app.get("/")
        .await
        .assert_inertia()
        .equals("windows.0.id", second.id)
        .equals("windows.1.id", third.id)
        .equals("focusedWindowId", third.id);

    Ok(())
}

#[laravel::test]
async fn at_startup_terminals_with_no_window_are_ended(app: Application) -> laravel::Result<()> {
    let terminals = with_terminal_host(&app);
    let project = project("reaped").await?;
    let window = open_window(&app, &project).await;

    let mut kept = terminals
        .attach(&window.terminal_key().unwrap(), login_shell(None), 80, 24)
        .await?;
    let mut old = terminals.attach("project-1", login_shell(None), 80, 24).await?;
    let mut closed = terminals.attach("window-999999", login_shell(None), 80, 24).await?;

    let ended = app::services::terminals::reap_orphans(&terminals).await?;

    assert_eq!(ended, ["project-1", "window-999999"]);
    assert!(exited(&mut old).await);
    assert!(exited(&mut closed).await);
    kept.kill().await?;

    Ok(())
}

async fn go_to_workspace(app: &Application, project: &Project, workspace: i64) {
    app.patch(format!("/projects/{}", project.id))
        .from("/")
        .json(json!({ "workspace": workspace }))
        .await
        .assert_redirect_back_without_errors();
}

async fn send(app: &Application, window: &Window, workspace: i64) {
    app.patch(format!("/windows/{}", window.id))
        .from("/")
        .json(json!({ "workspace": workspace }))
        .await
        .assert_redirect_back_without_errors();
}

#[laravel::test]
async fn switching_workspace_shows_its_windows_and_survives_a_reload(app: Application) -> laravel::Result<()> {
    let project = project("spaces").await?;
    let first = open_window(&app, &project).await;

    go_to_workspace(&app, &project, 2).await;

    app.get("/")
        .await
        .assert_inertia()
        .equals("environments.0.projects.0.workspace", 2)
        .has_count("windows", 0)
        .equals("focusedWindowId", serde_json::Value::Null);

    go_to_workspace(&app, &project, 0).await;

    app.get("/")
        .await
        .assert_inertia()
        .has_count("windows", 1)
        .equals("focusedWindowId", first.id);

    Ok(())
}

#[laravel::test]
async fn a_project_has_four_workspaces_0_to_3(app: Application) -> laravel::Result<()> {
    let project = project("spaces").await?;

    for workspace in ["-1", "4", "two"] {
        app.patch(format!("/projects/{}", project.id))
            .from("/")
            .form([("workspace", workspace)])
            .await
            .assert_redirect_back_with_errors(&["workspace"]);
    }

    app.assert_database_has("projects", json!({ "id": project.id, "workspace": 0 }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_window_is_sent_only_to_workspaces_0_to_3(app: Application) -> laravel::Result<()> {
    let project = project("spaces").await?;
    let window = open_window(&app, &project).await;

    for workspace in ["-1", "4"] {
        app.patch(format!("/windows/{}", window.id))
            .from("/")
            .form([("workspace", workspace)])
            .await
            .assert_redirect_back_with_errors(&["workspace"]);
    }

    app.assert_database_has("windows", json!({ "id": window.id, "workspace": 0 }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_sent_window_is_focused_on_its_new_workspace_and_focus_falls_back_on_the_old(
    app: Application,
) -> laravel::Result<()> {
    let project = project("spaces").await?;
    let first = open_window(&app, &project).await;
    let second = open_window(&app, &project).await;
    let third = open_window(&app, &project).await;
    go_to_workspace(&app, &project, 1).await;
    let waiting = open_window(&app, &project).await;
    go_to_workspace(&app, &project, 0).await;
    focus(&app, &second).await;

    send(&app, &second, 1).await;

    app.get("/")
        .await
        .assert_inertia()
        .has_count("windows", 2)
        .equals("windows.0.id", first.id)
        .equals("windows.1.id", third.id)
        .equals("focusedWindowId", first.id);

    go_to_workspace(&app, &project, 1).await;

    app.get("/")
        .await
        .assert_inertia()
        .has_count("windows", 2)
        .equals("windows.0.id", second.id)
        .equals("windows.1.id", waiting.id)
        .equals("focusedWindowId", second.id);

    Ok(())
}

#[laravel::test]
async fn sending_the_focused_first_window_focuses_the_new_first(app: Application) -> laravel::Result<()> {
    let project = project("spaces").await?;
    let first = open_window(&app, &project).await;
    let second = open_window(&app, &project).await;
    focus(&app, &first).await;

    send(&app, &first, 3).await;

    app.get("/")
        .await
        .assert_inertia()
        .has_count("windows", 1)
        .equals("focusedWindowId", second.id);

    Ok(())
}

#[laravel::test]
async fn sending_a_window_to_its_own_workspace_does_nothing(app: Application) -> laravel::Result<()> {
    let project = project("spaces").await?;
    let first = open_window(&app, &project).await;
    let second = open_window(&app, &project).await;
    focus(&app, &first).await;

    send(&app, &second, 0).await;

    app.get("/")
        .await
        .assert_inertia()
        .has_count("windows", 2)
        .equals("windows.1.id", second.id)
        .equals("focusedWindowId", first.id);

    Ok(())
}

#[laravel::test]
async fn workspace_counts_say_which_workspaces_have_windows(app: Application) -> laravel::Result<()> {
    app.get("/")
        .await
        .assert_inertia()
        .equals("workspaceCounts", json!([0, 0, 0, 0]));

    let other = project("other").await?;
    open_window(&app, &other).await;
    let project = project("spaces").await?;
    let first = open_window(&app, &project).await;
    open_window(&app, &project).await;
    open_window(&app, &project).await;
    send(&app, &first, 3).await;

    app.get("/")
        .await
        .assert_inertia()
        .equals("workspaceCounts", json!([2, 0, 0, 1]));

    Ok(())
}

async fn open_window_running(app: &Application, project: &Project, command: &str) -> Window {
    app.post(format!("/projects/{}/windows", project.id))
        .from("/")
        .json(json!({ "command": command }))
        .await
        .assert_redirect_back_without_errors();

    Window::query()
        .order_by(Window::id.desc())
        .first()
        .await
        .unwrap()
        .expect("a Window was opened")
}

#[laravel::test]
async fn a_window_stores_the_command_it_was_opened_with(app: Application) -> laravel::Result<()> {
    let project = project("agents").await?;

    let claude = open_window_running(&app, &project, "claude").await;
    let pi = open_window_running(&app, &project, "pi").await;
    let shell = open_window_running(&app, &project, "shell").await;

    assert_eq!(
        [claude.command, pi.command, shell.command],
        [Some("claude"), Some("pi"), Some("shell")].map(|id| id.map(str::to_owned))
    );
    app.get("/")
        .await
        .assert_inertia()
        .has_count("windows", 3)
        .equals("windows.0.command", "claude")
        .equals("focusedWindowId", shell.id);

    Ok(())
}

#[laravel::test]
async fn a_command_that_is_not_in_config_is_refused(app: Application) -> laravel::Result<()> {
    let project = project("agents").await?;

    app.post(format!("/projects/{}/windows", project.id))
        .from("/")
        .json(json!({ "command": "rm -rf /" }))
        .await
        .assert_invalid(&["command"]);
    app.assert_database_count("windows", 0).await;

    Ok(())
}

#[laravel::test]
async fn the_page_offers_the_commands_with_their_icons(app: Application) {
    app.get("/")
        .await
        .assert_inertia()
        .has_count("commands", 3)
        .equals(
            "commands.0",
            json!({ "id": "shell", "name": "shell", "icon": "SquareTerminal" }),
        )
        .equals(
            "commands.1",
            json!({ "id": "claude", "name": "claude", "icon": "Asterisk" }),
        )
        .equals("commands.2", json!({ "id": "pi", "name": "pi", "icon": "Pi" }));
}

#[laravel::test]
async fn a_windows_command_prints_its_output_and_leaves_a_shell(app: Application) -> laravel::Result<()> {
    let terminals = with_terminal_host(&app);
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");
    // Canonical, as `pwd` answers: the temp folder is behind a symlink on macOS.
    let folder = std::fs::canonicalize(std::env::temp_dir())?
        .to_string_lossy()
        .into_owned();
    let project = create!(Project {
        environment: &local,
        name: "greeting",
        path: folder.clone(),
        opened_at: laravel::now(),
    })
    .await?;
    let greet = Command {
        id: "greet",
        name: "greet",
        command: "echo greeting-$((40+2))",
        icon: "SquareTerminal",
    };

    let mut terminal = terminals
        .attach("greet", execution::shell(&local, &project.path, &greet), 80, 24)
        .await?;
    let greeted = output_until(&mut terminal, "[greet exited, starting a shell]").await;
    // The shell's echo of the line typed can't contain the answer, only its output can.
    terminal.write(b"echo \"cwd=$(pwd)=$((1+1))\"\r").await?;
    let needle = format!("cwd={folder}=2");
    let after = output_until(&mut terminal, &needle).await;
    terminal.kill().await?;

    assert!(greeted.contains("greeting-42"), "{greeted:?}");
    assert!(after.contains(&needle), "{needle:?} never came: {after:?}");

    Ok(())
}

/// Output up to and including `needle`, or all there was when it never came within 15 seconds.
async fn output_until(terminal: &mut Attachment, needle: &str) -> String {
    let mut seen = String::new();
    let _ = tokio::time::timeout(Duration::from_secs(15), async {
        while let Some(event) = terminal.events.recv().await {
            if let Event::Output(bytes) = event {
                seen.push_str(&String::from_utf8_lossy(&bytes));
                if seen.contains(needle) {
                    return;
                }
            }
        }
    })
    .await;
    seen
}

#[laravel::test]
async fn a_window_cannot_be_sent_past_the_last_workspace(app: Application) -> laravel::Result<()> {
    let project = project("last-workspace").await?;
    let window = open_window(&app, &project).await;

    app.patch(format!("/windows/{}", window.id))
        .from("/")
        .json(json!({ "workspace": 4 }))
        .await
        .assert_invalid(&["workspace"]);

    assert_eq!(Window::find_or_fail(window.id).await?.workspace, 0);
    Ok(())
}

async fn patch(app: &Application, window: &Window, body: serde_json::Value) {
    app.patch(format!("/windows/{}", window.id))
        .from("/")
        .json(body)
        .await
        .assert_redirect_back_without_errors();
}

#[laravel::test]
async fn minimising_the_focused_window_hands_focus_on_and_focusing_it_brings_it_back(
    app: Application,
) -> laravel::Result<()> {
    let project = project("tri-code").await?;
    let first = open_window(&app, &project).await;
    let second = open_window(&app, &project).await;

    patch(&app, &second, json!({ "minimized": true })).await;

    let minimised = Window::find(second.id).await?.unwrap();
    assert!(minimised.minimized_at.is_some());
    app.get("/")
        .await
        .assert_inertia()
        .has_count("windows", 2)
        .equals("focusedWindowId", first.id);

    focus(&app, &second).await;

    assert!(Window::find(second.id).await?.unwrap().minimized_at.is_none());
    app.get("/").await.assert_inertia().equals("focusedWindowId", second.id);
    Ok(())
}

#[laravel::test]
async fn with_every_window_minimised_none_is_focused(app: Application) -> laravel::Result<()> {
    let project = project("tri-code").await?;
    let only = open_window(&app, &project).await;

    patch(&app, &only, json!({ "minimized": true })).await;

    app.get("/")
        .await
        .assert_inertia()
        .equals("focusedWindowId", serde_json::Value::Null);
    Ok(())
}

#[laravel::test]
async fn a_maximised_window_stops_being_one_when_another_is_focused_or_opened(app: Application) -> laravel::Result<()> {
    let project = project("tri-code").await?;
    let first = open_window(&app, &project).await;
    let second = open_window(&app, &project).await;

    patch(&app, &first, json!({ "maximized": true })).await;

    assert!(Window::find(first.id).await?.unwrap().is_maximized);
    app.get("/").await.assert_inertia().equals("focusedWindowId", first.id);

    focus(&app, &second).await;
    assert!(!Window::find(first.id).await?.unwrap().is_maximized);

    patch(&app, &second, json!({ "maximized": true })).await;
    open_window(&app, &project).await;
    assert!(!Window::find(second.id).await?.unwrap().is_maximized);
    Ok(())
}

#[laravel::test]
async fn maximising_again_with_false_tiles_the_window_again(app: Application) -> laravel::Result<()> {
    let project = project("tri-code").await?;
    let window = open_window(&app, &project).await;

    patch(&app, &window, json!({ "maximized": true })).await;
    patch(&app, &window, json!({ "maximized": false })).await;

    assert!(!Window::find(window.id).await?.unwrap().is_maximized);
    Ok(())
}
