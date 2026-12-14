use std::io;
use std::path::PathBuf;
use std::time::Duration;

use laravel::container::singleton;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::{Mutex, mpsc};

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

/// A terminal's recent output (up to the host's scrollback), how many bytes it has printed in all, and
/// its size: 0 when a host from before sizes didn't say.
pub struct Snapshot {
    pub output: Vec<u8>,
    pub written: u64,
    pub rows: u16,
    pub cols: u16,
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
                FromHost::Killed { .. }
                | FromHost::Reaped { .. }
                | FromHost::Snapshot { .. }
                | FromHost::Written { .. } => {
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

    /// The recent output of the terminal at `key`, or `None` when none runs there. Like `kill`, it never
    /// launches the host, and an attached Window keeps its connection.
    pub async fn snapshot(&self, key: &str) -> io::Result<Option<Snapshot>> {
        let connected = {
            let _launching = self.launching.lock().await;
            self.try_connect().await
        };
        let Ok((stream, info)) = connected else {
            return Ok(None);
        };
        let (mut reader, mut writer) = stream.into_split();
        let snapshot = ToHost::Snapshot {
            token: info.token,
            protocol: terminal_host::PROTOCOL,
            key: key.to_owned(),
        };
        writer.write_all(&terminal_host::json_frame(&snapshot)).await?;

        let (written, rows, cols) = match read_frame(&mut reader).await {
            Ok((KIND_JSON, payload)) => match serde_json::from_slice(&payload)? {
                FromHost::Snapshot { running: false, .. } => return Ok(None),
                FromHost::Snapshot {
                    written, rows, cols, ..
                } => (written, rows, cols),
                FromHost::Refused { reason } => return Err(io::Error::other(reason)),
                _ => return Err(io::Error::other("the terminal host answered out of turn")),
            },
            // A host from before Snapshot closes the connection without a word...
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Err(older_host()),
            Ok(_) => return Err(io::Error::other("the terminal host did not answer")),
            Err(error) => return Err(error),
        };
        let (_, output) = read_frame(&mut reader).await?;

        Ok(Some(Snapshot {
            output,
            written,
            rows,
            cols,
        }))
    }

    /// Types `input` into the terminal at `key`, answering whether one ran there. Like `snapshot`, it
    /// never launches the host, and an attached Window keeps its connection and its size.
    pub async fn write(&self, key: &str, input: &[u8]) -> io::Result<bool> {
        let connected = {
            let _launching = self.launching.lock().await;
            self.try_connect().await
        };
        let Ok((stream, info)) = connected else {
            return Ok(false);
        };
        let write = ToHost::Write {
            token: info.token,
            protocol: terminal_host::PROTOCOL,
            key: key.to_owned(),
        };

        match exchange_write(stream, &write, input).await {
            Ok((KIND_JSON, payload)) => match serde_json::from_slice(&payload)? {
                FromHost::Written { running } => Ok(running),
                FromHost::Refused { reason } => Err(io::Error::other(reason)),
                _ => Err(io::Error::other("the terminal host answered out of turn")),
            },
            // A host from before Write hangs up on it, with or without reading the input...
            Err(error) if is_hang_up(&error) => Err(older_host()),
            Ok(_) => Err(io::Error::other("the terminal host did not answer")),
            Err(error) => Err(error),
        }
    }

    async fn connect(&self) -> io::Result<(TcpStream, Info)> {
        // One launch at a time: two terminals opening together must not start two hosts.
        let _launching = self.launching.lock().await;
        match self.try_connect().await {
            Ok((stream, info)) if info.protocol == terminal_host::PROTOCOL => return Ok((stream, info)),
            Ok((stream, info)) => stop_other_version(stream, &info).await,
            Err(_) => {}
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

/// Stops a host from another version, which this app can't speak to, so a new one takes its place
/// (ADR 0005): its terminals end, and their agents resume in the new host. One from before `Shutdown`
/// is ended by its process id when its info file has one.
async fn stop_other_version(mut stream: TcpStream, info: &Info) {
    let shutdown = ToHost::Shutdown {
        token: info.token.clone(),
    };
    let _ = stream.write_all(&terminal_host::json_frame(&shutdown)).await;
    drop(stream);

    for _ in 0..20 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if TcpStream::connect(("127.0.0.1", info.port)).await.is_err() {
            return;
        }
    }
    #[cfg(unix)]
    if info.pid > 0 {
        let _ = tokio::process::Command::new("kill")
            .arg(info.pid.to_string())
            .status()
            .await;
    }
}

/// Sends a `Write` and its input, and reads the host's answer.
async fn exchange_write(stream: TcpStream, write: &ToHost, input: &[u8]) -> io::Result<(u8, Vec<u8>)> {
    let (mut reader, mut writer) = stream.into_split();
    writer.write_all(&terminal_host::json_frame(write)).await?;
    writer.write_all(&terminal_host::frame(KIND_BYTES, input)).await?;
    read_frame(&mut reader).await
}

fn is_hang_up(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset | io::ErrorKind::BrokenPipe
    )
}

/// What a host from before a request answers it with: it closes the connection without a word.
fn older_host() -> io::Error {
    io::Error::other(
        "the Terminal Host is older than the app and can't do that yet; it updates once every Terminal has ended",
    )
}

/// Ends the Terminals of `windows`, as closing or removing them does. A Window with no Terminal,
/// such as the Git Window, has nothing to end.
pub async fn end_terminals_of(terminals: &Terminals, windows: &[crate::models::Window]) -> io::Result<()> {
    for key in windows.iter().filter_map(crate::models::Window::terminal_key) {
        terminals.kill(&key).await?;
    }
    Ok(())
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
