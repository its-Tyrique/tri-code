use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::Sometimes;

use crate::models::Environment;
use crate::services::commands;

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
    commands::check_connection(&mut environment).await?;

    Ok(Redirect::back())
}

pub async fn update(mut environment: Environment, Valid(input): Valid<UpdateEnvironment>) -> laravel::Result<Redirect> {
    update!(environment { ..input }).await?;
    Ok(Redirect::back())
}
