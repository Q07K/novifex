//! Speaks MCP with one server: a program over its input and output, or an address over HTTP. Only tools are used.

use crate::exec::{Job, decode, keep_secrets};
use novifex_model::{Call, Error, Stop, send_as};
use novifex_wire::extend::McpServer;
use regex::Regex;
use serde_json::{Value, json};
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// What we ask for. A server may answer with an older version; the few messages we use are the same in all of them.
const VERSION: &str = "2025-11-25";
const TICK: Duration = Duration::from_millis(100);
/// How long a program may take to end by itself after its input was closed.
const GRACE: Duration = Duration::from_secs(1);
const LONGEST: usize = 32 << 20;
const MOST_TOOLS: usize = 2000;
/// What is kept of the output of a program.
const LOG: usize = 16_000;

/// The end of what a server printed, for the person.
#[derive(Default)]
pub struct Log(Mutex<String>);

impl Log {
    fn add(&self, text: &str) {
        static COLOURS: LazyLock<Regex> =
            LazyLock::new(|| Regex::new("\x1b\\[[0-9;?]*[A-Za-z]").expect("a fixed pattern"));
        let text = COLOURS.replace_all(text, "");
        let mut all = locked(&self.0);
        all.extend(
            text.chars()
                .filter(|c| !c.is_control() || ['\n', '\t'].contains(c)),
        );
        if all.len() > 2 * LOG {
            let from = all.ceil_char_boundary(all.len() - LOG);
            all.drain(..from);
        }
    }

    /// At most this many characters from its end.
    pub fn end(&self, most: usize) -> String {
        let all = locked(&self.0);
        let from = all.ceil_char_boundary(all.len().saturating_sub(most));
        all[from..].trim().to_string()
    }
}

/// Nothing here can be left half done by a panic.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub name: String,
    pub about: String,
    /// The JSON schema of its arguments.
    pub shape: Value,
}

pub struct Client {
    way: Way,
    next: AtomicU64,
    tools: Mutex<Option<Arc<Vec<Tool>>>>,
    /// When it was needed the last time.
    pub used: Mutex<Instant>,
}

enum Way {
    Program(Program),
    Address(Address),
}

impl Client {
    /// Starts or reaches the server and greets it. Everything together takes no longer than `limit`.
    pub fn open(
        server: &McpServer,
        folder: &Path,
        log: &Arc<Log>,
        limit: Duration,
        stop: &Stop,
    ) -> Result<Self, String> {
        let way = match &server.url {
            Some(url) => Way::Address(Address {
                url: url.clone(),
                headers: server.headers.clone().into_iter().collect(),
                session: Mutex::default(),
                version: Mutex::default(),
                gone: AtomicBool::new(false),
            }),
            None => Way::Program(Program::start(server, folder, log)?),
        };
        let client = Self {
            way,
            next: AtomicU64::new(1),
            tools: Mutex::default(),
            used: Mutex::new(Instant::now()),
        };
        let hello = json!({
            "protocolVersion": VERSION,
            "capabilities": {},
            "clientInfo": {"name": "novifex", "version": crate::desk::version()},
        });
        let answer = client.request("initialize", hello, limit, stop)?;
        if let Way::Address(address) = &client.way {
            *locked(&address.version) = answer["protocolVersion"].as_str().map(str::to_string);
        }
        // Some servers only bring other things, and would refuse to list their tools.
        if answer["capabilities"]
            .as_object()
            .is_some_and(|can| !can.contains_key("tools"))
        {
            *locked(&client.tools) = Some(Arc::default());
        }
        client.tell("notifications/initialized", json!({}), stop);
        Ok(client)
    }

    pub fn alive(&self) -> bool {
        match &self.way {
            Way::Program(program) => !locked(&program.inbox.0).ended,
            Way::Address(address) => !address.gone.load(Ordering::Relaxed),
        }
    }

    /// Ends it now, also if somebody waits for an answer.
    pub fn end(&self) {
        match &self.way {
            Way::Program(program) => {
                locked(&program.inbox.0).ended = true;
                program.inbox.1.notify_all();
                program.end();
            }
            Way::Address(address) => address.gone.store(true, Ordering::Relaxed),
        }
    }

