use std::io;
use std::path::PathBuf;
use std::time::Duration;

use laravel::container::singleton;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::{Mutex, mpsc};

use crate::config::commands::Command;
use crate::config::ssh::Ssh;
use crate::models::{Environment, Project};
use crate::services::commands;
use crate::services::terminal_host::{self, FromHost, Info, KIND_BYTES, KIND_JSON, MAX_FRAME, Shell, ToHost};

/// The app's way to the terminal host: attaches to terminals by key, starting the host first when
/// it isn't running.
pub struct Terminals {
    info_file: PathBuf,
    exe: PathBuf,
    launching: Mutex<()>,
}

#[singleton]
async fn terminals() -> laravel::Result<Terminals> {
    // Absolute, because the host is started from wherever the app happens to be running.
    let info_file = std::path::absolute(laravel::config().app.storage_path("app/terminal-host.json"))?;

    Ok(Terminals::new(info_file, std::env::current_exe()?))
}

pub enum Event {
    Output(Vec<u8>),
    Exited(i32),
}

/// One terminal as seen by the app. Dropping it detaches; the terminal goes on in the host.
pub struct Attachment {
    pub started: bool,
    pub events: mpsc::Receiver<Event>,
    writer: OwnedWriteHalf,
}

impl Terminals {
    pub fn new(info_file: PathBuf, exe: PathBuf) -> Self {
        Self {
            info_file,
            exe,
            launching: Mutex::new(()),
        }
    }

    /// Attaches to the terminal at `key`, starting `shell` there when no terminal runs under it.
    pub async fn attach(&self, key: &str, shell: Shell, cols: u16, rows: u16) -> io::Result<Attachment> {
        let (stream, info) = self.connect().await?;
        let (mut reader, mut writer) = stream.into_split();
        let attach = ToHost::Attach {
            token: info.token,
            protocol: terminal_host::PROTOCOL,
            key: key.to_owned(),
            cols,
            rows,
            shell,
        };
        writer.write_all(&terminal_host::json_frame(&attach)).await?;

        let started = match read_frame(&mut reader).await? {
            (KIND_JSON, payload) => match serde_json::from_slice(&payload)? {
                FromHost::Attached { started } => started,
                FromHost::Refused { reason } => return Err(io::Error::other(reason)),
                FromHost::Exited { .. } => return Err(io::Error::other("the terminal exited")),
                FromHost::Killed { .. } | FromHost::Reaped { .. } => {
                    return Err(io::Error::other("the terminal host answered out of turn"));
                }
            },
            _ => return Err(io::Error::other("the terminal host did not answer")),
        };

        Ok(Attachment {
            started,
            events: spawn_events(reader),
            writer,
        })
    }

    /// Ends the terminal at `key`, answering whether one ran there. Never starts the host: when it
    /// isn't running, no terminal is either.
    pub async fn kill(&self, key: &str) -> io::Result<bool> {
        let connected = {
            // Waits out a launch in progress, whose attach may be about to start this very key.
            let _launching = self.launching.lock().await;
            self.try_connect().await
        };
        let Ok((stream, info)) = connected else {
            return Ok(false);
        };
        let (mut reader, mut writer) = stream.into_split();
        let kill = ToHost::KillTerminal {
            token: info.token,
            protocol: terminal_host::PROTOCOL,
            key: key.to_owned(),
        };
        writer.write_all(&terminal_host::json_frame(&kill)).await?;

        match read_frame(&mut reader).await? {
            (KIND_JSON, payload) => match serde_json::from_slice(&payload)? {
                FromHost::Killed { was_running } => Ok(was_running),
                FromHost::Refused { reason } => Err(io::Error::other(reason)),
                _ => Err(io::Error::other("the terminal host answered out of turn")),
            },
            _ => Err(io::Error::other("the terminal host did not answer")),
        }
    }

    /// Ends every terminal whose key isn't in `keep` and returns their keys. Like `kill`, it never
    /// launches the host: with none running there is nothing to end.
    pub async fn reap(&self, keep: Vec<String>) -> io::Result<Vec<String>> {
        let connected = {
            let _launching = self.launching.lock().await;
            self.try_connect().await
        };
        let Ok((stream, info)) = connected else {
            return Ok(Vec::new());
        };
        let (mut reader, mut writer) = stream.into_split();
        let reap = ToHost::Reap {
            token: info.token,
            protocol: terminal_host::PROTOCOL,
            keep,
        };
        writer.write_all(&terminal_host::json_frame(&reap)).await?;

        match read_frame(&mut reader).await? {
            (KIND_JSON, payload) => match serde_json::from_slice(&payload)? {
                FromHost::Reaped { ended } => Ok(ended),
                FromHost::Refused { reason } => Err(io::Error::other(reason)),
                _ => Err(io::Error::other("the terminal host answered out of turn")),
            },
            _ => Err(io::Error::other("the terminal host did not answer")),
        }
    }

