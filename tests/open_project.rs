use std::path::{Path, PathBuf};

use app::models::{Environment, Project};
use laravel::model::create;
use laravel::testing::prelude::*;

/// A folder tree under the system temp folder, removed when dropped.
struct Folders(PathBuf);

impl Folders {
    fn new(name: &str, children: &[&str]) -> Self {
        let root = std::env::temp_dir().join(format!("tri-code-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for child in children {
            std::fs::create_dir_all(root.join(child)).unwrap();
        }
        std::fs::write(root.join("notes.txt"), "not a folder").unwrap();
        // The temp folder is behind a symlink on macOS, and the listing answers with resolved paths...
        Self(std::fs::canonicalize(root).unwrap())
    }

    fn path(&self, child: &str) -> String {
        self.0.join(child).to_string_lossy().into_owned()
    }

    fn root(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn local() -> laravel::Result<Environment> {
    Ok(Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration"))
}

fn folders_url(environment: &Environment, query: &str) -> String {
    format!("/environments/{}/folders?{query}", environment.id)
}

#[laravel::test]
async fn the_folder_picker_lists_a_folders_children_sorted_by_name(app: Application) -> laravel::Result<()> {
    let folders = Folders::new("listing", &["zeta", "Alpha", "beta/inner", "tracked/.git"]);
    let local = local().await?;

    app.get(folders_url(&local, &format!("path={}", folders.root())))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json(json!({
            "path": folders.root(),
            "parent": Path::new(&folders.root()).parent().unwrap().to_string_lossy(),
            "folders": [
                { "name": "Alpha", "path": folders.path("Alpha"), "repository": false },
                { "name": "beta", "path": folders.path("beta"), "repository": false },
                { "name": "tracked", "path": folders.path("tracked"), "repository": true },
                { "name": "zeta", "path": folders.path("zeta"), "repository": false },
            ],
        }))
        .assert_json_count_at("folders", 4);

    Ok(())
}

#[laravel::test]
async fn hidden_folders_are_listed_only_when_asked_for(app: Application) -> laravel::Result<()> {
    let folders = Folders::new("hidden", &[".git", "src"]);
    let local = local().await?;

    app.get(folders_url(&local, &format!("path={}&hidden=true", folders.root())))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_count_at("folders", 2)
        .assert_json_path("folders.0.name", ".git");

    Ok(())
}

#[laravel::test]
async fn the_folder_picker_resolves_dot_dot_and_stops_at_the_root(app: Application) -> laravel::Result<()> {
    let folders = Folders::new("parent", &["child"]);
    let local = local().await?;

    app.get(folders_url(&local, &format!("path={}/..", folders.path("child"))))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("path", folders.root());

    app.get(folders_url(&local, "path=/"))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("path", "/")
        .assert_json_path("parent", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_folder_picker_starts_in_the_home_folder(app: Application) -> laravel::Result<()> {
    let local = local().await?;
    let home = std::fs::canonicalize(std::env::home_dir().unwrap()).unwrap();

    app.get(folders_url(&local, ""))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("path", home.to_string_lossy());

    Ok(())
}

#[laravel::test]
async fn a_missing_path_or_a_file_is_a_validation_error(app: Application) -> laravel::Result<()> {
    let folders = Folders::new("missing", &[]);
    let local = local().await?;

    app.get(folders_url(&local, &format!("path={}", folders.path("nowhere"))))
        .header("accept", "application/json")
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("path", "There is no folder at")]);

    app.get(folders_url(&local, &format!("path={}", folders.path("notes.txt"))))
        .header("accept", "application/json")
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("path", "is not a folder")]);

    Ok(())
}

#[laravel::test]
async fn opening_a_folder_adds_a_project_named_after_it_last_in_its_environment(
    app: Application,
) -> laravel::Result<()> {
    let folders = Folders::new("store", &["tri-code"]);
    let local = local().await?;
    create!(Project {
        environment: &local,
        name: "notes",
        path: "/code/notes",
        position: 4
    })
    .await?;

    app.post("/projects")
        .from("/")
        .form([
            ("environment", local.id.to_string()),
            ("path", folders.path("tri-code")),
        ])
        .await
        .assert_redirect_back();

    app.assert_database_has(
        "projects",
        json!({
            "environment_id": local.id,
            "name": "tri-code",
            "path": folders.path("tri-code"),
            "position": 5,
            "color": "#f7768e",
        }),
    )
    .await;

    let added = Project::first_where(Project::path.eq(folders.path("tri-code")))
        .await?
        .unwrap();
    app.get("/").await.assert_inertia().equals("openProjectId", added.id);

    Ok(())
}

#[laravel::test]
async fn opening_a_folder_that_is_already_a_project_adds_nothing_and_selects_it(
    app: Application,
) -> laravel::Result<()> {
    let folders = Folders::new("twice", &["tri-code"]);
    let local = local().await?;

    for path in [
        folders.path("tri-code"),
        format!("{}/../tri-code", folders.path("tri-code")),
    ] {
        app.post("/projects")
            .from("/")
            .form([("environment", local.id.to_string()), ("path", path)])
            .await
            .assert_redirect_back();
    }

    app.assert_database_count("projects", 1).await;

    // Opening it again while another Project is open selects it.
    let other = create!(Project {
        environment: &local,
        name: "other",
        path: "/code/other"
    })
    .await?;
    app.put("/open-project")
        .from("/")
        .form([("project", other.id.to_string())])
        .await
        .assert_redirect_back();
    app.post("/projects")
        .from("/")
        .form([
            ("environment", local.id.to_string()),
            ("path", folders.path("tri-code")),
        ])
        .await
        .assert_redirect_back();
    let project = Project::first_where(Project::path.eq(folders.path("tri-code")))
        .await?
        .unwrap();
    app.get("/").await.assert_inertia().equals("openProjectId", project.id);

    Ok(())
}

#[laravel::test]
async fn opening_a_missing_folder_is_a_validation_error(app: Application) -> laravel::Result<()> {
    let folders = Folders::new("store-missing", &[]);
    let local = local().await?;

    app.post("/projects")
        .from("/")
        .form([("environment", local.id.to_string()), ("path", folders.path("nowhere"))])
        .await
        .assert_redirect_back()
        .assert_invalid(&["path"]);

    app.post("/projects")
        .from("/")
        .form([("environment", "0".to_owned()), ("path", folders.root())])
        .await
        .assert_invalid(&["environment"]);

    app.assert_database_count("projects", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_code_workspace_file_is_listed_apart_from_the_folders(app: Application) -> laravel::Result<()> {
    let folders = Folders::new("workspaces", &["api", "web"]);
    std::fs::write(std::path::Path::new(&folders.root()).join("shop.code-workspace"), "{}").unwrap();
    let local = local().await?;

    app.get(folders_url(&local, &format!("path={}", folders.root())))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_count_at("folders", 2)
        .assert_json_count_at("workspaces", 1)
        .assert_json_path("workspaces.0.name", "shop.code-workspace")
        .assert_json_path("workspaces.0.path", folders.path("shop.code-workspace"));

    Ok(())
}
