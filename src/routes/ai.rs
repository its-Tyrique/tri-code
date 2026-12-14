use laravel::prelude::*;

use crate::http::handlers::{agent_sessions, mcp_messages};
use crate::http::middleware::authenticate_window;
use crate::services::agent_listener::{MCP_PATH, SESSIONS_PATH};

/// What agents reach on the Agent Listener. No session or CSRF: an agent proves itself with its
/// Window Token alone.
pub fn routes(route: &mut Router) {
    route
        .post(MCP_PATH, mcp_messages::store)
        .middleware(authenticate_window);
    route
        .post(SESSIONS_PATH, agent_sessions::store)
        .middleware(authenticate_window);
}
