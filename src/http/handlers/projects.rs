use std::path::Path;

use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{Field, Rule, RuleError, Rules, Sometimes, ValidatesRequest, ValidationRule, invalid};

use crate::models::project::{BACKDROPS, COLORS, PERCENT_MAX, WORKSPACES};
use crate::models::{Choice, Environment, Project, Window};
use crate::services::folders;
use crate::services::logos;
use crate::services::terminals::{self, Terminals};

#[laravel::input]
#[validate(anyone)]
pub struct StoreProject {
    #[validate(required, exists(Environment::id))]
    pub environment: u64,
    #[validate(required, max_length(4096))]
    pub path: String,
}

#[laravel::input(fills = Project)]
pub struct UpdateProject {
    /// Only the label: the Project's folder stays where it is.
    #[validate(required, max_length(255))]
    pub name: Sometimes<String>,
    /// The workspace the Canvas shows: switching is a visit. Below `WORKSPACES`, added in `rules`.
    #[validate(min_value(0))]
    pub workspace: Sometimes<i64>,
    /// Its colour: its avatar's, and the primary colour while it is open.
    #[validate(regex(r"\A#[0-9A-Fa-f]{6}\z").message("The :attribute must be a colour like #7aa2f7."))]
    pub color: Sometimes<String>,
    #[validate(KnownBackdrop)]
    pub background: Sometimes<String>,
    /// Steps of 5 in the page; the server takes any whole percentage up to `PERCENT_MAX`, added in `rules`.
    #[validate(min_value(0))]
    pub dim: Sometimes<i64>,
    /// How much of the Backdrop shows through the Windows, 0 to `PERCENT_MAX`.
    #[validate(min_value(0))]
    pub transparency: Sometimes<i64>,
    pub frosted: Sometimes<bool>,
    /// Sent as `transparentBars` by the page.
    #[serde(rename = "transparentBars")]
    pub transparent_bars: Sometimes<bool>,
    /// A logo file in the Project's folder, or null for the Auto icon. Checked in `update`.
    pub logo: Sometimes<Option<String>>,
    /// A Worktree's own name, shown with ◆; null goes back to following its branch.
    #[validate(max_length(255))]
    pub title: Sometimes<Option<String>>,
}

impl ValidatesRequest for UpdateProject {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    // `#[validate]` takes only literals, so the limits the page is also given are added here.
    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules
            .field("workspace", [Rule::max_value(WORKSPACES - 1)])
            .field("dim", [Rule::max_value(PERCENT_MAX)])
            .field("transparency", [Rule::max_value(PERCENT_MAX)]))
    }
}

/// One of the Backdrop presets, so a Project never stores a background the page can't draw.
pub struct KnownBackdrop;

impl ValidationRule for KnownBackdrop {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(id) if Choice::offers(&BACKDROPS, id) => Ok(()),
            _ => Err(field.reject("The :attribute must be one of the Backdrops.")),
        }
    }
}

/// Adds the folder as a Project on its Environment and opens it; a folder that already is one is opened.
pub async fn store(Valid(input): Valid<StoreProject>) -> laravel::Result<Redirect> {
    let environment = Environment::find_or_fail(input.environment).await?;
    let path = match folders::resolve(&environment, Some(&input.path)).await {
        Ok(path) => path.to_string_lossy().into_owned(),
        Err(error) => invalid!(path => error.to_string()),
    };

    let existing = Project::query()
        .filter(Project::environment_id.eq(environment.id) & Project::path.eq(&path))
        .first()
        .await?;
    if let Some(mut project) = existing {
        update!(project {
            opened_at: laravel::now()
        })
        .await?;
        return Ok(Redirect::back());
    }

    let last_position: Option<i64> = Project::query()
        .filter(Project::environment_id.eq(environment.id))
        .max(Project::position)
        .await?;
    let name = Path::new(&path)
        .file_name()
        .map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned());
    // Colours go round in turn, so Projects added one after another differ.
    let color = COLORS[Project::query().count().await? as usize % COLORS.len()];

    create!(Project {
        environment: &environment,
        name,
        path,
        position: last_position.map_or(0, |position| position + 1),
        opened_at: laravel::now(),
        color,
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn update(mut project: Project, Valid(input): Valid<UpdateProject>) -> laravel::Result<Redirect> {
    if let Sometimes::Present(Some(file)) = &input.logo
        && !logos::is_logo(Path::new(&project.path), file)
    {
        invalid!(logo => "The logo must be a logo file in this Project's folder.");
    }
    update!(project { ..input }).await?;
    Ok(Redirect::back())
}

/// Removes the Project from the sidebar and ends its Windows' Terminals; its folder stays. Removing the open
/// Project leaves none open, rather than falling back to the one opened before it.
pub async fn destroy(project: Project, terminals: Inject<Terminals>) -> laravel::Result<Redirect> {
    // Its Worktrees' rows go with it, so their Terminals end too; their folders stay.
    let worktrees = Project::query().filter(Project::parent_id.eq(project.id)).get().await?;
    let mut project_ids: Vec<u64> = worktrees.iter().map(|worktree| worktree.id).collect();
    project_ids.push(project.id);
    let windows = Window::query()
        .filter(Window::project_id.is_in(project_ids.clone()))
        .get()
        .await?;
    terminals::end_terminals_of(&terminals, &windows).await?;

    let open_project = Project::query().scope(Project::opened_last).first().await?;
    if open_project.is_some_and(|open| project_ids.contains(&open.id)) {
        update!(Project::query() { opened_at: None::<Timestamp> }).await?;
    }
    // Its Windows go with it: their foreign key cascades.
    project.delete().await?;

    Ok(Redirect::back())
}
