use std::path::Path;

use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{Sometimes, invalid};

use crate::models::project::COLORS;
use crate::models::{Environment, Project, Window};
use crate::services::folders;
use crate::services::terminals::Terminals;

#[laravel::input]
#[validate(anyone)]
pub struct StoreProject {
    #[validate(required, exists(Environment::id))]
    pub environment: u64,
    #[validate(required, max_length(4096))]
    pub path: String,
}

#[laravel::input(fills = Project)]
#[validate(anyone)]
pub struct UpdateProject {
    /// Only the label: the Project's folder stays where it is.
    #[validate(required, max_length(255))]
    pub name: Sometimes<String>,
    /// The workspace the Canvas shows: switching is a visit.
    #[validate(min_value(0), max_value(3))]
    pub workspace: Sometimes<i64>,
}

/// Adds the folder as a Project on its Environment and opens it; a folder that already is one is opened.
pub async fn store(Valid(input): Valid<StoreProject>) -> laravel::Result<Redirect> {
    let environment = Environment::find_or_fail(input.environment).await?;
    let path = match folders::resolve(&environment, Some(&input.path)).await {
        Ok(path) => path.to_string_lossy().into_owned(),
        Err(error) => invalid!(path => error.to_string()),
    };

    let existing = Project::query()
        .filter(Project::environment_id.eq(environment.id) & Project::path.eq(&path))
        .first()
        .await?;
    if let Some(mut project) = existing {
        update!(project {
            opened_at: laravel::now()
        })
        .await?;
        return Ok(Redirect::back());
    }

    let last_position: Option<i64> = Project::query()
        .filter(Project::environment_id.eq(environment.id))
        .max(Project::position)
        .await?;
    let name = Path::new(&path)
        .file_name()
        .map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned());
    // Colours go round in turn, so Projects added one after another differ.
    let color = COLORS[Project::query().count().await? as usize % COLORS.len()];

    create!(Project {
        environment: &environment,
        name,
        path,
        position: last_position.map_or(0, |position| position + 1),
        opened_at: laravel::now(),
        color,
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn update(mut project: Project, Valid(input): Valid<UpdateProject>) -> laravel::Result<Redirect> {
    update!(project { ..input }).await?;
    Ok(Redirect::back())
}

/// Removes the Project from the sidebar and ends its Windows' Terminals; its folder stays. Removing the open
/// Project leaves none open, rather than falling back to the one opened before it.
pub async fn destroy(project: Project, terminals: Inject<Terminals>) -> laravel::Result<Redirect> {
    let windows = Window::query().filter(Window::project_id.eq(project.id)).get().await?;
    for window in &windows {
        terminals.kill(&window.terminal_key()).await?;
    }

    let open_project = Project::query().scope(Project::opened_last).first().await?;
    if open_project.is_some_and(|open| open.id == project.id) {
        update!(Project::query() { opened_at: None::<Timestamp> }).await?;
    }
    // Its Windows go with it: their foreign key cascades.
    project.delete().await?;

    Ok(Redirect::back())
}
