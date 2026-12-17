//! The terminal host: a background process that owns every PTY, so terminals keep running while the
//! app is closed, crashed or rebuilt. It is the app's own executable started with `--terminal-host
//! <info file>` (see `launch`), and it leaves once it has had no terminals and no connections for a
//! while.
//!
//! Each attached terminal is one loopback TCP connection. Its first frame is `Attach`, carrying the
//! token from the info file and the terminal's key; the host starts the terminal if the key is new,
//! replays its recent output, then streams. A connection whose first frame is `KillTerminal` instead
//! ends the terminal under a key, if one runs, without starting or attaching to anything; one whose
//! first frame is `Reap` ends every terminal whose key it doesn't list; one whose first frame is
//! `Snapshot` gets a terminal's recent output, leaving its viewer attached. A frame is
//! `u32 length, u8 kind, payload`. Nothing here knows about Laravel or Tauri.

use std::collections::{HashMap, VecDeque};
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde::{Deserialize, Serialize};

pub const FLAG: &str = "--terminal-host";
/// Bumped when the messages change. A host on another version is stopped and its agents resumed in a
/// new one (ADR 0005). `Shutdown` and `Info` must keep their shape in every version.
pub const PROTOCOL: u32 = 1;
pub const KIND_JSON: u8 = 0;
pub const KIND_BYTES: u8 = 1;
pub const MAX_FRAME: usize = 16 * 1024 * 1024;
/// How much recent output is kept for the next attach.
const SCROLLBACK: usize = 256 * 1024;
const IDLE_EXIT: Duration = Duration::from_secs(30);

/// Where the running host listens, written once it is ready.
#[derive(Serialize, Deserialize, Clone)]
pub struct Info {
    pub port: u16,
    pub token: String,
    /// What the host speaks; a file from before it said is protocol 1.
    #[serde(default = "first_protocol")]
    pub protocol: u32,
    /// The host's process, so an app can stop one from before `Shutdown`. 0 when not known.
    #[serde(default)]
    pub pid: u32,
}

fn first_protocol() -> u32 {
    1
}

/// What to run when a key is new. The host outlives the app, so it gets the app's environment here.
#[derive(Serialize, Deserialize, Clone)]
pub struct Shell {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: Option<String>,
    pub env: Vec<(String, String)>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum ToHost {
    Attach {
        token: String,
        protocol: u32,
        key: String,
        cols: u16,
        rows: u16,
        shell: Shell,
    },
    Resize {
        cols: u16,
        rows: u16,
    },
    Kill,
    /// The first frame of a connection that only ends the terminal at `key`.
    KillTerminal {
        token: String,
        protocol: u32,
        key: String,
    },
    /// The first frame of a connection that ends every terminal whose key isn't in `keep`.
    Reap {
        token: String,
        protocol: u32,
        keep: Vec<String>,
    },
    /// The first frame of a connection that only reads the terminal at `key`: its recent output follows
    /// the answer as one bytes frame. Never starts a terminal, and leaves its viewer attached.
    Snapshot {
        token: String,
        protocol: u32,
        key: String,
    },
    /// The first frame of a connection that only types into the terminal at `key`: the input follows as
    /// one bytes frame. Never starts a terminal, and leaves its viewer attached at its size.
    Write {
        token: String,
        protocol: u32,
        key: String,
    },
    /// The first frame of a connection that ends every terminal and the host itself, from an app of
    /// another version. Without a protocol, so every host understands it.
    Shutdown {
        token: String,
    },
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(tag = "t")]
pub enum FromHost {
    Attached {
        started: bool,
    },
    Refused {
        reason: String,
    },
    Exited {
        code: i32,
    },
    Killed {
        was_running: bool,
    },
    Reaped {
        ended: Vec<String>,
    },
    /// `written` counts every byte the terminal ever printed, so a reader can tell what is new since an
    /// earlier snapshot even after the recent output has moved on. Not running: no bytes follow.
    /// `rows` and `cols` are the terminal's size, so a reader can lay the output out as its screen did.
    /// Whether a terminal ran at the key to take the input.
    Written {
        running: bool,
    },
    Snapshot {
        running: bool,
        written: u64,
        #[serde(default)]
        rows: u16,
        #[serde(default)]
        cols: u16,
    },
}

pub fn frame(kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 5);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.push(kind);
    out.extend_from_slice(payload);
    out
}

