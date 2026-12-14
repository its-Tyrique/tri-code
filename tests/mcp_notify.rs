use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app::models::{Environment, Project, Window, WindowToken};
use app::services::app_window::{AppWindow, Shell};
use app::services::page_events::{PageEvent, PageEvents};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;
use tokio::sync::oneshot;

/// tri-code's window, in front or not, keeping the notifications it was asked to show.
#[derive(Default)]
struct FakeShell {
    in_front: bool,
    shown: Mutex<Vec<(String, String)>>,
    clicks: Mutex<Vec<oneshot::Sender<()>>>,
    brought_forward: AtomicBool,
}

impl FakeShell {
    fn swap_into(app: &Application, in_front: bool) -> Arc<Self> {
        let shell = Arc::new(Self {
            in_front,
            ..Self::default()
        });
        app.swap(AppWindow::new(shell.clone()));
        shell
    }

    fn click(&self) {
        let click = self.clicks.lock().unwrap().pop().expect("a notification to click");
        click.send(()).unwrap();
    }
}

impl Shell for FakeShell {
    fn is_in_front(&self) -> bool {
        self.in_front
    }

    fn notify(&self, title: &str, message: &str) -> oneshot::Receiver<()> {
        self.shown.lock().unwrap().push((title.to_owned(), message.to_owned()));
        let (clicked, heard) = oneshot::channel();
        self.clicks.lock().unwrap().push(clicked);
        heard
    }

    fn bring_forward(&self) {
        self.brought_forward.store(true, Ordering::SeqCst);
    }
}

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
async fn in_front_a_notice_is_only_a_toast(app: Application) -> laravel::Result<()> {
    let shell = FakeShell::swap_into(&app, true);
    let mut page = app.resolve::<PageEvents>().await.listen();
    let caller = caller().await?;

    let (text, _) = notify(&app, &caller, "done").await?;

    assert_eq!(text, "shown");
    assert!(matches!(page.try_recv(), Ok(PageEvent::Notice { .. })));
    assert!(shell.shown.lock().unwrap().is_empty());

    Ok(())
}

#[laravel::test]
async fn in_the_background_a_notice_is_only_a_notification(app: Application) -> laravel::Result<()> {
    let shell = FakeShell::swap_into(&app, false);
    let mut page = app.resolve::<PageEvents>().await.listen();
    let caller = caller().await?;

    let (text, failed) = notify(&app, &caller, "tests pass").await?;

    assert!(!failed);
    assert_eq!(text, "shown as a notification");
    assert_eq!(
        *shell.shown.lock().unwrap(),
        [("claude".to_owned(), "tests pass".to_owned())]
    );
    assert!(page.try_recv().is_err(), "no toast as well");

    Ok(())
}

#[laravel::test]
async fn clicking_the_notification_puts_the_window_in_front(app: Application) -> laravel::Result<()> {
    let shell = FakeShell::swap_into(&app, false);
    let mut page = app.resolve::<PageEvents>().await.listen();
    let mut caller = caller().await?;
    laravel::model::update!(caller { workspace: 2_i64 }).await?;
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .unwrap();
    let other = create!(Project {
        environment: &local,
        name: "other",
        path: "/code/other",
        opened_at: laravel::now(),
    })
    .await?;
    notify(&app, &caller, "done").await?;

    shell.click();
    let shown = tokio::time::timeout(Duration::from_secs(5), page.recv()).await;

    assert_eq!(
        shown.ok().and_then(Result::ok),
        Some(PageEvent::WindowShown {
            project_id: caller.project_id,
            window_id: caller.id,
        })
    );
    assert!(shell.brought_forward.load(Ordering::SeqCst));
    let project = Project::find_or_fail(caller.project_id).await?;
    let opened_last = Project::query().scope(Project::opened_last).first().await?.unwrap();
    assert_eq!(opened_last.id, project.id, "not {}", other.name);
    assert_eq!(project.workspace, 2);
    let caller = Window::find_or_fail(caller.id).await?;
    assert!(caller.focused_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_window_closed_before_the_click_is_nothing_to_show(app: Application) -> laravel::Result<()> {
    let mut page = app.resolve::<PageEvents>().await.listen();
    let caller = caller().await?;
    let closed_id = caller.id;
    caller.delete().await?;

    app::actions::windows::show(closed_id).await?;

    assert!(page.try_recv().is_err());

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
    assert_eq!(
        serde_json::to_value(PageEvent::WindowShown {
            project_id: 3,
            window_id: 61
        })
        .unwrap(),
        json!({ "type": "windowShown", "projectId": 3, "windowId": 61 })
    );
}
