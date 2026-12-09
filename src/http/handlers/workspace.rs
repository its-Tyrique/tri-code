use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{Environment, Project};

pub async fn show() -> laravel::Result<Page> {
    let environments = Environment::query()
        .with(Environment::projects.query(|projects| projects.order_by(Project::position).order_by(Project::id)))
        .order_by(Environment::position)
        .order_by(Environment::id)
        .get()
        .await?;
    let open_project = Project::query()
        .filter(!Project::opened_at.is_null())
        .order_by(Project::opened_at.desc())
        .first()
        .await?;

    Ok(inertia::render(
        "Workspace",
        props! { environments, openProjectId => open_project.map(|project| project.id) },
    ))
}
