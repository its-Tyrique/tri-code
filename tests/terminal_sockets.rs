use app::models::{Environment, Project, Window};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn window() -> laravel::Result<Window> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .unwrap();
    let project = create!(Project {
        environment: &local,
        name: "tmp",
        path: "/tmp"
    })
    .await?;
    create!(Window {
        project: &project,
        position: 0_i64
    })
    .await
}

#[laravel::test]
async fn another_site_cannot_open_a_terminal(app: Application) -> laravel::Result<()> {
    let window = window().await?;

    app.get(format!("/api/windows/{}/terminal", window.id))
        .header("host", "127.0.0.1:4000")
        .header("origin", "https://example.com")
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_request_without_an_origin_cannot_open_a_terminal(app: Application) -> laravel::Result<()> {
    let window = window().await?;

    app.get(format!("/api/windows/{}/terminal", window.id))
        .header("host", "127.0.0.1:4000")
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_app_itself_reaches_the_websocket_upgrade(app: Application) -> laravel::Result<()> {
    let window = window().await?;

    let response = app
        .get(format!("/api/windows/{}/terminal", window.id))
        .header("host", "127.0.0.1:4000")
        .header("origin", "http://127.0.0.1:4000")
        .await;

    assert_ne!(response.status(), 403);
    assert_ne!(response.status(), 404);

    Ok(())
}

#[laravel::test]
async fn a_terminal_needs_a_window(app: Application) {
    app.get("/api/windows/999999/terminal")
        .header("host", "127.0.0.1:4000")
        .header("origin", "http://127.0.0.1:4000")
        .await
        .assert_not_found();
}
