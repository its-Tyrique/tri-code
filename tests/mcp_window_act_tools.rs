use std::time::Duration;

use app::models::{Environment, Project, Window, WindowOpener, WindowToken};
use app::services::page_events::{PageEvent, PageEvents};
use app::services::terminal_host::Shell;
use app::services::terminals::{Attachment, Event, Terminals};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

/// A Project in a folder that exists, so a Window's shell can start there.
async fn project(name: &str) -> laravel::Result<Project> {
    std::fs::create_dir_all(std::env::temp_dir().join(name))?;
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");
    create!(Project {
        environment: &local,
        name,
        path: std::env::temp_dir().join(name).to_string_lossy().into_owned(),
    })
    .await
}

async fn window(project: &Project, opened_by: WindowOpener) -> laravel::Result<Window> {
    create!(Window {
        project,
        position: 0_i64,
        command: Some("shell".to_owned()),
        opened_by,
    })
    .await
}

/// Calls `tool` as the agent holding `token`, answering the result's text and whether it failed.
async fn call(app: &Application, token: &str, tool: &str, arguments: Value) -> (String, bool) {
    let response = app
        .post("/mcp")
        .token(token)
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": tool, "arguments": arguments }
        }))
        .await;
    response.assert_ok();
    let body: Value = response.json();

    (
        body["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        body["result"]["isError"] == json!(true),
    )
}

/// Starts `script` as the Terminal at `key`.
async fn terminal(terminals: &Terminals, key: &str, script: &str) -> Attachment {
    let shell = Shell {
        program: "/bin/sh".into(),
        args: vec!["-c".into(), script.into()],
        cwd: None,
        env: vec![],
    };
    terminals.attach(key, shell, 80, 24).await.expect("the terminal starts")
}

/// Waits until the attached terminal has printed `text`.
async fn printed(terminal: &mut Attachment, text: &str) -> String {
    let mut seen = String::new();
    tokio::time::timeout(Duration::from_secs(10), async {
        while !seen.contains(text) {
            match terminal.events.recv().await {
                Some(Event::Output(bytes)) => seen.push_str(&String::from_utf8_lossy(&bytes)),
                Some(Event::Exited(_)) | None => break,
            }
        }
    })
    .await
    .expect("the terminal printed it");

    seen
}

#[laravel::test]
async fn open_window_opens_a_command_as_the_agents_window_and_starts_it(app: Application) -> laravel::Result<()> {
    let terminals = app.swap(app::testing::terminal_host());
    let mut changes = app.resolve::<PageEvents>().await.listen();
    let tri = project("tri").await?;
    let caller = window(&tri, WindowOpener::User).await?;
    let token = WindowToken::for_window(&caller).await?;

    let (text, failed) = call(&app, &token, "open_window", json!({ "command": "Shell" })).await;

    assert!(!failed, "{text}");
    let opened = Window::query()
        .filter(Window::project_id.eq(tri.id) & Window::id.ne(caller.id))
        .first()
        .await?
        .expect("a Window was opened");
    assert_eq!(text, format!("opened shell as window {}", opened.id));
    assert_eq!(opened.opened_by, WindowOpener::Agent);
    assert_eq!(opened.command.as_deref(), Some("shell"));
    assert!(opened.focused_at.is_none(), "an agent's Window doesn't take focus");
    assert!(
        terminals.snapshot(&opened.terminal_key().unwrap()).await?.is_some(),
        "its terminal runs"
    );
    assert_eq!(
        changes.try_recv().ok(),
        Some(PageEvent::CanvasChanged {
            project_id: tri.id,
            closing: None
        })
    );

    terminals.kill(&opened.terminal_key().unwrap()).await?;
    Ok(())
}

