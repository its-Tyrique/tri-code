use laravel::prelude::*;

use crate::services::agent_registration::{self, Registrations};

/// Whether Claude Code and pi have the app's MCP server, for Settings' Agents page.
pub async fn index() -> laravel::Result<Json<Registrations>> {
    Ok(Json(agent_registration::status().await?))
}

/// The Register button: registers the server with every installed agent, then answers as `index`.
pub async fn store() -> laravel::Result<Json<Registrations>> {
    if let Err(message) = agent_registration::register().await {
        return Err(laravel::abort_with(422, message));
    }

    index().await
}
