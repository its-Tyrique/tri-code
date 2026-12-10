use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::OnceLock;

use app::models::Environment;
use app::services::execution;
use laravel::model::create;
use laravel::testing::prelude::*;

/// A stand-in for ssh: it records its arguments, then runs the remote command here, or fails as
/// ssh does when the destination is marked unreachable. No real host is ever contacted.
const STUB_SSH: &str = r#"#!/bin/sh
folder=$(dirname "$0")
arguments="$*"
while [ "$1" = "-o" ]; do shift 2; done
destination=$1
shift
printf '%s\n' "$arguments" > "$folder/calls/$destination"
if [ -e "$folder/unreachable/$destination" ]; then
    echo "ssh: connect to host $destination port 22: Connection refused" >&2
    exit 255
fi
exec sh -c "$*"
"#;

fn stub_folder() -> &'static PathBuf {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        let folder = std::env::temp_dir().join(format!("tri-code-stub-ssh-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("calls")).unwrap();
        std::fs::create_dir_all(folder.join("unreachable")).unwrap();
        let program = folder.join("ssh");
        std::fs::write(&program, STUB_SSH).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        folder
    })
}

fn stub_ssh() -> Application {
    let program = stub_folder().join("ssh");
    app::testing::configure()
        .with_env("SSH_PROGRAM", program.to_str().unwrap())
        .create()
}

fn missing_ssh() -> Application {
    app::testing::configure()
        .with_env("SSH_PROGRAM", "/nonexistent/ssh")
        .create()
}

fn mark_unreachable(destination: &str, is_unreachable: bool) {
    let marker = stub_folder().join("unreachable").join(destination);
    if is_unreachable {
        std::fs::write(marker, "").unwrap();
    } else {
        let _ = std::fs::remove_file(marker);
    }
}

fn last_ssh_call(destination: &str) -> String {
    std::fs::read_to_string(stub_folder().join("calls").join(destination)).unwrap()
}

async fn environment_at(destination: &str) -> laravel::Result<Environment> {
    Ok(Environment::first_where(Environment::destination.eq(destination))
        .await?
        .expect("the Environment was saved"))
}

