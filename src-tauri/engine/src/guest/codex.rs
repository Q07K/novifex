//! What `codex app-server` says, in our words: JSON lines with requests in both directions.

use super::{BACKGROUND, Heard, Talk, Words, text_of};
use crate::exec::Folder;
use novifex_rules::policy::Mode;
use serde_json::{Value, json};
use std::collections::HashMap;

/// What one of our requests was for. Its answer only carries the number.
enum Sent {
    Hello,
    Account,
    Sandbox,
    Session,
    Turn,
    Steer(Words),
    /// Nobody waits for the answer.
    Aside,
}

/// How a question of the program must be answered.
enum Asked {
    Approval,
    /// More rights than the sandbox gives. The answer names what was granted.
    Rights(Value),
    /// A question of an MCP server that needs no text.
    Server,
}

pub struct Codex {
    mode: Mode,
    model: String,
    folder: Folder,
    /// The session to go on with.
    old: Option<String>,
    out: Vec<Value>,
    sent: HashMap<u64, Sent>,
    next: u64,
    thread: Option<String>,
    turn: Option<String>,
    /// Messages that no turn has yet.
    waiting: Vec<Words>,
    /// The person wants to be asked from now on, and this turn does not.
    too_free: bool,
    /// The results of a step were taken. What still runs when it goes on runs next to the work.
    stepped: bool,
    changes: HashMap<String, Vec<(String, Value)>>,
    asked: HashMap<String, (Value, String, Asked)>,
    /// What the person said instead of yes, by item.
    refused: HashMap<String, String>,
}

/// With a goal it begins one turn after the other by itself, and the answer to a message would have no end.
pub fn arguments() -> Vec<String> {
    ["-c", "features.goals=false", "app-server"]
        .map(String::from)
        .into()
}

impl Codex {
    pub fn new(mode: Mode, model: &str, folder: Folder, old: Option<String>) -> Self {
        let mut new = Self {
            mode,
            model: model.into(),
            folder,
            old,
            out: Vec::new(),
            sent: HashMap::new(),
            next: 1,
            thread: None,
            turn: None,
            waiting: Vec::new(),
            too_free: false,
            stepped: false,
            changes: HashMap::new(),
            asked: HashMap::new(),
            refused: HashMap::new(),
        };
        let client =
            json!({"name": "novifex", "title": "Novifex", "version": crate::desk::version()});
        new.request(Sent::Hello, "initialize", json!({"clientInfo": client}));
        new
    }

    fn request(&mut self, what: Sent, method: &str, params: Value) {
        self.out
            .push(json!({"id": self.next, "method": method, "params": params}));
        self.sent.insert(self.next, what);
        self.next += 1;
    }

    fn begin(&mut self, sandbox: bool) {
        let mut params = json!({"cwd": self.folder.root().to_string_lossy()});
        if !self.model.is_empty() {
            params["model"] = self.model.as_str().into();
        }
        if !sandbox {
            // Without a sandbox it refuses every command while it may only look, even those that read. This one needs no
            // preparation, and it holds for this session only.
            params["config"] = json!({"windows.sandbox": "unelevated"});
        }
        let method = match &self.old {
            Some(id) => {
                params["threadId"] = id.as_str().into();
                params["excludeTurns"] = true.into();
                "thread/resume"
            }
            None => "thread/start",
        };
        self.request(Sent::Session, method, params);
    }

    /// Hands over the messages that wait, if it can take them now.
    fn push(&mut self) {
        let Some(thread) = self.thread.clone().filter(|_| !self.waiting.is_empty()) else {
            return;
        };
        if let Some(turn) = self.turn.clone() {
            for words in std::mem::take(&mut self.waiting) {
                let params =
                    json!({"threadId": thread, "expectedTurnId": turn, "input": input(&words)});
                self.request(Sent::Steer(words), "turn/steer", params);
            }
        } else if !self.sent.values().any(|s| matches!(s, Sent::Turn)) {
            let words = Words::join(std::mem::take(&mut self.waiting));
            let (approval, sandbox) = match self.mode {
                Mode::Look => ("never", json!({"type": "readOnly", "networkAccess": false})),
                Mode::Ask => (
                    "untrusted",
                    json!({"type": "workspaceWrite", "writableRoots": [], "networkAccess": false,
                        "excludeTmpdirEnvVar": false, "excludeSlashTmp": false}),
                ),
                Mode::All => ("never", json!({"type": "dangerFullAccess"})),
            };
            let params = json!({"threadId": thread, "input": input(&words), "approvalPolicy": approval,
                "approvalsReviewer": "user", "sandboxPolicy": sandbox});
            self.request(Sent::Turn, "turn/start", params);
        }
    }

