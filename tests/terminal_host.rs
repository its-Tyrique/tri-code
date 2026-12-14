use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

use app::services::execution::login_shell;
use app::services::terminal_host::{self, Shell, ToHost};
use app::services::terminals::{Attachment, Event, Terminals};

fn host() -> Terminals {
    app::testing::terminal_host()
}

async fn output_until(terminal: &mut Attachment, needle: &str) -> String {
    let mut seen = String::new();
    let wait = async {
        while let Some(event) = terminal.events.recv().await {
            if let Event::Output(bytes) = event {
                seen.push_str(&String::from_utf8_lossy(&bytes));
                if seen.contains(needle) {
                    return;
                }
            }
        }
    };
    let found = tokio::time::timeout(Duration::from_secs(15), wait).await;

    assert!(
        found.is_ok() && seen.contains(needle),
        "{needle:?} never came: {seen:?}"
    );
    seen
}

#[laravel::test]
async fn a_terminal_outlives_its_app_and_comes_back_with_its_output() {
    let terminals = host();

    let mut first = terminals.attach("main", login_shell(None), 80, 24).await.unwrap();
    assert!(first.started);
    // The shell's echo of the line typed can't contain the answer, only its output can.
    first.write(b"echo marker-$((40+2))\r").await.unwrap();
    output_until(&mut first, "marker-42").await;
    drop(first);

    let mut again = terminals.attach("main", login_shell(None), 80, 24).await.unwrap();
    assert!(!again.started);
    output_until(&mut again, "marker-42").await;
    again.kill().await.unwrap();
}

#[laravel::test]
async fn output_while_detached_is_replayed_on_the_next_attach() {
    let terminals = host();

    let mut first = terminals.attach("main", login_shell(None), 80, 24).await.unwrap();
    first.write(b"sleep 1; echo later-$((1+1))\r").await.unwrap();
    drop(first);
    tokio::time::sleep(Duration::from_secs(3)).await;

    let mut again = terminals.attach("main", login_shell(None), 80, 24).await.unwrap();
    output_until(&mut again, "later-2").await;
    again.kill().await.unwrap();
}

#[laravel::test]
async fn terminals_with_different_keys_are_different_shells() {
    let terminals = host();

    let mut one = terminals.attach("one", login_shell(None), 80, 24).await.unwrap();
    let mut two = terminals.attach("two", login_shell(None), 80, 24).await.unwrap();

    assert!(one.started && two.started);
    one.kill().await.unwrap();
    two.kill().await.unwrap();
}

#[laravel::test]
async fn a_new_attach_takes_the_terminal_from_the_last_one() {
    let terminals = host();

    let mut first = terminals.attach("main", login_shell(None), 80, 24).await.unwrap();
    let mut second = terminals.attach("main", login_shell(None), 80, 24).await.unwrap();

    let ended = tokio::time::timeout(Duration::from_secs(5), async {
        while first.events.recv().await.is_some() {}
    })
    .await;
    assert!(ended.is_ok(), "the first attachment was not let go");
    second.kill().await.unwrap();
}

#[laravel::test]
async fn killing_a_terminal_ends_it_and_its_key_starts_fresh() {
    let terminals = host();

    let mut terminal = terminals.attach("main", login_shell(None), 80, 24).await.unwrap();
    terminal.kill().await.unwrap();
    let exited = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            match terminal.events.recv().await {
                Some(Event::Exited(_)) | None => return,
                Some(Event::Output(_)) => {}
            }
        }
    })
    .await;
    assert!(exited.is_ok(), "the terminal did not exit");

    let mut fresh = terminals.attach("main", login_shell(None), 80, 24).await.unwrap();
    assert!(fresh.started);
    fresh.kill().await.unwrap();
}

