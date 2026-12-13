use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use laravel::prelude::*;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;

use super::terminal_sockets::is_same_origin;
use crate::services::page_events::{PageEvent, PageEvents};

/// Streams every page event to the page as JSON, until it goes (ADR 0004).
pub async fn show(
    headers: HeaderMap,
    events: Inject<PageEvents>,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    if !is_same_origin(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }

    match upgrade {
        Ok(upgrade) => {
            let events = events.listen();
            upgrade.on_upgrade(async move |socket| relay(socket, events).await)
        }
        Err(rejection) => rejection.into_response(),
    }
}

async fn relay(mut socket: WebSocket, mut events: Receiver<PageEvent>) {
    loop {
        tokio::select! {
            event = events.recv() => {
                let text = match event {
                    Ok(event) => serde_json::to_string(&event).unwrap_or_default(),
                    // Fell behind: a Canvas change naming no Project reloads whatever the page shows...
                    Err(RecvError::Lagged(_)) => r#"{"type":"canvasChanged"}"#.to_owned(),
                    Err(RecvError::Closed) => break,
                };
                if socket.send(Message::Text(text.into())).await.is_err() {
                    break;
                }
            }
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
        }
    }
}
