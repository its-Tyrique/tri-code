use laravel::prelude::*;

use super::git_status::repository;
use crate::models::Window;
use crate::services::git::{self, Remotes};

/// The remotes the branch can be pushed to, for the Push drawer.
pub async fn index(window: Window) -> laravel::Result<Json<Remotes>> {
    let (environment, folder) = repository(&window).await?;
    git::remotes(&environment, &folder)
        .await
        .map(Json)
        .map_err(|message| laravel::abort_with(422, message))
}
