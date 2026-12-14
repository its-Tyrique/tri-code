use std::net::SocketAddr;
use std::ops::RangeInclusive;
use std::sync::Arc;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::http::header::HOST;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use tokio::net::TcpListener;

/// The rewrite's ports: the old app keeps 7521 and its spares, so the two run side by side.
const PORTS: RangeInclusive<u16> = 7531..=7539;
pub const MCP_PATH: &str = "/mcp";
/// Where claude's `SessionStart` hook reports its session id.
pub const SESSIONS_PATH: &str = "/sessions";

/// Where agents reach the app: the Agent Listener's address, told to every Terminal as `TRICODE_URL`.
/// `None` when the app has no listener, as in tests and commands, or when every port was taken.
pub struct AgentListener {
    pub url: Option<String>,
}

impl AgentListener {
    pub fn none() -> Self {
        Self { url: None }
    }
}

/// Listens on the first free port of 7531 to 7539.
pub async fn bind() -> std::io::Result<TcpListener> {
    let mut last_error = std::io::Error::other("no port to try");
    for port in PORTS {
        match TcpListener::bind(("127.0.0.1", port)).await {
            Ok(listener) => return Ok(listener),
            Err(error) => last_error = error,
        }
    }

    Err(last_error)
}

/// Serves `router` on `listener`, answering only `/mcp` and `/sessions` at its exact address. The app's cookie guard
/// isn't here: an agent has no cookie, only its Window Token, which both routes check themselves.
pub fn serve(listener: TcpListener, router: Router) -> std::io::Result<()> {
    let address = listener.local_addr()?;
    let router = router.layer(middleware::from_fn_with_state(Arc::new(address), check));

    tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, router).await {
            tracing::error!(%error, "the agent listener stopped");
        }
    });

    Ok(())
}

async fn check(State(address): State<Arc<SocketAddr>>, request: Request, next: Next) -> Response {
    // A Host check stops DNS rebinding, as on the app's own port...
    let host = request.headers().get(HOST).and_then(|host| host.to_str().ok());
    if host != Some(address.to_string().as_str()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if ![MCP_PATH, SESSIONS_PATH].contains(&request.uri().path()) {
        return StatusCode::NOT_FOUND.into_response();
    }

    next.run(request).await
}
