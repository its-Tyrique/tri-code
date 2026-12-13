use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use laravel::prelude::*;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;

use super::terminal_sockets::is_same_origin;
use crate::services::canvas_changes::{CanvasChange, CanvasChanges};

/// Streams every Canvas change to the page as JSON, until it goes. The page reloads the Windows of the
/// Project it shows (ADR 0004).
pub async fn show(
    headers: HeaderMap,
    changes: Inject<CanvasChanges>,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    if !is_same_origin(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }

    match upgrade {
        Ok(upgrade) => {
            let changes = changes.listen();
            upgrade.on_upgrade(async move |socket| relay(socket, changes).await)
        }
        Err(rejection) => rejection.into_response(),
    }
}

async fn relay(mut socket: WebSocket, mut changes: Receiver<CanvasChange>) {
    loop {
        tokio::select! {
            change = changes.recv() => {
                let text = match change {
                    Ok(change) => serde_json::to_string(&change).unwrap_or_default(),
                    // Fell behind: tell the page to reload whatever it shows...
                    Err(RecvError::Lagged(_)) => "{}".to_owned(),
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
