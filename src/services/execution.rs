//! Runs things on an Environment: on this machine for Local, through ssh for the others.
//!
//! The one module that knows how an ssh Environment is reached (the ssh program, its options, the
//! connect timeout and the quoting the remote shell needs), so the Folder Picker, the Git Window,
//! the Connection test and a Window's Terminal all work on either kind of Environment.

use std::io;
use std::time::Duration;

use laravel::model::update;
use laravel::process::{Process, ProcessResult, ProcessTimedOut};
use laravel::time::ExactDuration;

use crate::config::commands::{self, Command};
use crate::config::ssh::Ssh;
use crate::models::{Environment, Project, Window, WindowToken};
use crate::services::agent_launch;
use crate::services::agent_listener::AgentListener;
use crate::services::terminal_host::Shell;

/// The program didn't run to an end: ssh couldn't reach the Environment, the run outlasted its
/// time, or the program (ssh, or locally the program itself) couldn't be started. The message says
/// which, in words fit for the Environment's problem or a picker's error.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct Unreachable(pub String);

/// ssh's own exit code for a failure to connect or authenticate, as opposed to the remote program's.
const SSH_FAILED: i32 = 255;

/// Runs `command` (a program and its arguments) on `environment`, allowing it `work` to finish.
///
/// Locally the program runs directly, without a shell, for `work`. Over ssh it runs as
/// `<ssh program> -o BatchMode=yes -o ConnectTimeout=<n> <destination> <command>`, with each
/// argument quoted for the remote shell, so arguments arrive there exactly as given; it has the
/// connect timeout on top of `work`. A non-zero exit of the program itself is `Ok`, except 255 over
/// ssh: that is ssh's own code for failing to connect, and ssh can't tell it apart from a remote
/// program that exits 255 itself, so both are `Unreachable`.
pub async fn run(
    environment: &Environment,
    command: &[&str],
    work: impl Into<ExactDuration>,
) -> Result<ProcessResult, Unreachable> {
    run_with_input(environment, command, None, work).await
}

/// `run`, writing `input` to the program's stdin: over ssh it goes through ssh to the remote program.
pub async fn run_with_input(
    environment: &Environment,
    command: &[&str],
    input: Option<&str>,
    work: impl Into<ExactDuration>,
) -> Result<ProcessResult, Unreachable> {
    let work = Duration::from(work.into());
    let (process, timeout) = match &environment.destination {
        None => (Process::new(command), work),
        Some(destination) => {
            let ssh = ssh();
            let timeout = Duration::from(ssh.connect_timeout) + work;
            (Process::new(ssh_command(&ssh, destination, command)), timeout)
        }
    };

    let process = match input {
        Some(input) => process.input(input.to_owned()),
        None => process,
    };

    match process.timeout(timeout).run().await {
        Ok(result) if environment.destination.is_some() && result.exit_code() == Some(SSH_FAILED) => {
            Err(Unreachable(failure_message(&result, "ssh")))
        }
        Ok(result) => Ok(result),
        Err(error) => Err(Unreachable(error_message(environment, command, &error))),
    }
}

/// What a Window's Terminal runs: its Command in its Project's folder, on the Project's Environment;
/// a Command since gone from config is the login shell. The Terminal is told the Agent Listener's
/// address and its Window Token, so an agent started in it can reach the app as that Window.
pub async fn window_shell(window: &Window) -> laravel::Result<Shell> {
    let project = Project::find_or_fail(window.project_id).await?;
    let environment = Environment::find_or_fail(project.environment_id).await?;
    if window.command.as_deref() == Some(commands::SETUP) {
        return setup_shell(&project, &environment).await;
    }
    let command = window
        .command
        .as_deref()
        .and_then(commands::find)
        .unwrap_or(commands::SHELL);

    // Never a port the app failed to get: whatever has it would be sent the token...
    let listener = laravel::resolve::<AgentListener>().await?;
    let connects = environment.destination.is_none() && command.id == "claude" && listener.url.is_some();
    let line = agent_launch::command_line(window, command, connects).await?;

    let mut shell = shell_running(&environment, &project.path, command.name, &line);
    shell
        .env
        .push(("TRICODE_TOKEN".into(), WindowToken::for_window(window).await?));
    shell
        .env
        .push(("TRICODE_URL".into(), listener.url.clone().unwrap_or_default()));
    if connects {
        shell.env.extend(no_proxy(|key| std::env::var(key).ok()));
    }

    Ok(shell)
}