#[laravel::test]
async fn open_window_names_the_commands_when_it_doesnt_know_one(app: Application) -> laravel::Result<()> {
    let tri = project("tri").await?;
    let caller = window(&tri, WindowOpener::User).await?;
    let token = WindowToken::for_window(&caller).await?;

    let (text, failed) = call(&app, &token, "open_window", json!({ "command": "emacs" })).await;

    assert!(failed);
    assert_eq!(text, "no Command \"emacs\" in this project; it has shell, claude, pi");
    assert_eq!(Window::query().filter(Window::project_id.eq(tri.id)).count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn send_types_into_a_window_leaving_its_viewer_attached(app: Application) -> laravel::Result<()> {
    let terminals = app.swap(app::testing::terminal_host());
    let tri = project("tri").await?;
    let caller = window(&tri, WindowOpener::User).await?;
    let server = window(&tri, WindowOpener::User).await?;
    let token = WindowToken::for_window(&caller).await?;
    let mut viewer = terminal(
        &terminals,
        &server.terminal_key().unwrap(),
        r#"stty -echo; printf 'ready\n'; read line; printf 'got:%s\n' "$line"; sleep 30"#,
    )
    .await;
    printed(&mut viewer, "ready").await;

    let (first, first_failed) = call(
        &app,
        &token,
        "send",
        json!({ "window": server.id, "text": "ab", "enter": false }),
    )
    .await;
    let (second, second_failed) = call(&app, &token, "send", json!({ "window": server.id, "text": "c" })).await;

    assert!(!first_failed && !second_failed, "{first} / {second}");
    assert_eq!(second, "sent");
    assert!(printed(&mut viewer, "got:abc").await.contains("got:abc"));

    Ok(())
}

#[laravel::test]
async fn send_to_a_window_whose_terminal_isnt_running_fails(app: Application) -> laravel::Result<()> {
    let _terminals = app.swap(app::testing::terminal_host());
    let tri = project("tri").await?;
    let caller = window(&tri, WindowOpener::User).await?;
    let server = window(&tri, WindowOpener::User).await?;
    let token = WindowToken::for_window(&caller).await?;

    let (text, failed) = call(&app, &token, "send", json!({ "window": server.id, "text": "ls" })).await;

    assert!(failed);
    assert!(text.contains("isn't running"), "{text}");

    Ok(())
}

#[laravel::test]
async fn close_window_closes_a_window_an_agent_opened(app: Application) -> laravel::Result<()> {
    let terminals = app.swap(app::testing::terminal_host());
    let mut changes = app.resolve::<PageEvents>().await.listen();
    let tri = project("tri").await?;
    let caller = window(&tri, WindowOpener::User).await?;
    let server = window(&tri, WindowOpener::Agent).await?;
    let token = WindowToken::for_window(&caller).await?;
    let key = server.terminal_key().unwrap();
    let _viewer = terminal(&terminals, &key, "sleep 30").await;

    let (text, failed) = call(&app, &token, "close_window", json!({ "window": server.id })).await;

    assert!(!failed, "{text}");
    assert_eq!(text, format!("closed window {} (shell)", server.id));
    assert!(Window::find(server.id).await?.is_none());
    assert!(terminals.snapshot(&key).await?.is_none(), "its terminal ended");
    assert_eq!(
        changes.try_recv().ok(),
        Some(PageEvent::CanvasChanged {
            project_id: tri.id,
            closing: Some(server.id)
        }),
        "the page hears first, so its Terminal ends without a word"
    );
    assert_eq!(
        changes.try_recv().ok(),
        Some(PageEvent::CanvasChanged {
            project_id: tri.id,
            closing: None
        })
    );

    Ok(())
}

#[laravel::test]
async fn an_agent_cant_close_a_window_the_user_opened(app: Application) -> laravel::Result<()> {
    let mut changes = app.resolve::<PageEvents>().await.listen();
    let tri = project("tri").await?;
    let caller = window(&tri, WindowOpener::User).await?;
    let users = window(&tri, WindowOpener::User).await?;
    let token = WindowToken::for_window(&caller).await?;

    let (text, failed) = call(&app, &token, "close_window", json!({ "window": users.id })).await;

    assert!(failed);
    assert_eq!(
        text,
        format!(
            "the user opened window {} (shell); an agent can only close windows an agent opened",
            users.id
        )
    );
    assert!(Window::find(users.id).await?.is_some());
    assert!(changes.try_recv().is_err(), "nothing changed on the Canvas");

    Ok(())
}

#[laravel::test]
async fn an_agent_cant_close_another_projects_window(app: Application) -> laravel::Result<()> {
    let tri = project("tri").await?;
    let caller = window(&tri, WindowOpener::User).await?;
    let elsewhere = window(&project("other").await?, WindowOpener::Agent).await?;
    let token = WindowToken::for_window(&caller).await?;

    let (text, failed) = call(&app, &token, "close_window", json!({ "window": elsewhere.id })).await;

    assert!(failed);
    assert_eq!(text, format!("no window {} in this project", elsewhere.id));
    assert!(Window::find(elsewhere.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn only_the_app_itself_may_listen_for_page_events(app: Application) -> laravel::Result<()> {
    app.get("/api/events")
        .header("host", "127.0.0.1:4000")
        .header("origin", "https://example.com")
        .await
        .assert_forbidden();
    let response = app
        .get("/api/events")
        .header("host", "127.0.0.1:4000")
        .header("origin", "http://127.0.0.1:4000")
        .await;
    assert_ne!(response.status(), 403);
    assert_ne!(response.status(), 404);

    Ok(())
}
