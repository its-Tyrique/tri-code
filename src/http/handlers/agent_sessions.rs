use laravel::context;
use laravel::model::update;
use laravel::prelude::*;

use crate::http::middleware::CALLER_WINDOW;
use crate::models::{AgentSession, Window};

/// What claude's `SessionStart` hook reports (`desktop --session-hook`).
#[laravel::input]
#[validate(anyone)]
pub struct ReportedSession {
    #[validate(required, max_length(128))]
    pub id: String,
}

/// A claude's hook reporting its session id, which its Window keeps so a new process can resume
/// it. Only the Window's own token reaches here, so no program output can set an id.
pub async fn store(Valid(input): Valid<ReportedSession>) -> laravel::Result<StatusCode> {
    let Some(session) = AgentSession::parse(&input.id) else {
        return Err(laravel::abort_with(422, "not a session id"));
    };
    let window_id: u64 = context::get_hidden(CALLER_WINDOW).or_abort(401)?;
    let mut window = Window::find_or_fail(window_id).await?;
    if window.command.as_deref() != Some("claude") {
        return Err(laravel::abort_with(422, "this Window doesn't run claude"));
    }

    update!(window {
        agent_session: Some(session.as_str().to_owned()),
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}
