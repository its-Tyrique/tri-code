use app::models::{Environment, Project};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn local() -> laravel::Result<Environment> {
    Ok(Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration"))
}

#[laravel::test]
async fn a_fresh_workspace_has_local_and_nothing_else(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Workspace")
        .has_count("environments", 1)
        .equals("environments.0.name", "Local")
        .equals("environments.0.destination", serde_json::Value::Null)
        .has_count("environments.0.projects", 0)
        .equals("openProjectId", serde_json::Value::Null);
}

#[laravel::test]
async fn environments_list_their_projects_in_order(app: Application) -> laravel::Result<()> {
    let local = local().await?;
    let home_lab = create!(Environment {
        name: "Home lab",
        destination: "pi@pi.lan",
        position: 1
    })
    .await?;
    create!(Project {
        environment: &local,
        name: "notes",
        path: "/code/notes",
        position: 1
    })
    .await?;
    create!(Project {
        environment: &local,
        name: "tri-code",
        path: "/code/tri-code",
        position: 0
    })
    .await?;

    app.get("/")
        .await
        .assert_inertia()
        .has_count("environments", 2)
        .equals("environments.0.projects.0.name", "tri-code")
        .equals("environments.0.projects.1.name", "notes")
        .equals("environments.1.name", "Home lab")
        .equals("environments.1.id", home_lab.id)
        .has_count("environments.1.projects", 0);

    Ok(())
}

#[laravel::test]
async fn a_section_stays_collapsed(app: Application) -> laravel::Result<()> {
    let local = local().await?;

    app.patch(format!("/environments/{}", local.id))
        .from("/")
        .form([("collapsed", "true")])
        .await
        .assert_redirect_back();

    app.get("/")
        .await
        .assert_inertia()
        .equals("environments.0.collapsed", true);

    app.patch(format!("/environments/{}", local.id))
        .from("/")
        .form([("collapsed", "false")])
        .await
        .assert_redirect_back();

    app.get("/")
        .await
        .assert_inertia()
        .equals("environments.0.collapsed", false);

    Ok(())
}

#[laravel::test]
async fn the_project_opened_last_is_the_open_project(app: Application) -> laravel::Result<()> {
    let local = local().await?;
    let notes = create!(Project {
        environment: &local,
        name: "notes",
        path: "/code/notes"
    })
    .await?;
    let tri_code = create!(Project {
        environment: &local,
        name: "tri-code",
        path: "/code/tri-code"
    })
    .await?;

    for project in [&notes, &tri_code] {
        app.put("/open-project")
            .from("/")
            .form([("project", project.id.to_string())])
            .await
            .assert_redirect_back();
        app.get("/").await.assert_inertia().equals("openProjectId", project.id);
    }

    Ok(())
}

#[laravel::test]
async fn only_a_project_can_be_opened(app: Application) {
    app.put("/open-project")
        .from("/")
        .form([("project", "999999")])
        .await
        .assert_redirect_back_with_errors(&["project"]);
}

#[laravel::test]
async fn the_workspace_page_carries_the_version_for_the_status_line(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Workspace")
        .equals("version", env!("CARGO_PKG_VERSION"));
}