    fn answered(&mut self, what: Sent, result: Result<&Value, String>) -> Vec<Heard> {
        match (what, result) {
            (Sent::Hello, Ok(_)) => {
                self.out.push(json!({"method": "initialized"}));
                self.request(Sent::Account, "account/read", json!({}));
            }
            (Sent::Account, Ok(result)) if needs_login(result) => {
                return vec![Heard::NotSignedIn];
            }
            (Sent::Account, _) if self.mode == Mode::Look && cfg!(windows) => {
                self.request(Sent::Sandbox, "windowsSandbox/readiness", json!({}));
            }
            (Sent::Aside, _) => {}
            (Sent::Account, _) => self.begin(true),
            (Sent::Sandbox, result) => {
                let ready = result.map_or(true, |r| r["status"] != "notConfigured");
                self.begin(ready);
            }
            (Sent::Session, Ok(result)) => {
                let Some(id) = result["thread"]["id"].as_str() else {
                    return vec![Heard::Strange(result.to_string())];
                };
                self.thread = Some(id.into());
                if self.old.is_none() {
                    // Its own field for this would replace what the person wrote into the settings of the program.
                    let text = json!([{"type": "input_text", "text": BACKGROUND}]);
                    let item = json!({"type": "message", "role": "developer", "content": text});
                    let params = json!({"threadId": id, "items": [item]});
                    self.request(Sent::Aside, "thread/inject_items", params);
                }
                self.push();
                return vec![Heard::Session(id.into())];
            }
            (Sent::Session, Err(_)) if self.old.is_some() => return vec![Heard::Lost],
            (Sent::Turn, Ok(result)) => {
                self.turn = result["turn"]["id"].as_str().map(str::to_string);
                self.push();
            }
            (Sent::Steer(_), Ok(_)) => return self.rest(),
            (Sent::Steer(words), Err(_)) => {
                // The turn ended before it arrived. It starts the next one.
                self.waiting.push(words);
                if self.turn.is_none() {
                    self.push();
                }
            }
            (Sent::Hello | Sent::Session | Sent::Turn, Err(why)) => {
                return vec![Heard::Failed(why)];
            }
        }
        Vec::new()
    }

    /// The turn is over unless something is still on its way.
    fn rest(&mut self) -> Vec<Heard> {
        let moving = self
            .sent
            .values()
            .any(|s| matches!(s, Sent::Turn | Sent::Steer(_)));
        if self.turn.is_none() && self.waiting.is_empty() && !moving {
            vec![Heard::Over]
        } else {
            Vec::new()
        }
    }

    fn told(&mut self, method: &str, params: &Value) -> Vec<Heard> {
        let goes_on = matches!(
            method,
            "item/started"
                | "item/agentMessage/delta"
                | "item/reasoning/summaryTextDelta"
                | "item/reasoning/textDelta"
        );
        let mut heard = Vec::new();
        if goes_on && std::mem::take(&mut self.stepped) {
            heard.push(Heard::NextStep);
        }
        heard.extend(self.translated(method, params));
        heard
    }

