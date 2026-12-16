use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{Field, Rule, RuleError, Rules, Sometimes, ValidatesRequest, ValidationRule};

use crate::actions;
use crate::config::commands;
use crate::models::project::WORKSPACES;
use crate::models::{Project, Window, WindowKind, WindowOpener};
use crate::services::terminals::Terminals;

#[laravel::input]
#[validate(anyone)]
pub struct StoreWindow {
    /// The id of the Command the Window runs; the login shell without one.
    #[validate(KnownCommand)]
    pub command: Option<String>,
    /// `git` for the Project's Git Window, `editor` for an Editor Window; a terminal without one. Only kinds
    /// the Canvas can draw are taken.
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
    /// Takes the Window off the Canvas (Minimise); focusing it brings it back.
    #[validate(accepted)]
    pub minimized: Sometimes<bool>,
    /// Maximises the Window, or with false tiles it again.
    pub maximized: Sometimes<bool>,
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

    let command =
        (kind == WindowKind::Terminal).then(|| input.command.unwrap_or_else(|| commands::SHELL.id.to_owned()));
    actions::windows::open(&project, kind, command, WindowOpener::User).await?;

    Ok(Redirect::back())
}

/// Focuses the Window (bringing it back if Minimised), sends it to another workspace, Minimises it,
/// or Maximises it. Sent or Minimised, focus on the workspace it left falls back as when it closes;
/// sent, it is that workspace's focused Window. Sending it where it is does nothing.
pub async fn update(mut window: Window, Valid(input): Valid<UpdateWindow>) -> laravel::Result<Redirect> {
    if let Sometimes::Present(workspace) = input.workspace
        && workspace != window.workspace
    {
        let left_behind = Window::on_workspace(window.project_id, window.workspace).await?;
        update!(window {
            workspace,
            is_maximized: false
        })
        .await?;
        window.focus().await?;
        Window::refocus_after_leaving(&left_behind, window.id).await?;
    } else if matches!(input.minimized, Sometimes::Present(true)) {
        let windows = Window::on_workspace(window.project_id, window.workspace).await?;
        update!(window {
            minimized_at: laravel::now(),
            is_maximized: false
        })
        .await?;
        Window::refocus_after_leaving(&windows, window.id).await?;
    } else if let Sometimes::Present(is_maximized) = input.maximized {
        update!(window { is_maximized }).await?;
        window.focus().await?;
    } else if matches!(input.focused, Sometimes::Present(true)) {
        window.focus().await?;
    }

    Ok(Redirect::back())
}

/// Closes the Window and ends its Terminal, if it has one. When it was focused, focus falls to the nearest Window
/// before it on its workspace, else the first.
pub async fn destroy(window: Window, terminals: Inject<Terminals>) -> laravel::Result<Redirect> {
    actions::windows::close(window, &terminals).await?;

    Ok(Redirect::back())
}
