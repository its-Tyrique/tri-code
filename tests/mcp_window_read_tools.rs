use std::time::Duration;

use app::models::{Environment, Project, Window, WindowKind, WindowOpener, WindowToken};
use app::services::terminal_host::Shell;
use app::services::terminals::{Attachment, Event, Terminals};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn project(name: &str) -> laravel::Result<Project> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");
    create!(Project {
        environment: &local,
        name,
        path: format!("/code/{name}"),
    })
    .await
}

async fn window(project: &Project, command: &str) -> laravel::Result<Window> {
    create!(Window {
        project,
        position: 0_i64,
        command: Some(command.to_owned()),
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

/// Starts `script` as the Terminal at `key` and waits until it has printed `last`.
async fn terminal_printing(terminals: &Terminals, key: &str, script: &str, last: &str) -> Attachment {
    let shell = Shell {
        program: "/bin/sh".into(),
        args: vec!["-c".into(), script.into()],
        cwd: None,
        env: vec![],
    };
    let mut terminal = terminals.attach(key, shell, 80, 24).await.expect("the terminal starts");
    let mut seen = String::new();
    tokio::time::timeout(Duration::from_secs(10), async {
        while !seen.contains(last) {
            if let Some(Event::Output(bytes)) = terminal.events.recv().await {
                seen.push_str(&String::from_utf8_lossy(&bytes));
            }
        }
    })
    .await
    .expect("the terminal printed its output");

    terminal
}

#[laravel::test]
async fn list_windows_lists_the_projects_windows_including_the_callers(app: Application) -> laravel::Result<()> {
    let tri = project("tri").await?;
    let caller = window(&tri, "claude").await?;
    let shell = window(&tri, "shell").await?;
    let elsewhere = window(&project("other").await?, "pi").await?;
    let token = WindowToken::for_window(&caller).await?;

    let (text, failed) = call(&app, &token, "list_windows", json!({})).await;

    assert!(!failed);
    assert!(
        text.contains(&format!("{}  claude  opened by you  (this window)", caller.id)),
        "{text}"
    );
    assert!(text.contains(&format!("{}  shell  opened by you", shell.id)), "{text}");
    assert!(!text.contains(&format!("{}  pi", elsewhere.id)), "{text}");

    Ok(())
}

#[laravel::test]
async fn status_shows_a_windows_name_and_who_opened_it(app: Application) -> laravel::Result<()> {
    let tri = project("tri").await?;
    let caller = window(&tri, "claude").await?;
    let dev_server = create!(Window {
        project: &tri,
        position: 1_i64,
        command: Some("shell".to_owned()),
        label: Some("dev server".to_owned()),
        opened_by: WindowOpener::Agent,
    })
    .await?;
    let token = WindowToken::for_window(&caller).await?;

    let (text, failed) = call(&app, &token, "status", json!({ "window": dev_server.id })).await;

    assert!(!failed);
    assert_eq!(
        text,
        format!("dev server · window {} · opened by an agent", dev_server.id)
    );

    Ok(())
}

#[laravel::test]
async fn a_token_cannot_reach_another_projects_windows(app: Application) -> laravel::Result<()> {
    let caller = window(&project("tri").await?, "claude").await?;
    let elsewhere = window(&project("other").await?, "shell").await?;
    let token = WindowToken::for_window(&caller).await?;

    for tool in ["status", "read"] {
        let (text, failed) = call(&app, &token, tool, json!({ "window": elsewhere.id })).await;

        assert!(failed, "{tool}");
        assert_eq!(text, format!("no window {} in this project", elsewhere.id));
    }

    Ok(())
}

#[laravel::test]
async fn a_window_id_written_as_a_string_is_understood(app: Application) -> laravel::Result<()> {
    let caller = window(&project("tri").await?, "claude").await?;
    let token = WindowToken::for_window(&caller).await?;

    let (text, failed) = call(&app, &token, "status", json!({ "window": caller.id.to_string() })).await;

    assert!(!failed, "{text}");
    assert!(text.starts_with("claude · window"));

    Ok(())
}

#[laravel::test]
async fn missing_arguments_are_a_failure_the_agent_reads(app: Application) -> laravel::Result<()> {
    let caller = window(&project("tri").await?, "claude").await?;
    let token = WindowToken::for_window(&caller).await?;

    let (text, failed) = call(&app, &token, "read", json!({})).await;

    assert!(failed);
    assert!(text.starts_with("invalid arguments"), "{text}");

    Ok(())
}

#[laravel::test]
async fn read_returns_the_last_lines_of_a_windows_output_as_plain_text(app: Application) -> laravel::Result<()> {
    let terminals = app.swap(app::testing::terminal_host());
    let tri = project("tri").await?;
    let caller = window(&tri, "claude").await?;
    let shell = window(&tri, "shell").await?;
    let token = WindowToken::for_window(&caller).await?;
    let _terminal = terminal_printing(
        &terminals,
        &shell.terminal_key().unwrap(),
        r"printf 'one\n\033[32mtwo\033[0m\nthree\n'; sleep 30",
        "three",
    )
    .await;

    let (text, failed) = call(&app, &token, "read", json!({ "window": shell.id, "lines": 2 })).await;

    assert!(!failed, "{text}");
    assert_eq!(text, "two\nthree");

    Ok(())
}

#[laravel::test]
async fn reading_a_window_leaves_the_window_attached_to_its_terminal(app: Application) -> laravel::Result<()> {
    let terminals = app.swap(app::testing::terminal_host());
    let tri = project("tri").await?;
    let caller = window(&tri, "claude").await?;
    let shell = window(&tri, "shell").await?;
    let token = WindowToken::for_window(&caller).await?;
    let mut terminal = terminal_printing(
        &terminals,
        &shell.terminal_key().unwrap(),
        "echo first; read line; echo \"got $line\"; sleep 30",
        "first",
    )
    .await;

    call(&app, &token, "read", json!({ "window": shell.id })).await;
    terminal.write(b"hello\n").await?;

    let mut seen = String::new();
    let arrived = tokio::time::timeout(Duration::from_secs(10), async {
        while !seen.contains("got hello") {
            match terminal.events.recv().await {
                Some(Event::Output(bytes)) => seen.push_str(&String::from_utf8_lossy(&bytes)),
                _ => break,
            }
        }
    })
    .await;
    assert!(arrived.is_ok() && seen.contains("got hello"), "{seen}");

    Ok(())
}

#[laravel::test]
async fn reading_a_window_whose_terminal_is_not_running_says_so(app: Application) -> laravel::Result<()> {
    app.swap(app::testing::terminal_host());
    let tri = project("tri").await?;
    let caller = window(&tri, "claude").await?;
    let idle = window(&tri, "shell").await?;
    let token = WindowToken::for_window(&caller).await?;

    let (text, failed) = call(&app, &token, "read", json!({ "window": idle.id })).await;

    assert!(!failed);
    assert!(text.contains("isn't running"), "{text}");

    Ok(())
}

#[laravel::test]
async fn the_git_window_has_no_output_to_read(app: Application) -> laravel::Result<()> {
    let tri = project("tri").await?;
    let caller = window(&tri, "claude").await?;
    let git = create!(Window {
        project: &tri,
        position: 1_i64,
        kind: WindowKind::Git,
    })
    .await?;
    let token = WindowToken::for_window(&caller).await?;

    let (text, failed) = call(&app, &token, "read", json!({ "window": git.id })).await;

    assert!(failed);
    assert_eq!(text, format!("window {} (Git) has no terminal output", git.id));

    Ok(())
}

#[laravel::test]
async fn read_shows_a_program_that_redraws_as_its_screen(app: Application) -> laravel::Result<()> {
    let terminals = app.swap(app::testing::terminal_host());
    let tri = project("tri").await?;
    let caller = window(&tri, "claude").await?;
    let agent = window(&tri, "claude").await?;
    let token = WindowToken::for_window(&caller).await?;
    // Draws "working", then moves back up and overwrites it, as an agent's spinner line does.
    let _terminal = terminal_printing(
        &terminals,
        &agent.terminal_key().unwrap(),
        r"printf 'working...\n> prompt\n\033[2A\r\033[2Kdone\n'; sleep 30",
        "done",
    )
    .await;

    let (text, failed) = call(&app, &token, "read", json!({ "window": agent.id })).await;

    assert!(!failed, "{text}");
    assert_eq!(text, "done\n> prompt");

    Ok(())
}

#[laravel::test]
async fn wait_for_returns_once_new_output_contains_the_pattern(app: Application) -> laravel::Result<()> {
    let terminals = app.swap(app::testing::terminal_host());
    let tri = project("tri").await?;
    let caller = window(&tri, "claude").await?;
    let server = window(&tri, "shell").await?;
    let token = WindowToken::for_window(&caller).await?;
    let _terminal = terminal_printing(
        &terminals,
        &server.terminal_key().unwrap(),
        r"printf 'starting\n'; sleep 1; printf 'ready on :5173\n'; sleep 30",
        "starting",
    )
    .await;

    let (text, failed) = call(
        &app,
        &token,
        "wait_for",
        json!({ "window": server.id, "pattern": "ready", "timeout_secs": 10 }),
    )
    .await;

    assert!(!failed, "{text}");
    assert_eq!(text, "matched\nstarting\nready on :5173");

    Ok(())
}

#[laravel::test]
async fn wait_for_ignores_output_from_before_the_call_and_times_out(app: Application) -> laravel::Result<()> {
    let terminals = app.swap(app::testing::terminal_host());
    let tri = project("tri").await?;
    let caller = window(&tri, "claude").await?;
    let server = window(&tri, "shell").await?;
    let token = WindowToken::for_window(&caller).await?;
    let _terminal = terminal_printing(
        &terminals,
        &server.terminal_key().unwrap(),
        r"printf 'ready on :5173\n'; sleep 30",
        "ready",
    )
    .await;

    let started = std::time::Instant::now();
    let (text, failed) = call(
        &app,
        &token,
        "wait_for",
        json!({ "window": server.id, "pattern": "ready", "timeout_secs": 0.5 }),
    )
    .await;

    assert!(!failed, "{text}");
    assert_eq!(text, "timed out without a match\nready on :5173");
    assert!(started.elapsed() >= Duration::from_millis(500));

    Ok(())
}

#[laravel::test]
async fn wait_for_a_window_whose_terminal_isnt_running_fails(app: Application) -> laravel::Result<()> {
    let _terminals = app.swap(app::testing::terminal_host());
    let tri = project("tri").await?;
    let caller = window(&tri, "claude").await?;
    let server = window(&tri, "shell").await?;
    let token = WindowToken::for_window(&caller).await?;

    let (text, failed) = call(
        &app,
        &token,
        "wait_for",
        json!({ "window": server.id, "pattern": "ready" }),
    )
    .await;

    assert!(failed);
    assert!(text.contains("isn't running"), "{text}");

    Ok(())
}
