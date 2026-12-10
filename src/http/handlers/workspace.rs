use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::project::WORKSPACES;
use crate::models::{Environment, Project, Settings, Window};

pub async fn show() -> laravel::Result<Page> {
    let environments = Environment::query()
        .with(Environment::projects.query(|projects| projects.order_by(Project::position).order_by(Project::id)))
        .order_by(Environment::position)
        .order_by(Environment::id)
        .get()
        .await?;
    let open_project = Project::query().scope(Project::opened_last).first().await?;
    // The open Project's Windows on its active workspace, in tiling order.
    let windows = match &open_project {
        Some(project) => Window::on_workspace(project.id, project.workspace).await?,
        None => Vec::new(),
    };
    let focused_window_id = Window::focused(&windows).map(|window| window.id);
    let settings = Settings::current().await?;
    // How many Windows each of the open Project's workspaces has, for its workspace buttons.
    let mut workspace_counts = Vec::new();
    for workspace in 0..WORKSPACES {
        let count = match &open_project {
            Some(project) => {
                Window::query()
                    .filter(Window::project_id.eq(project.id) & Window::workspace.eq(workspace))
                    .count()
                    .await?
            }
            None => 0,
        };
        workspace_counts.push(count);
    }

    Ok(inertia::render(
        "Workspace",
        props! {
            environments,
            openProjectId => open_project.map(|project| project.id),
            windows,
            focusedWindowId => focused_window_id,
            workspaceCounts => workspace_counts,
            settings,
            version => env!("CARGO_PKG_VERSION"),
        },
    ))
}
