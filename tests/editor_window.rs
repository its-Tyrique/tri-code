//! The Editor Window: a Project's folders and files, on Local and through the stub ssh program.

// Only some of the stub's helpers are needed here.
#[allow(dead_code)]
mod support;

use std::path::PathBuf;

use app::models::{Environment, Project, Window, WindowKind};
use laravel::model::create;
use laravel::testing::prelude::*;
use support::{last_ssh_call, stub_ssh};

/// A repository with a committed file, a changed one, an untracked one, an ignored folder, a
/// binary file and a source folder; removed when dropped.
struct Repository(PathBuf);

impl Repository {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("tri-code-editor-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::fs::create_dir_all(folder.join("target")).unwrap();
        let git = |args: &[&str]| {
            assert!(
                std::process::Command::new("git")
                    .args(args)
                    .current_dir(&folder)
                    .output()
                    .unwrap()
                    .status
                    .success()
            );
        };
        git(&["init", "-q", "-b", "main"]);
        std::fs::write(folder.join(".gitignore"), "target/\n").unwrap();
        std::fs::write(folder.join("README.md"), "# Hello\n").unwrap();
        std::fs::write(folder.join("src/main.rs"), "fn main() {}\n").unwrap();
        git(&["add", "."]);
        git(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-q",
            "-m",
            "first",
        ]);
        std::fs::write(folder.join("README.md"), "# Hello, again\n").unwrap();
        std::fs::write(folder.join("notes.txt"), "new").unwrap();
        std::fs::write(folder.join("target/out"), "built").unwrap();
        std::fs::write(folder.join("logo.png"), b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR").unwrap();
        Self(std::fs::canonicalize(folder).unwrap())
    }

