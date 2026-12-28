//! Turns a request into the OpenAI chat format and the streamed answer back into a reply.

use crate::http::{Answer, Call as Http, send};
use crate::{Error, Server, Stop, picture, queue, repair};
use novifex_rules::context::{Message, Request, UNSEEN};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// A local server can read a long prompt for minutes before the first word.
const PATIENCE: Duration = Duration::from_secs(900);
/// Waits before trying again, in seconds.
const AGAIN: [u64; 4] = [1, 3, 8, 20];

/// How a model or server differs from the common form.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Quirks {
    /// Send the model's own thinking back with its earlier replies.
    pub send_thinking: bool,
    pub temperature: Option<Decimal>,
    /// Extra fields for the request, as a JSON object. For example `{"chat_template_kwargs":{"enable_thinking":false}}`.
    pub extra: Option<String>,
}

/// A number kept as text, so that settings compare and print exactly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decimal(pub String);

/// What arrives while the model writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delta<'a> {
    /// Another request is using the server.
    Waiting,
    /// The line is over, and the server gets the request.
    Begins,
    Text(&'a str),
    Thinking(&'a str),
    /// The model started to write a call of this tool.
    Tool(&'a str),
    /// More of the arguments of that call, for a progress display only.
    Arguments(&'a str),
    /// Something failed and the request is sent again. What arrived so far no longer counts.
    Again(&'a str),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    pub text: String,
    pub thinking: String,
    /// Tool name and arguments.
    pub calls: Vec<(String, String)>,
    /// The reply reached the length limit. The calls are not complete.
    pub cut: bool,
    pub prompt: u32,
    pub cached: u32,
    pub written: u32,
    /// Milliseconds until the first word came, and from there to the end.
    pub took: Option<(u32, u32)>,
}

/// Sends one request and waits for its turn first. Tries again when the server is busy or the connection breaks.
pub fn ask(
    server: &Server,
    request: &Request,
    at_most: u32,
    stop: &Stop,
    on: &mut dyn FnMut(Delta),
) -> Result<Reply, Error> {
    let body = body(server, request, at_most).to_string();
    let tools: Vec<String> = request.tools.iter().map(|t| t.name.clone()).collect();
    let mut tries = AGAIN.iter();
    loop {
        let mut waited = false;
        let turn = queue::take(server, stop, &mut || {
            waited = true;
            on(Delta::Waiting);
        })?;
        if waited {
            on(Delta::Begins);
        }
        let result = once(server, &body, &tools, PATIENCE, stop, on);
        drop(turn);
        queue::rest(server);
        let error = match result {
            Ok(reply) => return Ok(reply),
            Err(error) => error,
        };
        let worth_it = match &error {
            Error::Unknown(_) | Error::Unreachable(_) | Error::Broken(_) => true,
            // llama.cpp says 500 to a picture that its model cannot see. It will not see it later either.
            Error::Status { message, .. } if message.contains("image input") => false,
            Error::Status { code, .. } => matches!(code, 408 | 429 | 500..=599),
            _ => false,
        };
        let Some(wait) = tries.next().filter(|_| worth_it) else {
            return Err(error);
        };
        on(Delta::Again(&error.to_string()));
        for _ in 0..wait * 10 {
            if stop.pressed() {
                return Err(Error::Stopped);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Sends one request a single time and does not wait for a turn. For checks, which hold the turn themselves and want
/// to see every error. The server may stay silent for as long as `patience`.
pub fn ask_once(
    server: &Server,
    request: &Request,
    at_most: u32,
    patience: Duration,
    stop: &Stop,
    on: &mut dyn FnMut(Delta),
) -> Result<Reply, Error> {
    let tools: Vec<String> = request.tools.iter().map(|t| t.name.clone()).collect();
    let body = body(server, request, at_most).to_string();
    once(server, &body, &tools, patience, stop, on)
}

fn body(server: &Server, request: &Request, at_most: u32) -> Value {
    let mut messages = Vec::new();
    if !request.system.is_empty() {
        messages.push(json!({"role": "system", "content": request.system}));
    }
    let mut shows = false;
    for part in &request.messages {
        match part {
            Message::Pictures(pictures) => {
                for one in pictures {
                    let there =
                        picture(&server.pictures, &one.name).filter(|_| server.sees != Some(false));
                    show(&mut messages, there);
                }
            }
            Message::User(text) if shows => say(&mut messages, text),
            _ => messages.push(message(part, server.quirks.send_thinking)),
        }
        shows = matches!(part, Message::Pictures(_));
    }
    let mut body = json!({
        "model": server.model,
        "messages": messages,
        "max_tokens": at_most,
        "stream": true,
        "stream_options": {"include_usage": true},
    });
    if !request.tools.is_empty() {
        let tools = request.tools.iter().map(|t| {
            json!({"type": "function", "function": {"name": t.name, "description": t.description, "parameters": t.parameters}})
        });
        body["tools"] = tools.collect();
    }
    if let Some(t) = server
        .quirks
        .temperature
        .as_ref()
        .and_then(|t| t.0.parse::<f64>().ok())
    {
        body["temperature"] = json!(t);
    }
    if let Some(Value::Object(extra)) = server
        .quirks
        .extra
        .as_ref()
        .and_then(|e| serde_json::from_str(e).ok())
    {
        for (key, value) in extra {
            body[key] = value;
        }
    }
    // The choice for this chat counts more than what the settings say about every chat.
    if let Some(effort) = server.effort {
        body["reasoning_effort"] = json!(effort.name());
        let own = body.get_mut("chat_template_kwargs");
        if let Some(own) = own.and_then(|own| own.get_mut("reasoning_effort")) {
            *own = json!(effort.name());
        }
    }
    body
}

/// What the user says is one text, until a picture makes it a list.
fn said(messages: &mut [Value]) -> Option<&mut Value> {
    let last = messages.last_mut().filter(|m| m["role"] == "user")?;
    Some(&mut last["content"])
}

fn say(messages: &mut Vec<Value>, text: &str) {
    match said(messages) {
        Some(Value::String(before)) => {
            before.push_str("\n\n");
            before.push_str(text);
        }
        Some(Value::Array(parts)) => parts.push(json!({"type": "text", "text": text})),
        _ => messages.push(json!({"role": "user", "content": text})),
    }
}

/// Without a picture, the model hears that there was one.
fn show(messages: &mut Vec<Value>, picture: Option<String>) {
    let Some(url) = picture else {
        return say(messages, UNSEEN);
    };
    let part = json!({"type": "image_url", "image_url": {"url": url}});
    match said(messages) {
        Some(Value::Array(parts)) => parts.push(part),
        Some(before) => {
            let text = before.take();
            *before = json!([{"type": "text", "text": text}, part]);
        }
        None => messages.push(json!({"role": "user", "content": [part]})),
    }
}

fn message(message: &Message, send_thinking: bool) -> Value {
    match message {
        Message::User(text) => json!({"role": "user", "content": text}),
        Message::Pictures(_) => unreachable!("`body` puts them into the message next to them"),
        Message::Result { call, text } => {
            json!({"role": "tool", "tool_call_id": call_id(*call), "content": text})
        }
        Message::Model {
            text,
            thinking,
            calls,
        } => {
            let mut m = json!({"role": "assistant", "content": text});
            if send_thinking && !thinking.is_empty() {
                m["reasoning_content"] = json!(thinking);
            }
            if !calls.is_empty() {
                let calls = calls.iter().map(|c| {
                    // Some chat templates read the arguments as an object and fail the whole request otherwise.
                    let fits = serde_json::from_str::<Value>(&c.arguments).is_ok_and(|v| v.is_object());
                    let arguments = if fits { c.arguments.clone() } else { json!({"unreadable": c.arguments}).to_string() };
                    json!({"id": call_id(c.id), "type": "function", "function": {"name": c.tool, "arguments": arguments}})
                });
                m["tool_calls"] = calls.collect();
            }
            m
        }
    }
}

/// Mistral's templates want exactly nine letters or digits. Every other server takes them too.
fn call_id(id: u32) -> String {
    format!("call{id:05}")
}

fn once(
    server: &Server,
    body: &str,
    tools: &[String],
    patience: Duration,
    stop: &Stop,
    on: &mut dyn FnMut(Delta),
) -> Result<Reply, Error> {
    let url = format!("{}/chat/completions", server.address.trim_end_matches('/'));
    let since = Instant::now();
    let mut answer = send(
        &Http {
            url: &url,
            key: server.key.as_deref(),
            json: Some(body),
            patience,
        },
        stop,
    )?;
    if answer.status != 200 {
        let code = answer.status;
        let text = answer.text(stop)?;
        return Err(refusal(
            code,
            &serde_json::from_str(&text).unwrap_or(Value::String(text)),
        ));
    }
    let mut stream = Stream::default();
    let mut first = None;
    let mut heard = |delta: Delta| {
        first.get_or_insert_with(Instant::now);
        on(delta);
    };
    read_events(&mut answer, stop, &mut |event| {
        stream.take(event, &mut heard)
    })?;
    let mut reply = stream.finish(tools)?;
    let millis = |time: Duration| time.as_millis() as u32;
    reply.took = first.map(|first| (millis(first - since), millis(first.elapsed())));
    Ok(reply)
}

/// Splits a server-sent event stream into its JSON values.
fn read_events(
    answer: &mut Answer,
    stop: &Stop,
    on: &mut dyn FnMut(&Value) -> Result<(), Error>,
) -> Result<(), Error> {
    let mut buffer = Vec::new();
    loop {
        let piece = answer.piece(stop)?;
        let last = piece.is_none();
        buffer.extend(piece.unwrap_or_else(|| b"\n".to_vec()));
        while let Some(end) = buffer.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buffer.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line);
            let Some(data) = line.trim().strip_prefix("data:").map(str::trim) else {
                continue;
            };
            if data == "[DONE]" {
                return Ok(());
            }
            let event = serde_json::from_str(data)
                .map_err(|_| Error::Broken("an event is not JSON".into()))?;
            on(&event)?;
        }
        if last {
            return Ok(());
        }
    }
}

/// Reads the many ways servers say "too long" or "no".
pub(crate) fn refusal(code: u16, body: &Value) -> Error {
    let error = if body["error"].is_object() {
        &body["error"]
    } else {
        body
    };
    let message = error["message"]
        .as_str()
        .or_else(|| error.as_str())
        .or_else(|| body["error"].as_str())
        .unwrap_or("")
        .trim();
    let low = message.to_lowercase();
    let too_long = error["type"] == "exceed_context_size_error"
        || error["code"] == "context_length_exceeded"
        || [
            "context size",
            "context length",
            "maximum context",
            "context window",
            "prompt is too long",
        ]
        .iter()
        .any(|s| low.contains(s));
    if too_long {
        let number = |key: &str| error[key].as_u64().map(|n| n as u32);
        let mut found = low
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|n| n.parse::<u32>().ok())
            .filter(|n| *n >= 512);
        // vLLM: "maximum context length is 32768 tokens. However, you requested 33000 …" names the window first.
        let window = number("n_ctx").or_else(|| {
            if low.contains("maximum context length is") {
                found.next()
            } else {
                None
            }
        });
        return Error::TooLong {
            prompt: number("n_prompt_tokens"),
            window,
        };
    }
    let message = if message.is_empty() {
        "no reason given".into()
    } else {
        message.chars().take(500).collect()
    };
    Error::Status { code, message }
}

#[derive(Default)]
struct Stream {
    reply: Reply,
    calls: Vec<Begun>,
    finish: Option<String>,
    /// Text that may be the start of a `<think>` tag.
    held: String,
    thinks: bool,
    any_text: bool,
}

/// A call as far as it has arrived.
#[derive(Default)]
struct Begun {
    number: Option<u64>,
    id: String,
    tool: String,
    arguments: String,
}

impl Begun {
    /// Whether this piece begins another call: it names a tool, although this call has one already and nothing more can
    /// follow. Some servers repeat the name with every piece, also with a last one that brings nothing.
    fn is_followed_by(&self, id: &str, name: &str, arguments: &str) -> bool {
        let is_same = !id.is_empty() && id == self.id;
        let is_new = !id.is_empty() || !arguments.is_empty();
        let is_whole =
            || serde_json::from_str::<Value>(&self.arguments).is_ok_and(|v| v.is_object());
        !is_same
            && !name.is_empty()
            && !self.tool.is_empty()
            && (name != self.tool || (is_new && is_whole()))
    }
}

impl Stream {
    fn take(&mut self, event: &Value, on: &mut dyn FnMut(Delta)) -> Result<(), Error> {
        if !event["error"].is_null() {
            let code = event["error"]["code"].as_u64().unwrap_or(500) as u16;
            return Err(refusal(code, event));
        }
        if let Some(usage) = event["usage"].as_object() {
            let number = |v: Option<&Value>| v.and_then(Value::as_u64).unwrap_or(0) as u32;
            self.reply.prompt = number(usage.get("prompt_tokens"));
            self.reply.written = number(usage.get("completion_tokens"));
            self.reply.cached = number(
                usage
                    .get("prompt_tokens_details")
                    .and_then(|d| d.get("cached_tokens")),
            );
        }
        let choice = &event["choices"][0];
        if let Some(why) = choice["finish_reason"].as_str() {
            self.finish = Some(why.to_string());
        }
        let delta = &choice["delta"];
        for key in ["reasoning_content", "reasoning"] {
            if let Some(text) = delta[key].as_str().filter(|t| !t.is_empty()) {
                self.reply.thinking.push_str(text);
                on(Delta::Thinking(text));
                break;
            }
        }
        if let Some(text) = delta["content"].as_str().filter(|t| !t.is_empty()) {
            self.text(text, on);
        }
        for call in delta["tool_calls"].as_array().into_iter().flatten() {
            self.call(call, on);
        }
        Ok(())
    }

    fn call(&mut self, call: &Value, on: &mut dyn FnMut(Delta)) {
        let number = call["index"].as_u64();
        let id = call["id"].as_str().unwrap_or("");
        let name = call["function"]["name"].as_str().unwrap_or("");
        let more = match &call["function"]["arguments"] {
            Value::String(text) => text.clone(),
            Value::Null => String::new(),
            // Not in the protocol, but some servers send the object itself.
            other => other.to_string(),
        };
        // Servers that send whole calls may leave out the number or give every call the same one.
        let last = self.calls.len().checked_sub(1);
        let known = match number {
            Some(_) => self.calls.iter().rposition(|c| c.number == number),
            None if id.is_empty() => last,
            None => {
                let same = self.calls.iter().rposition(|c| c.id == id);
                // Without a name, nothing new begins.
                same.or(last.filter(|_| name.is_empty()))
            }
        };
        let place = known.filter(|n| !self.calls[*n].is_followed_by(id, name, &more));
        let place = place.unwrap_or_else(|| {
            self.calls.push(Begun {
                number,
                id: id.into(),
                ..Begun::default()
            });
            self.calls.len() - 1
        });
        let Begun {
            tool, arguments, ..
        } = &mut self.calls[place];
        if !name.is_empty() && tool.is_empty() {
            tool.push_str(name);
            on(Delta::Tool(name));
        }
        if !more.is_empty() {
            arguments.push_str(&more);
            on(Delta::Arguments(&more));
        }
    }

    /// Some servers leave the thinking inside the text, between `<think>` tags.
    fn text(&mut self, text: &str, on: &mut dyn FnMut(Delta)) {
        self.held.push_str(text);
        loop {
            let tag = if self.thinks { "</think>" } else { "<think>" };
            // Only a reply that starts with the tag holds thinking. Later it is just text about tags.
            if !self.thinks && self.any_text {
                break;
            }
            if let Some(at) = self.held.find(tag)
                && (self.thinks || self.held[..at].trim().is_empty())
            {
                let before: String = self.held.drain(..at + tag.len()).collect();
                if self.thinks {
                    self.give(&before[..at], true, on);
                }
                self.thinks = !self.thinks;
                continue;
            }
            let start = self.held.trim_start();
            let may_come = if self.thinks {
                (1..tag.len())
                    .rev()
                    .find(|n| self.held.ends_with(&tag[..*n]))
                    .unwrap_or(0)
            } else if tag.starts_with(start) {
                self.held.len()
            } else {
                0
            };
            if may_come == 0 {
                break;
            }
            let ready: String = self.held.drain(..self.held.len() - may_come).collect();
            self.give(&ready, self.thinks, on);
            return;
        }
        let ready = std::mem::take(&mut self.held);
        self.give(&ready, self.thinks, on);
    }

    fn give(&mut self, text: &str, thinking: bool, on: &mut dyn FnMut(Delta)) {
        if text.is_empty() {
            return;
        }
        if thinking {
            self.reply.thinking.push_str(text);
            on(Delta::Thinking(text));
        } else {
            self.any_text |= !text.trim().is_empty();
            self.reply.text.push_str(text);
            on(Delta::Text(text));
        }
    }

    fn finish(mut self, tools: &[String]) -> Result<Reply, Error> {
        let held = std::mem::take(&mut self.held);
        self.give(&held, self.thinks, &mut |_| {});
        let Some(finish) = self.finish else {
            return Err(Error::Broken("the reply ended without a reason".into()));
        };
        self.reply.cut = finish == "length";
        self.reply.calls = self
            .calls
            .into_iter()
            .map(|call| (call.tool, call.arguments))
            .collect();
        if !self.reply.cut {
            if self.reply.calls.is_empty() {
                (self.reply.text, self.reply.calls) =
                    repair::calls_in_text(&self.reply.text, tools);
            }
            self.reply
                .calls
                .iter_mut()
                .for_each(|(_, arguments)| *arguments = repair::arguments(arguments));
        }
        Ok(self.reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novifex_rules::record::{Call, Effort, Picture, Tool};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    /// Answers each connection with the next script and reports the body it got.
    fn serve(scripts: Vec<String>) -> (Server, mpsc::Receiver<Value>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/v1", listener.local_addr().unwrap());
        let (tell, heard) = mpsc::channel();
        std::thread::spawn(move || {
            for script in scripts {
                let (mut tcp, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(tcp.try_clone().unwrap());
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                        length = n.trim().parse().unwrap();
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                tell.send(serde_json::from_slice(&body).unwrap()).unwrap();
                tcp.write_all(script.as_bytes()).unwrap();
            }
        });
        (
            Server {
                address,
                model: "m".into(),
                at_once: 1,
                ..Server::default()
            },
            heard,
        )
    }

    fn chunked(events: &[Value]) -> String {
        let mut out = String::from("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n");
        for event in events {
            let line = format!("data: {event}\n\n");
            // Split in the middle, as networks do.
            let (a, b) = line.split_at(line.floor_char_boundary(line.len() / 2));
            for part in [a, b] {
                out.push_str(&format!("{:x}\r\n{part}\r\n", part.len()));
            }
        }
        out + "e\r\ndata: [DONE]\n\n\r\n0\r\n\r\n"
    }

    fn delta(delta: &Value, finish: Option<&str>) -> Value {
        json!({"choices": [{"delta": delta, "finish_reason": finish}]})
    }

    fn request() -> Request {
        let call = Call {
            id: 7,
            tool: "read".into(),
            arguments: "{\"a\":".into(),
        };
        Request {
            system: "S".into(),
            tools: vec![Tool {
                name: "read".into(),
                description: "Reads".into(),
                parameters: json!({"type": "object"}),
            }],
            messages: vec![
                Message::User("hi".into()),
                Message::Model {
                    text: String::new(),
                    thinking: "hm".into(),
                    calls: vec![call],
                },
                Message::Result {
                    call: 7,
                    text: "x".into(),
                },
            ],
        }
    }

    fn run(server: &Server) -> (Result<Reply, Error>, Vec<String>) {
        let mut seen = Vec::new();
        let reply = ask(server, &request(), 100, &Stop::default(), &mut |d| {
            seen.push(format!("{d:?}"))
        });
        (reply, seen)
    }

    #[test]
    fn reads_a_streamed_reply_with_a_tool_call() {
        let (server, heard) = serve(vec![chunked(&[
            delta(&json!({"role": "assistant", "content": null}), None),
            delta(&json!({"reasoning_content": "생각"}), None),
            delta(&json!({"content": "Looking."}), None),
            delta(
                &json!({"tool_calls": [{"index": 0, "id": "x", "function": {"name": "read", "arguments": ""}}]}),
                None,
            ),
            delta(
                &json!({"tool_calls": [{"index": 0, "function": {"arguments": "{\"path\":"}}]}),
                None,
            ),
            delta(
                &json!({"tool_calls": [{"index": 0, "function": {"arguments": "\"a\",}"}}]}),
                None,
            ),
            delta(&json!({}), Some("tool_calls")),
            json!({"choices": [], "usage": {"prompt_tokens": 50, "completion_tokens": 9, "prompt_tokens_details": {"cached_tokens": 40}}}),
        ])]);
        let (reply, seen) = run(&server);
        let reply = reply.unwrap();
        assert!(reply.took.is_some());
        let expected = Reply {
            took: reply.took,
            text: "Looking.".into(),
            thinking: "생각".into(),
            calls: vec![("read".into(), r#"{"path":"a"}"#.into())],
            cut: false,
            prompt: 50,
            cached: 40,
            written: 9,
        };
        assert_eq!(reply, expected);
        assert!(seen.contains(&"Tool(\"read\")".to_string()));
        let body = heard.recv().unwrap();
        assert_eq!(
            body["messages"][0],
            json!({"role": "system", "content": "S"})
        );
        assert_eq!(
            body["messages"][2]["tool_calls"][0]["id"],
            body["messages"][3]["tool_call_id"]
        );
        assert_eq!(body["messages"][2].get("reasoning_content"), None);
        let sent = body["messages"][2]["tool_calls"][0]["function"]["arguments"]
            .as_str()
            .unwrap();
        assert!(serde_json::from_str::<Value>(sent).unwrap().is_object());
        assert_eq!(
            (
                body["max_tokens"].as_u64(),
                body["tools"][0]["function"]["name"].as_str()
            ),
            (Some(100), Some("read"))
        );
    }

    #[test]
    fn the_effort_of_a_chat_counts_more_than_the_settings() {
        let mut server = Server::default();
        let sent = |server: &Server| body(server, &request(), 100);
        assert!(sent(&server).get("reasoning_effort").is_none());
        server.effort = Some(Effort::Xhigh);
        assert_eq!(sent(&server)["reasoning_effort"], "xhigh");
        assert!(sent(&server).get("chat_template_kwargs").is_none());
        let extra = r#"{"reasoning_effort": "low", "chat_template_kwargs": {"reasoning_effort": "low", "a": 1}}"#;
        server.quirks.extra = Some(extra.into());
        let body = sent(&server);
        assert_eq!(body["reasoning_effort"], "xhigh");
        let own = json!({"reasoning_effort": "xhigh", "a": 1});
        assert_eq!(body["chat_template_kwargs"], own);
        server.effort = None;
        assert_eq!(sent(&server)["reasoning_effort"], "low");
    }

    #[test]
    fn a_picture_makes_a_list_of_the_message() {
        let folder = std::env::temp_dir().join(format!("novifex-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let name = "0123456789abcdef0123456789abcdef.jpg";
        std::fs::write(folder.join(name), "abc").unwrap();
        let user = |text: &str| Message::User(text.into());
        let shown = |names: &[&str]| {
            let one = |name: &&str| Picture {
                name: name.to_string(),
                width: 1,
                height: 1,
            };
            Message::Pictures(names.iter().map(one).collect())
        };
        let mut server = Server {
            pictures: folder.clone(),
            ..Server::default()
        };
        let sent = |server: &Server, messages: Vec<Message>| {
            let request = Request {
                messages,
                ..request()
            };
            body(server, &request, 100)["messages"].as_array().unwrap()[1..].to_vec()
        };
        let text = |text: &str| json!({"type": "text", "text": text});
        let picture =
            json!({"type": "image_url", "image_url": {"url": "data:image/jpeg;base64,YWJj"}});
        assert_eq!(
            sent(
                &server,
                vec![user("a"), shown(&[name, "gone.png"]), user("b")]
            ),
            [
                json!({"role": "user", "content": [text("a"), picture.clone(), text(UNSEEN), text("b")]})
            ]
        );
        assert_eq!(
            sent(&server, vec![shown(&[name]), user("a")]),
            [json!({"role": "user", "content": [picture, text("a")]})]
        );
        server.sees = Some(false);
        assert_eq!(
            sent(&server, vec![shown(&[name]), user("a")]),
            [json!({"role": "user", "content": format!("{UNSEEN}\n\na")})]
        );
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn thinking_inside_the_text_is_taken_out() {
        let parts = ["<th", "ink>a <b", "> c</thi", "nk>\nHello <think> tag"];
        let mut events: Vec<Value> = parts
            .iter()
            .map(|p| delta(&json!({"content": p}), None))
            .collect();
        events.push(delta(&json!({}), Some("stop")));
        let (server, _heard) = serve(vec![chunked(&events)]);
        let reply = run(&server).0.unwrap();
        assert_eq!(
            (reply.thinking.as_str(), reply.text.trim()),
            ("a <b> c", "Hello <think> tag")
        );
    }

    #[test]
    fn a_reply_that_hits_the_limit_is_marked() {
        let (server, _heard) = serve(vec![chunked(&[
            delta(
                &json!({"tool_calls": [{"index": 0, "function": {"name": "read", "arguments": "{\"path\":\"a"}}]}),
                None,
            ),
            delta(&json!({}), Some("length")),
        ])]);
        let reply = run(&server).0.unwrap();
        assert!(reply.cut);
        assert_eq!(reply.calls[0].1, "{\"path\":\"a");
    }

    #[test]
    fn tries_again_after_an_error_and_a_broken_stream() {
        let half =
            "HTTP/1.1 200 OK\r\n\r\ndata: {\"choices\":[{\"delta\":{\"content\":\"Hal\"}}]}\n\n"
                .to_string();
        let good = chunked(&[delta(&json!({"content": "Whole"}), Some("stop"))]);
        let busy =
            "HTTP/1.1 503 Busy\r\nContent-Length: 30\r\n\r\n{\"error\":{\"message\":\"loading\"}}"
                [..]
                .to_string();
        let (server, _heard) = serve(vec![busy, half, good]);
        let (reply, seen) = run(&server);
        assert_eq!(reply.unwrap().text, "Whole");
        assert_eq!(seen.iter().filter(|s| s.starts_with("Again")).count(), 2);
    }

    #[test]
    fn knows_when_a_request_is_too_long() {
        for (body, prompt, window) in [
            (
                json!({"error": {"message": "request (40000 tokens) exceeds the available context size (32768 tokens)", "type": "exceed_context_size_error", "n_prompt_tokens": 40000, "n_ctx": 32768}}),
                Some(40000),
                Some(32768),
            ),
            (
                json!({"object": "error", "message": "This model's maximum context length is 8192 tokens. However, you requested 9000 tokens"}),
                None,
                Some(8192),
            ),
            (
                json!({"error": {"message": "too many", "code": "context_length_exceeded"}}),
                None,
                None,
            ),
        ] {
            assert_eq!(refusal(400, &body), Error::TooLong { prompt, window });
        }
        assert_eq!(
            refusal(404, &json!({"error": "model not found"})),
            Error::Status {
                code: 404,
                message: "model not found".into()
            }
        );
    }

    #[test]
    fn a_stop_closes_the_connection_quickly() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/v1", listener.local_addr().unwrap());
        let closed = std::thread::spawn(move || {
            let (mut tcp, _) = listener.accept().unwrap();
            let mut some = [0; 4096];
            // Reads until the other side closes.
            while tcp.read(&mut some).is_ok_and(|n| n > 0) {}
        });
        let stop = Stop::default();
        let press = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            press.press();
        });
        let since = std::time::Instant::now();
        let server = Server {
            address,
            model: "m".into(),
            at_once: 1,
            ..Server::default()
        };
        assert_eq!(
            ask(&server, &request(), 10, &stop, &mut |_| {}),
            Err(Error::Stopped)
        );
        assert!(since.elapsed() < Duration::from_secs(1));
        closed.join().unwrap();
    }

    /// The number of a call is missing, as some servers do that send whole calls.
    #[test]
    fn two_calls_without_a_number_stay_two() {
        let call = |id: &str, path: &str| {
            json!({"id": id, "type": "function",
                "function": {"name": "read", "arguments": format!("{{\"path\":\"{path}\"}}")}})
        };
        let (server, _heard) = serve(vec![chunked(&[
            delta(
                &json!({"tool_calls": [call("x1", "a.txt"), call("x2", "b.txt")]}),
                None,
            ),
            delta(&json!({}), Some("tool_calls")),
        ])]);
        let (reply, _) = run(&server);
        assert_eq!(
            reply.unwrap().calls,
            [
                ("read".to_string(), r#"{"path":"a.txt"}"#.to_string()),
                ("read".to_string(), r#"{"path":"b.txt"}"#.to_string())
            ]
        );
    }

    #[test]
    fn calls_are_kept_apart_however_a_server_counts_them() {
        let piece = |index: Option<u32>, id: &str, name: &str, arguments: &str| {
            let mut call = json!({"function": {"name": name, "arguments": arguments}});
            if let Some(index) = index {
                call["index"] = json!(index);
            }
            if !id.is_empty() {
                call["id"] = json!(id);
            }
            delta(&json!({"tool_calls": [call]}), None)
        };
        let (a, b) = (r#"{"path":"a"}"#, r#"{"path":"b"}"#);
        let two = [("read", a), ("read", b)];
        for (pieces, expected) in [
            // The same number for every call.
            (
                vec![
                    piece(Some(0), "x1", "read", a),
                    piece(Some(0), "x2", "read", b),
                ],
                two,
            ),
            // Neither a number nor an id.
            (
                vec![piece(None, "", "read", a), piece(None, "", "read", b)],
                two,
            ),
            // No number, and the calls come in pieces.
            (
                vec![
                    piece(None, "x1", "read", ""),
                    piece(None, "", "", &a[..5]),
                    piece(None, "", "", &a[5..]),
                    piece(None, "x2", "read", &b[..5]),
                    piece(None, "x2", "read", &b[5..]),
                ],
                two,
            ),
            // Another id with every piece, as older versions of vLLM send it. There the number counts.
            (
                vec![
                    piece(Some(0), "x1", "read", ""),
                    piece(Some(0), "x2", "", &a[..5]),
                    piece(Some(0), "x3", "", &a[5..]),
                    piece(Some(1), "x4", "list", "{}"),
                ],
                [("read", a), ("list", "{}")],
            ),
            // A tool that needs no arguments.
            (
                vec![piece(None, "", "list", ""), piece(None, "", "read", a)],
                [("list", "{}"), ("read", a)],
            ),
            // The name comes with every piece, also with the last one that brings nothing new.
            (
                vec![
                    piece(Some(0), "", "read", &a[..5]),
                    piece(Some(0), "", "read", &a[5..]),
                    piece(Some(0), "", "read", ""),
                    piece(Some(1), "", "read", b),
                    piece(Some(1), "", "read", ""),
                ],
                two,
            ),
            // The id comes later than the name, or is another one with every piece.
            (
                vec![
                    piece(None, "", "read", ""),
                    piece(None, "x1", "", a),
                    piece(None, "x2", "read", &b[..5]),
                    piece(None, "x3", "", &b[5..]),
                ],
                two,
            ),
        ] {
            let mut events = pieces;
            events.push(delta(&json!({}), Some("tool_calls")));
            let (server, _heard) = serve(vec![chunked(&events)]);
            let calls = run(&server).0.unwrap().calls;
            assert_eq!(calls, expected.map(|(t, a)| (t.into(), a.into())));
        }
    }

    #[test]
    fn an_unknown_name_is_said_as_such() {
        // No name may be this long, so nobody has to be asked.
        let name = "a".repeat(70);
        let server = Server {
            address: format!("http://{name}:8000/v1"),
            ..Server::default()
        };
        let (stop, mut seen) = (Stop::default(), Vec::new());
        let end = ask(&server, &request(), 10, &stop, &mut |delta| {
            seen.push(format!("{delta:?}"));
            stop.press();
        });
        assert_eq!(end, Err(Error::Stopped));
        assert!(
            seen[0].contains(&format!("No computer with the name {name} was found")),
            "{seen:?}"
        );
    }

    /// Nobody listens on this port; Windows needs about two seconds for each address to say so.
    #[test]
    fn a_stop_counts_while_it_connects() {
        let free = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = free.local_addr().unwrap().port();
        drop(free);
        let server = Server {
            address: format!("http://localhost:{port}/v1"),
            model: "m".into(),
            at_once: 1,
            ..Server::default()
        };
        let stop = Stop::default();
        let press = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            press.press();
        });
        let since = std::time::Instant::now();
        let _ = ask(&server, &request(), 10, &stop, &mut |_| {});
        assert!(
            since.elapsed() < Duration::from_secs(1),
            "{:?}",
            since.elapsed()
        );
    }
}
