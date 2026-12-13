mod handle_inertia_requests;
mod window_tokens;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;
pub use window_tokens::{CALLER_WINDOW, authenticate_window};

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}
