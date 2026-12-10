use std::time::Duration;

use app::models::{Environment, Project, Window};
use app::services::execution::login_shell;
use app::services::terminals::{Attachment, Event, Terminals};
use laravel::model::create;
use laravel::testing::prelude::*;

/// Removing reaches the Terminal Host, so every test here swaps in one served in-process: none
/// ever launches the real host, or ends a Terminal in it.
fn with_terminal_host(app: &Application) -> std::sync::Arc<Terminals> {
    app.swap(app::testing::terminal_host())
}

async fn local() -> laravel::Result<Environment> {
    Ok(Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration"))
}

async fn home_lab() -> laravel::Result<Environment> {
    create!(Environment {
        name: "Home lab",
        destination: "pi@pi.lan",
        position: 1
    })
    .await
}

async fn project_on(environment: &Environment, name: &str) -> laravel::Result<Project> {
    create!(Project {
        environment: environment,
        name,
        path: format!("/code/{name}"),
    })
    .await
}

async fn window_on(project: &Project, position: i64) -> laravel::Result<Window> {
    create!(Window {
        project: project,
        position
    })
    .await
}

async fn open(app: &Application, project: &Project) {
    app.put("/open-project")
        .from("/")
        .form([("project", project.id.to_string())])
        .await
        .assert_redirect_back_without_errors();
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
async fn renaming_a_project_changes_only_its_name(app: Application) -> laravel::Result<()> {
    let project = project_on(&local().await?, "tri-code").await?;

    app.patch(format!("/projects/{}", project.id))
        .from("/")
        .form([("name", "  tri-code (rewrite) "), ("path", "/elsewhere")])
        .await
        .assert_redirect_back_without_errors();

    app.get("/")
        .await
        .assert_inertia()
        .equals("environments.0.projects.0.name", "tri-code (rewrite)")
        .equals("environments.0.projects.0.path", "/code/tri-code");

    Ok(())
}

#[laravel::test]
async fn renaming_an_environment_changes_only_its_name(app: Application) -> laravel::Result<()> {
    let home_lab = home_lab().await?;

    app.patch(format!("/environments/{}", home_lab.id))
        .from("/")
        .form([("name", "Raspberry Pi"), ("destination", "root@elsewhere")])
        .await
        .assert_redirect_back_without_errors();

    app.get("/")
        .await
        .assert_inertia()
        .equals("environments.1.name", "Raspberry Pi")
        .equals("environments.1.destination", "pi@pi.lan")
        .equals("environments.1.collapsed", false);

    // Collapsing still works beside it, and keeps the new name.
    app.patch(format!("/environments/{}", home_lab.id))
        .from("/")
        .form([("collapsed", "1")])
        .await
        .assert_redirect_back_without_errors();
    app.get("/")
        .await
        .assert_inertia()
        .equals("environments.1.name", "Raspberry Pi")
        .equals("environments.1.collapsed", true);

    Ok(())
}

#[laravel::test]
async fn local_can_be_renamed(app: Application) -> laravel::Result<()> {
    let local = local().await?;

    app.patch(format!("/environments/{}", local.id))
        .from("/")
        .form([("name", "This Mac")])
        .await
        .assert_redirect_back_without_errors();

    app.get("/")
        .await
        .assert_inertia()
        .equals("environments.0.name", "This Mac")
        .equals("environments.0.destination", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn a_name_must_be_given_and_fit(app: Application) -> laravel::Result<()> {
    let local = local().await?;
    let project = project_on(&local, "notes").await?;
    let too_long = "x".repeat(256);

    for name in ["", "   ", too_long.as_str()] {
        app.patch(format!("/projects/{}", project.id))
            .from("/")
            .form([("name", name)])
            .await
            .assert_redirect_back_with_errors(&["name"]);
        app.patch(format!("/environments/{}", local.id))
            .from("/")
            .form([("name", name)])
            .await
            .assert_redirect_back_with_errors(&["name"]);
    }

    app.assert_database_has("projects", json!({ "id": project.id, "name": "notes" }))
        .await;
    app.assert_database_has("environments", json!({ "id": local.id, "name": "Local" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn removing_a_project_deletes_it_and_ends_every_windows_terminal(app: Application) -> laravel::Result<()> {
    let terminals = with_terminal_host(&app);
    let local = local().await?;
    let project = project_on(&local, "doomed").await?;
    let kept = project_on(&local, "kept").await?;
    let first = window_on(&project, 0).await?;
    let second = window_on(&project, 1).await?;
    let kept_window = window_on(&kept, 0).await?;
    let mut first_terminal = terminals
        .attach(&first.terminal_key().unwrap(), login_shell(None), 80, 24)
        .await?;
    let mut second_terminal = terminals
        .attach(&second.terminal_key().unwrap(), login_shell(None), 80, 24)
        .await?;
    let mut kept_terminal = terminals
        .attach(&kept_window.terminal_key().unwrap(), login_shell(None), 80, 24)
        .await?;

    app.delete(format!("/projects/{}", project.id))
        .from("/")
        .await
        .assert_redirect_back();

    app.assert_database_missing("projects", json!({ "id": project.id }))
        .await;
    app.assert_database_has("projects", json!({ "id": kept.id })).await;
    app.assert_database_missing("windows", json!({ "project_id": project.id }))
        .await;
    assert!(
        exited(&mut first_terminal).await,
        "the removed Project's Window's Terminal still runs"
    );
    assert!(
        exited(&mut second_terminal).await,
        "the removed Project's Window's Terminal still runs"
    );
    assert!(
        terminals.kill(&kept_window.terminal_key().unwrap()).await?,
        "another Project's Window's Terminal was ended"
    );
    assert!(exited(&mut kept_terminal).await);

    Ok(())
}

#[laravel::test]
async fn removing_a_project_with_no_terminal_running_removes_it(app: Application) -> laravel::Result<()> {
    with_terminal_host(&app);
    let project = project_on(&local().await?, "idle").await?;

    app.delete(format!("/projects/{}", project.id))
        .from("/")
        .await
        .assert_redirect_back();

    app.assert_database_count("projects", 0).await;

    Ok(())
}

#[laravel::test]
async fn removing_the_open_project_leaves_none_open(app: Application) -> laravel::Result<()> {
    with_terminal_host(&app);
    let local = local().await?;
    let earlier = project_on(&local, "earlier").await?;
    let project = project_on(&local, "open").await?;
    open(&app, &earlier).await;
    open(&app, &project).await;

    app.delete(format!("/projects/{}", project.id))
        .from("/")
        .await
        .assert_redirect_back();

    app.get("/")
        .await
        .assert_inertia()
        .equals("openProjectId", serde_json::Value::Null)
        .has_count("environments.0.projects", 1);

    Ok(())
}

#[laravel::test]
async fn removing_another_project_keeps_the_open_one_open(app: Application) -> laravel::Result<()> {
    with_terminal_host(&app);
    let local = local().await?;
    let other = project_on(&local, "other").await?;
    let project = project_on(&local, "open").await?;
    open(&app, &project).await;

    app.delete(format!("/projects/{}", other.id))
        .from("/")
        .await
        .assert_redirect_back();

    app.get("/").await.assert_inertia().equals("openProjectId", project.id);

    Ok(())
}

#[laravel::test]
async fn removing_an_ssh_environment_removes_its_projects_and_ends_their_windows_terminals(
    app: Application,
) -> laravel::Result<()> {
    let terminals = with_terminal_host(&app);
    let home_lab = home_lab().await?;
    let remote = project_on(&home_lab, "remote").await?;
    let other_remote = project_on(&home_lab, "other-remote").await?;
    let kept = project_on(&local().await?, "kept").await?;
    let remote_window = window_on(&remote, 0).await?;
    let other_remote_window = window_on(&other_remote, 0).await?;
    let kept_window = window_on(&kept, 0).await?;
    let mut terminal = terminals
        .attach(&remote_window.terminal_key().unwrap(), login_shell(None), 80, 24)
        .await?;
    let mut other_terminal = terminals
        .attach(&other_remote_window.terminal_key().unwrap(), login_shell(None), 80, 24)
        .await?;
    let mut kept_terminal = terminals
        .attach(&kept_window.terminal_key().unwrap(), login_shell(None), 80, 24)
        .await?;
    open(&app, &remote).await;

    app.delete(format!("/environments/{}", home_lab.id))
        .from("/")
        .await
        .assert_redirect_back();

    app.assert_database_missing("environments", json!({ "id": home_lab.id }))
        .await;
    app.assert_database_missing("projects", json!({ "id": remote.id }))
        .await;
    app.assert_database_has("projects", json!({ "id": kept.id })).await;
    assert!(
        exited(&mut terminal).await,
        "the removed Project's Window's Terminal still runs"
    );
    assert!(
        exited(&mut other_terminal).await,
        "the removed Project's Window's Terminal still runs"
    );
    assert!(
        terminals.kill(&kept_window.terminal_key().unwrap()).await?,
        "a Local Project's Window's Terminal was ended"
    );
    assert!(exited(&mut kept_terminal).await);
    app.get("/")
        .await
        .assert_inertia()
        .has_count("environments", 1)
        .equals("openProjectId", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn local_cannot_be_removed(app: Application) -> laravel::Result<()> {
    with_terminal_host(&app);
    let local = local().await?;
    let project = project_on(&local, "stays").await?;

    app.delete(format!("/environments/{}", local.id))
        .from("/")
        .await
        .assert_forbidden();

    app.assert_database_has("environments", json!({ "id": local.id })).await;
    app.assert_database_has("projects", json!({ "id": project.id })).await;

    Ok(())
}
