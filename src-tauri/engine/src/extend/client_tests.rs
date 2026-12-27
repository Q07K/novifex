//! The server for these tests is this test program itself, started again with only one test, which then speaks MCP.

use super::*;
use crate::testing::Temp;
use std::net::{TcpListener, TcpStream};

const SOON: Duration = Duration::from_secs(20);

/// A server that this program can start.
pub fn fake(name: &str, how: &str) -> McpServer {
    let program = std::env::current_exe().unwrap();
    McpServer {
        name: name.into(),
        command: Some(program.to_string_lossy().into()),
        args: [
            "extend::client::tests::speaks_mcp",
            "--exact",
            "--nocapture",
        ]
        .map(str::to_string)
        .to_vec(),
        env: [("NOVIFEX_FAKE_MCP".to_string(), how.to_string())].into(),
        ..Default::default()
    }
}

/// Not a test. It is a server when `fake` starts it, and does nothing otherwise.
#[test]
fn speaks_mcp() {
    let Ok(how) = std::env::var("NOVIFEX_FAKE_MCP") else {
        return;
    };
    eprintln!("\x1b[32mhello from the fake\x1b[0m");
    if how == "silent" {
        std::thread::sleep(SOON * 3);
    }
    if how == "broken" {
        eprintln!("cannot find the module x");
        std::process::exit(7);
    }
    let answer = |id: &Value, result: Value| {
        let mut out = std::io::stdout();
        let message = json!({"jsonrpc": "2.0", "id": id, "result": result});
        writeln!(out, "{message}")
            .and_then(|()| out.flush())
            .unwrap();
    };
    let tool = |name: &str, about: &str, needs: &[&str]| json!({"name": name, "description": about, "inputSchema": {"type": "object", "required": needs}});
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let ask: Value = serde_json::from_str(&line).unwrap();
        let (id, given) = (&ask["id"], &ask["params"]);
        match ask["method"].as_str().unwrap_or_default() {
            "initialize" => {
                // News and requests in between must not confuse anyone.
                println!(
                    "just some words\n{}",
                    json!({"jsonrpc": "2.0", "method": "notifications/message", "params": {}})
                );
                println!("{}", json!({"jsonrpc": "2.0", "id": "p", "method": "ping"}));
                answer(
                    id,
                    json!({"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}, "serverInfo": {"name": "fake"}}),
                );
            }
            "tools/list" if given["cursor"].is_null() => {
                let tools = [
                    tool("echo", "Says it again. More words.", &["text"]),
                    tool("env", "Lists variables.", &[]),
                    tool("", "Nobody can call it.", &[]),
                ];
                answer(id, json!({"tools": tools, "nextCursor": "2"}));
            }
            "tools/list" => {
                let tools = [
                    tool("hang", "Never answers.", &[]),
                    tool("die", "Ends the program.", &[]),
                    tool("count", "Counts calls.", &[]),
                ];
                answer(id, json!({"tools": tools}));
            }
            "tools/call" => {
                static CALLS: AtomicU64 = AtomicU64::new(0);
                let count = CALLS.fetch_add(1, Ordering::Relaxed) + 1;
                let text = match given["name"].as_str().unwrap() {
                    "echo" => given["arguments"]["text"].as_str().unwrap().to_string(),
                    "env" => std::env::vars_os()
                        .map(|(k, _)| k.to_string_lossy().into_owned() + "\n")
                        .collect(),
                    "count" => count.to_string(),
                    "die" => {
                        eprintln!("it hurts");
                        std::process::exit(3)
                    }
                    _ => continue,
                };
                let failed = text == "fail";
                answer(
                    id,
                    json!({"content": [{"type": "text", "text": text}, {"type": "image", "mimeType": "image/png", "data": "AAAA"}], "isError": failed}),
                );
            }
            _ => {}
        }
    }
    std::process::exit(0);
}

fn open(how: &str, limit: Duration, log: &Arc<Log>, stop: &Stop) -> Result<Client, String> {
    Client::open(
        &fake("x", how),
        std::env::temp_dir().as_path(),
        log,
        limit,
        stop,
    )
}

#[test]
fn starts_a_program_and_uses_its_tools() {
    let (log, stop) = (Arc::default(), Stop::default());
    let client = open("good", SOON, &log, &stop).unwrap();
    let tools = client.tools(SOON, &stop).unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["echo", "env", "hang", "die", "count"]);
    let echo = |text: &str| {
        client
            .call("echo", &json!({"text": text}), SOON, &stop)
            .unwrap()
    };
    assert_eq!(
        echo("한글\n\"a\""),
        (
            true,
            "한글\n\"a\"\n[image image/png, which cannot be shown here]".into()
        )
    );
    assert!(!echo("fail").0);
    // More than a pipe holds at once.
    let long = "x".repeat(300_000);
    assert!(echo(&long).1.starts_with(&long));
    let names = client.call("env", &json!({}), SOON, &stop).unwrap().1;
    assert!(
        names.contains("NOVIFEX_FAKE_MCP") && !names.lines().any(crate::exec::is_secret),
        "{names}"
    );
    let printed = log.end(1000);
    assert!(
        printed.contains("just some words")
            && printed.contains("hello from the fake")
            && !printed.contains('\u{1b}')
    );
}