pub fn json_frame<T: Serialize>(message: &T) -> Vec<u8> {
    frame(KIND_JSON, &serde_json::to_vec(message).unwrap_or_default())
}

fn read_frame(reader: &mut impl Read) -> io::Result<(u8, Vec<u8>)> {
    let mut head = [0u8; 5];
    reader.read_exact(&mut head)?;
    let length = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
    if length > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame too large"));
    }
    let mut payload = vec![0u8; length];
    reader.read_exact(&mut payload)?;
    Ok((head[4], payload))
}

struct Session {
    recent: VecDeque<u8>,
    written: u64,
    probes: Probes,
    master: Box<dyn MasterPty + Send>,
    input: Sender<Vec<u8>>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    viewer: Option<Viewer>,
    /// Dropped with the session, once its waiting thread has seen the program exit: how `kill`
    /// knows this terminal, and not a new one under the same key, has ended.
    alive: Arc<()>,
}

/// The connection a terminal's output goes to. Dropping its sender ends that connection.
struct Viewer {
    id: u64,
    frames: Sender<Vec<u8>>,
}

#[derive(Default)]
struct Host {
    /// Whether `Shutdown` ends the process: the real host's, not one the tests run in-process.
    exits: bool,
    sessions: HashMap<String, Session>,
    connections: usize,
    next_viewer: u64,
}

type Shared = Arc<Mutex<Host>>;

fn lock(host: &Shared) -> MutexGuard<'_, Host> {
    host.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Binds and serves on background threads. The tests run the host in-process this way.
pub fn serve() -> io::Result<Info> {
    serve_shared().map(|(info, _)| info)
}

fn serve_shared() -> io::Result<(Info, Shared)> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let info = Info {
        port: listener.local_addr()?.port(),
        token: random_token()?,
        protocol: PROTOCOL,
        pid: std::process::id(),
    };
    let host = Shared::default();

    let (accepting, token) = (Arc::clone(&host), info.token.clone());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (host, token) = (Arc::clone(&accepting), token.clone());
            std::thread::spawn(move || {
                lock(&host).connections += 1;
                let _ = handle(&host, stream, &token);
                lock(&host).connections -= 1;
            });
        }
    });

    Ok((info, host))
}

/// The host process's whole life: listen, say where, and stay until it has nothing left to do.
pub fn run(info_file: &Path) {
    let Ok((info, host)) = serve_shared() else { return };
    lock(&host).exits = true;
    if write_info(info_file, &info).is_err() {
        return;
    }

    let mut idle_since: Option<Instant> = None;
    loop {
        std::thread::sleep(Duration::from_secs(2));
        let busy = {
            let host = lock(&host);
            host.connections > 0 || !host.sessions.is_empty()
        };
        if busy {
            idle_since = None;
        } else if idle_since.get_or_insert_with(Instant::now).elapsed() >= IDLE_EXIT {
            let _ = std::fs::remove_file(info_file);
            std::process::exit(0);
        }
    }
}

/// The info file when this process was started as the host.
pub fn requested() -> Option<PathBuf> {
    let mut args = std::env::args_os().skip(1);
    (args.next()? == FLAG).then(|| args.next().map(PathBuf::from)).flatten()
}

/// Starts the host from `exe`, detached from this process so it outlives it.
pub fn launch(exe: &Path, info_file: &Path) -> io::Result<()> {
    let mut command = std::process::Command::new(exe);
    command
        .arg(FLAG)
        .arg(info_file)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());

    // Its own process group, away from a Ctrl+C or any other signal sent to the app's.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);

    command.spawn().map(|_| ())
}

