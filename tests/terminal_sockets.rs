use laravel::testing::prelude::*;

#[laravel::test]
async fn another_site_cannot_open_a_terminal(app: Application) {
    app.get("/api/terminal?key=main")
        .header("host", "127.0.0.1:4000")
        .header("origin", "https://example.com")
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn a_request_without_an_origin_cannot_open_a_terminal(app: Application) {
    app.get("/api/terminal?key=main")
        .header("host", "127.0.0.1:4000")
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn the_app_itself_reaches_the_websocket_upgrade(app: Application) {
    let response = app
        .get("/api/terminal?key=main")
        .header("host", "127.0.0.1:4000")
        .header("origin", "http://127.0.0.1:4000")
        .await;

    assert_ne!(response.status(), 403);
}