/// The test above again, now with a key around.
#[test]
fn keys_of_this_computer_stay_here() {
    let ran = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "extend::client::tests::starts_a_program_and_uses_its_tools",
            "--exact",
        ])
        .env("SOME_API_KEY", "x")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stdout);
    assert!(ran.status.success() && said.contains("1 passed"), "{said}");
}

#[test]
fn nothing_waits_longer_than_its_limit() {
    let since = Instant::now();
    let (log, stop, short) = (Arc::default(), Stop::default(), Duration::from_secs(1));
    let why = open("silent", short, &log, &stop).err().unwrap();
    assert!(why.contains("within 1 seconds"), "{why}");

    let client = open("good", SOON, &log, &stop).unwrap();
    let why = client.call("hang", &json!({}), short, &stop).unwrap_err();
    assert!(why.contains("was ended") && !client.alive(), "{why}");

    // The person stops the work. The server is fine and stays.
    let client = open("good", SOON, &log, &stop).unwrap();
    std::thread::scope(|both| {
        both.spawn(|| {
            std::thread::sleep(short / 2);
            stop.press();
        });
        assert!(client.call("hang", &json!({}), SOON, &stop).is_err());
    });
    assert!(client.alive());
    let again = client.call("echo", &json!({"text": "a"}), SOON, &Stop::default());
    assert!(again.unwrap().1.starts_with('a'));
    assert!(since.elapsed() < SOON);
}

#[test]
fn says_how_a_program_ended() {
    let (log, stop) = (Arc::default(), Stop::default());
    let why = open("broken", SOON, &log, &stop).err().unwrap();
    // The fake is a test itself, and what that prints can come later.
    let said = log.end(500);
    assert!(
        why.contains("exit code 7") && said.contains("cannot find the module x"),
        "{why} {said}"
    );
    let client = open("good", SOON, &log, &stop).unwrap();
    let why = client.call("die", &json!({}), SOON, &stop).unwrap_err();
    assert!(why.contains("exit code 3") && !client.alive(), "{why}");
}

#[test]
fn only_programs_of_this_computer_are_started() {
    let temp = Temp::new();
    let ending = if cfg!(windows) { ".cmd" } else { "" };
    temp.write(&format!("tool{ending}"), "echo hi");
    let dir = temp.path().to_string_lossy().into_owned();
    let found = find("tool", Some(dir.clone().into())).unwrap();
    assert!(found.starts_with(temp.path()) && found.is_file());
    assert_eq!(
        find(&format!("{dir}/tool{ending}"), None).unwrap(),
        PathBuf::from(format!("{dir}/tool{ending}"))
    );
    assert!(
        find("./tool", Some(dir.into()))
            .unwrap_err()
            .contains("not a full path")
    );
    assert!(
        find("tool", Some(".".into()))
            .unwrap_err()
            .contains("no program")
    );
}

