use std::path::{Path, PathBuf};

use app::models::{Environment, Project};
use laravel::model::create;
use laravel::testing::prelude::*;

/// A project folder with the given files in it, in a folder no other test shares.
fn folder(name: &str, files: &[&str]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("tri-logos-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for file in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "logo").unwrap();
    }
    std::fs::canonicalize(&root).unwrap_or(root)
}

async fn project_at(path: &Path) -> laravel::Result<Project> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");
    create!(Project {
        environment: &local,
        name: "logos",
        path: path.to_string_lossy().into_owned(),
        opened_at: laravel::now(),
    })
    .await
}

#[laravel::test]
async fn the_auto_icon_is_the_first_curated_logo_the_folder_has(app: Application) -> laravel::Result<()> {
    let root = folder("auto", &["logo.png", "public/logo.svg", "notes.txt"]);
    let project = project_at(&root).await?;

    app.get(format!("/projects/{}/logo", project.id))
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
    Ok(())
}

#[laravel::test]
async fn a_folder_with_no_logo_has_nothing_to_show(app: Application) -> laravel::Result<()> {
    let root = folder("none", &["notes.txt"]);
    let project = project_at(&root).await?;

    app.get(format!("/projects/{}/logo", project.id))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn the_picker_lists_the_logos_with_the_auto_one_marked(app: Application) -> laravel::Result<()> {
    let root = folder("listing", &["logo.png", "public/logo.svg", "notes.txt"]);
    let project = project_at(&root).await?;

    app.get(format!("/projects/{}/logos", project.id))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("auto", "logo.png")
        .assert_json_count_at("logos", 2);
    Ok(())
}

#[laravel::test]
async fn a_chosen_logo_is_served_and_clearing_it_returns_to_auto(app: Application) -> laravel::Result<()> {
    let root = folder("choice", &["logo.png", "public/logo.svg"]);
    let project = project_at(&root).await?;

    app.patch(format!("/projects/{}", project.id))
        .from("/")
        .json(json!({ "logo": "public/logo.svg" }))
        .await
        .assert_redirect_back_without_errors();
    app.get(format!("/projects/{}/logo", project.id))
        .await
        .assert_header("content-type", "image/svg+xml");

    app.patch(format!("/projects/{}", project.id))
        .from("/")
        .json(json!({ "logo": null }))
        .await
        .assert_redirect_back_without_errors();
    app.get(format!("/projects/{}/logo", project.id))
        .await
        .assert_header("content-type", "image/png");
    Ok(())
}

#[laravel::test]
async fn a_file_that_is_not_a_logo_or_is_outside_the_folder_is_refused(app: Application) -> laravel::Result<()> {
    let root = folder("refuse", &["notes.txt", "logo.png"]);
    let project = project_at(&root).await?;

    app.patch(format!("/projects/{}", project.id))
        .from("/")
        .json(json!({ "logo": "notes.txt" }))
        .await
        .assert_invalid(&["logo"]);
    app.patch(format!("/projects/{}", project.id))
        .from("/")
        .json(json!({ "logo": "../logo.png" }))
        .await
        .assert_invalid(&["logo"]);

    app.get(format!("/projects/{}/logo?file=notes.txt", project.id))
        .await
        .assert_not_found();
    Ok(())
}