    fn translated(&mut self, method: &str, params: &Value) -> Vec<Heard> {
        let item = &params["item"];
        let key = || {
            params["itemId"]
                .as_str()
                .or(item["id"].as_str())
                .unwrap_or_default()
                .to_string()
        };
        let delta = || params["delta"].as_str().unwrap_or_default().to_string();
        match method {
            "item/agentMessage/delta" => vec![Heard::Text(delta())],
            "item/reasoning/summaryTextDelta" | "item/reasoning/textDelta" => {
                vec![Heard::Thinking(delta())]
            }
            "item/commandExecution/outputDelta" => vec![Heard::Output {
                key: key(),
                text: delta(),
            }],
            "item/started" => self.started(key(), item),
            "item/completed" => self.completed(&key(), item),
            "thread/tokenUsage/updated" => {
                self.stepped = true;
                // Between two steps, so nothing is left half done.
                if self.too_free
                    && let (Some(thread), Some(turn)) = (&self.thread, &self.turn)
                {
                    let params = json!({"threadId": thread, "turnId": turn});
                    self.request(Sent::Aside, "turn/interrupt", params);
                }
                let usage = &params["tokenUsage"];
                let number = |v: &Value| u32::try_from(v.as_u64().unwrap_or(0)).unwrap_or(0);
                vec![Heard::Meter {
                    used: number(&usage["last"]["totalTokens"]),
                    window: number(&usage["modelContextWindow"]),
                }]
            }
            "error" if params["willRetry"] == true => {
                let error = &params["error"];
                let why = error["additionalDetails"]
                    .as_str()
                    .or(error["message"].as_str());
                vec![Heard::Again(why.unwrap_or("no answer").into())]
            }
            "turn/completed" => {
                self.turn = None;
                let too_free = std::mem::take(&mut self.too_free);
                let turn = &params["turn"];
                match turn["status"].as_str() {
                    Some("interrupted") if too_free => {
                        let text = "[The user changed your permissions. Go on with the work.]";
                        self.waiting.insert(0, text.into());
                        self.push();
                        Vec::new()
                    }
                    Some("failed") => vec![failure(&turn["error"])],
                    Some("interrupted") => vec![Heard::Failed("It stopped by itself.".into())],
                    _ => {
                        self.push();
                        self.rest()
                    }
                }
            }
            _ => Vec::new(),
        }
    }

