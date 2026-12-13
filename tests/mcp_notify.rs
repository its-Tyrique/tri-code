use app::models::{Environment, Project, Window, WindowToken};
use app::services::page_events::{PageEvent, PageEvents};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn caller() -> laravel::Result<Window> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");
    let tri = create!(Project {
        environment: &local,
        name: "tri",
        path: "/code/tri",
    })
    .await?;
    create!(Window {
        project: &tri,
        position: 0_i64,
        command: Some("claude".to_owned()),
    })
    .await
}

async fn notify(app: &Application, window: &Window, message: &str) -> laravel::Result<(String, bool)> {
    let token = WindowToken::for_window(window).await?;
    let response = app
        .post("/mcp")
        .token(&token)
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "notify", "arguments": { "message": message } }
        }))
        .await;
    response.assert_ok();
    let body: Value = response.json();

    Ok((
        body["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        body["result"]["isError"] == json!(true),
    ))
}

#[laravel::test]
async fn notify_shows_the_message_on_open_pages_naming_the_window(app: Application) -> laravel::Result<()> {
    let mut page = app.resolve::<PageEvents>().await.listen();
    let caller = caller().await?;

    let (text, failed) = notify(&app, &caller, "  tests pass,\n ready for review ").await?;

    assert!(!failed, "{text}");
    assert_eq!(text, "shown");
    assert_eq!(
        page.try_recv().ok(),
        Some(PageEvent::Notice {
            project_id: caller.project_id,
            window_id: caller.id,
            from: "claude".into(),
            message: "tests pass, ready for review".into(),
        })
    );

    Ok(())
}

#[laravel::test]
async fn notify_says_when_no_page_saw_it(app: Application) -> laravel::Result<()> {
    let caller = caller().await?;

    let (text, failed) = notify(&app, &caller, "done").await?;

    assert!(!failed);
    assert_eq!(text, "tri-code isn't open, so nobody saw it");

    Ok(())
}

#[laravel::test]
async fn notify_refuses_an_empty_or_long_message(app: Application) -> laravel::Result<()> {
    let _page = app.resolve::<PageEvents>().await.listen();
    let caller = caller().await?;

    let (empty, empty_failed) = notify(&app, &caller, " \n ").await?;
    let (long, long_failed) = notify(&app, &caller, &"a".repeat(301)).await?;

    assert!(empty_failed && long_failed);
    assert_eq!(empty, "message is empty");
    assert_eq!(long, "message is longer than 300 characters");

    Ok(())
}

#[test]
fn a_notice_reaches_the_page_as_tagged_json() {
    let notice = PageEvent::Notice {
        project_id: 3,
        window_id: 61,
        from: "claude".into(),
        message: "done".into(),
    };
    let change = PageEvent::CanvasChanged {
        project_id: 3,
        closing: None,
    };

    assert_eq!(
        serde_json::to_value(&notice).unwrap(),
        json!({ "type": "notice", "projectId": 3, "windowId": 61, "from": "claude", "message": "done" })
    );
    assert_eq!(
        serde_json::to_value(&change).unwrap(),
        json!({ "type": "canvasChanged", "projectId": 3 })
    );
}
