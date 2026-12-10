use app::models::{Environment, Project};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn project(name: &str) -> laravel::Result<Project> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");
    create!(Project {
        environment: &local,
        name,
        path: format!("/code/{name}"),
        opened_at: laravel::now(),
    })
    .await
}

async fn change(app: &Application, project: &Project, changes: serde_json::Value) {
    app.patch(format!("/projects/{}", project.id))
        .from("/")
        .json(changes)
        .await
        .assert_redirect_back_without_errors();
}

#[laravel::test]
async fn a_new_project_has_the_plain_canvas_and_no_dim(_app: Application) -> laravel::Result<()> {
    let project = project("plain").await?;

    let saved = Project::find_or_fail(project.id).await?;

    assert_eq!(saved.background, "none");
    assert_eq!(saved.dim, 0);
    Ok(())
}

#[laravel::test]
async fn a_chosen_backdrop_and_dim_are_saved_with_the_project(app: Application) -> laravel::Result<()> {
    let project = project("aurora").await?;

    change(&app, &project, json!({ "background": "aurora", "dim": 30 })).await;

    let saved = Project::find_or_fail(project.id).await?;
    assert_eq!(saved.background, "aurora");
    assert_eq!(saved.dim, 30);
    Ok(())
}

#[laravel::test]
async fn a_changed_colour_is_saved_with_the_project(app: Application) -> laravel::Result<()> {
    let project = project("red").await?;

    change(&app, &project, json!({ "color": "#f7768e" })).await;

    let saved = Project::find_or_fail(project.id).await?;
    assert_eq!(saved.color, "#f7768e");
    Ok(())
}

#[laravel::test]
async fn a_backdrop_that_is_not_a_preset_is_refused(app: Application) -> laravel::Result<()> {
    let project = project("unknown").await?;

    app.patch(format!("/projects/{}", project.id))
        .from("/")
        .json(json!({ "background": "wallpaper.png" }))
        .await
        .assert_invalid(&["background"]);

    let saved = Project::find_or_fail(project.id).await?;
    assert_eq!(saved.background, "none");
    Ok(())
}

#[laravel::test]
async fn a_dim_above_85_percent_is_refused(app: Application) -> laravel::Result<()> {
    let project = project("too-dim").await?;

    app.patch(format!("/projects/{}", project.id))
        .from("/")
        .json(json!({ "dim": 90 }))
        .await
        .assert_invalid(&["dim"]);

    let saved = Project::find_or_fail(project.id).await?;
    assert_eq!(saved.dim, 0);
    Ok(())
}

#[laravel::test]
async fn a_colour_that_is_not_a_hex_colour_is_refused(app: Application) -> laravel::Result<()> {
    let project = project("not-a-colour").await?;

    app.patch(format!("/projects/{}", project.id))
        .from("/")
        .json(json!({ "color": "rebeccapurple" }))
        .await
        .assert_invalid(&["color"]);

    let saved = Project::find_or_fail(project.id).await?;
    assert_ne!(saved.color, "rebeccapurple");
    Ok(())
}

#[laravel::test]
async fn a_new_project_is_opaque_and_not_frosted(_app: Application) -> laravel::Result<()> {
    let project = project("opaque").await?;

    let saved = Project::find_or_fail(project.id).await?;

    assert_eq!(saved.transparency, 0);
    assert!(!saved.frosted);
    assert!(!saved.transparent_bars);
    Ok(())
}

#[laravel::test]
async fn a_transparency_with_blur_and_bars_is_saved(app: Application) -> laravel::Result<()> {
    let project = project("glass").await?;

    change(
        &app,
        &project,
        json!({ "transparency": 40, "frosted": true, "transparentBars": true }),
    )
    .await;

    let saved = Project::find_or_fail(project.id).await?;
    assert_eq!(saved.transparency, 40);
    assert!(saved.frosted);
    assert!(saved.transparent_bars);
    Ok(())
}

#[laravel::test]
async fn a_transparency_above_85_percent_is_refused(app: Application) -> laravel::Result<()> {
    let project = project("too-clear").await?;

    app.patch(format!("/projects/{}", project.id))
        .from("/")
        .json(json!({ "transparency": 90 }))
        .await
        .assert_invalid(&["transparency"]);

    assert_eq!(Project::find_or_fail(project.id).await?.transparency, 0);
    Ok(())
}

#[laravel::test]
async fn every_page_is_given_the_appearance_options_and_their_limits(app: Application) -> laravel::Result<()> {
    app.get("/")
        .await
        .assert_inertia()
        .has_count("appearance.projectColors", 8)
        .equals("appearance.projectColors.0", "#7aa2f7")
        .has_count("appearance.backdrops", 5)
        .equals("appearance.backdrops.1.id", "aurora")
        .equals("appearance.backdrops.1.name", "Aurora")
        .equals("appearance.themes.1.id", "light")
        .equals("appearance.themes.1.name", "Light")
        .equals("appearance.gapMax", 64)
        .equals("appearance.percentMax", 85);
    Ok(())
}

#[laravel::test]
async fn dim_and_transparency_go_up_to_the_limit_the_page_is_given(app: Application) -> laravel::Result<()> {
    let project = project("at-the-limit").await?;

    change(&app, &project, json!({ "dim": 85, "transparency": 85 })).await;
    app.patch(format!("/projects/{}", project.id))
        .from("/")
        .json(json!({ "dim": 86, "transparency": 86 }))
        .await
        .assert_invalid(&["dim", "transparency"]);

    let saved = Project::find_or_fail(project.id).await?;
    assert_eq!((saved.dim, saved.transparency), (85, 85));
    Ok(())
}

#[laravel::test]
async fn there_is_no_fifth_workspace_to_show(app: Application) -> laravel::Result<()> {
    let project = project("four-workspaces").await?;

    change(&app, &project, json!({ "workspace": 3 })).await;
    app.patch(format!("/projects/{}", project.id))
        .from("/")
        .json(json!({ "workspace": 4 }))
        .await
        .assert_invalid(&["workspace"]);

    assert_eq!(Project::find_or_fail(project.id).await?.workspace, 3);
    Ok(())
}