    async fn connect(&self) -> io::Result<(TcpStream, Info)> {
        // One launch at a time: two terminals opening together must not start two hosts.
        let _launching = self.launching.lock().await;
        if let Ok(connected) = self.try_connect().await {
            return Ok(connected);
        }

        let _ = tokio::fs::remove_file(&self.info_file).await;
        terminal_host::launch(&self.exe, &self.info_file)?;
        for _ in 0..50 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            if let Ok(connected) = self.try_connect().await {
                return Ok(connected);
            }
        }

        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "the terminal host did not start",
        ))
    }

    async fn try_connect(&self) -> io::Result<(TcpStream, Info)> {
        let info: Info = serde_json::from_slice(&tokio::fs::read(&self.info_file).await?)?;
        let stream = TcpStream::connect(("127.0.0.1", info.port)).await?;
        stream.set_nodelay(true)?;

        Ok((stream, info))
    }
}

/// Ends every Terminal whose Window no longer exists, such as those of Windows closed while the
/// app was away and the per-Project Terminals from before Windows. The desktop app runs it once at
/// startup.
pub async fn reap_orphans(terminals: &Terminals) -> laravel::Result<Vec<String>> {
    let keep = crate::models::Window::query()
        .get()
        .await?
        .iter()
        .filter_map(crate::models::Window::terminal_key)
        .collect();

    Ok(terminals.reap(keep).await?)
}

impl Attachment {
    pub async fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.writer.write_all(&terminal_host::frame(KIND_BYTES, bytes)).await
    }

    pub async fn resize(&mut self, cols: u16, rows: u16) -> io::Result<()> {
        self.writer
            .write_all(&terminal_host::json_frame(&ToHost::Resize { cols, rows }))
            .await
    }

    pub async fn kill(&mut self) -> io::Result<()> {
        self.writer.write_all(&terminal_host::json_frame(&ToHost::Kill)).await
    }
}

/// Frames are read on their own task: a read cut off halfway by `select!` would lose its place.
fn spawn_events(mut reader: OwnedReadHalf) -> mpsc::Receiver<Event> {
    let (sender, receiver) = mpsc::channel(64);

    tokio::spawn(async move {
        while let Ok((kind, payload)) = read_frame(&mut reader).await {
            let event = match kind {
                KIND_BYTES => Event::Output(payload),
                _ => match serde_json::from_slice(&payload) {
                    Ok(FromHost::Exited { code }) => Event::Exited(code),
                    _ => continue,
                },
            };
            if sender.send(event).await.is_err() {
                break;
            }
        }
    });

    receiver
}

async fn read_frame(reader: &mut OwnedReadHalf) -> io::Result<(u8, Vec<u8>)> {
    let mut head = [0u8; 5];
    reader.read_exact(&mut head).await?;
    let length = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
    if length > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame too large"));
    }

    let mut payload = vec![0u8; length];
    reader.read_exact(&mut payload).await?;

    Ok((head[4], payload))
}

/// What a Project's Window runs: its Command in the user's login shell, in the Project's folder.
///
/// The login shell alone is `$SHELL -l` on Local, and on an ssh Environment
/// `ssh -t -o ConnectTimeout=<n> <destination> 'cd -- <folder> && exec "$SHELL" -l'`. Any other
/// Command runs as `$SHELL -l -c <script>` (on the host, after the same `cd`), where the script runs
/// the command line and then becomes a login shell, so the Window is still a shell when the agent quits.
pub fn project_shell(project: &Project, environment: &Environment, command: &Command) -> Shell {
    let Some(destination) = &environment.destination else {
        let mut shell = login_shell(Some(&project.path));
        if !command.command.is_empty() {
            let script = then_login_shell(command, &commands::quote(&shell.program));
            shell.args = vec!["-l".into(), "-c".into(), script];
        }
        return shell;
    };

    let ssh = laravel::config().section::<Ssh>().clone();
    let connect_timeout = Duration::from(ssh.connect_timeout).as_secs().max(1);
    let remote_shell = if command.command.is_empty() {
        r#"exec "$SHELL" -l"#.to_owned()
    } else {
        let script = then_login_shell(command, r#""$SHELL""#);
        format!(r#"exec "$SHELL" -l -c {}"#, commands::quote(&script))
    };
    // Not BatchMode, unlike commands::run: this is a real terminal, so ssh may ask for a password
    // or a host key there.
    let args = vec![
        "-t".to_owned(),
        "-o".to_owned(),
        format!("ConnectTimeout={connect_timeout}"),
        destination.clone(),
        format!("cd -- {} && {remote_shell}", commands::quote(&project.path)),
    ];

    Shell {
        program: ssh.program,
        args,
        ..login_shell(None)
    }
}

/// The command line, a note that it ended, then `shell` as a login shell in its place. The note
/// leaves out the exit code: `$?` is a parse error in fish, which would stop the command running at all.
fn then_login_shell(command: &Command, shell: &str) -> String {
    format!(
        r"{}; printf '\r\n\033[90m[%s exited, starting a shell]\033[0m\r\n' {}; exec {shell} -l",
        command.command,
        commands::quote(command.name),
    )
}

/// The user's login shell, started in `cwd`, or in their home folder without one.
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