fn handle(host: &Shared, stream: TcpStream, token: &str) -> io::Result<()> {
    stream.set_nodelay(true)?;
    let mut reader = stream.try_clone()?;
    let mut writer = stream.try_clone()?;

    reader.set_read_timeout(Some(Duration::from_secs(5)))?;
    let (kind, payload) = read_frame(&mut reader)?;
    let first = (kind == KIND_JSON)
        .then(|| serde_json::from_slice::<ToHost>(&payload).ok())
        .flatten();
    if let Some(ToHost::Shutdown { token: given }) = &first {
        if !same(given, token) {
            return Ok(());
        }
        return shut_down(host);
    }
    if let Some(ToHost::KillTerminal {
        token: given,
        protocol,
        key,
    }) = first
    {
        if !admitted(&given, protocol, token, &mut writer)? {
            return Ok(());
        }
        let was_running = kill(host, &key);
        return writer.write_all(&json_frame(&FromHost::Killed { was_running }));
    }
    if let Some(ToHost::Reap {
        token: given,
        protocol,
        keep,
    }) = first
    {
        if !admitted(&given, protocol, token, &mut writer)? {
            return Ok(());
        }
        let ended = reap(host, &keep);
        return writer.write_all(&json_frame(&FromHost::Reaped { ended }));
    }
    if let Some(ToHost::Snapshot {
        token: given,
        protocol,
        key,
    }) = first
    {
        if !admitted(&given, protocol, token, &mut writer)? {
            return Ok(());
        }
        return snapshot(host, &key, &mut writer);
    }
    if let Some(ToHost::Write {
        token: given,
        protocol,
        key,
    }) = first
    {
        if !admitted(&given, protocol, token, &mut writer)? {
            return Ok(());
        }
        let (KIND_BYTES, input) = read_frame(&mut reader)? else {
            return Ok(());
        };
        let running = lock(host)
            .sessions
            .get(&key)
            .is_some_and(|session| session.input.send(input).is_ok());
        return writer.write_all(&json_frame(&FromHost::Written { running }));
    }
    let Some(ToHost::Attach {
        token: given,
        protocol,
        key,
        cols,
        rows,
        shell,
    }) = first
    else {
        return Ok(());
    };
    if !admitted(&given, protocol, token, &mut writer)? {
        return Ok(());
    }
    reader.set_read_timeout(None)?;

    let (frames, outgoing) = channel::<Vec<u8>>();
    std::thread::spawn(move || {
        for frame in outgoing {
            if writer.write_all(&frame).is_err() {
                break;
            }
        }
        let _ = writer.shutdown(Shutdown::Both);
    });

    let me = attach_viewer(host, &key, cols, rows, &shell, frames)?;
    let result = serve_viewer(host, &key, me, &mut reader);

    if let Some(session) = lock(host).sessions.get_mut(&key)
        && session.viewer.as_ref().is_some_and(|viewer| viewer.id == me)
    {
        session.viewer = None;
    }

    result
}

/// Ends every terminal, then the host when it is the real one. Its info file is left to the app that
/// asked, which replaces it.
fn shut_down(host: &Shared) -> io::Result<()> {
    let exits = {
        let mut host = lock(host);
        for session in host.sessions.values_mut() {
            let _ = session.killer.kill();
        }
        host.exits
    };
    if exits {
        std::process::exit(0);
    }
    Ok(())
}

/// Whether a connection's first frame may go on: a wrong token gets no answer at all, another
/// protocol is told why.
fn admitted(given: &str, protocol: u32, token: &str, writer: &mut TcpStream) -> io::Result<bool> {
    if !same(given, token) {
        return Ok(false);
    }
    if protocol != PROTOCOL {
        let reason = format!("the terminal host speaks protocol {PROTOCOL}, not {protocol}");
        writer.write_all(&json_frame(&FromHost::Refused { reason }))?;
        return Ok(false);
    }

    Ok(true)
}

/// How long `kill` waits for a killed program to exit before answering anyway.
const KILL_WAIT: Duration = Duration::from_secs(2);

/// Ends the terminal at `key` and answers once it has: its waiting thread removes it and tells its
/// viewer it exited. Answering at the signal instead left a moment in which a Window was closed but
/// its terminal still showed as running.
fn kill(host: &Shared, key: &str) -> bool {
    let alive = match lock(host).sessions.get_mut(key) {
        Some(session) => {
            let _ = session.killer.kill();
            Arc::downgrade(&session.alive)
        }
        None => return false,
    };
    wait_ended(&alive, KILL_WAIT);
    true
}

