//! Projects on an ssh Environment, through the stub ssh program in `support`.

mod support;

use std::path::{Path, PathBuf};
use std::time::Duration;

use app::config::commands::{self, Command};
use app::models::{Environment, Project};
use app::services::execution;
use app::services::terminal_host;
use app::services::terminals::{Attachment, Event, Terminals};
use laravel::model::create;
use laravel::testing::prelude::*;
use support::{last_ssh_call, make_chatty, mark_unreachable, set_home, stub_ssh};

/// A folder tree under the system temp folder, standing in for the remote host's; removed when dropped.
struct Folders(PathBuf);

impl Folders {
    fn new(name: &str, children: &[&str]) -> Self {
        let root = std::env::temp_dir().join(format!("tri-code-remote-{name}-{}", std::process::id()));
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

async fn ssh_environment(destination: &str) -> laravel::Result<Environment> {
    create!(Environment {
        name: destination,
        destination,
        position: 1
    })
    .await
}

fn folders_url(environment: &Environment, query: &str) -> String {
    format!("/environments/{}/folders?{query}", environment.id)
}

#[laravel::test(app = stub_ssh)]
async fn the_folder_picker_lists_folders_on_an_ssh_environment(app: Application) -> laravel::Result<()> {
    let folders = Folders::new("listing", &["zeta", "Alpha", "it's here", "beta/inner", ".git"]);
    let remote = ssh_environment("pi@listing.lan").await?;

    app.get(folders_url(&remote, &format!("path={}", folders.root())))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json(json!({
            "path": folders.root(),
            "parent": Path::new(&folders.root()).parent().unwrap().to_string_lossy(),
            "folders": [
                { "name": "Alpha", "path": folders.path("Alpha") },
                { "name": "beta", "path": folders.path("beta") },
                { "name": "it's here", "path": folders.path("it's here") },
                { "name": "zeta", "path": folders.path("zeta") },
            ],
        }));
    assert!(
        last_ssh_call("pi@listing.lan").starts_with("-o BatchMode=yes -o ConnectTimeout=5 pi@listing.lan sh -c"),
        "{}",
        last_ssh_call("pi@listing.lan")
    );

    app.get(folders_url(&remote, &format!("path={}&hidden=true", folders.root())))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_count_at("folders", 5)
        .assert_json_path("folders.0.name", ".git");

    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn the_folder_picker_starts_in_the_remote_home_folder(app: Application) -> laravel::Result<()> {
    let folders = Folders::new("home", &["code/tri-code"]);
    let remote = ssh_environment("pi@home.lan").await?;
    set_home("pi@home.lan", &folders.root());

    app.get(folders_url(&remote, ""))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("path", folders.root())
        .assert_json_path("folders.0.name", "code");

    for path in ["~/code", "code", "code/tri-code/.."] {
        app.get(folders_url(&remote, &format!("path={path}")))
            .header("accept", "application/json")
            .await
            .assert_ok()
            .assert_json_path("path", folders.path("code"));
    }

    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn a_missing_remote_path_or_a_file_is_a_validation_error(app: Application) -> laravel::Result<()> {
    let folders = Folders::new("missing", &[]);
    let remote = ssh_environment("pi@missing.lan").await?;

    app.get(folders_url(&remote, &format!("path={}", folders.path("nowhere"))))
        .header("accept", "application/json")
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("path", &format!("There is no folder at {}.", folders.path("nowhere")))]);

    app.get(folders_url(&remote, &format!("path={}", folders.path("notes.txt"))))
        .header("accept", "application/json")
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("path", "is not a folder")]);

    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn an_unreachable_environments_folder_picker_answers_with_its_error(app: Application) -> laravel::Result<()> {
    let remote = ssh_environment("pi@down.lan").await?;
    mark_unreachable("pi@down.lan");

    app.get(folders_url(&remote, ""))
        .header("accept", "application/json")
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("path", "ssh: connect to host pi@down.lan port 22: Connection refused")]);

    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn opening_a_remote_folder_adds_a_project_on_its_environment(app: Application) -> laravel::Result<()> {
    let folders = Folders::new("store", &["tri-code"]);
    let remote = ssh_environment("pi@store.lan").await?;
    set_home("pi@store.lan", &folders.root());

    app.post("/projects")
        .from("/")
        .form([
            ("environment", remote.id.to_string()),
            ("path", "~/tri-code".to_owned()),
        ])
        .await
        .assert_redirect_back_without_errors();

    app.assert_database_has(
        "projects",
        json!({
            "environment_id": remote.id,
            "name": "tri-code",
            "path": folders.path("tri-code"),
            "position": 0,
        }),
    )
    .await;

    app.post("/projects")
        .from("/")
        .form([("environment", remote.id.to_string()), ("path", "~/nowhere".to_owned())])
        .await
        .assert_invalid(&["path"]);
    app.assert_database_count("projects", 1).await;

    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn a_remote_projects_terminal_is_ssh_into_its_folder(_app: Application) -> laravel::Result<()> {
    let remote = ssh_environment("pi@shell.lan").await?;
    let project = create!(Project {
        environment: &remote,
        name: "it's here",
        path: "/srv/it's here"
    })
    .await?;

    let shell = execution::shell(&remote, &project.path, commands::SHELL);

    assert!(shell.program.ends_with("/ssh"), "{}", shell.program);
    assert_eq!(
        shell.args,
        [
            "-t",
            "-o",
            "ConnectTimeout=5",
            "pi@shell.lan",
            r#"cd -- '/srv/it'\''s here' && exec "$SHELL" -l"#,
        ]
    );

    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn a_local_projects_terminal_is_a_login_shell_in_its_folder(_app: Application) -> laravel::Result<()> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");
    let project = create!(Project {
        environment: &local,
        name: "tmp",
        path: "/tmp"
    })
    .await?;

    let shell = execution::shell(&local, &project.path, commands::SHELL);

    assert_eq!(shell.args, ["-l"]);
    assert_eq!(shell.cwd.as_deref(), Some("/tmp"));

    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn a_remote_command_runs_in_a_login_shell_in_its_folder_then_a_shell(_app: Application) -> laravel::Result<()> {
    let remote = ssh_environment("pi@agent.lan").await?;
    let project = create!(Project {
        environment: &remote,
        name: "it's here",
        path: "/srv/it's here"
    })
    .await?;
    let claude = commands::find("claude").expect("claude is a Command");

    let shell = execution::shell(&remote, &project.path, claude);

    assert_eq!(
        shell.args,
        [
            "-t",
            "-o",
            "ConnectTimeout=5",
            "pi@agent.lan",
            concat!(
                r#"cd -- '/srv/it'\''s here' && exec "$SHELL" -l -c "#,
                r#"'claude; printf '\''\r\n\033[90m[%s exited, starting a shell]\033[0m\r\n'\'' claude; exec "$SHELL" -l'"#,
            ),
        ]
    );

    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn a_local_command_runs_in_a_login_shell_in_its_folder_then_a_shell(_app: Application) -> laravel::Result<()> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");
    let project = create!(Project {
        environment: &local,
        name: "tmp",
        path: "/tmp"
    })
    .await?;
    let pi = commands::find("pi").expect("pi is a Command");

    let shell = execution::shell(&local, &project.path, pi);

    assert_eq!(shell.cwd.as_deref(), Some("/tmp"));
    assert_eq!(
        shell.args,
        [
            "-l".to_owned(),
            "-c".to_owned(),
            format!(
                r"pi; printf '\r\n\033[90m[%s exited, starting a shell]\033[0m\r\n' pi; exec {} -l",
                shell.program
            ),
        ]
    );

    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn a_remote_projects_terminal_starts_in_its_folder(_app: Application) -> laravel::Result<()> {
    let folders = Folders::new("terminal", &["tri-code"]);
    let remote = ssh_environment("pi@terminal.lan").await?;
    let project = create!(Project {
        environment: &remote,
        name: "tri-code",
        path: folders.path("tri-code")
    })
    .await?;
    let terminals = in_process_host();

    let mut terminal = terminals
        .attach(
            "remote",
            execution::shell(&remote, &project.path, commands::SHELL),
            80,
            24,
        )
        .await?;
    // The shell's echo of the line typed can't contain the answer, only its output can.
    terminal.write(b"echo \"cwd=$(pwd)=$((40+2))\"\r").await?;

    let needle = format!("cwd={}=42", folders.path("tri-code"));
    let mut seen = String::new();
    let _ = tokio::time::timeout(Duration::from_secs(15), async {
        while let Some(event) = terminal.events.recv().await {
            if let Event::Output(bytes) = event {
                seen.push_str(&String::from_utf8_lossy(&bytes));
                if seen.contains(&needle) {
                    return;
                }
            }
        }
    })
    .await;
    terminal.kill().await?;

    assert!(seen.contains(&needle), "{needle:?} never came: {seen:?}");
    assert!(last_ssh_call("pi@terminal.lan").starts_with("-t -o ConnectTimeout=5 pi@terminal.lan cd -- "));

    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn a_remote_command_prints_its_output_and_leaves_a_shell(_app: Application) -> laravel::Result<()> {
    let folders = Folders::new("command", &["tri-code"]);
    let remote = ssh_environment("pi@command.lan").await?;
    let project = create!(Project {
        environment: &remote,
        name: "tri-code",
        path: folders.path("tri-code")
    })
    .await?;
    let greet = Command {
        id: "greet",
        name: "greet",
        command: "echo greeting-$((40+2))",
        icon: "SquareTerminal",
    };
    let terminals = in_process_host();

    let mut terminal = terminals
        .attach(
            "remote-command",
            execution::shell(&remote, &project.path, &greet),
            80,
            24,
        )
        .await?;
    let greeted = output_until(&mut terminal, "[greet exited, starting a shell]").await;
    terminal.write(b"echo \"cwd=$(pwd)=$((1+1))\"\r").await?;
    let needle = format!("cwd={}=2", folders.path("tri-code"));
    let after = output_until(&mut terminal, &needle).await;
    terminal.kill().await?;

    assert!(greeted.contains("greeting-42"), "{greeted:?}");
    assert!(after.contains(&needle), "{needle:?} never came: {after:?}");

    Ok(())
}

/// Output up to and including `needle`, or all there was when it never came within 15 seconds.
async fn output_until(terminal: &mut Attachment, needle: &str) -> String {
    let mut seen = String::new();
    let _ = tokio::time::timeout(Duration::from_secs(15), async {
        while let Some(event) = terminal.events.recv().await {
            if let Event::Output(bytes) = event {
                seen.push_str(&String::from_utf8_lossy(&bytes));
                if seen.contains(needle) {
                    return;
                }
            }
        }
    })
    .await;
    seen
}

/// A Terminal Host served in-process, and a client that finds it through its own info file.
fn in_process_host() -> Terminals {
    let info = terminal_host::serve().expect("the host starts");
    let folder = std::env::temp_dir().join(format!("tri-code-remote-host-{}-{}", std::process::id(), info.port));
    std::fs::create_dir_all(&folder).unwrap();
    let info_file = folder.join("terminal-host.json");
    let json = serde_json::json!({ "port": info.port, "token": info.token });
    std::fs::write(&info_file, json.to_string()).unwrap();

    // Never launched: the host is already there.
    Terminals::new(info_file, PathBuf::from("/nonexistent"))
}

/// A real repository on `main` with one untracked file, standing in for one on the remote host.
fn repository(name: &str) -> Folders {
    let folders = Folders::new(name, &[]);
    let initialised = std::process::Command::new("git")
        .args(["init", "-q", "-b", "main"])
        .current_dir(&folders.0)
        .status()
        .unwrap();
    assert!(initialised.success());
    folders
}

#[laravel::test(app = stub_ssh)]
async fn a_remote_projects_git_status_is_read_over_ssh(app: Application) -> laravel::Result<()> {
    let remote = ssh_environment("pi@git.lan").await?;
    let repository = repository("git");
    let project = create!(Project {
        environment: &remote,
        name: "repo",
        path: repository.root(),
    })
    .await?;

    app.get(format!("/projects/{}/git", project.id))
        .await
        .assert_ok()
        .assert_json_path("branch", "main")
        .assert_json_count_at("changes", 1)
        .assert_json_path("changes.0.path", "notes.txt");
    assert!(
        last_ssh_call("pi@git.lan").contains("git status --porcelain"),
        "git ran on the Environment"
    );
    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn an_unreachable_remote_projects_git_status_says_why(app: Application) -> laravel::Result<()> {
    let remote = ssh_environment("pi@gitdown.lan").await?;
    mark_unreachable("pi@gitdown.lan");
    let project = create!(Project {
        environment: &remote,
        name: "repo",
        path: "/code/repo",
    })
    .await?;

    app.get(format!("/projects/{}/git", project.id))
        .await
        .assert_unprocessable();
    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn what_a_remote_rc_file_prints_is_not_a_changed_file(app: Application) -> laravel::Result<()> {
    let remote = ssh_environment("pi@chatty.lan").await?;
    make_chatty("pi@chatty.lan");
    let repository = repository("chatty-git");
    let project = create!(Project {
        environment: &remote,
        name: "repo",
        path: repository.root(),
    })
    .await?;

    app.get(format!("/projects/{}/git", project.id))
        .await
        .assert_ok()
        .assert_json_path("branch", "main")
        .assert_json_count_at("changes", 1)
        .assert_json_path("changes.0.path", "notes.txt");
    Ok(())
}