    fn path(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn local() -> laravel::Result<Environment> {
    Ok(Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration"))
}

async fn ssh_environment(destination: &str) -> laravel::Result<Environment> {
    create!(Environment {
        name: destination,
        destination,
        position: 1
    })
    .await
}

/// Opens an Editor Window on a Project at `path` on `environment`, as Alt+E does.
async fn editor_window(app: &Application, environment: &Environment, path: &str) -> laravel::Result<Window> {
    let project = create!(Project {
        environment,
        name: "repo",
        path: path.to_owned(),
        opened_at: laravel::now(),
    })
    .await?;
    app.post(format!("/projects/{}/windows", project.id))
        .from("/")
        .json(json!({ "kind": "editor" }))
        .await
        .assert_redirect_back_without_errors();
    Ok(Window::query()
        .filter(Window::project_id.eq(project.id) & Window::kind.eq(WindowKind::Editor))
        .first()
        .await?
        .expect("the Editor Window"))
}

#[laravel::test]
async fn an_editor_window_has_no_terminal_and_each_open_makes_another(app: Application) -> laravel::Result<()> {
    let local = local().await?;
    let first = editor_window(&app, &local, "/code/repo").await?;
    app.post(format!("/projects/{}/windows", first.project_id))
        .from("/")
        .json(json!({ "kind": "editor" }))
        .await
        .assert_redirect_back_without_errors();

    assert_eq!(first.command, None);
    assert_eq!(first.terminal_key(), None);
    assert_eq!(first.title(), "Editor");
    let editors = Window::query()
        .filter(Window::project_id.eq(first.project_id) & Window::kind.eq(WindowKind::Editor))
        .count()
        .await?;
    assert_eq!(editors, 2);
    Ok(())
}

#[laravel::test]
async fn the_tree_lists_a_folder_folders_first_with_gits_view(app: Application) -> laravel::Result<()> {
    let repository = Repository::new("tree");
    let window = editor_window(&app, &local().await?, &repository.path()).await?;

    app.get(format!("/windows/{}/folders", window.id))
        .await
        .assert_ok()
        .assert_json_path("path", "")
        .assert_json_path("entries.0.name", "src")
        .assert_json_path("entries.0.isFolder", true)
        .assert_json_path("entries.1.name", "target")
        .assert_json_path("entries.1.isIgnored", true)
        .assert_json_path("entries.2.name", ".gitignore")
        .assert_json_path("entries.2.gitLetter", serde_json::Value::Null)
        .assert_json_path("entries.4.name", "notes.txt")
        .assert_json_path("entries.4.gitLetter", "U")
        .assert_json_path("entries.5.name", "README.md")
        .assert_json_path("entries.5.gitLetter", "M");

    app.get(format!("/windows/{}/folders?path=src", window.id))
        .await
        .assert_ok()
        .assert_json_path("path", "src")
        .assert_json_count_at("entries", 1)
        .assert_json_path("entries.0.name", "main.rs");
    Ok(())
}

#[laravel::test]
async fn a_folder_with_a_change_inside_gets_a_dot(app: Application) -> laravel::Result<()> {
    let repository = Repository::new("dot");
    std::fs::write(repository.0.join("src/main.rs"), "fn main() { todo!() }\n").unwrap();
    let window = editor_window(&app, &local().await?, &repository.path()).await?;

    app.get(format!("/windows/{}/folders", window.id))
        .await
        .assert_ok()
        .assert_json_path("entries.0.name", "src")
        .assert_json_path("entries.0.hasChanges", true);
    Ok(())
}

#[laravel::test]
async fn a_file_reads_as_text_and_a_binary_one_as_a_note(app: Application) -> laravel::Result<()> {
    let repository = Repository::new("read");
    let window = editor_window(&app, &local().await?, &repository.path()).await?;

    app.get(format!("/windows/{}/file?path=src/main.rs", window.id))
        .await
        .assert_ok()
        .assert_json_path("path", "src/main.rs")
        .assert_json_path("text", "fn main() {}\n")
        .assert_json_path("isBinary", false)
        .assert_json_path("isReadOnly", false);

    app.get(format!("/windows/{}/file?path=logo.png", window.id))
        .await
        .assert_ok()
        .assert_json_path("isBinary", true)
        .assert_json_path("text", serde_json::Value::Null);
    Ok(())
}

#[laravel::test]
async fn a_large_file_opens_read_only_and_a_huge_one_does_not_open(app: Application) -> laravel::Result<()> {
    let repository = Repository::new("large");
    std::fs::write(repository.0.join("large.log"), "x".repeat(6 * 1024 * 1024)).unwrap();
    std::fs::write(repository.0.join("huge.log"), "x".repeat(21 * 1024 * 1024)).unwrap();
    let window = editor_window(&app, &local().await?, &repository.path()).await?;

    app.get(format!("/windows/{}/file?path=large.log", window.id))
        .await
        .assert_ok()
        .assert_json_path("isReadOnly", true)
        .assert_json_path("isTooLarge", false);

    app.get(format!("/windows/{}/file?path=huge.log", window.id))
        .await
        .assert_ok()
        .assert_json_path("isTooLarge", true)
        .assert_json_path("size", 21 * 1024 * 1024)
        .assert_json_path("text", serde_json::Value::Null);
    Ok(())
}

#[laravel::test]
async fn a_path_outside_the_project_or_missing_is_refused(app: Application) -> laravel::Result<()> {
    let repository = Repository::new("outside");
    let window = editor_window(&app, &local().await?, &repository.path()).await?;

    app.get(format!("/windows/{}/file?path=../../etc/passwd", window.id))
        .await
        .assert_unprocessable();
    app.get(format!("/windows/{}/file?path=/etc/passwd", window.id))
        .await
        .assert_unprocessable();
    app.get(format!("/windows/{}/file?path=nowhere.rs", window.id))
        .await
        .assert_not_found();
    app.get(format!("/windows/{}/folders?path=README.md", window.id))
        .await
        .assert_unprocessable();
    Ok(())
}

#[laravel::test]
async fn only_an_editor_window_has_files(app: Application) -> laravel::Result<()> {
    let repository = Repository::new("kind");
    let editor = editor_window(&app, &local().await?, &repository.path()).await?;
    app.post(format!("/projects/{}/windows", editor.project_id))
        .from("/")
        .json(json!({ "kind": "git" }))
        .await
        .assert_redirect_back_without_errors();
    let git = Window::query()
        .filter(Window::kind.eq(WindowKind::Git))
        .first()
        .await?
        .expect("the Git Window");

    app.get(format!("/windows/{}/folders", git.id)).await.assert_not_found();
    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn an_ssh_projects_files_are_listed_and_read_over_ssh(app: Application) -> laravel::Result<()> {
    let repository = Repository::new("ssh");
    let remote = ssh_environment("pi@editor.lan").await?;
    let window = editor_window(&app, &remote, &repository.path()).await?;

    app.get(format!("/windows/{}/folders", window.id))
        .await
        .assert_ok()
        .assert_json_path("entries.0.name", "src")
        .assert_json_path("entries.5.gitLetter", "M");
    assert!(last_ssh_call("pi@editor.lan").contains("tri-code-files"));

    app.get(format!("/windows/{}/file?path=README.md", window.id))
        .await
        .assert_ok()
        .assert_json_path("text", "# Hello, again\n");
    Ok(())
}

#[laravel::test]
async fn an_editor_windows_tabs_and_tree_come_back_with_the_page(app: Application) -> laravel::Result<()> {
    let window = editor_window(&app, &local().await?, "/code/remembers").await?;

    app.put(format!("/windows/{}/editor-state", window.id))
        .json(json!({
            "openPaths": ["src/main.rs", "README.md"],
            "activePath": "README.md",
            "previewPath": "README.md",
            "expandedFolders": ["src", "src/http"],
        }))
        .await
        .assert_ok();

    app.get("/")
        .await
        .assert_inertia()
        .equals("windows.0.editorState.openPaths.0", "src/main.rs")
        .equals("windows.0.editorState.activePath", "README.md")
        .equals("windows.0.editorState.previewPath", "README.md")
        .equals("windows.0.editorState.expandedFolders.1", "src/http");
    Ok(())
}

#[laravel::test]
async fn a_kept_state_drops_paths_outside_the_project_and_files_not_open(app: Application) -> laravel::Result<()> {
    let window = editor_window(&app, &local().await?, "/code/tidy").await?;

    app.put(format!("/windows/{}/editor-state", window.id))
        .json(json!({
            "openPaths": ["../secrets", "a.rs", "a.rs", "/etc/passwd"],
            "activePath": "b.rs",
            "previewPath": null,
            "expandedFolders": ["../.."],
        }))
        .await
        .assert_ok();

    let kept = Window::find_or_fail(window.id).await?.editor_state.expect("kept");
    assert_eq!(kept.open_paths, ["a.rs"]);
    assert_eq!(kept.active_path, None);
    assert!(kept.expanded_folders.is_empty());
    Ok(())
}

#[laravel::test]
async fn only_an_editor_window_keeps_editor_state(app: Application) -> laravel::Result<()> {
    let editor = editor_window(&app, &local().await?, "/code/only-editor").await?;
    app.post(format!("/projects/{}/windows", editor.project_id))
        .from("/")
        .json(json!({ "kind": "git" }))
        .await
        .assert_redirect_back_without_errors();
    let git = Window::query()
        .filter(Window::kind.eq(WindowKind::Git))
        .first()
        .await?
        .expect("the Git Window");

    app.put(format!("/windows/{}/editor-state", git.id))
        .json(json!({ "openPaths": [], "activePath": null, "previewPath": null, "expandedFolders": [] }))
        .await
        .assert_not_found();
    Ok(())
}