    pub fn tools(&self, limit: Duration, stop: &Stop) -> Result<Arc<Vec<Tool>>, String> {
        if let Way::Program(program) = &self.way
            && std::mem::take(&mut locked(&program.inbox.0).changed)
        {
            *locked(&self.tools) = None;
        }
        if let Some(tools) = &*locked(&self.tools) {
            return Ok(Arc::clone(tools));
        }
        let since = Instant::now();
        let mut all: Vec<Tool> = Vec::new();
        let mut ask = json!({});
        loop {
            let left = limit.saturating_sub(since.elapsed());
            let page = self.request("tools/list", ask, left, stop)?;
            let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
            // Nobody could call a tool without a name.
            let tools = page["tools"].as_array().into_iter().flatten();
            let tools = tools.filter(|tool| !text(&tool["name"]).trim().is_empty());
            all.extend(tools.map(|tool| Tool {
                name: text(&tool["name"]),
                about: text(&tool["description"]),
                shape: tool["inputSchema"].clone(),
            }));
            match page["nextCursor"].as_str() {
                Some(cursor) if all.len() < MOST_TOOLS => ask = json!({"cursor": cursor}),
                _ => break,
            }
        }
        all.truncate(MOST_TOOLS);
        let all = Arc::new(all);
        *locked(&self.tools) = Some(Arc::clone(&all));
        Ok(all)
    }

    /// The text of the result, and whether the tool says that it worked.
    pub fn call(
        &self,
        tool: &str,
        arguments: &Value,
        limit: Duration,
        stop: &Stop,
    ) -> Result<(bool, String), String> {
        let ask = json!({"name": tool, "arguments": arguments});
        let result = self.request("tools/call", ask, limit, stop)?;
        Ok((result["isError"] != true, read(&result)))
    }

    fn request(
        &self,
        method: &str,
        ask: Value,
        limit: Duration,
        stop: &Stop,
    ) -> Result<Value, String> {
        *locked(&self.used) = Instant::now();
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": ask});
        let mut answer = match &self.way {
            Way::Program(program) => program.ask(id, &message, limit, stop),
            Way::Address(address) => address.post(&message, Some(id), limit, stop),
        }?;
        *locked(&self.used) = Instant::now();
        match answer.get("error") {
            Some(error) => Err(refusal(error)),
            None => Ok(answer["result"].take()),
        }
    }

    fn tell(&self, method: &str, what: Value, stop: &Stop) {
        let message = json!({"jsonrpc": "2.0", "method": method, "params": what});
        match &self.way {
            Way::Program(program) => program.write(&message),
            // Nobody waits for an answer to this, so a failure shows up with the next request.
            Way::Address(address) => drop(address.post(&message, None, GRACE * 5, stop)),
        }
    }
}

fn refusal(error: &Value) -> String {
    let why: String = error["message"]
        .as_str()
        .unwrap_or("no reason given")
        .chars()
        .take(600)
        .collect();
    format!("It answered with an error: {why}")
}

/// Everything readable in a tool result.
fn read(result: &Value) -> String {
    let parts = result["content"].as_array().into_iter().flatten();
    let parts = parts.map(|part| {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        match part["type"].as_str() {
            Some("text") => text(&part["text"]),
            Some("resource") if part["resource"]["text"].is_string() => {
                let from = &part["resource"];
                format!("{}\n{}", text(&from["uri"]), text(&from["text"]))
            }
            Some("resource_link") => format!("{} {}", text(&part["name"]), text(&part["uri"])),
            other => format!(
                "[{} {}, which cannot be shown here]",
                other.unwrap_or("something"),
                text(&part["mimeType"])
            ),
        }
    });
    let all = parts.collect::<Vec<_>>().join("\n");
    match result.get("structuredContent") {
        Some(data) if all.trim().is_empty() => data.to_string(),
        _ => all,
    }
}

struct Program {
    child: Mutex<Option<(Child, Option<Job>)>>,
    /// Lines for its input. Writing happens in a thread, because a program that does not read would block us.
    input: Arc<Mutex<Option<Sender<String>>>>,
    inbox: Arc<(Mutex<Inbox>, Condvar)>,
}

