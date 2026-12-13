use axum::Json;
use axum::body::Bytes;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use laravel::context;
use laravel::prelude::*;
use serde_json::Value;

use crate::http::middleware::CALLER_WINDOW;
use crate::mcp::servers::agents::{self, AgentServer};
use crate::models::Window;

/// One MCP message from an agent, as streamable HTTP with plain JSON answers and no sessions, so an
/// agent carries on across app restarts.
pub async fn store(body: Bytes) -> laravel::Result<Response> {
    let Ok(message) = serde_json::from_slice::<Value>(&body) else {
        return Ok(bad_request(agents::error(
            &Value::Null,
            agents::PARSE_ERROR,
            "parse error",
        )));
    };
    if !message.is_object() {
        return Ok(bad_request(agents::error(
            &Value::Null,
            agents::INVALID_REQUEST,
            "one message at a time",
        )));
    }

    let window_id: u64 = context::get_hidden(CALLER_WINDOW).or_abort(401)?;
    let caller = Window::find_or_fail(window_id).await?;

    Ok(match AgentServer::new(caller).answer(&message).await? {
        Some(answer) => Json(answer).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    })
}

fn bad_request(answer: Value) -> Response {
    (StatusCode::BAD_REQUEST, Json(answer)).into_response()
}
