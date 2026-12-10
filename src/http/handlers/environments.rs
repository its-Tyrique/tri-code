use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::Sometimes;

use crate::models::{Environment, Project, Window};
use crate::services::execution;
use crate::services::terminals::Terminals;

#[laravel::input]
#[validate(anyone)]
pub struct StoreEnvironment {
    /// An alias from ~/.ssh/config or user@host; a leading '-' would read as an ssh option.
    #[validate(
        bail,
        required,
        max_length(255),
        regex(r"\A[A-Za-z0-9_\[][A-Za-z0-9_.@%:+\[\]-]*\z")
            .message("Enter an ssh alias or user@host, without spaces or options."),
        unique(Environment::destination).message("That destination is already an Environment.")
    )]
    pub destination: String,
    #[validate(max_length(255))]
    pub name: Option<String>,
}

#[laravel::input(fills = Environment)]
#[validate(anyone)]
pub struct UpdateEnvironment {
    #[validate(required)]
    pub collapsed: Sometimes<bool>,
    /// Only the label: the destination stays as it was added.
    #[validate(required, max_length(255))]
    pub name: Sometimes<String>,
}

/// Saves the Environment even when its connection test fails, so a host that is down now can be added.
pub async fn store(Valid(input): Valid<StoreEnvironment>) -> laravel::Result<Redirect> {
    let last_position = Environment::query().max(Environment::position).await?.unwrap_or(0);
    let name = input.name.unwrap_or_else(|| input.destination.clone());

    let mut environment = create!(Environment {
        name,
        destination: input.destination,
        position: last_position + 1,
    })
    .await?;
    execution::check_connection(&mut environment).await?;

    Ok(Redirect::back())
}

pub async fn update(mut environment: Environment, Valid(input): Valid<UpdateEnvironment>) -> laravel::Result<Redirect> {
    update!(environment { ..input }).await?;
    Ok(Redirect::back())
}

/// Removes an ssh Environment with its Projects, ending their Windows' Terminals; their folders stay. Local
/// is where Projects can always be added, so it can't be removed.
pub async fn destroy(environment: Environment, terminals: Inject<Terminals>) -> laravel::Result<Redirect> {
    laravel::abort_if(environment.destination.is_none(), 403)?;

    let projects = Project::query()
        .filter(Project::environment_id.eq(environment.id))
        .get()
        .await?;
    let windows = Window::query()
        .filter(Window::project_id.is_in(projects.iter().map(|project| project.id)))
        .get()
        .await?;
    for key in windows.iter().filter_map(Window::terminal_key) {
        terminals.kill(&key).await?;
    }

    let open_project = Project::query().scope(Project::opened_last).first().await?;
    if open_project.is_some_and(|open| open.environment_id == environment.id) {
        update!(Project::query() { opened_at: None::<Timestamp> }).await?;
    }
    // Its Projects go with it: their foreign key cascades.
    environment.delete().await?;

    Ok(Redirect::back())
}
