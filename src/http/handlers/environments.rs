use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::Sometimes;

use crate::models::Environment;

#[laravel::input(fills = Environment)]
#[validate(anyone)]
pub struct UpdateEnvironment {
    #[validate(required)]
    pub collapsed: Sometimes<bool>,
}

pub async fn update(mut environment: Environment, Valid(input): Valid<UpdateEnvironment>) -> laravel::Result<Redirect> {
    update!(environment { ..input }).await?;
    Ok(Redirect::back())
}