#[laravel::test]
fn a_wrong_token_gets_no_terminal() {
    let info = terminal_host::serve().unwrap();
    let mut stream = TcpStream::connect(("127.0.0.1", info.port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();

    let attach = ToHost::Attach {
        token: "wrong".into(),
        protocol: terminal_host::PROTOCOL,
        key: "main".into(),
        cols: 80,
        rows: 24,
        shell: Shell {
            program: "/bin/sh".into(),
            args: vec![],
            cwd: None,
            env: vec![],
        },
    };
    stream.write_all(&terminal_host::json_frame(&attach)).unwrap();

    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    assert!(answer.is_empty());
}

#[laravel::test]
fn probes_are_answered_while_nobody_is_attached() {
    let mut probes = terminal_host::Probes::default();

    assert_eq!(probes.feed(b"hello\x1b[6n"), b"\x1b[1;1R");
    assert_eq!(probes.feed(b"\x1b[c"), b"\x1b[?1;2c");
    assert_eq!(probes.feed(b"\x1b[31mred\x1b[0m"), b"");
    assert_eq!(probes.feed(b"\x1b"), b"");
    assert_eq!(probes.feed(b"[6"), b"");
    assert_eq!(probes.feed(b"n"), b"\x1b[1;1R");
}

#[laravel::test]
async fn a_terminal_starts_in_the_folder_it_is_given() {
    let terminals = host();
    let folder = std::env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("tri-code-cwd-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();

    let mut terminal = terminals
        .attach("in-folder", login_shell(Some(folder.to_str().unwrap())), 80, 24)
        .await
        .unwrap();
    terminal.write(b"echo \"cwd=$(pwd)=\"\r").await.unwrap();
    output_until(&mut terminal, &format!("cwd={}=", folder.display())).await;
    terminal.kill().await.unwrap();
}

async fn exited(terminal: &mut Attachment) -> bool {
    let wait = async {
        loop {
            match terminal.events.recv().await {
                Some(Event::Exited(_)) | None => return,
                Some(Event::Output(_)) => {}
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), wait).await.is_ok()
}

#[laravel::test]
async fn killing_a_running_terminal_by_its_key_ends_it() {
    let terminals = host();
    let mut terminal = terminals.attach("doomed", login_shell(None), 80, 24).await.unwrap();

    assert!(terminals.kill("doomed").await.unwrap());
    assert!(exited(&mut terminal).await, "the terminal did not exit");

    let mut fresh = terminals.attach("doomed", login_shell(None), 80, 24).await.unwrap();
    assert!(fresh.started);
    fresh.kill().await.unwrap();
}

#[laravel::test]
async fn killing_a_key_with_no_terminal_starts_nothing() {
    let terminals = host();

    assert!(!terminals.kill("nobody").await.unwrap());
    assert!(!terminals.kill("nobody").await.unwrap());

    let mut first = terminals.attach("nobody", login_shell(None), 80, 24).await.unwrap();
    assert!(first.started, "a kill left a terminal behind");
    first.kill().await.unwrap();
}

#[laravel::test]
async fn killing_with_no_host_running_launches_none() {
    let folder = std::env::temp_dir().join(format!("tri-code-no-host-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let info_file = folder.join("terminal-host.json");
    let _ = std::fs::remove_file(&info_file);
    // A launch would fail on this program, and leave no info file.
    let terminals = Terminals::new(info_file.clone(), PathBuf::from("/nonexistent"));

    assert!(!terminals.kill("project-1").await.unwrap());
    assert!(!info_file.exists());
}

#[laravel::test]
async fn reaping_ends_every_terminal_not_kept_and_starts_none() {
    let terminals = host();
    let mut kept = terminals.attach("window-1", login_shell(None), 80, 24).await.unwrap();
    let mut gone = terminals.attach("window-2", login_shell(None), 80, 24).await.unwrap();
    let mut old = terminals.attach("project-7", login_shell(None), 80, 24).await.unwrap();

    let ended = terminals
        .reap(vec!["window-1".into(), "window-9".into()])
        .await
        .unwrap();

    assert_eq!(ended, ["project-7", "window-2"]);
    assert!(exited(&mut gone).await, "an unlisted terminal did not exit");
    assert!(exited(&mut old).await, "an unlisted terminal did not exit");

    // A listed key with no terminal is not started by the reap.
    let mut nine = terminals.attach("window-9", login_shell(None), 80, 24).await.unwrap();
    assert!(nine.started);
    nine.kill().await.unwrap();

    kept.write(b"echo still-$((40+2))\r").await.unwrap();
    output_until(&mut kept, "still-42").await;
    kept.kill().await.unwrap();
}

#[laravel::test]
async fn reaping_with_no_host_running_launches_none() {
    let folder = std::env::temp_dir().join(format!("tri-code-no-host-reap-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let info_file = folder.join("terminal-host.json");
    let _ = std::fs::remove_file(&info_file);
    let terminals = Terminals::new(info_file.clone(), PathBuf::from("/nonexistent"));

    assert!(terminals.reap(Vec::new()).await.unwrap().is_empty());
    assert!(!info_file.exists());
}

#[laravel::test]
async fn a_host_of_another_version_is_stopped_and_a_new_one_takes_over() {
    let old = terminal_host::serve().unwrap();
    let folder = std::env::temp_dir().join(format!("tri-code-takeover-{}-{}", std::process::id(), old.port));
    std::fs::create_dir_all(&folder).unwrap();
    let info_file = folder.join("terminal-host.json");
    let other_version = terminal_host::Info {
        protocol: terminal_host::PROTOCOL + 1,
        pid: 0,
        ..old.clone()
    };
    std::fs::write(&info_file, serde_json::to_vec(&other_version).unwrap()).unwrap();
    let mut before = attach_directly(&old, "main").await;

    let terminals = Terminals::new(info_file.clone(), PathBuf::from(env!("CARGO_BIN_EXE_desktop")));
    let mut after = terminals.attach("main", login_shell(None), 80, 24).await.unwrap();

    assert!(after.started, "the new host starts the terminal afresh");
    assert!(exited(&mut before).await, "the old host's terminal ended");
    let info: terminal_host::Info = serde_json::from_slice(&std::fs::read(&info_file).unwrap()).unwrap();
    assert_eq!(info.protocol, terminal_host::PROTOCOL);
    assert_ne!(info.port, old.port);
    after.kill().await.unwrap();
}

#[laravel::test]
fn shutdown_needs_the_hosts_token() {
    let info = terminal_host::serve().unwrap();
    let mut stream = TcpStream::connect(("127.0.0.1", info.port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();

    let shutdown = ToHost::Shutdown { token: "wrong".into() };
    stream.write_all(&terminal_host::json_frame(&shutdown)).unwrap();
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);

    assert!(answer.is_empty());
    assert!(TcpStream::connect(("127.0.0.1", info.port)).is_ok());
}

#[test]
fn an_info_file_from_before_versions_is_protocol_one() {
    let info: terminal_host::Info = serde_json::from_str(r#"{"port":7000,"token":"t"}"#).unwrap();

    assert_eq!((info.protocol, info.pid), (1, 0));
}

/// A terminal on `info`'s host, attached as the app of that host's version did.
async fn attach_directly(info: &terminal_host::Info, key: &str) -> Attachment {
    let folder = std::env::temp_dir().join(format!("tri-code-direct-{}-{}", std::process::id(), info.port));
    std::fs::create_dir_all(&folder).unwrap();
    let info_file = folder.join("terminal-host.json");
    std::fs::write(&info_file, serde_json::to_vec(info).unwrap()).unwrap();
    let terminals = Terminals::new(info_file, PathBuf::from("/nonexistent"));

    terminals.attach(key, login_shell(None), 80, 24).await.unwrap()
}