#[laravel::test(app = stub_ssh)]
async fn a_reachable_ssh_environment_is_added_after_local(app: Application) -> laravel::Result<()> {
    app.post("/environments")
        .from("/")
        .form([("destination", "pi@reachable.lan"), ("name", "Home lab")])
        .await
        .assert_redirect_back_without_errors();

    app.get("/")
        .await
        .assert_inertia()
        .has_count("environments", 2)
        .equals("environments.0.name", "Local")
        .equals("environments.1.name", "Home lab")
        .equals("environments.1.destination", "pi@reachable.lan")
        .equals("environments.1.problem", serde_json::Value::Null)
        .has_count("environments.1.projects", 0);

    let environment = environment_at("pi@reachable.lan").await?;
    assert!(environment.checked_at.is_some());
    assert_eq!(
        last_ssh_call("pi@reachable.lan").trim(),
        "-o BatchMode=yes -o ConnectTimeout=5 pi@reachable.lan true"
    );

    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn an_environment_without_a_name_is_named_after_its_destination(app: Application) {
    app.post("/environments")
        .from("/")
        .form([("destination", "build-box"), ("name", "")])
        .await
        .assert_redirect_back_without_errors();

    app.get("/")
        .await
        .assert_inertia()
        .equals("environments.1.name", "build-box");
}

#[laravel::test(app = stub_ssh)]
async fn an_unreachable_ssh_environment_is_saved_with_its_problem(app: Application) -> laravel::Result<()> {
    mark_unreachable("pi@unreachable.lan", true);

    app.post("/environments")
        .from("/")
        .form([("destination", "pi@unreachable.lan")])
        .await
        .assert_redirect_back_without_errors();

    app.get("/")
        .await
        .assert_inertia()
        .has_count("environments", 2)
        .equals("environments.1.name", "pi@unreachable.lan")
        .equals(
            "environments.1.problem",
            "ssh: connect to host pi@unreachable.lan port 22: Connection refused",
        );

    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn retry_runs_the_connection_test_again(app: Application) -> laravel::Result<()> {
    mark_unreachable("pi@flaky.lan", true);
    app.post("/environments")
        .from("/")
        .form([("destination", "pi@flaky.lan")])
        .await
        .assert_redirect_back_without_errors();
    let environment = environment_at("pi@flaky.lan").await?;
    assert!(environment.problem.is_some());

    mark_unreachable("pi@flaky.lan", false);
    app.post(format!("/environments/{}/check", environment.id))
        .from("/")
        .await
        .assert_redirect_back();
    app.get("/")
        .await
        .assert_inertia()
        .equals("environments.1.problem", serde_json::Value::Null);

    mark_unreachable("pi@flaky.lan", true);
    app.post(format!("/environments/{}/check", environment.id))
        .from("/")
        .await
        .assert_redirect_back();
    app.get("/").await.assert_inertia().equals(
        "environments.1.problem",
        "ssh: connect to host pi@flaky.lan port 22: Connection refused",
    );

    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn bad_destinations_are_rejected(app: Application) -> laravel::Result<()> {
    create!(Environment {
        name: "Taken",
        destination: "pi@taken.lan",
        position: 1
    })
    .await?;

    for destination in [
        "",
        "pi @pi.lan",
        "-oProxyCommand=touch /tmp/x",
        "pi.lan;reboot",
        "pi@taken.lan",
    ] {
        app.post("/environments")
            .from("/")
            .form([("destination", destination)])
            .await
            .assert_redirect_back_with_errors(&["destination"]);
    }

    app.assert_database_count("environments", 2).await;

    Ok(())
}

#[laravel::test(app = missing_ssh)]
async fn a_missing_ssh_program_is_the_environments_problem(app: Application) -> laravel::Result<()> {
    app.post("/environments")
        .from("/")
        .form([("destination", "pi@nossh.lan")])
        .await
        .assert_redirect_back_without_errors();

    let problem = environment_at("pi@nossh.lan").await?.problem.unwrap_or_default();
    assert!(problem.starts_with("Couldn't run /nonexistent/ssh"), "{problem}");

    Ok(())
}

#[laravel::test]
async fn a_command_runs_on_local_directly(_app: Application) -> laravel::Result<()> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");

    let result = execution::run(&local, &["sh", "-c", "echo out; echo err >&2; exit 3"], 5.seconds()).await?;

    assert_eq!(result.exit_code(), Some(3));
    assert_eq!(result.output(), "out\n");
    assert_eq!(result.error_output(), "err\n");

    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn a_command_runs_over_ssh_with_its_arguments_intact(_app: Application) -> laravel::Result<()> {
    let remote = create!(Environment {
        name: "Remote",
        destination: "pi@quoting.lan",
        position: 1
    })
    .await?;

    let result = execution::run(&remote, &["printf", "%s|", "it's here", "$HOME"], 5.seconds()).await?;

    assert!(result.successful());
    assert_eq!(result.output(), "it's here|$HOME|");

    Ok(())
}

#[laravel::test(app = missing_ssh)]
async fn local_is_never_tested_over_ssh(app: Application) -> laravel::Result<()> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");

    app.post(format!("/environments/{}/check", local.id))
        .from("/")
        .await
        .assert_redirect_back();

    app.get("/")
        .await
        .assert_inertia()
        .equals("environments.0.problem", serde_json::Value::Null);

    Ok(())
}

#[laravel::test(app = stub_ssh)]
async fn an_ssh_failure_is_unreachable_not_the_programs_own_exit(_app: Application) -> laravel::Result<()> {
    let remote = create!(Environment {
        name: "Down",
        destination: "pi@runfails.lan",
        position: 1
    })
    .await?;
    mark_unreachable("pi@runfails.lan", true);

    let Err(execution::Unreachable(message)) = execution::run(&remote, &["true"], 5.seconds()).await else {
        panic!("ssh's own failure is Unreachable");
    };
    assert!(message.contains("Connection refused"), "{message}");

    mark_unreachable("pi@runfails.lan", false);
    let result = execution::run(&remote, &["sh", "-c", "exit 3"], 5.seconds()).await?;
    assert_eq!(result.exit_code(), Some(3));

    Ok(())
}

#[laravel::test]
async fn a_local_program_that_cannot_start_says_so(_app: Application) -> laravel::Result<()> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");

    let Err(execution::Unreachable(message)) = execution::run(&local, &["/nonexistent/git"], 5.seconds()).await else {
        panic!("a program that can't start is Unreachable");
    };
    assert!(message.starts_with("Couldn't run /nonexistent/git"), "{message}");

    Ok(())
}
