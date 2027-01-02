//! Helpers for tests.

use crate::exec::Folder;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// A folder that is gone after the test.
pub struct Temp(PathBuf);

impl Temp {
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        loop {
            let name = format!(
                "novifex-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let path = std::env::temp_dir().join(name);
            match std::fs::create_dir(&path) {
                // An earlier program with the same number left it behind.
                Err(why) if why.kind() == std::io::ErrorKind::AlreadyExists => {}
                made => {
                    made.unwrap();
                    // Its real name, as a chat has it. GitHub gives the short one, `RUNNER~1`.
                    return Self(Folder::open(&path).unwrap().root().into());
                }
            }
        }
    }

    /// A folder that another program has made for its tests.
    pub fn at(path: PathBuf) -> Self {
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    pub fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).unwrap()
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Makes a link to a folder, if the system lets us.
pub fn link(to: &Path, at: &Path) -> bool {
    #[cfg(unix)]
    return std::os::unix::fs::symlink(to, at).is_ok();
    // A junction needs no special right, unlike a symbolic link.
    #[cfg(windows)]
    return std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([at, to])
        .output()
        .is_ok_and(|o| o.status.success());
}

/// A model server that answers with prepared replies, one for each request.
pub struct FakeModel {
    pub address: String,
    /// The requests as they arrived.
    pub seen: Arc<Mutex<Vec<Value>>>,
}

/// One prepared answer.
#[derive(Clone, Debug)]
pub enum Say {
    Text(&'static str),
    /// Says it after a moment.
    Late(&'static str),
    /// Reaches the length limit after these words.
    Cut(&'static str),
    /// Tool name and arguments, one or more.
    Calls(Vec<(&'static str, Value)>),
    /// A status and a message.
    Error(u16, &'static str),
    /// Hangs up after these words.
    Broken(&'static str),
    /// Writes a word and then nothing until the other side hangs up.
    Hang,
}

impl FakeModel {
    /// When the replies run out, every further request gets the last one again.
    pub fn new(window: u32, replies: Vec<Say>) -> Self {
        Self::made_by("somebody", window, replies)
    }

    /// The same behind the name of a real program, for example "vllm".
    pub fn made_by(maker: &'static str, window: u32, replies: Vec<Say>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/v1", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&seen);
        std::thread::spawn(move || {
            let mut replies = VecDeque::from(replies);
            for stream in listener.incoming().flatten() {
                let Some((path, body)) = read_request(&stream) else {
                    continue;
                };
                if path.ends_with("/models") {
                    let model = json!({"id": "fake", "owned_by": maker, "max_model_len": window});
                    let list = json!({ "data": [model] });
                    respond(&stream, 200, "application/json", &list.to_string());
                } else if path.ends_with("/chat/completions") {
                    kept.lock().unwrap().push(body);
                    let say = if replies.len() > 1 {
                        replies.pop_front().unwrap()
                    } else {
                        replies[0].clone()
                    };
                    std::thread::spawn(move || answer(stream, say));
                } else {
                    respond(&stream, 404, "application/json", "{}");
                }
            }
        });
        Self { address, seen }
    }
}

fn read_request(stream: &TcpStream) -> Option<(String, Value)> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let path = line.split(' ').nth(1)?.to_string();
    let mut length = 0;
    loop {
        line.clear();
        reader.read_line(&mut line).ok()?;
        if line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().ok()?;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    Some((path, serde_json::from_slice(&body).unwrap_or(Value::Null)))
}

fn respond(mut stream: &TcpStream, status: u16, kind: &str, body: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

fn answer(mut stream: TcpStream, say: Say) {
    let event = |delta: Value, end: Value| {
        format!(
            "data: {}\n\n",
            json!({"choices": [{"index": 0, "delta": delta, "finish_reason": end}]})
        )
    };
    let say = match say {
        Say::Late(text) => {
            std::thread::sleep(std::time::Duration::from_millis(400));
            Say::Text(text)
        }
        other => other,
    };
    let events = match say {
        Say::Late(_) => unreachable!(),
        Say::Text(text) => {
            event(json!({"content": text}), Value::Null) + &event(json!({}), json!("stop"))
        }
        Say::Cut(text) => {
            event(json!({"content": text}), Value::Null) + &event(json!({}), json!("length"))
        }
        Say::Calls(calls) => {
            let calls: Vec<Value> = calls
                .into_iter()
                .enumerate()
                .map(|(n, (name, arguments))| {
                    // A text goes out as it is, to test arguments that are not JSON.
                    let arguments = arguments.as_str().map_or_else(|| arguments.to_string(), str::to_string);
                    json!({"index": n, "id": format!("x{n}"), "type": "function", "function": {"name": name, "arguments": arguments}})
                })
                .collect();
            event(json!({"tool_calls": calls}), Value::Null)
                + &event(json!({}), json!("tool_calls"))
        }
        Say::Error(status, message) => {
            return respond(
                &stream,
                status,
                "application/json",
                &json!({"error": {"message": message}}).to_string(),
            );
        }
        Say::Broken(_) | Say::Hang => {
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n"
            );
            let (text, hangs) = match say {
                Say::Broken(text) => (text, false),
                _ => ("word", true),
            };
            let _ = stream.write_all(event(json!({"content": text}), Value::Null).as_bytes());
            if hangs {
                let _ = stream.read(&mut [0; 1]);
            }
            return;
        }
    };
    let usage = json!({"choices": [], "usage": {"prompt_tokens": 1000, "completion_tokens": 10}});
    respond(
        &stream,
        200,
        "text/event-stream",
        &format!("{events}data: {usage}\n\ndata: [DONE]\n\n"),
    );
}