/// Waits, at most `limit`, for the session `alive` belongs to to be dropped.
fn wait_ended(alive: &Weak<()>, limit: Duration) {
    let deadline = Instant::now() + limit;
    while alive.strong_count() > 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Answers with the terminal's recent output, copied under the lock and written after it.
fn snapshot(host: &Shared, key: &str, writer: &mut TcpStream) -> io::Result<()> {
    let copied = lock(host).sessions.get_mut(key).map(|session| {
        let size = session.master.get_size().unwrap_or_default();
        let answer = FromHost::Snapshot {
            running: true,
            written: session.written,
            rows: size.rows,
            cols: size.cols,
        };
        (answer, session.recent.make_contiguous().to_vec())
    });

    let Some((answer, recent)) = copied else {
        return writer.write_all(&json_frame(&FromHost::Snapshot {
            running: false,
            written: 0,
            rows: 0,
            cols: 0,
        }));
    };
    writer.write_all(&json_frame(&answer))?;
    writer.write_all(&frame(KIND_BYTES, &recent))
}

/// Ends every terminal whose key isn't in `keep`, and names them.
fn reap(host: &Shared, keep: &[String]) -> Vec<String> {
    let mut state = lock(host);
    let mut ended: Vec<String> = state
        .sessions
        .keys()
        .filter(|key| !keep.contains(key))
        .cloned()
        .collect();
    for key in &ended {
        if let Some(session) = state.sessions.get_mut(key) {
            let _ = session.killer.kill();
        }
    }
    ended.sort();

    ended
}

fn attach_viewer(
    host: &Shared,
    key: &str,
    cols: u16,
    rows: u16,
    shell: &Shell,
    frames: Sender<Vec<u8>>,
) -> io::Result<u64> {
    let mut state = lock(host);
    let started = !state.sessions.contains_key(key);
    if started {
        let session = spawn(host, key, shell, cols, rows);
        match session {
            Ok(session) => state.sessions.insert(key.to_owned(), session),
            Err(error) => {
                let reason = format!("could not start {}: {error}", shell.program);
                let _ = frames.send(json_frame(&FromHost::Refused { reason }));
                return Err(error);
            }
        };
    }

    let id = state.next_viewer;
    state.next_viewer += 1;

    let session = state
        .sessions
        .get_mut(key)
        .ok_or_else(|| io::Error::other("the terminal just exited"))?;
    let _ = session.master.resize(size(cols, rows));
    // The lock is held from this replay until the viewer is set, so no output is lost or sent twice.
    // Replacing the viewer ends the connection that was attached before.
    let _ = frames.send(json_frame(&FromHost::Attached { started }));
    if !session.recent.is_empty() {
        let _ = frames.send(frame(KIND_BYTES, session.recent.make_contiguous()));
    }
    session.viewer = Some(Viewer { id, frames });

    Ok(id)
}

fn serve_viewer(host: &Shared, key: &str, me: u64, reader: &mut TcpStream) -> io::Result<()> {
    loop {
        let (kind, payload) = read_frame(reader)?;
        let mut state = lock(host);
        let Some(session) = state.sessions.get_mut(key) else {
            return Ok(());
        };
        if session.viewer.as_ref().is_none_or(|viewer| viewer.id != me) {
            return Ok(());
        }

        if kind == KIND_BYTES {
            let _ = session.input.send(payload);
            continue;
        }
        match serde_json::from_slice::<ToHost>(&payload) {
            Ok(ToHost::Resize { cols, rows }) => {
                let _ = session.master.resize(size(cols, rows));
            }
            Ok(ToHost::Kill) => {
                let _ = session.killer.kill();
            }
            _ => {}
        }
    }
}

/// Starts the terminal and the threads that feed it, read it and wait on it. Called with the host
/// locked; the threads only lock it once they have something to say.
fn spawn(host: &Shared, key: &str, shell: &Shell, cols: u16, rows: u16) -> io::Result<Session> {
    let pair = native_pty_system()
        .openpty(size(cols, rows))
        .map_err(io::Error::other)?;
    let mut command = CommandBuilder::new(&shell.program);
    command.args(&shell.args);
    for (name, value) in &shell.env {
        command.env(name, value);
    }
    if let Some(cwd) = &shell.cwd {
        command.cwd(cwd);
    }

    let mut child = pair.slave.spawn_command(command).map_err(io::Error::other)?;
    // Dropping our copy of the slave lets the reader see EOF when the program exits.
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().map_err(io::Error::other)?;
    let mut writer = pair.master.take_writer().map_err(io::Error::other)?;

    // Its own thread, so a program that stops reading its input can't hold up the host.
    let (input, pending) = channel::<Vec<u8>>();
    std::thread::spawn(move || {
        for bytes in pending {
            if writer.write_all(&bytes).and_then(|()| writer.flush()).is_err() {
                break;
            }
        }
    });

    let (reading, owner) = (Arc::clone(host), key.to_owned());
    let reader_thread = std::thread::spawn(move || {
        let mut buffer = vec![0u8; 64 * 1024];
        while let Ok(read @ 1..) = reader.read(&mut buffer) {
            let output = &buffer[..read];
            let mut state = lock(&reading);
            let Some(session) = state.sessions.get_mut(&owner) else {
                continue;
            };

            session.recent.extend(output);
            session.written += output.len() as u64;
            let over = session.recent.len().saturating_sub(SCROLLBACK);
            session.recent.drain(..over);

            let reply = session.probes.feed(output);
            match &session.viewer {
                Some(viewer) => {
                    let _ = viewer.frames.send(frame(KIND_BYTES, output));
                }
                // With a viewer attached, its xterm answers.
                None if !reply.is_empty() => {
                    let _ = session.input.send(reply);
                }
                None => {}
            }
        }
    });

    let (waiting, owner) = (Arc::clone(host), key.to_owned());
    let killer = child.clone_killer();
    std::thread::spawn(move || {
        let code = child.wait().map(|status| status.exit_code() as i32).unwrap_or(-1);
        let ended = lock(&waiting).sessions.remove(&owner);
        // The last output reaches the viewer before it hears the terminal exited.
        let _ = reader_thread.join();
        if let Some(viewer) = ended.and_then(|session| session.viewer) {
            let _ = viewer.frames.send(json_frame(&FromHost::Exited { code }));
        }
    });

    Ok(Session {
        recent: VecDeque::new(),
        written: 0,
        probes: Probes::default(),
        master: pair.master,
        input,
        killer,
        viewer: None,
        alive: Arc::new(()),
    })
}

/// Answers the probes a program waits on while no xterm is attached to answer them: where the
/// cursor is, and what the terminal is. Holds its place between reads, so a probe split across two
/// reads is still seen.
#[derive(Default)]
pub struct Probes {
    state: ProbeState,
    params: Vec<u8>,
}

#[derive(Default)]
enum ProbeState {
    #[default]
    Text,
    Escape,
    Csi,
}

impl Probes {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut reply = Vec::new();
        for &byte in bytes {
            self.state = match self.state {
                ProbeState::Text if byte == 0x1b => ProbeState::Escape,
                ProbeState::Text => ProbeState::Text,
                ProbeState::Escape if byte == b'[' => {
                    self.params.clear();
                    ProbeState::Csi
                }
                ProbeState::Escape if byte == 0x1b => ProbeState::Escape,
                ProbeState::Escape => ProbeState::Text,
                ProbeState::Csi if (0x40..=0x7e).contains(&byte) => {
                    match (self.params.as_slice(), byte) {
                        (b"6", b'n') => reply.extend_from_slice(b"\x1b[1;1R"),
                        (b"" | b"0", b'c') => reply.extend_from_slice(b"\x1b[?1;2c"),
                        _ => {}
                    }
                    ProbeState::Text
                }
                ProbeState::Csi => {
                    if self.params.len() < 64 {
                        self.params.push(byte);
                    }
                    ProbeState::Csi
                }
            };
        }
        reply
    }
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows: rows.max(1),
        cols: cols.max(1),
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn random_token() -> io::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(io::Error::from)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn write_info(path: &Path, info: &Info) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("json.tmp");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    // The token opens every terminal, so only this user may read it.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);

    let mut file = options.open(&temporary)?;
    file.write_all(&serde_json::to_vec(info)?)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&temporary, path)
}
