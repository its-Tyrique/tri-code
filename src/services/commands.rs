//! Runs a command on an Environment: on this machine for Local, through ssh for the others.

use std::io;
use std::time::Duration;

use laravel::model::update;
use laravel::process::{Process, ProcessResult, ProcessTimedOut};
use laravel::time::ExactDuration;

use crate::config::ssh::Ssh;
use crate::models::Environment;

/// Runs `command` (a program and its arguments) on `environment` and waits up to `timeout`.
///
/// Locally the program runs directly, without a shell. Over ssh it runs as
/// `<ssh program> -o BatchMode=yes -o ConnectTimeout=<n> <destination> <command>`, with each
/// argument quoted for the remote shell, so arguments arrive there exactly as given.
/// A non-zero exit is `Ok`; a timeout is a `ProcessTimedOut` error, and a missing program an `io::Error`.
pub async fn run(
    environment: &Environment,
    command: &[&str],
    timeout: impl Into<ExactDuration>,
) -> laravel::Result<ProcessResult> {
    let process = match &environment.destination {
        None => Process::new(command),
        Some(destination) => Process::new(ssh_command(destination, command)),
    };

    process.timeout(timeout.into()).run().await
}

/// Runs the connection test on `environment` and keeps its result there.
pub async fn check_connection(environment: &mut Environment) -> laravel::Result<()> {
    let problem = connection_problem(environment).await;

    update!(environment {
        problem,
        checked_at: laravel::now(),
    })
    .await
}

/// Why `environment` can't be reached, or `None` when it can. Local is always reachable.
pub async fn connection_problem(environment: &Environment) -> Option<String> {
    let destination = environment.destination.as_deref()?;
    let ssh = laravel::config().section::<Ssh>().clone();
    // ssh gives up on its own after ConnectTimeout; this only catches a host that accepts and then hangs...
    let timeout = Duration::from(ssh.connect_timeout) + Duration::from_secs(5);

    match run(environment, &["true"], timeout).await {
        Ok(result) if result.successful() => None,
        Ok(result) => Some(failure_message(&result)),
        Err(error) => Some(error_message(destination, &error)),
    }
}

/// Why `run` on `destination` returned an error: it timed out, or ssh couldn't be started.
pub fn error_message(destination: &str, error: &laravel::Error) -> String {
    if let Some(timed_out) = error.downcast_ref::<ProcessTimedOut>() {
        return format!("No answer from {destination} within {}", timed_out.timeout());
    }
    if let Some(io_error) = error.downcast_ref::<io::Error>() {
        let program = laravel::config().section::<Ssh>().program.clone();
        return format!("Couldn't run {program}: {io_error}");
    }

    error.to_string()
}

fn ssh_command(destination: &str, command: &[&str]) -> Vec<String> {
    let ssh = laravel::config().section::<Ssh>().clone();
    let connect_timeout = Duration::from(ssh.connect_timeout).as_secs().max(1);
    let remote_command = command
        .iter()
        .map(|argument| quote(argument))
        .collect::<Vec<_>>()
        .join(" ");

    vec![
        ssh.program,
        "-o".to_owned(),
        "BatchMode=yes".to_owned(),
        "-o".to_owned(),
        format!("ConnectTimeout={connect_timeout}"),
        destination.to_owned(),
        remote_command,
    ]
}

/// ssh hands the remote command to the remote user's shell as one string, so each argument is quoted for it...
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

/// ssh's last line of stderr is the reason, such as "Could not resolve hostname pi.lan".
pub fn failure_message(result: &ProcessResult) -> String {
    let error_output = result.error_output();
    let last_line = error_output.lines().map(str::trim).rfind(|line| !line.is_empty());

    match (last_line, result.exit_code()) {
        (Some(line), _) => line.to_owned(),
        (None, Some(code)) => format!("ssh exited with code {code}"),
        (None, None) => "ssh was killed".to_owned(),
    }
}