    fn started(&mut self, key: String, item: &Value) -> Vec<Heard> {
        let call = |key: String, tool: &str, arguments: Value| Heard::Call {
            key,
            tool: tool.into(),
            arguments,
        };
        match item["type"].as_str().unwrap_or_default() {
            "commandExecution" => {
                let command = unwrapped(item["command"].as_str().unwrap_or_default());
                vec![call(key, "run", json!({"command": command}))]
            }
            "fileChange" => {
                let changes: Vec<_> = item["changes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .flat_map(|change| self.change(change))
                    .collect();
                let calls = changes
                    .iter()
                    .enumerate()
                    .map(|(n, (tool, arguments))| {
                        call(format!("{key}#{n}"), tool, arguments.clone())
                    })
                    .collect();
                self.changes.insert(key, changes);
                calls
            }
            "mcpToolCall" => {
                let tool = format!("mcp__{}__{}", plain(&item["server"]), plain(&item["tool"]));
                vec![call(key, &tool, item["arguments"].clone())]
            }
            "collabAgentToolCall" if !item["prompt"].is_null() => {
                vec![call(key, "agent", json!({"task": item["prompt"]}))]
            }
            _ => Vec::new(),
        }
    }

    fn completed(&mut self, key: &str, item: &Value) -> Vec<Heard> {
        let answer = |key: String, ok: bool, text: String| Heard::Answer { key, ok, text };
        let status = item["status"].as_str().unwrap_or_default();
        let ok = status == "completed";
        let refused = |this: &mut Self| {
            this.refused
                .remove(key)
                .unwrap_or_else(|| "[Not allowed.]".into())
        };
        match item["type"].as_str().unwrap_or_default() {
            "agentMessage" => vec![Heard::Wrote(plain(&item["text"]))],
            "reasoning" => {
                let parts = |name: &str| -> Vec<String> {
                    let all = item[name].as_array().into_iter().flatten();
                    all.map(plain).filter(|t| !t.is_empty()).collect()
                };
                let mut all = parts("summary");
                if all.is_empty() {
                    all = parts("content");
                }
                vec![Heard::Thought(all.join("\n\n"))]
            }
            "commandExecution" if status == "declined" => {
                vec![answer(key.into(), false, refused(self))]
            }
            "commandExecution" => {
                let output = plain(&item["aggregatedOutput"]);
                let output = if output.trim().is_empty() {
                    "(no output)"
                } else {
                    output.trim_end()
                };
                let text = match item["exitCode"].as_i64() {
                    Some(0) if ok => output.to_string(),
                    Some(code) => format!("{output}\n[exit code {code}]"),
                    None if ok => output.to_string(),
                    None => format!("{output}\n[It did not finish.]"),
                };
                vec![answer(
                    key.into(),
                    ok && item["exitCode"].as_i64().unwrap_or(0) == 0,
                    text,
                )]
            }
            "fileChange" => {
                let text = match status {
                    "completed" => "Done.".to_string(),
                    "declined" => refused(self),
                    _ => "[The change was not made.]".into(),
                };
                let count = self.changes.remove(key).map_or(0, |c| c.len());
                (0..count)
                    .map(|n| answer(format!("{key}#{n}"), ok, text.clone()))
                    .collect()
            }
            "mcpToolCall" => {
                let text = match &item["error"]["message"] {
                    Value::String(why) => why.clone(),
                    _ => text_of(&item["result"]["content"]),
                };
                vec![answer(key.into(), ok, text)]
            }
            "collabAgentToolCall" => vec![answer(
                key.into(),
                status != "failed",
                "It works in the background.".into(),
            )],
            "webSearch" => vec![
                Heard::Call {
                    key: key.into(),
                    tool: "web_search".into(),
                    arguments: json!({"query": item["query"]}),
                },
                answer(key.into(), true, "Done.".into()),
            ],
            _ => Vec::new(),
        }
    }

    /// One changed file as calls of our own tools, so that the screen can show the difference.
    fn change(&self, change: &Value) -> Vec<(String, Value)> {
        let shown = |path: &Value| self.folder.shown(&plain(path));
        let path = shown(&change["path"]);
        let diff = change["diff"].as_str().unwrap_or_default();
        match change["kind"]["type"].as_str() {
            Some("add") => vec![("write".into(), json!({"path": path, "content": diff}))],
            Some("delete") => vec![("delete".into(), json!({"path": path}))],
            _ => {
                let mut calls: Vec<_> = hunks(diff)
                    .into_iter()
                    .map(|(old, new)| {
                        (
                            "edit".to_string(),
                            json!({"path": path, "old": old, "new": new}),
                        )
                    })
                    .collect();
                if change["kind"]["move_path"].is_string() {
                    let to = shown(&change["kind"]["move_path"]);
                    calls.push(("move".into(), json!({"path": path, "to": to})));
                }
                calls
            }
        }
    }

    fn asks(&mut self, id: Value, method: &str, params: &Value) -> Vec<Heard> {
        let item = plain(&params["itemId"]);
        let mut why = plain(&params["reason"]);
        let mut once = false;
        let (calls, asked) = match method {
            "item/commandExecution/requestApproval" => {
                let host = &params["networkApprovalContext"]["host"];
                let mut calls = Vec::new();
                if let Some(command) = params["command"].as_str() {
                    let mut command = unwrapped(command);
                    if let Some(typed) = params["stdin"].as_str() {
                        command = format!("{command}\n\nIt wants to type into it:\n{typed}");
                    }
                    let cwd = plain(&params["cwd"]);
                    if !cwd.is_empty() && self.folder.shown(&cwd) != "." {
                        why = format!("{why} It runs in {cwd}.").trim().into();
                        once = true;
                    }
                    // It has an id of its own if it is another question about the same command, such as whether it may
                    // run again without the sandbox.
                    once |= params["approvalId"].is_string();
                    calls.push(("run".to_string(), json!({"command": command})));
                }
                if host.is_string() {
                    calls.push(("fetch".into(), json!({"url": host})));
                }
                (calls, Asked::Approval)
            }
            "item/fileChange/requestApproval" => {
                let mut calls = self.changes.get(&item).cloned().unwrap_or_default();
                if let Some(root) = params["grantRoot"].as_str() {
                    calls.push(("write".into(), json!({"path": root, "content": ""})));
                }
                (calls, Asked::Approval)
            }
            "item/permissions/requestApproval" => {
                let rights = params["permissions"].clone();
                (
                    vec![("rights".into(), rights.clone())],
                    Asked::Rights(rights),
                )
            }
            "mcpServer/elicitation/request" if needs_no_text(params) => {
                why = plain(&params["message"]);
                let server = format!("mcp__{}", plain(&params["serverName"]));
                let more = &params["_meta"];
                let call = if more["codex_approval_kind"] == "mcp_tool_call" {
                    let tool = plain(&more["tool_name"]);
                    (format!("{server}__{tool}"), more["tool_params"].clone())
                } else {
                    (server, json!({"question": why}))
                };
                (vec![call], Asked::Server)
            }
            "mcpServer/elicitation/request" => {
                self.reply(id, json!({"action": "decline"}));
                return Vec::new();
            }
            _ => {
                let error = json!({"code": -32601, "message": "Novifex cannot do this."});
                self.out.push(json!({"id": id, "error": error}));
                return Vec::new();
            }
        };
        let name = id.to_string();
        self.asked.insert(name.clone(), (id, item, asked));
        vec![Heard::Ask {
            id: name,
            calls,
            why,
            once,
        }]
    }

    fn reply(&mut self, id: Value, result: Value) {
        self.out.push(json!({"id": id, "result": result}));
    }
}

impl Talk for Codex {
    fn say(&mut self, words: Words) {
        self.waiting.push(words);
        self.push();
    }

