//! Opening and closing Windows, as the Canvas does for the user and the Agent Tools do for agents.

use laravel::model::{create, update};

use crate::models::{Project, Window, WindowKind, WindowOpener};
use crate::services::page_events::{PageEvent, PageEvents};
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

    let mut window = create!(Window {
        project: project,
        workspace: project.workspace,
        position: last_position.map_or(0, |position| position + 1),
        command,
        kind,
        opened_by,
    })
    .await?;
    if opened_by == WindowOpener::User {
        window.focus().await?;
    }
    Ok(window)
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

/// Puts the Window in front of the user: opens its Project, shows its workspace and focuses it, then
/// tells open pages to show it. A Window closed since is nothing to show.
pub async fn show(window_id: u64) -> laravel::Result<()> {
    let Some(mut window) = Window::find(window_id).await? else {
        return Ok(());
    };
    let mut project = Project::find_or_fail(window.project_id).await?;

    update!(project {
        opened_at: laravel::now(),
        workspace: window.workspace,
    })
    .await?;
    update!(window {
        focused_at: laravel::now()
    })
    .await?;

    laravel::resolve::<PageEvents>().await?.tell(PageEvent::WindowShown {
        project_id: project.id,
        window_id,
    });

    Ok(())
}
