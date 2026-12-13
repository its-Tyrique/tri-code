//! The stdio bridge, run as agents run it: the desktop executable with `--mcp`, talking to a stand-in
//! Agent Listener.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Runs the bridge with `env`, sends it `lines`, and returns its answers once stdin closes.
fn bridge(env: &[(&str, &str)], lines: &[&str]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_desktop"))
        .arg("--mcp")
        .env_remove("TRICODE_URL")
        .env_remove("TRICODE_TOKEN")
        .envs(env.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    let mut stdin = child.stdin.take().unwrap();
    for line in lines {
        writeln!(stdin, "{line}").unwrap();
    }
    drop(stdin);

    let answers = BufReader::new(child.stdout.take().unwrap())
        .lines()
        .map(|line| serde_json::from_str(&line.unwrap()).unwrap())
        .collect();
    assert!(child.wait().unwrap().success());
    answers
}

/// A stand-in Agent Listener that answers every POST with the request's Authorization header and body.
async fn listener() -> String {
    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = socket.accept().await.unwrap();
            tokio::spawn(async move {
                let mut request = Vec::new();
                let mut buffer = [0; 4096];
                let (head, body) = loop {
                    let read = stream.read(&mut buffer).await.unwrap();
                    request.extend_from_slice(&buffer[..read]);
                    let text = String::from_utf8_lossy(&request).to_string();
                    if let Some((head, body)) = text.split_once("\r\n\r\n") {
                        let length: usize = head
                            .lines()
                            .find_map(|line| line.to_lowercase().strip_prefix("content-length: ").map(str::to_string))
                            .and_then(|length| length.trim().parse().ok())
                            .unwrap_or(0);
                        if body.len() >= length {
                            break (head.to_string(), body.to_string());
                        }
                    }
                };
                let message: Value = serde_json::from_str(&body).unwrap();
                let authorization = head.lines().find_map(|line| {
                    line.to_lowercase()
                        .starts_with("authorization:")
                        .then(|| line[14..].trim().to_string())
                });
                let answer =
                    json!({ "jsonrpc": "2.0", "id": message["id"], "result": { "authorization": authorization } })
                        .to_string();
                let response = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}",
                    answer.len()
                );
                stream.write_all(response.as_bytes()).await.unwrap();
            });
        }
    });
    url
}

#[tokio::test]
async fn in_a_tri_code_terminal_it_passes_each_message_on_with_the_terminal_token() {
    let url = listener().await;

    let answers = tokio::task::spawn_blocking(move || {
        bridge(
            &[("TRICODE_URL", &url), ("TRICODE_TOKEN", "window-token")],
            &[r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#],
        )
    })
    .await
    .unwrap();

    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0]["id"], 1);
    assert_eq!(answers[0]["result"]["authorization"], "Bearer window-token");
}

#[test]
fn outside_a_tri_code_terminal_it_has_no_tools_and_says_why() {
    let answers = bridge(
        &[],
        &[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        ],
    );

    let initialize = answers.iter().find(|answer| answer["id"] == 1).unwrap();
    assert_eq!(
        initialize["result"]["instructions"],
        "Not in a tri-code terminal, so there are no tools here."
    );
    let list = answers.iter().find(|answer| answer["id"] == 2).unwrap();
    assert_eq!(list["result"]["tools"], json!([]));
    assert_eq!(answers.len(), 2);
}

#[tokio::test]
async fn an_app_that_is_not_running_is_an_error_for_the_call() {
    let free = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", free.local_addr().unwrap());
    drop(free);

    let answers = tokio::task::spawn_blocking(move || {
        bridge(
            &[("TRICODE_URL", &url), ("TRICODE_TOKEN", "window-token")],
            &[r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#],
        )
    })
    .await
    .unwrap();

    assert_eq!(answers[0]["id"], 3);
    assert!(
        answers[0]["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("tri-code isn't answering")
    );
}