    fn hear(&mut self, line: &Value) -> Vec<Heard> {
        // Both sides count their requests from the start, so a number alone does not tell whose it is.
        if let Some(method) = line["method"].as_str() {
            let params = &line["params"];
            if let Some(id) = line.get("id") {
                return self.asks(id.clone(), method, params);
            }
            if method == "serverRequest/resolved" {
                return vec![Heard::AskGone(params["requestId"].to_string())];
            }
            let mine = params["threadId"]
                .as_str()
                .is_none_or(|t| self.thread.as_deref() == Some(t));
            return if mine {
                self.told(method, params)
            } else {
                Vec::new()
            };
        }
        let Some(what) = line["id"].as_u64().and_then(|id| self.sent.remove(&id)) else {
            return vec![Heard::Strange(line.to_string())];
        };
        let result = match &line["error"] {
            Value::Null => Ok(&line["result"]),
            error => Err(plain(&error["message"])),
        };
        self.answered(what, result)
    }

    fn decide(&mut self, id: &str, answer: Result<(), String>) {
        let Some((id, item, asked)) = self.asked.remove(id) else {
            return;
        };
        let yes = answer.is_ok();
        let result = match asked {
            Asked::Approval => json!({"decision": if yes { "accept" } else { "decline" }}),
            Asked::Rights(rights) => {
                json!({"permissions": if yes { rights } else { json!({}) }, "scope": "turn"})
            }
            Asked::Server => {
                json!({"action": if yes { "accept" } else { "decline" }, "content": yes.then(|| json!({}))})
            }
        };
        self.reply(id, result);
        if let Err(text) = answer {
            self.refused.insert(item, text);
        }
    }

    fn explain(&mut self, note: &str) {
        // Its "no" has no place for words.
        self.say(format!("I did not allow this: {note}").into());
    }

    fn ask_from_now_on(&mut self) {
        // A turn keeps its permissions to the end.
        if self.mode == Mode::All {
            self.mode = Mode::Ask;
            self.too_free = self.turn.is_some();
        }
    }

    fn out(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.out)
    }
}

pub fn needs_login(account: &Value) -> bool {
    account["account"].is_null() && account["requiresOpenaiAuth"] == true
}

fn input(words: &Words) -> Value {
    let pictures = words.pictures.iter();
    let pictures = pictures.map(|url| json!({"type": "image", "url": url}));
    let text = json!({"type": "text", "text": words.text, "text_elements": []});
    pictures.chain([text]).collect()
}

