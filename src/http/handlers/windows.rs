use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Field, RuleError, Sometimes, ValidationRule};

use crate::config::commands;
use crate::models::{Project, Window};
use crate::services::terminals::Terminals;

#[laravel::input]
#[validate(anyone)]
pub struct StoreWindow {
    /// The id of the Command the Window runs; the login shell without one.
    #[validate(KnownCommand)]
    pub command: Option<String>,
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
#[validate(anyone)]
pub struct UpdateWindow {
    /// Focusing is the only change for now; sending to another workspace comes with workspaces.
    #[validate(accepted)]
    pub focused: Sometimes<bool>,
}

/// Opens a Window running the Command (the login shell by default) on the Project's active
/// workspace, after its last Window, and focuses it.
pub async fn store(project: Project, Valid(input): Valid<StoreWindow>) -> laravel::Result<Redirect> {
    let last_position: Option<i64> = Window::query()
        .filter(Window::project_id.eq(project.id))
        .max(Window::position)
        .await?;

    create!(Window {
        project: &project,
        workspace: project.workspace,
        position: last_position.map_or(0, |position| position + 1),
        command: input.command.unwrap_or_else(|| commands::SHELL.id.to_owned()),
        focused_at: laravel::now(),
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn update(mut window: Window, Valid(input): Valid<UpdateWindow>) -> laravel::Result<Redirect> {
    if matches!(input.focused, Sometimes::Present(true)) {
        update!(window {
            focused_at: laravel::now()
        })
        .await?;
    }

    Ok(Redirect::back())
}

/// Closes the Window and ends its Terminal. When it was focused, focus falls to the nearest Window
/// before it on its workspace, else the first.
pub async fn destroy(window: Window, terminals: Inject<Terminals>) -> laravel::Result<Redirect> {
    terminals.kill(&window.terminal_key()).await?;

    let windows = Window::on_workspace(window.project_id, window.workspace).await?;
    let was_focused = Window::focused(&windows).is_some_and(|focused| focused.id == window.id);
    let index = windows.iter().position(|other| other.id == window.id);
    window.delete().await?;

    if was_focused && let Some(index) = index {
        let fallback = if index > 0 {
            windows.get(index - 1)
        } else {
            windows.get(1)
        };
        if let Some(mut fallback) = fallback.cloned() {
            update!(fallback {
                focused_at: laravel::now()
            })
            .await?;
        }
    }

    Ok(Redirect::back())
}
