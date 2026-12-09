use std::path::Path;

use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Environment, Project};
use crate::services::folders;

#[laravel::input]
#[validate(anyone)]
pub struct StoreProject {
    #[validate(required, exists(Environment::id))]
    pub environment: u64,
    #[validate(required, max_length(4096))]
    pub path: String,
}

/// Adds the folder as a Project on its Environment; a folder that already is one is left as it is.
pub async fn store(Valid(input): Valid<StoreProject>) -> laravel::Result<Redirect> {
    let environment = Environment::find_or_fail(input.environment).await?;
    let path = match folders::resolve(&environment, Some(&input.path)).await {
        Ok(path) => path.to_string_lossy().into_owned(),
        Err(error) => invalid!(path => error.to_string()),
    };

    let is_project = Project::query()
        .filter(Project::environment_id.eq(environment.id) & Project::path.eq(&path))
        .exists()
        .await?;
    if is_project {
        return Ok(Redirect::back());
    }

    let last_position: Option<i64> = Project::query()
        .filter(Project::environment_id.eq(environment.id))
        .max(Project::position)
        .await?;
    let name = Path::new(&path)
        .file_name()
        .map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned());

    create!(Project {
        environment: &environment,
        name,
        path,
        position: last_position.map_or(0, |position| position + 1),
    })
    .await?;

    Ok(Redirect::back())
}
