use laravel::prelude::*;
use laravel::process::Process;

use super::git_pull_requests::{Answer, unprocessable};
use super::git_status::repository;
use crate::models::Window;
use crate::services::github;

/// Opens the branch's pull request in the browser on this machine, wherever the Project is. The
/// address is gh's, never the page's.
pub async fn store(window: Window) -> laravel::Result<Json<Answer>> {
    let (environment, folder) = repository(&window).await?;
    let Some(pull_request) = github::view(&environment, &folder).await.map_err(unprocessable)? else {
        return Err(laravel::abort_with(422, "This branch has no pull request."));
    };

    let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    Process::new([opener, pull_request.url.as_str()])
        .timeout(std::time::Duration::from_secs(10))
        .run()
        .await
        .map_err(|error| laravel::abort_with(422, format!("The browser didn't open: {error}")))?;
    Ok(Json(Answer {
        pull_request: Some(pull_request),
    }))
}