fn plain(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

fn failure(error: &Value) -> Heard {
    let info = &error["codexErrorInfo"];
    let refused = info.as_object().is_some_and(|kinds| {
        kinds
            .values()
            .any(|k| matches!(k["httpStatusCode"].as_u64(), Some(401 | 403)))
    });
    let why = error["message"].as_str().unwrap_or("It gave no reason.");
    // Some services answer with JSON, and it is passed on as it is.
    let inner = serde_json::from_str::<Value>(why).ok();
    let inner = inner.as_ref().and_then(|v| v["error"]["message"].as_str());
    let why = inner.unwrap_or(why);
    if info == "unauthorized" || refused {
        Heard::Failed(format!("The service refused the login: {why}"))
    } else {
        Heard::Failed(why.into())
    }
}

/// A question that yes or no can answer.
fn needs_no_text(params: &Value) -> bool {
    let fields = &params["requestedSchema"]["properties"];
    params["mode"] == "form" && fields.as_object().is_none_or(|f| f.is_empty())
}

/// The command itself, without the shell around it. If that is not certain, everything stays as it is.
fn unwrapped(command: &str) -> String {
    let inner = [" -Command ", " -lc ", " -c "].iter().find_map(|flag| {
        let (_, inner) = command.split_once(flag)?;
        let single = inner.strip_prefix('\'').and_then(|i| i.strip_suffix('\''));
        let double = inner.strip_prefix('"').and_then(|i| i.strip_suffix('"'));
        match (single, double) {
            (Some(text), _) if !text.contains('\'') => Some(text),
            (_, Some(text)) if !text.contains(['"', '\\', '$', '`']) => Some(text),
            _ => None,
        }
    });
    inner.unwrap_or(command).to_string()
}

/// The old and the new text of each changed place.
fn hunks(diff: &str) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = Vec::new();
    for line in diff.lines() {
        if line.starts_with("@@") {
            all.push(Default::default());
            continue;
        }
        let (Some((old, new)), Some(sign)) = (all.last_mut(), line.chars().next()) else {
            continue;
        };
        let text = &line[sign.len_utf8()..];
        if matches!(sign, ' ' | '-') {
            old.push_str(text);
            old.push('\n');
        }
        if matches!(sign, ' ' | '+') {
            new.push_str(text);
            new.push('\n');
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Temp;

    /// Past the greeting, with a session and a running turn.
    fn at_work(temp: &Temp, mode: Mode) -> Codex {
        let mut codex = Codex::new(mode, "", Folder::open(temp.path()).unwrap(), None);
        codex.say("Hi".into());
        let answers = [
            json!({}),
            json!({"account": null, "requiresOpenaiAuth": false}),
            json!({"thread": {"id": "t"}}),
            json!({}),
            json!({"turn": {"id": "u"}}),
        ];
        for (result, id) in answers.iter().zip(1..) {
            codex.hear(&json!({"id": id, "result": result}));
        }
        codex.out();
        codex
    }

    fn item(codex: &mut Codex, state: &str, item: Value) -> Vec<Heard> {
        codex.hear(
            &json!({"method": format!("item/{state}"), "params": {"threadId": "t", "item": item}}),
        )
    }

    fn call(tool: &str, key: &str, arguments: Value) -> Heard {
        Heard::Call {
            key: key.into(),
            tool: tool.into(),
            arguments,
        }
    }

    #[test]
    fn a_patch_becomes_calls_that_the_screen_knows() {
        let temp = Temp::new();
        let mut codex = at_work(&temp, Mode::Ask);
        let path = |name: &str| temp.path().join(name).to_string_lossy().into_owned();
        let patch = json!({"type": "fileChange", "id": "c", "status": "inProgress", "changes": [
            {"path": path("a.txt"), "kind": {"type": "delete"}, "diff": "one\n"},
            {"path": path("b.txt"), "kind": {"type": "update", "move_path": path("c.txt")},
                "diff": "@@ -1,2 +1,2 @@\n one\n-two\n+2\n@@ -9 +9 @@\n-x\n\n\nMoved to: c.txt"},
            {"path": path("d/e.txt"), "kind": {"type": "add"}, "diff": "new\n"}]});
        let calls = item(&mut codex, "started", patch.clone());
        assert_eq!(
            calls,
            [
                call("delete", "c#0", json!({"path": "a.txt"})),
                call(
                    "edit",
                    "c#1",
                    json!({"path": "b.txt", "old": "one\ntwo\n", "new": "one\n2\n"})
                ),
                call(
                    "edit",
                    "c#2",
                    json!({"path": "b.txt", "old": "x\n", "new": ""})
                ),
                call("move", "c#3", json!({"path": "b.txt", "to": "c.txt"})),
                call(
                    "write",
                    "c#4",
                    json!({"path": "d/e.txt", "content": "new\n"})
                ),
            ]
        );
        // The question names no files, so they come from the item.
        let heard = codex.hear(
            &json!({"id": 0, "method": "item/fileChange/requestApproval",
            "params": {"itemId": "c", "reason": null, "grantRoot": null}}),
        );
        let [Heard::Ask { id, calls, .. }] = &heard[..] else {
            panic!("{heard:?}")
        };
        assert_eq!(calls.len(), 5);
        codex.decide(id, Err("no".into()));
        assert_eq!(
            codex.out(),
            [json!({"id": 0, "result": {"decision": "decline"}})]
        );
        let mut done = patch;
        done["status"] = "declined".into();
        let answers = item(&mut codex, "completed", done);
        assert_eq!(answers.len(), 5);
        assert!(
            answers
                .iter()
                .all(|a| matches!(a, Heard::Answer { ok: false, text, .. } if text == "no"))
        );
    }

    #[test]
    fn a_picture_comes_before_its_words() {
        let mut codex = at_work(&Temp::new(), Mode::Ask);
        codex.say(Words {
            text: "Look.".into(),
            pictures: vec!["data:image/png;base64,YWJj".into()],
        });
        assert_eq!(
            codex.out()[0]["params"]["input"],
            json!([
                {"type": "image", "url": "data:image/png;base64,YWJj"},
                {"type": "text", "text": "Look.", "text_elements": []},
            ])
        );
    }

    #[test]
    fn a_question_of_the_same_number_is_not_taken_for_an_answer() {
        let temp = Temp::new();
        let mut codex = at_work(&temp, Mode::Ask);
        codex.say("More".into());
        let steer = codex.out()[0]["id"].clone();
        let shell = r#""C:\Windows\System32\powershell.exe" -Command 'npm test'"#;
        let ask = json!({"id": steer, "method": "item/commandExecution/requestApproval",
            "params": {"itemId": "c", "command": shell, "cwd": temp.path(), "reason": null}});
        assert_eq!(
            codex.hear(&ask),
            [Heard::Ask {
                id: steer.to_string(),
                calls: vec![("run".into(), json!({"command": "npm test"}))],
                why: String::new(),
                once: false,
            }]
        );
        codex.decide(&steer.to_string(), Ok(()));
        assert_eq!(
            codex.out(),
            [json!({"id": steer, "result": {"decision": "accept"}})]
        );
        // The turn ended before the message arrived, so it opens the next one.
        let end = json!({"method": "turn/completed", "params": {"threadId": "t", "turn": {"id": "u", "status": "completed"}}});
        assert_eq!(codex.hear(&end), []);
        codex.hear(&json!({"id": steer, "error": {"message": "no active turn"}}));
        assert_eq!(codex.out()[0]["method"], "turn/start");
    }

    #[test]
    fn what_a_command_does_not_show_is_allowed_only_once() {
        let temp = Temp::new();
        let mut codex = at_work(&temp, Mode::Ask);
        let mut once = |more: Value| {
            let mut params = json!({"itemId": "c", "command": "npm test", "cwd": temp.path()});
            for (name, value) in more.as_object().unwrap() {
                params[name] = value.clone();
            }
            let ask = json!({"id": 7, "method": "item/commandExecution/requestApproval", "params": params});
            match &codex.hear(&ask)[..] {
                [Heard::Ask { once, .. }] => *once,
                heard => panic!("{heard:?}"),
            }
        };
        assert!(!once(json!({})));
        assert!(!once(json!({"approvalId": null})));
        assert!(once(json!({"cwd": temp.path().join("other")})));
        assert!(once(json!({"cwd": temp.path().parent()})));
        assert!(once(json!({"approvalId": "again"})));
    }

    #[test]
    fn a_command_runs_in_the_background_only_once_the_work_goes_on() {
        let temp = Temp::new();
        let mut codex = at_work(&temp, Mode::All);
        let run = |id: &str| {
            json!({"type": "commandExecution", "id": id, "command": "x", "status": "completed",
            "aggregatedOutput": "out", "exitCode": 0})
        };
        let usage = json!({"method": "thread/tokenUsage/updated", "params": {"threadId": "t", "tokenUsage": {}}});
        item(&mut codex, "started", run("a"));
        codex.hear(&usage);
        // Its result is only late.
        let heard = item(&mut codex, "completed", run("a"));
        assert!(
            matches!(&heard[..], [Heard::Answer { ok: true, .. }]),
            "{heard:?}"
        );
        codex.hear(&usage);
        let heard = item(&mut codex, "started", run("b"));
        assert!(
            matches!(&heard[..], [Heard::NextStep, Heard::Call { .. }]),
            "{heard:?}"
        );
    }

    #[test]
    fn a_server_tool_is_asked_about_by_its_own_name() {
        let temp = Temp::new();
        let mut codex = at_work(&temp, Mode::Ask);
        let mut ask = json!({"id": 0, "method": "mcpServer/elicitation/request", "params": {"serverName": "pad", "mode": "form",
            "_meta": {"codex_approval_kind": "mcp_tool_call", "tool_name": "put", "tool_params": {"text": "q"}},
            "message": "Allow it?", "requestedSchema": {"type": "object", "properties": {}}}});
        let calls = vec![("mcp__pad__put".to_string(), json!({"text": "q"}))];
        let (id, why) = ("0".to_string(), "Allow it?".to_string());
        assert_eq!(
            codex.hear(&ask),
            [Heard::Ask {
                id,
                calls,
                why,
                once: false
            }]
        );
        codex.decide("0", Ok(()));
        let yes = json!({"action": "accept", "content": {}});
        assert_eq!(codex.out(), [json!({"id": 0, "result": yes})]);
        // A form that wants more than a yes has no place here.
        ask["params"]["requestedSchema"]["properties"] = json!({"name": {"type": "string"}});
        assert_eq!(codex.hear(&ask), []);
        assert_eq!(codex.out()[0]["result"]["action"], "decline");
    }

    #[test]
    fn a_failure_is_told_in_words() {
        let error = json!({"message": "{\"error\":{\"message\":\"No credit left\"}}", "codexErrorInfo": "other"});
        assert_eq!(failure(&error), Heard::Failed("No credit left".into()));
        let error = json!({"message": "401", "codexErrorInfo": {"httpConnectionFailed": {"httpStatusCode": 401}}});
        assert_eq!(
            failure(&error),
            Heard::Failed("The service refused the login: 401".into())
        );
    }

    #[test]
    fn asks_nobody_what_we_cannot_answer() {
        let temp = Temp::new();
        let mut codex = at_work(&temp, Mode::Ask);
        for method in [
            "item/tool/requestUserInput",
            "account/chatgptAuthTokens/refresh",
            "something/new",
        ] {
            assert_eq!(
                codex.hear(&json!({"id": 5, "method": method, "params": {}})),
                []
            );
            assert!(codex.out()[0]["error"]["message"].is_string());
        }
        // Words of a helper's own conversation are not ours.
        let other = json!({"method": "item/agentMessage/delta", "params": {"threadId": "x", "delta": "hm"}});
        assert_eq!(codex.hear(&other), []);
    }

    #[test]
    fn commands_lose_only_a_shell_that_is_certain() {
        assert_eq!(
            unwrapped(r#""C:\p.exe" -Command 'echo "a" $b'"#),
            r#"echo "a" $b"#
        );
        assert_eq!(unwrapped("/bin/bash -lc 'ls'"), "ls");
        assert_eq!(unwrapped(r#"bash -lc "ls -l""#), "ls -l");
        for unclear in [
            r#"p -Command 'echo ''a'''"#,
            r#"bash -lc "echo \"$a\"""#,
            "git -c a=b log",
        ] {
            assert_eq!(unwrapped(unclear), unclear);
        }
    }

    #[test]
    fn only_look_gets_a_sandbox_that_needs_no_preparation() {
        let temp = Temp::new();
        let mut codex = Codex::new(
            Mode::Look,
            "m",
            Folder::open(temp.path()).unwrap(),
            Some("old".into()),
        );
        codex.hear(&json!({"id": 1, "result": {}}));
        codex.hear(&json!({"id": 2, "result": {"account": {}}}));
        if cfg!(windows) {
            codex.hear(&json!({"id": 3, "result": {"status": "notConfigured"}}));
        }
        let begin = codex.out().pop().unwrap();
        assert_eq!(begin["method"], "thread/resume");
        assert_eq!(
            (&begin["params"]["threadId"], &begin["params"]["model"]),
            (&json!("old"), &json!("m"))
        );
        assert_eq!(begin["params"]["config"].is_object(), cfg!(windows));
        assert_eq!(
            codex.hear(&json!({"id": begin["id"], "error": {"message": "no rollout found"}})),
            [Heard::Lost]
        );
    }
}
