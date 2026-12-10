use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::config::commands::COMMANDS;
use crate::models::project::{BACKDROPS, COLORS, PERCENT_MAX};
use crate::models::settings::{GAP_MAX, THEMES};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            // What the New Window menu offers; the command lines stay on the server.
            commands => COMMANDS
                .iter()
                .map(|command| serde_json::json!({ "id": command.id, "name": command.name, "icon": command.icon }))
                .collect::<Vec<_>>(),
            // From the same constants the validators use, so the controls can't offer what the server refuses.
            appearance => serde_json::json!({
                "projectColors": COLORS,
                "backdrops": BACKDROPS,
                "themes": THEMES,
                "gapMax": GAP_MAX,
                "percentMax": PERCENT_MAX,
            }),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
