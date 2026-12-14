use app::models::{Environment, Project, Window, WindowToken};
use app::services::agent_listener::{self, AgentListener};
use app::services::execution;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn window_in(project_name: &str) -> laravel::Result<Window> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");
    let project = create!(Project {
        environment: &local,
        name: project_name,
        path: format!("/code/{project_name}"),
    })
    .await?;
    create!(Window {
        project: &project,
        position: 0_i64
    })
    .await
}

/// An agent's token: that of a Window in a Project called `tri`.
async fn agent_token() -> laravel::Result<String> {
    WindowToken::for_window(&window_in("tri").await?).await
}

#[laravel::test]
async fn a_request_without_a_window_token_is_refused(app: Application) {
    app.post("/mcp")
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }))
        .await
        .assert_unauthorized();
}

#[laravel::test]
async fn a_token_no_window_was_given_is_refused(app: Application) -> laravel::Result<()> {
    agent_token().await?;

    app.post("/mcp")
        .token("not-a-window-token")
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn a_closed_windows_token_is_refused(app: Application) -> laravel::Result<()> {
    let window = window_in("tri").await?;
    let token = WindowToken::for_window(&window).await?;
    window.delete().await?;

    app.post("/mcp")
        .token(&token)
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn initialize_answers_as_json_rpc_and_names_the_agents_project(app: Application) -> laravel::Result<()> {
    let token = agent_token().await?;

    app.post("/mcp")
        .token(&token)
        .json(json!({
            "jsonrpc": "2.0",
            "id": "a",
            "method": "initialize",
            "params": { "protocolVersion": "2025-03-26" }
        }))
        .await
        .assert_ok()
        .assert_json(json!({
            "jsonrpc": "2.0",
            "id": "a",
            "result": {
                "protocolVersion": "2025-03-26",
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "tri-code-next" }
            }
        }))
        .assert_json_path_where("result.instructions", |instructions: String| {
            instructions.contains("\"tri\" at /code/tri")
        });

    Ok(())
}

#[laravel::test]
async fn tools_list_answers_with_the_tools_and_their_hints(app: Application) -> laravel::Result<()> {
    let token = agent_token().await?;

    app.post("/mcp")
        .token(&token)
        .json(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
        .await
        .assert_ok()
        .assert_json(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "result": { "tools": [
                { "name": "list_windows", "annotations": { "readOnlyHint": true } },
                { "name": "status", "inputSchema": { "required": ["window"] } },
                { "name": "read", "annotations": { "readOnlyHint": true, "destructiveHint": false } },
                { "name": "wait_for", "inputSchema": { "required": ["window", "pattern"] } },
                { "name": "open_window", "annotations": { "readOnlyHint": false, "destructiveHint": false } },
                { "name": "send", "inputSchema": { "required": ["window", "text"] } },
                { "name": "close_window", "annotations": { "readOnlyHint": false, "destructiveHint": true } },
                { "name": "notify", "inputSchema": { "required": ["message"] } },
                { "name": "create_worktree", "inputSchema": { "required": ["branch"] } }
            ] }
        }));

    Ok(())
}

#[laravel::test]
async fn calling_a_tool_there_is_not_is_a_failed_result_the_agent_can_read(app: Application) -> laravel::Result<()> {
    let token = agent_token().await?;

    app.post("/mcp")
        .token(&token)
        .json(json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": { "name": "make_coffee", "arguments": {} }
        }))
        .await
        .assert_ok()
        .assert_json(json!({
            "id": 3,
            "result": {
                "isError": true,
                "content": [{ "type": "text", "text": "unknown tool make_coffee" }]
            }
        }));

    Ok(())
}

#[laravel::test]
async fn an_unknown_method_is_a_json_rpc_error(app: Application) -> laravel::Result<()> {
    let token = agent_token().await?;

    app.post("/mcp")
        .token(&token)
        .json(json!({ "jsonrpc": "2.0", "id": 4, "method": "server/discover" }))
        .await
        .assert_ok()
        .assert_json(json!({ "id": 4, "error": { "code": -32601 } }));

    Ok(())
}

#[laravel::test]
async fn a_notification_is_accepted_without_an_answer(app: Application) -> laravel::Result<()> {
    let token = agent_token().await?;

    app.post("/mcp")
        .token(&token)
        .json(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
        .await
        .assert_status(202);

    Ok(())
}

#[laravel::test]
async fn a_batch_is_refused(app: Application) -> laravel::Result<()> {
    let token = agent_token().await?;

    app.post("/mcp")
        .token(&token)
        .json(json!([{ "jsonrpc": "2.0", "id": 1, "method": "ping" }]))
        .await
        .assert_bad_request()
        .assert_json(json!({ "error": { "code": -32600 } }));

    Ok(())
}

#[laravel::test]
async fn a_windows_terminal_is_told_its_token_and_where_the_agent_listener_is(app: Application) -> laravel::Result<()> {
    app.swap(AgentListener {
        url: Some("http://127.0.0.1:7531".into()),
    });
    let window = window_in("tri").await?;

    let shell = execution::window_shell(&window).await?;

    let value_of = |name: &str| {
        shell
            .env
            .iter()
            .rev()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    };
    assert_eq!(value_of("TRICODE_TOKEN"), Some(WindowToken::for_window(&window).await?));
    assert_eq!(value_of("TRICODE_URL").as_deref(), Some("http://127.0.0.1:7531"));

    Ok(())
}

#[laravel::test]
async fn a_window_keeps_one_token_and_each_window_has_its_own(_app: Application) -> laravel::Result<()> {
    let first = window_in("tri").await?;
    let second = window_in("other").await?;

    let token = WindowToken::for_window(&first).await?;

    assert_eq!(WindowToken::for_window(&first).await?, token);
    assert_ne!(WindowToken::for_window(&second).await?, token);
    assert_eq!(
        WindowToken::window_of(&token).await?.map(|window| window.id),
        Some(first.id)
    );

    Ok(())
}

#[tokio::test]
async fn the_desktop_apps_listener_address_replaces_the_default_none() {
    let app = app::testing::configure()
        .with_services(|app| {
            app.instance(AgentListener {
                url: Some("http://127.0.0.1:7532".into()),
            });
        })
        .create();

    let listener = app.resolve::<AgentListener>().await;

    assert_eq!(listener.url.as_deref(), Some("http://127.0.0.1:7532"));
}

#[tokio::test]
async fn the_agent_listener_takes_7531_or_a_spare_and_answers_only_mcp_at_its_own_address() {
    let listener = agent_listener::bind().await.expect("a port in 7531 to 7539 is free");
    let address = listener.local_addr().unwrap();
    assert!((7531..=7539).contains(&address.port()));

    let router = axum::Router::new()
        .route("/mcp", axum::routing::post(async || "mcp"))
        .route("/", axum::routing::get(async || "app"));
    agent_listener::serve(listener, router).unwrap();

    let status_of = async |method: &str, path: &str, host: &str| {
        let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
        let request =
            format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        tokio::io::AsyncWriteExt::write_all(&mut stream, request.as_bytes())
            .await
            .unwrap();
        let mut response = String::new();
        tokio::io::AsyncReadExt::read_to_string(&mut stream, &mut response)
            .await
            .unwrap();
        response.split_whitespace().nth(1).unwrap().to_owned()
    };
    let own = address.to_string();

    assert_eq!(status_of("POST", "/mcp", &own).await, "200");
    assert_eq!(status_of("GET", "/", &own).await, "404");
    assert_eq!(status_of("POST", "/mcp", "evil.example:7531").await, "403");
}
