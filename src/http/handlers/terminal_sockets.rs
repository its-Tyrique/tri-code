use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::header::{HOST, ORIGIN};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use laravel::prelude::*;
use serde::Deserialize;

use crate::models::Window;
use crate::services::execution;
use crate::services::terminals::{Attachment, Event, Terminals};

#[laravel::query]
pub struct Attach {
    #[default = 80]
    cols: u16,
    #[default = 24]
    rows: u16,
}

#[derive(Deserialize)]
struct Resize {
    cols: u16,
    rows: u16,
}

/// Attaches to a Window's Terminal, started in its Project's folder on the Project's Environment.
pub async fn show(
    window: Window,
    headers: HeaderMap,
    Query(attach): Query<Attach>,
    terminals: Inject<Terminals>,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    // Browsers don't apply CORS to WebSockets, so another site could open a shell here...
    if !is_same_origin(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    // A Window that shows something else, such as the Git Window, has no Terminal to start.
    let Some(terminal_key) = window.terminal_key() else {
        return StatusCode::NOT_FOUND.into_response();
    };

    match upgrade {
        Ok(upgrade) => {
            // Read here, while the request is in the application's scope: the socket runs on a task the
            // database isn't in scope for, so a query made there panics.
            let shell = execution::window_shell(&window).await;
            upgrade.on_upgrade(async move |mut socket| {
                let shell = match shell {
                    Ok(shell) => shell,
                    Err(error) => {
                        let _ = socket.send(Message::Text(format!("\r\n{error}\r\n").into())).await;
                        return;
                    }
                };
                match terminals.attach(&terminal_key, shell, attach.cols, attach.rows).await {
                    Ok(attachment) => relay(socket, attachment).await,
                    Err(error) => {
                        let _ = socket.send(Message::Text(format!("\r\n{error}\r\n").into())).await;
                    }
                }
            })
        }
        Err(rejection) => rejection.into_response(),
    }
}

/// Closing the socket only detaches: the terminal goes on in the host until it exits.
async fn relay(mut socket: WebSocket, mut terminal: Attachment) {
    loop {
        tokio::select! {
            event = terminal.events.recv() => match event {
                Some(Event::Output(bytes)) => {
                    if socket.send(Message::Binary(bytes.into())).await.is_err() {
                        break;
                    }
                }
                Some(Event::Exited(_)) | None => break,
            },
            message = socket.recv() => match message {
                Some(Ok(Message::Binary(bytes))) => {
                    if terminal.write(&bytes).await.is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Text(text))) => {
                    if let Ok(size) = serde_json::from_str::<Resize>(&text) {
                        let _ = terminal.resize(size.cols, size.rows).await;
                    }
                }
                Some(Ok(_)) => {}
                Some(Err(_)) | None => return,
            },
        }
    }

    let _ = socket.send(Message::Close(None)).await;
}

pub fn is_same_origin(headers: &HeaderMap) -> bool {
    let host = headers.get(HOST).and_then(|value| value.to_str().ok());
    let origin = headers
        .get(ORIGIN)
        .and_then(|value| value.to_str().ok())
        .and_then(|origin| origin.split_once("://"))
        .map(|(_, authority)| authority);

    matches!((host, origin), (Some(host), Some(origin)) if host == origin)
}
