use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Field, Rule, RuleError, Rules, Sometimes, ValidatesRequest, ValidationRule};

use crate::config::commands;
use crate::models::project::WORKSPACES;
use crate::models::{Project, Window, WindowKind};
use crate::services::terminals::{self, Terminals};

#[laravel::input]
#[validate(anyone)]
pub struct StoreWindow {
    /// The id of the Command the Window runs; the login shell without one.
    #[validate(KnownCommand)]
    pub command: Option<String>,
    /// `git` for the Project's Git Window; a terminal without one. Only kinds the Canvas can draw are taken.
    pub kind: Option<WindowKind>,
}

/// One of the Commands in config, so a Window never stores a command line the menu didn't offer.
pub struct KnownCommand;

impl ValidationRule for KnownCommand {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(id) if commands::find(id).is_some() => Ok(()),
            _ => Err(field.reject("The :attribute must be one of the Commands.")),
        }
    }
}

#[laravel::input]
pub struct UpdateWindow {
    #[validate(accepted)]
    pub focused: Sometimes<bool>,
    /// Sends the Window to another of its Project's workspaces: below `WORKSPACES`, added in `rules`.
    #[validate(min_value(0))]
    pub workspace: Sometimes<i64>,
}

impl ValidatesRequest for UpdateWindow {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    // `#[validate]` takes only literals, so the workspace count is added here.
    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules.field("workspace", [Rule::max_value(WORKSPACES - 1)]))
    }
}

/// Opens a Window running the Command (the login shell by default) on the Project's active
/// workspace, after its last Window, and focuses it. The Git Window is one per Project: asking for
/// another focuses the one there is.
pub async fn store(project: Project, Valid(input): Valid<StoreWindow>) -> laravel::Result<Redirect> {
    let kind = input.kind.unwrap_or_default();
    if kind == WindowKind::Git {
        let existing = Window::query()
            .filter(Window::project_id.eq(project.id) & Window::kind.eq(WindowKind::Git))
            .first()
            .await?;
        if let Some(mut window) = existing {
            update!(window {
                focused_at: laravel::now()
            })
            .await?;
            return Ok(Redirect::back());
        }
    }

    let last_position: Option<i64> = Window::query()
        .filter(Window::project_id.eq(project.id))
        .max(Window::position)
        .await?;

    create!(Window {
        project: &project,
        workspace: project.workspace,
        position: last_position.map_or(0, |position| position + 1),
        command: (kind == WindowKind::Terminal).then(|| input.command.unwrap_or_else(|| commands::SHELL.id.to_owned())),
        kind,
        focused_at: laravel::now(),
    })
    .await?;

    Ok(Redirect::back())
}

/// Focuses the Window, or sends it to another workspace: it becomes that workspace's focused Window,
/// and focus on the one it left falls back as when it closes. Sending it where it is does nothing.
pub async fn update(mut window: Window, Valid(input): Valid<UpdateWindow>) -> laravel::Result<Redirect> {
    if let Sometimes::Present(workspace) = input.workspace
        && workspace != window.workspace
    {
        let left_behind = Window::on_workspace(window.project_id, window.workspace).await?;
        update!(window {
            workspace,
            focused_at: laravel::now()
        })
        .await?;
        Window::refocus_after_leaving(&left_behind, window.id).await?;
    } else if matches!(input.focused, Sometimes::Present(true)) {
        update!(window {
            focused_at: laravel::now()
        })
        .await?;
    }

    Ok(Redirect::back())
}

/// Closes the Window and ends its Terminal, if it has one. When it was focused, focus falls to the nearest Window
/// before it on its workspace, else the first.
pub async fn destroy(window: Window, terminals: Inject<Terminals>) -> laravel::Result<Redirect> {
    terminals::end_terminals_of(&terminals, std::slice::from_ref(&window)).await?;

    let windows = Window::on_workspace(window.project_id, window.workspace).await?;
    let window_id = window.id;
    window.delete().await?;
    Window::refocus_after_leaving(&windows, window_id).await?;

    Ok(Redirect::back())
}
