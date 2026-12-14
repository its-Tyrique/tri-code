use app::models::{AgentSession, Environment, Project, Window, WindowToken};
use app::services::agent_listener::AgentListener;
use app::services::execution;
use app::services::terminal_host::Shell;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

const ID: &str = "0b6b1c1e-7a11-4a57-9d6a-2f9a4c3e8f10";

async fn local_window(command: &str) -> laravel::Result<Window> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");
    let project = create!(Project {
        environment: &local,
        name: command,
        path: format!("/code/{command}"),
    })
    .await?;
    create!(Window {
        project: &project,
        position: 0_i64,
        command: Some(command.to_owned()),
    })
    .await
}

fn with_listener(app: &Application) {
    app.swap(AgentListener {
        url: Some("http://127.0.0.1:7531".into()),
    });
}

fn script(shell: &Shell) -> String {
    shell.args.last().cloned().unwrap_or_default()
}

#[laravel::test]
async fn claudes_hook_reports_its_session_to_its_window(app: Application) -> laravel::Result<()> {
    let window = local_window("claude").await?;
    let token = WindowToken::for_window(&window).await?;

    app.post("/sessions")
        .token(&token)
        .json(json!({ "id": ID }))
        .await
        .assert_no_content();

    let window = Window::find_or_fail(window.id).await?;
    assert_eq!(window.resumable_session(), AgentSession::parse(ID));

    Ok(())
}

#[laravel::test]
async fn only_a_windows_own_token_can_report_a_session(app: Application) {
    app.post("/sessions")
        .json(json!({ "id": ID }))
        .await
        .assert_unauthorized();
    app.post("/sessions")
        .token("not-a-window-token")
        .json(json!({ "id": ID }))
        .await
        .assert_unauthorized();
}

#[laravel::test]
async fn an_id_that_could_run_something_is_refused(app: Application) -> laravel::Result<()> {
    let window = local_window("claude").await?;
    let token = WindowToken::for_window(&window).await?;

    for bad in ["a & calc", "a;rm -rf ~", "$(x)", "a b", "", &"x".repeat(129)] {
        app.post("/sessions")
            .token(&token)
            .json(json!({ "id": bad }))
            .await
            .assert_unprocessable();
    }
    assert_eq!(Window::find_or_fail(window.id).await?.agent_session, None);

    Ok(())
}

#[laravel::test]
async fn a_window_that_doesnt_run_claude_keeps_no_reported_session(app: Application) -> laravel::Result<()> {
    let window = local_window("shell").await?;
    let token = WindowToken::for_window(&window).await?;

    app.post("/sessions")
        .token(&token)
        .json(json!({ "id": ID }))
        .await
        .assert_unprocessable();

    Ok(())
}

#[laravel::test]
async fn a_new_claude_gets_the_hook_and_a_relaunched_one_resumes(app: Application) -> laravel::Result<()> {
    with_listener(&app);
    let mut window = local_window("claude").await?;

    let first = script(&execution::window_shell(&window).await?);
    assert!(first.contains("--settings '{\"hooks\""), "{first}");
    assert!(first.contains("--session-hook"), "{first}");
    assert!(!first.contains("--resume"), "{first}");

    update!(window {
        agent_session: Some(ID.to_owned()),
    })
    .await?;
    let relaunched = script(&execution::window_shell(&window).await?);
    assert!(relaunched.contains(&format!(" --resume {ID};")), "{relaunched}");

    Ok(())
}

#[laravel::test]
async fn a_session_id_edited_into_the_database_never_reaches_the_command_line(app: Application) -> laravel::Result<()> {
    with_listener(&app);
    let mut window = local_window("claude").await?;
    update!(window {
        agent_session: Some("x; touch /tmp/owned".to_owned()),
    })
    .await?;

    let line = script(&execution::window_shell(&window).await?);
    assert!(!line.contains("--resume"), "{line}");
    assert!(!line.contains("owned"), "{line}");

    Ok(())
}

#[laravel::test]
async fn pi_is_given_a_session_up_front_and_keeps_it(_app: Application) -> laravel::Result<()> {
    let window = local_window("pi").await?;

    let first = script(&execution::window_shell(&window).await?);
    let window = Window::find_or_fail(window.id).await?;
    let session = window.resumable_session().expect("pi's session is kept");
    assert!(
        first.starts_with(&format!("pi --session-id {};", session.as_str())),
        "{first}"
    );

    let relaunched = script(&execution::window_shell(&window).await?);
    assert!(
        relaunched.starts_with(&format!("pi --session-id {};", session.as_str())),
        "{relaunched}"
    );

    Ok(())
}
