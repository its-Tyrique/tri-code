use laravel::model::{BelongsTo, create, model};
use laravel::time::Timestamp;

use super::Window;

/// The secret a Window's Terminal is started with (`TRICODE_TOKEN`). An agent in that Terminal
/// shows it to the Agent Listener, which then knows the agent's Window and, through it, its Project.
#[model]
pub struct WindowToken {
    pub id: u64,
    pub window_id: u64,
    #[serde(skip)]
    pub token: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub window: BelongsTo<Window>,
}

impl WindowToken {
    /// The Window's token, made the first time its Terminal starts.
    pub async fn for_window(window: &Window) -> laravel::Result<String> {
        if let Some(existing) = WindowToken::first_where(WindowToken::window_id.eq(window.id)).await? {
            return Ok(existing.token);
        }

        let token = create!(WindowToken {
            window,
            token: crate::desktop::random_token()?,
        })
        .await?;
        Ok(token.token)
    }

    /// The Window a token belongs to, if any.
    pub async fn window_of(token: &str) -> laravel::Result<Option<Window>> {
        let Some(found) = WindowToken::first_where(WindowToken::token.eq(token)).await? else {
            return Ok(None);
        };

        Window::find(found.window_id).await
    }
}