/// Behind a proxy, claude is told to reach this machine without it, or the Terminal's token would go
/// to the proxy. What `NO_PROXY` already says is kept.
pub fn no_proxy(get: impl Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    let proxies = [
        "HTTP_PROXY",
        "http_proxy",
        "HTTPS_PROXY",
        "https_proxy",
        "ALL_PROXY",
        "all_proxy",
    ];
    if !proxies
        .iter()
        .any(|key| get(key).is_some_and(|value| !value.is_empty()))
    {
        return Vec::new();
    }
    let had = get("no_proxy").or_else(|| get("NO_PROXY")).unwrap_or_default();
    if had.split(',').any(|host| matches!(host.trim(), "127.0.0.1" | "*")) {
        return Vec::new();
    }
    let now = match had.trim() {
        "" => "127.0.0.1".to_owned(),
        _ => format!("{had},127.0.0.1"),
    };

    ["NO_PROXY", "no_proxy"]
        .iter()
        .map(|key| (key.to_string(), now.clone()))
        .collect()
}

/// What a Window runs: `command` in the user's login shell, in `folder` on `environment`.
///
/// The login shell alone is `$SHELL -l` on Local, and on an ssh Environment
/// `ssh -t -o ConnectTimeout=<n> <destination> 'cd -- <folder> && exec "$SHELL" -l'`. Any other
/// Command runs as `$SHELL -l -c <script>` (on the host, after the same `cd`), where the script runs
/// the command line and then becomes a login shell, so the Window is still a shell when the agent quits.
pub fn shell(environment: &Environment, folder: &str, command: &Command) -> Shell {
    shell_running(environment, folder, command.name, command.command)
}

/// `shell`, running the command line `line` of the Command named `name`.
/// A new Worktree's setup window: its repo's setup script, once, in the checkout. It ends when the
/// script succeeds; a failure leaves a shell there.
async fn setup_shell(worktree: &Project, environment: &Environment) -> laravel::Result<Shell> {
    let repo = match worktree.parent_id {
        Some(id) => Some(Project::find_or_fail(id).await?),
        None => None,
    };
    let line = repo
        .as_ref()
        .and_then(|repo| {
            let script = repo.setup.as_deref()?;
            let branch = worktree.branch.as_deref().unwrap_or_default();
            crate::services::worktrees::setup_line(script, &repo.path, &worktree.path, branch)
        })
        .unwrap_or_else(|| "true".to_owned());

    let Some(destination) = &environment.destination else {
        let mut shell = login_shell(Some(&worktree.path));
        shell.args = vec!["-l".into(), "-c".into(), line];
        return Ok(shell);
    };
    let ssh = ssh();
    let args = vec![
        "-t".to_owned(),
        "-o".to_owned(),
        format!("ConnectTimeout={}", connect_timeout_seconds(&ssh)),
        destination.clone(),
        format!(
            r#"cd -- {} && exec "$SHELL" -l -c {}"#,
            quote(&worktree.path),
            quote(&line)
        ),
    ];
    Ok(Shell {
        program: ssh.program,
        args,
        ..login_shell(None)
    })
}

