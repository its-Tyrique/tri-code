//! Opening and closing Windows, as the Canvas does for the user and the Agent Tools do for agents.

use laravel::model::create;

use crate::models::{Project, Window, WindowKind, WindowOpener};
use crate::services::terminals::{self, Terminals};

/// Opens a Window on the Project's active workspace, after its last Window. The user's Window takes
/// focus; an agent's doesn't, so it never pulls the user away from what they are typing.
pub async fn open(
    project: &Project,
    kind: WindowKind,
    command: Option<String>,
    opened_by: WindowOpener,
) -> laravel::Result<Window> {
    let last_position: Option<i64> = Window::query()
        .filter(Window::project_id.eq(project.id))
        .max(Window::position)
        .await?;

    create!(Window {
        project: project,
        workspace: project.workspace,
        position: last_position.map_or(0, |position| position + 1),
        command,
        kind,
        opened_by,
        focused_at: (opened_by == WindowOpener::User).then(laravel::now),
    })
    .await
}

/// Closes the Window and ends its Terminal, if it has one. When it was focused, focus falls to the
/// nearest Window before it on its workspace, else the first.
pub async fn close(window: Window, terminals: &Terminals) -> laravel::Result<()> {
    terminals::end_terminals_of(terminals, std::slice::from_ref(&window)).await?;

    let windows = Window::on_workspace(window.project_id, window.workspace).await?;
    let window_id = window.id;
    window.delete().await?;
    Window::refocus_after_leaving(&windows, window_id).await?;

    Ok(())
}
