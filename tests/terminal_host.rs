use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

use app::services::terminal_host::{self, Shell, ToHost};
use app::services::terminals::{Attachment, Event, Terminals, login_shell};

/// A host served in-process, and a client that finds it through its own info file.
fn host() -> Terminals {
    let info = terminal_host::serve().expect("the host starts");
    let folder = std::env::temp_dir().join(format!("tri-code-host-{}-{}", std::process::id(), info.port));
    std::fs::create_dir_all(&folder).unwrap();
    let info_file = folder.join("terminal-host.json");
    let json = serde_json::json!({ "port": info.port, "token": info.token });
    std::fs::write(&info_file, json.to_string()).unwrap();

    // Never launched: the host is already there.
    Terminals::new(info_file, PathBuf::from("/nonexistent"))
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
