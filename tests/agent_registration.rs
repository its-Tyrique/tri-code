use app::models::{Environment, Project, Window};
use app::services::agent_listener::AgentListener;
use app::services::execution;
use app::services::terminal_host::Shell;
use laravel::model::create;
use laravel::process::{self, Invocation};
use laravel::testing::prelude::*;

async fn local_window(command: &str) -> laravel::Result<Window> {
    let local = Environment::first_where(Environment::destination.is_null())
        .await?
        .expect("Local is created by the migration");
    let project = create!(Project {
        environment: &local,
        name: command,
        path: format!("/code/{command}"),
    })
    .await?;
    create!(Window {
        project: &project,
        position: 0_i64,
        command: Some(command.to_owned()),
    })
    .await
}

fn script(shell: &Shell) -> String {
    shell.args.last().cloned().unwrap_or_default()
}

/// The line a login shell was asked to run, as `$SHELL -l -c <line>`.
fn line_of(process: &Invocation) -> String {
    process
        .arguments()
        .last()
        .map(|line| line.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[laravel::test]
async fn a_claude_window_connects_to_the_mcp_server_through_mcp_config(app: Application) -> laravel::Result<()> {
    app.swap(AgentListener {
        url: Some("http://127.0.0.1:7531".into()),
    });
    let window = local_window("claude").await?;

    let shell = execution::window_shell(&window).await?;

    let script = script(&shell);
    assert!(script.starts_with("claude --mcp-config '{"), "{script}");
    assert!(script.contains(r#""tri-code-next""#), "{script}");
    assert!(script.contains("${TRICODE_URL}/mcp"), "{script}");
    assert!(script.contains("Bearer ${TRICODE_TOKEN}"), "{script}");

    Ok(())
}

#[laravel::test]
async fn without_an_agent_listener_or_for_another_command_there_is_no_mcp_config(
    app: Application,
) -> laravel::Result<()> {
    let claude = execution::window_shell(&local_window("claude").await?).await?;
    assert!(!script(&claude).contains("--mcp-config"));

    app.swap(AgentListener {
        url: Some("http://127.0.0.1:7531".into()),
    });
    let pi = execution::window_shell(&local_window("pi").await?).await?;
    assert!(!script(&pi).contains("--mcp-config"));

    Ok(())
}

#[test]
fn behind_a_proxy_claude_reaches_the_app_directly() {
    let env = |pairs: &'static [(&'static str, &'static str)]| {
        move |key: &str| {
            pairs
                .iter()
                .find(|(name, _)| *name == key)
                .map(|(_, value)| value.to_string())
        }
    };

    assert!(execution::no_proxy(env(&[])).is_empty());
    assert!(execution::no_proxy(env(&[("HTTPS_PROXY", "http://proxy:3128"), ("NO_PROXY", "*")])).is_empty());
    assert_eq!(
        execution::no_proxy(env(&[("HTTPS_PROXY", "http://proxy:3128"), ("NO_PROXY", "corp.lan")])),
        [
            ("NO_PROXY".to_owned(), "corp.lan,127.0.0.1".to_owned()),
            ("no_proxy".to_owned(), "corp.lan,127.0.0.1".to_owned()),
        ]
    );
}

#[laravel::test]
async fn register_adds_the_server_to_each_installed_agent_beside_the_old_apps(app: Application) {
    let processes = process::fake().with("* -c 'command -v pi'", process::result().exit_code(1));
    let exe = std::env::current_exe().unwrap().to_string_lossy().into_owned();

    app.post("/agent-registrations").await.assert_ok();

    processes
        .assert_ran_where(|process| line_of(process) == "claude mcp remove --scope user tri-code-next")
        .assert_ran_where(|process| {
            line_of(process) == format!("claude mcp add --scope user tri-code-next -- '{exe}' --mcp")
        })
        .assert_ran_where(|process| process.arguments()[..2] == ["-l", "-c"].map(std::ffi::OsString::from))
        .assert_ran_times("*pi mcp add*", 0)
        .assert_ran_times("* tri-code'", 0);
}

#[laravel::test]
async fn a_failed_registration_says_what_the_agent_said(app: Application) {
    let _processes = process::fake().with(
        "*claude mcp add*",
        process::result()
            .error_output("claude: config is read-only\n")
            .exit_code(1),
    );

    app.post("/agent-registrations")
        .header("accept", "application/json")
        .await
        .assert_unprocessable()
        .assert_see("claude: config is read-only");
}

#[laravel::test]
async fn the_agents_page_reads_where_each_agent_stands(app: Application) {
    let _processes = process::fake();

    app.get("/agent-registrations")
        .await
        .assert_ok()
        .assert_json_path("claude.present", true)
        .assert_json_path("pi.present", true);
}