fn shell_running(environment: &Environment, folder: &str, name: &str, line: &str) -> Shell {
    let Some(destination) = &environment.destination else {
        let mut shell = login_shell(Some(folder));
        if !line.is_empty() {
            let script = then_login_shell(name, line, &quote(&shell.program));
            shell.args = vec!["-l".into(), "-c".into(), script];
        }
        return shell;
    };

    let ssh = ssh();
    let remote_shell = if line.is_empty() {
        r#"exec "$SHELL" -l"#.to_owned()
    } else {
        let script = then_login_shell(name, line, r#""$SHELL""#);
        format!(r#"exec "$SHELL" -l -c {}"#, quote(&script))
    };
    // Not BatchMode, unlike `run`: this is a real terminal, so ssh may ask for a password or a host key there.
    let args = vec![
        "-t".to_owned(),
        "-o".to_owned(),
        format!("ConnectTimeout={}", connect_timeout_seconds(&ssh)),
        destination.clone(),
        format!("cd -- {} && {remote_shell}", quote(folder)),
    ];

    Shell {
        program: ssh.program,
        args,
        ..login_shell(None)
    }
}

/// The user's login shell on this machine, started in `cwd`, or in their home folder without one.
pub fn login_shell(cwd: Option<&str>) -> Shell {
    Shell {
        program: std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into()),
        args: vec!["-l".into()],
        cwd: cwd
            .map(str::to_owned)
            .or_else(|| std::env::home_dir().map(|home| home.to_string_lossy().into_owned())),
        env: std::env::vars()
            .chain([
                ("TERM".into(), "xterm-256color".into()),
                ("COLORTERM".into(), "truecolor".into()),
            ])
            .collect(),
    }
}

/// Runs the Connection test on `environment` and keeps its result there.
pub async fn check_connection(environment: &mut Environment) -> laravel::Result<()> {
    let problem = connection_problem(environment).await;

    update!(environment {
        problem,
        checked_at: laravel::now(),
    })
    .await
}

/// Why `environment` can't be reached, or `None` when it can. Local is never tested.
pub async fn connection_problem(environment: &Environment) -> Option<String> {
    environment.destination.as_ref()?;

    // ssh gives up on its own after ConnectTimeout; the work time only catches a host that accepts and then hangs.
    match run(environment, &["true"], Duration::from_secs(5)).await {
        Ok(result) if result.successful() => None,
        Ok(result) => Some(failure_message(&result, "ssh")),
        Err(Unreachable(message)) => Some(message),
    }
}

/// Why `program`'s run ended badly, from its output: the last line of stderr, such as ssh's "Could
/// not resolve hostname pi.lan", else its exit code.
pub fn failure_message(result: &ProcessResult, program: &str) -> String {
    let error_output = result.error_output();
    let last_line = error_output.lines().map(str::trim).rfind(|line| !line.is_empty());

    match (last_line, result.exit_code()) {
        (Some(line), _) => line.to_owned(),
        (None, Some(code)) => format!("{program} exited with code {code}"),
        (None, None) => format!("{program} was killed"),
    }
}

fn error_message(environment: &Environment, command: &[&str], error: &laravel::Error) -> String {
    let program = match &environment.destination {
        Some(_) => ssh().program,
        None => command.first().copied().unwrap_or_default().to_owned(),
    };
    if let Some(timed_out) = error.downcast_ref::<ProcessTimedOut>() {
        return match &environment.destination {
            Some(destination) => format!("No answer from {destination} within {}", timed_out.timeout()),
            None => format!("{program} gave no answer within {}", timed_out.timeout()),
        };
    }
    if let Some(io_error) = error.downcast_ref::<io::Error>() {
        return format!("Couldn't run {program}: {io_error}");
    }

    error.to_string()
}

fn ssh() -> Ssh {
    laravel::config().section::<Ssh>().clone()
}

/// ssh takes whole seconds, and 0 would mean no timeout at all.
fn connect_timeout_seconds(ssh: &Ssh) -> u64 {
    Duration::from(ssh.connect_timeout).as_secs().max(1)
}

fn ssh_command(ssh: &Ssh, destination: &str, command: &[&str]) -> Vec<String> {
    let remote_command = command
        .iter()
        .map(|argument| quote(argument))
        .collect::<Vec<_>>()
        .join(" ");

    vec![
        ssh.program.clone(),
        "-o".to_owned(),
        "BatchMode=yes".to_owned(),
        "-o".to_owned(),
        format!("ConnectTimeout={}", connect_timeout_seconds(ssh)),
        destination.to_owned(),
        remote_command,
    ]
}

/// The command line, a note that it ended, then `shell` as a login shell in its place. The note
/// leaves out the exit code: `$?` is a parse error in fish, which would stop the command running at all.
fn then_login_shell(name: &str, line: &str, shell: &str) -> String {
    format!(
        r"{line}; printf '\r\n\033[90m[%s exited, starting a shell]\033[0m\r\n' {}; exec {shell} -l",
        quote(name),
    )
}

/// ssh hands the remote command to the remote user's shell as one string, so each argument is
/// quoted for it; a plain argument is left bare so the command line stays readable.
pub fn quote(argument: &str) -> String {
    let is_plain = !argument.is_empty()
        && argument
            .chars()
            .all(|char| char.is_ascii_alphanumeric() || "_-./=:@%+,".contains(char));

    if is_plain {
        argument.to_owned()
    } else {
        format!("'{}'", argument.replace('\'', r"'\''"))
    }
}
