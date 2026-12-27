//! Nothing that the agent started may go on when the program is gone, however that happened.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const COMMAND: &str = "(while true; do echo x >> beat; sleep 0.05; done) & sleep 60";

/// A model that only wants to run this command.
fn model() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || answer(stream));
        }
    });
    address
}

fn answer(mut stream: TcpStream) -> Option<()> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let (mut first, mut length) = (String::new(), 0);
    reader.read_line(&mut first).ok()?;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let line = line.trim().to_lowercase();
        if line.is_empty() {
            break;
        }
        if let Some(value) = line.strip_prefix("content-length:") {
            length = value.trim().parse().ok()?;
        }
    }
    reader.read_exact(&mut vec![0; length]).ok()?;
    let (kind, body) = if first.contains("/models") {
        let list = serde_json::json!({"data": [{"id": "fake", "max_model_len": 32768}]});
        ("application/json", list.to_string())
    } else {
        let arguments = serde_json::json!({"command": COMMAND}).to_string();
        let call = serde_json::json!({"index": 0, "id": "x", "type": "function", "function": {"name": "run", "arguments": arguments}});
        let part = |delta, end| serde_json::json!({"choices": [{"index": 0, "delta": delta, "finish_reason": end}]});
        let call = part(serde_json::json!({"tool_calls": [call]}), None::<&str>);
        let end = part(serde_json::json!({}), Some("tool_calls"));
        (
            "text/event-stream",
            format!("data: {call}\n\ndata: {end}\n\ndata: [DONE]\n\n"),
        )
    };
    let size = body.len();
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n{body}"
    )
    .ok()
}

fn size(folder: &Path) -> u64 {
    std::fs::metadata(folder.join("beat")).map_or(0, |about| about.len())
}

/// Starts the program in a new folder and waits until its command writes.
fn at_work(name: &str) -> (PathBuf, Child) {
    let temp = std::env::temp_dir().join(format!("novifex-ends-{name}-{}", std::process::id()));
    let folder = temp.join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_novifex"))
        .args([
            "run",
            "--yes",
            "--model",
            "fake",
            "--server",
            &model(),
            "go",
        ])
        .env("NOVIFEX_HOME", temp.join("home"))
        .current_dir(&folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let since = Instant::now();
    while size(&folder) == 0 {
        assert!(
            since.elapsed() < Duration::from_secs(30),
            "the command runs"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    (temp, child)
}

fn check_quiet(temp: &Path) {
    std::thread::sleep(Duration::from_millis(500));
    let before = size(&temp.join("work"));
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(size(&temp.join("work")), before, "the command still runs");
    std::fs::remove_dir_all(temp).unwrap();
}

#[test]
fn a_crash_leaves_nothing_running() {
    let (temp, mut child) = at_work("crash");
    child.kill().unwrap();
    child.wait().unwrap();
    check_quiet(&temp);
}

/// The app sees that the engine is gone, because nobody else holds its pipe. Others cannot read what it keeps.
#[test]
fn the_app_notices_a_crash_at_once() {
    let home = std::env::temp_dir().join(format!("novifex-ends-serve-{}", std::process::id()));
    let mut child = Command::new(env!("CARGO_BIN_EXE_novifex"))
        .arg("serve")
        .env("NOVIFEX_HOME", &home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    // It answers, so it is up.
    child.stdin.as_mut().unwrap().write_all(b"?\n").unwrap();
    let mut from = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    from.read_line(&mut line).unwrap();
    assert!(line.contains("does not understand"), "{line}");
    let since = Instant::now();
    child.kill().unwrap();
    from.read_to_string(&mut line).unwrap();
    child.wait().unwrap();
    assert!(since.elapsed() < Duration::from_secs(2));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&home).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }
    let _ = std::fs::remove_dir_all(&home);
}

/// Ctrl+C in a terminal goes to all that belong to it, and `kill` only to this one.
#[cfg(unix)]
#[test]
fn a_signal_leaves_nothing_running() {
    for signal in ["INT", "TERM", "HUP"] {
        let (temp, mut child) = at_work(signal);
        let sent = Command::new("kill")
            .args(["-s", signal, &child.id().to_string()])
            .status();
        assert!(sent.unwrap().success());
        child.wait().unwrap();
        check_quiet(&temp);
    }
}