#[cfg(windows)]
#[test]
fn starts_the_small_scripts_of_node_too() {
    let temp = Temp::new();
    // npx and most other programs of node are scripts like this one.
    let program = std::env::current_exe().unwrap();
    temp.write(
        "tool.cmd",
        &format!("@ECHO off\r\n\"{}\" %*\r\n", program.display()),
    );
    let mut server = fake("x", "good");
    server.command = Some("tool".into());
    server
        .env
        .insert("PATH".into(), temp.path().to_string_lossy().into());
    let (log, stop) = (Arc::default(), Stop::default());
    let client = Client::open(&server, temp.path(), &log, SOON, &stop).unwrap();
    assert_eq!(client.tools(SOON, &stop).unwrap().len(), 5);
}

/// Answers one request after the other and keeps what it got: the first line, the headers and the body.
fn web(
    answers: Vec<(u16, &'static str, String)>,
) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/mcp", listener.local_addr().unwrap());
    let one = |mut stream: TcpStream, (status, kind, body): (u16, &str, String)| {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let (mut seen, mut length) = (String::new(), 0);
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if let Some(n) = line.strip_prefix("Content-Length: ") {
                length = n.trim().parse().unwrap();
            }
            seen.push_str(&line);
            if line.trim().is_empty() {
                break;
            }
        }
        let mut sent = vec![0; length];
        reader.read_exact(&mut sent).unwrap();
        seen.push_str(&String::from_utf8(sent).unwrap());
        // A stream stays open after the answer.
        let end = if kind == "text/event-stream" {
            String::new()
        } else {
            format!("Content-Length: {}\r\n", body.len())
        };
        write!(
            stream,
            "HTTP/1.1 {status} X\r\nContent-Type: {kind}\r\nMcp-Session-Id: s1\r\n{end}\r\n{body}"
        )
        .unwrap();
        (seen, stream)
    };
    let server = std::thread::spawn(move || {
        let done: Vec<_> = answers
            .into_iter()
            .map(|answer| one(listener.accept().unwrap().0, answer))
            .collect();
        done.into_iter().map(|(seen, _)| seen).collect()
    });
    (url, server)
}

#[test]
fn reaches_a_server_over_http() {
    let hello = json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": "2025-06-18"}});
    let tools = json!({"jsonrpc": "2.0", "id": 2, "result": {"tools": [{"name": "a"}]}});
    let stream = format!(
        ": hi\r\n\r\nevent: message\r\ndata: {}\r\n\r\ndata: {tools}\n\n",
        json!({"method": "notifications/progress"})
    );
    let error =
        json!({"jsonrpc": "2.0", "id": 3, "error": {"code": -1, "message": "No such thing"}});
    let (url, server) = web(vec![
        (200, "application/json", hello.to_string()),
        (202, "text/plain", String::new()),
        (200, "text/event-stream", stream),
        (400, "application/json", error.to_string()),
        (404, "text/plain", "gone".into()),
    ]);
    let ask = McpServer {
        name: "web".into(),
        url: Some(url),
        headers: [("Authorization".to_string(), "Bearer k".to_string())].into(),
        ..Default::default()
    };
    let (log, stop) = (Arc::default(), Stop::default());
    let client = Client::open(&ask, "".as_ref(), &log, SOON, &stop).unwrap();
    assert_eq!(client.tools(SOON, &stop).unwrap()[0].name, "a");
    let call = || client.call("a", &json!({}), SOON, &stop).unwrap_err();
    assert!(call().contains("No such thing"));
    assert!(call().contains("ended the session") && !client.alive());
    let seen = server.join().unwrap();
    assert!(
        seen[0].starts_with("POST /mcp ")
            && seen[0].contains("Accept: application/json, text/event-stream")
    );
    assert!(
        seen.iter().all(|s| s.contains("Authorization: Bearer k"))
            && !seen[0].contains("Mcp-Session-Id")
    );
    assert!(
        seen[2].contains("Mcp-Session-Id: s1")
            && seen[2].contains("MCP-Protocol-Version: 2025-06-18")
    );

    let (url, _server) = web(vec![(401, "text/plain", "no".into())]);
    let ask = McpServer {
        url: Some(url),
        ..ask
    };
    let why = Client::open(&ask, "".as_ref(), &log, SOON, &stop)
        .err()
        .unwrap();
    assert!(why.contains("wants a key"), "{why}");
}
