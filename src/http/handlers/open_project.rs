use laravel::model::update;
use laravel::prelude::*;

use crate::models::Project;

/// Which Project the Canvas shows: the one opened last.
#[laravel::input]
#[validate(anyone)]
pub struct OpenProject {
    #[validate(required, exists(Project::id))]
    pub project: u64,
}

pub async fn update(Valid(input): Valid<OpenProject>) -> laravel::Result<Redirect> {
    let mut project = Project::find_or_fail(input.project).await?;
    update!(project {
        opened_at: laravel::now()
    })
    .await?;

    Ok(Redirect::back())
}