#[derive(Default)]
struct Inbox {
    /// The request we wait for. Answers to older ones are thrown away.
    asked: u64,
    answer: Option<Value>,
    ended: bool,
    /// It said that its tools are different now.
    changed: bool,
}

impl Program {
    fn start(server: &McpServer, folder: &Path, log: &Arc<Log>) -> Result<Self, String> {
        let name = server.command.as_deref().unwrap_or_default();
        let own = server
            .env
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("PATH"));
        let path = own
            .map(|(_, v)| OsString::from(v))
            .or_else(|| std::env::var_os("PATH"));
        let mut command = Command::new(find(name, path)?);
        keep_secrets(&mut command);
        command
            .args(&server.args)
            .current_dir(folder)
            .env("NO_COLOR", "1")
            .envs(&server.env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let (mut child, job) =
            Job::start(&mut command).map_err(|e| format!("{name} does not start: {e}"))?;
        let mut stdin = child.stdin.take().expect("it was asked for");
        let stdout = child.stdout.take().expect("it was asked for");
        let mut stderr = child.stderr.take().expect("it was asked for");

        let (input, lines) = channel::<String>();
        std::thread::spawn(move || {
            for line in lines {
                if stdin
                    .write_all(line.as_bytes())
                    .and_then(|()| stdin.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
        let errors = Arc::clone(log);
        let errors = std::thread::spawn(move || {
            let mut some = [0; 4096];
            while let Ok(n @ 1..) = stderr.read(&mut some) {
                errors.add(&decode(&some[..n]));
            }
        });
        let input = Arc::new(Mutex::new(Some(input)));
        let inbox = Arc::new((Mutex::new(Inbox::default()), Condvar::new()));
        let (reply, filled, log) = (Arc::clone(&input), Arc::clone(&inbox), Arc::clone(log));
        std::thread::spawn(move || {
            let mut from = BufReader::new(stdout);
            let mut line = Vec::new();
            loop {
                line.clear();
                let read = (&mut from)
                    .take(LONGEST as u64)
                    .read_until(b'\n', &mut line);
                if !matches!(read, Ok(1..)) || line.len() >= LONGEST {
                    break;
                }
                match serde_json::from_slice::<Value>(&line) {
                    Ok(message @ Value::Object(_)) => take(message, &filled, &reply),
                    // Some programs also talk to people here.
                    _ => log.add(&decode(&line)),
                }
            }
            // Its last words often say why. Something that it left behind can keep this pipe open.
            let since = Instant::now();
            while !errors.is_finished() && since.elapsed() < TICK * 3 {
                std::thread::sleep(TICK / 20);
            }
            locked(&filled.0).ended = true;
            filled.1.notify_all();
        });
        Ok(Self {
            child: Mutex::new(Some((child, job))),
            input,
            inbox,
        })
    }

    fn write(&self, message: &Value) {
        if let Some(input) = &*locked(&self.input) {
            // If nobody takes it any more, the program has ended, and whoever waits for an answer sees that.
            let _ = input.send(format!("{message}\n"));
        }
    }

    fn ask(&self, id: u64, message: &Value, limit: Duration, stop: &Stop) -> Result<Value, String> {
        let since = Instant::now();
        {
            let mut inbox = locked(&self.inbox.0);
            inbox.asked = id;
            inbox.answer = None;
        }
        self.write(message);
        let mut inbox = locked(&self.inbox.0);
        let why = loop {
            if let Some(answer) = inbox.answer.take() {
                return Ok(answer);
            }
            if inbox.ended {
                drop(inbox);
                return Err(match self.code() {
                    Some(code) => format!("It ended by itself (exit code {code})."),
                    None => "It has ended.".into(),
                });
            }
            if stop.pressed() {
                break "Stopped.".to_string();
            }
            if since.elapsed() > limit {
                // Whatever keeps it busy, the next call should not have to wait for it.
                inbox.ended = true;
                break format!(
                    "It did not answer within {} seconds, so it was ended.",
                    limit.as_secs()
                );
            }
            inbox = self
                .inbox
                .1
                .wait_timeout(inbox, TICK)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        };
        let late = inbox.ended;
        drop(inbox);
        self.write(&json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id}}));
        if late {
            self.end();
        }
        Err(why)
    }

    fn code(&self) -> Option<i32> {
        let since = Instant::now();
        loop {
            let status = locked(&self.child).as_mut()?.0.try_wait().ok()?;
            if status.is_some() || since.elapsed() > TICK * 3 {
                return status?.code();
            }
            std::thread::sleep(TICK / 10);
        }
    }

    fn end(&self) {
        // The polite way to end a server is to close its input.
        drop(locked(&self.input).take());
        let Some((mut child, job)) = locked(&self.child).take() else {
            return;
        };
        std::thread::spawn(move || {
            let since = Instant::now();
            while since.elapsed() < GRACE && matches!(child.try_wait(), Ok(None)) {
                std::thread::sleep(TICK / 5);
            }
            if let Some(job) = &job {
                job.end();
            }
            let _ = child.kill();
            let _ = child.wait();
        });
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        self.end();
    }
}

/// One message from the program: an answer, news, or a request to us.
fn take(message: Value, inbox: &(Mutex<Inbox>, Condvar), reply: &Mutex<Option<Sender<String>>>) {
    let id = message.get("id").filter(|id| !id.is_null());
    match (message["method"].as_str(), id) {
        (Some(method), Some(id)) => {
            let answer = if method == "ping" {
                json!({"jsonrpc": "2.0", "id": id, "result": {}})
            } else {
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Novifex cannot do this."}})
            };
            if let Some(input) = &*locked(reply) {
                let _ = input.send(format!("{answer}\n"));
            }
        }
        (Some("notifications/tools/list_changed"), None) => locked(&inbox.0).changed = true,
        (Some(_), None) => {}
        (None, id) => {
            let mut now = locked(&inbox.0);
            if id.and_then(Value::as_u64) == Some(now.asked) {
                now.answer = Some(message);
                inbox.1.notify_all();
            }
        }
    }
}

/// Finds a program the way a shell does. Nothing is taken from the open folder, where a stranger could have put it.
fn find(name: &str, path: Option<OsString>) -> Result<PathBuf, String> {
    let known = Path::new(name).extension().is_some_and(|e| {
        ["exe", "cmd", "bat", "com"]
            .iter()
            .any(|k| e.eq_ignore_ascii_case(k))
    });
    let ends: &[&str] = if cfg!(windows) && !known {
        &[".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    let file = |base: &Path| {
        ends.iter()
            .map(|end| {
                let mut path = base.as_os_str().to_os_string();
                path.push(end);
                PathBuf::from(path)
            })
            .find(|path| path.is_file())
    };
    let none = || format!("There is no program \"{name}\" on this computer.");
    if Path::new(name).is_absolute() {
        return file(name.as_ref()).ok_or_else(none);
    }
    if name.contains(['/', '\\']) {
        return Err(format!(
            "\"{name}\" is not a full path. Give the full path of the program, or only its name."
        ));
    }
    std::env::split_paths(&path.unwrap_or_default())
        .filter(|dir| dir.is_absolute())
        .find_map(|dir| file(&dir.join(name)))
        .ok_or_else(none)
}

struct Address {
    url: String,
    headers: Vec<(String, String)>,
    session: Mutex<Option<String>>,
    version: Mutex<Option<String>>,
    /// The server has forgotten us.
    gone: AtomicBool,
}

impl Address {
    /// `id` is the request whose answer is wanted.
    fn post(
        &self,
        message: &Value,
        id: Option<u64>,
        limit: Duration,
        stop: &Stop,
    ) -> Result<Value, String> {
        let since = Instant::now();
        let late = || format!("It did not answer within {} seconds.", limit.as_secs());
        let failed = |e: Error| match e {
            Error::Stopped => "Stopped.".into(),
            Error::Address(why) => format!("The address does not work: {why}"),
            Error::Unreachable(why) => format!("Nobody answers at {why}"),
            _ if since.elapsed() >= limit => late(),
            Error::Broken(why) => format!("The connection broke: {why}"),
            other => other.to_string(),
        };
        let text = message.to_string();
        let mut answer = self
            .send("POST", Some(&text), limit, stop)
            .map_err(failed)?;
        let header = |name: &str| {
            let found = answer.headers.iter().find(|(n, _)| n == name);
            found.map(|(_, v)| v.clone())
        };
        if let Some(session) = header("mcp-session-id") {
            *locked(&self.session) = Some(session);
        }
        let stream = header("content-type").is_some_and(|t| t.starts_with("text/event-stream"));
        let fine = (200..300).contains(&answer.status);
        if fine && id.is_none() {
            return Ok(Value::Null);
        }
        let mut body = Vec::new();
        while let Some(piece) = answer.piece(stop).map_err(failed)? {
            body.extend(piece);
            if fine
                && stream
                && let Some(found) = event(&mut body, id)
            {
                return Ok(found);
            }
            if since.elapsed() > limit {
                return Err(late());
            }
            if body.len() > LONGEST {
                return Err("Its answer is far too long.".into());
            }
        }
        // The last event may end without an empty line.
        body.extend(b"\n\n");
        let whole = if stream {
            event(&mut body, id)
        } else {
            serde_json::from_slice(&body).ok()
        };
        match (fine, whole) {
            (true, Some(message)) => Ok(message),
            (true, None) => {
                Err("Its answer is not what MCP servers send. Is the address right?".into())
            }
            (false, Some(message)) if message["error"].is_object() => {
                Err(refusal(&message["error"]))
            }
            (false, _) => Err(self.refused(answer.status, &body)),
        }
    }

    fn refused(&self, status: u16, body: &[u8]) -> String {
        if status == 404 && locked(&self.session).is_some() {
            self.gone.store(true, Ordering::Relaxed);
            return "It has ended the session. The next call starts a new one.".into();
        }
        match status {
            401 | 403 => format!(
                "It wants a key ({status}). Add the key as a header, for example Authorization. Signing in with a browser is not supported."
            ),
            404 | 405 => format!("There is no MCP server at this address ({status})."),
            _ => {
                let text: String = String::from_utf8_lossy(body)
                    .trim()
                    .chars()
                    .take(300)
                    .collect();
                format!("It answered {status}. {text}").trim_end().into()
            }
        }
    }

    fn send(
        &self,
        method: &str,
        json: Option<&str>,
        patience: Duration,
        stop: &Stop,
    ) -> Result<novifex_model::Answer, Error> {
        let session = locked(&self.session).clone();
        let version = locked(&self.version).clone();
        let mut headers = vec![("Accept", "application/json, text/event-stream")];
        headers.extend(session.as_deref().map(|s| ("Mcp-Session-Id", s)));
        headers.extend(version.as_deref().map(|v| ("MCP-Protocol-Version", v)));
        headers.extend(self.headers.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        let call = Call {
            url: &self.url,
            key: None,
            json,
            patience,
        };
        send_as(method, &call, &headers, stop)
    }
}

impl Drop for Address {
    fn drop(&mut self) {
        if locked(&self.session).is_none() || self.gone.load(Ordering::Relaxed) {
            return;
        }
        let last = Address {
            url: std::mem::take(&mut self.url),
            headers: std::mem::take(&mut self.headers),
            session: Mutex::new(locked(&self.session).take()),
            version: Mutex::new(locked(&self.version).take()),
            gone: AtomicBool::new(true),
        };
        // The server may forget the session now. If it does not hear this, it will do so later by itself.
        std::thread::spawn(move || drop(last.send("DELETE", None, GRACE, &Stop::default())));
    }
}

/// Takes complete events off the front until one is the answer to `id`.
fn event(body: &mut Vec<u8>, id: Option<u64>) -> Option<Value> {
    loop {
        let end = body.windows(2).position(|w| w == b"\n\n").map(|n| (n, 2));
        let windows = body.windows(4).position(|w| w == b"\r\n\r\n");
        let (at, long) = [end, windows.map(|n| (n, 4))].into_iter().flatten().min()?;
        let event: Vec<u8> = body.drain(..at + long).collect();
        let event = String::from_utf8_lossy(&event);
        let data: Vec<&str> = event
            .lines()
            .filter_map(|l| l.strip_prefix("data:"))
            .map(|l| l.strip_prefix(' ').unwrap_or(l))
            .collect();
        if let Ok(message) = serde_json::from_str::<Value>(&data.join("\n"))
            && message["id"].as_u64() == id
            && message.get("method").is_none()
        {
            return Some(message);
        }
    }
}

#[cfg(test)]
#[path = "client_tests.rs"]
pub mod tests;
