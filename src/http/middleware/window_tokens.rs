use laravel::context;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::models::WindowToken;

/// The context key holding the id of the Window whose token a request carried.
pub const CALLER_WINDOW: &str = "caller_window";

/// Lets a request through only with a Window Token in `Authorization: Bearer`, and remembers whose.
#[middleware]
pub async fn authenticate_window(request: Request, next: Next) -> laravel::Result<Response> {
    let Some(token) = request.bearer_token() else {
        laravel::abort!(401);
    };
    let Some(window) = WindowToken::window_of(token).await? else {
        laravel::abort!(401);
    };

    context::add_hidden(CALLER_WINDOW, window.id);

    Ok(next.run(request).await)
}
