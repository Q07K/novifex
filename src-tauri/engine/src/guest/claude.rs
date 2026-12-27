//! What `claude -p` says with JSON lines in both directions, in our words.

use super::{BACKGROUND, BEHIND, Heard, Talk, Words, text_of};
use crate::clock;
use crate::exec::Folder;
use novifex_rules::policy::Mode;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;

pub struct Claude {
    mode: Mode,
    folder: Folder,
    /// It was started to go on with an earlier session.
    resumed: bool,
    out: Vec<Value>,
    /// The names of the messages that it has not begun with. It may do something else first, such as the end of a command
    /// of the last time, and that ends with a result too.
    waiting: Vec<String>,
    /// It says by itself when nothing is left to do. Not every version does.
    tells_rest: bool,
    session: String,
    model: String,
    used: u32,
    /// Helpers and commands in the background. It goes on by itself when one of them is done.
    helpers: usize,
    commands: usize,
    /// Whether this turn has shown any text.
    wrote: bool,
    /// The last message was an error of the service, not a reply.
    trouble: Option<String>,
    asked: HashMap<String, Value>,
}

/// What a folder brings along that can start commands or servers. Without a terminal the program uses it unasked.
pub fn folder_settings(folder: &Path) -> Vec<String> {
    let own = std::env::home_dir();
    folder
        .ancestors()
        .filter(|f| own.as_deref() != Some(*f))
        .flat_map(|f| [f.join(".claude"), f.join(".mcp.json")])
        .filter(|f| f.exists())
        .map(|f| f.to_string_lossy().into_owned())
        .collect()
}

/// Lets it say when nothing is left to do.
pub const TELL_REST: (&str, &str) = ("CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS", "1");

/// The mode is always named, so that a setting of the person cannot loosen it.
/// `folder` says whether it may use the settings that the folder brings.
pub fn arguments(mode: Mode, model: &str, old: Option<&str>, folder: bool) -> Vec<String> {
    let mut all: Vec<String> = [
        "-p",
        "--verbose",
        "--input-format=stream-json",
        "--output-format=stream-json",
        "--include-partial-messages",
        "--replay-user-messages",
        "--permission-prompt-tool=stdio",
    ]
    .map(String::from)
    .into();
    match mode {
        // Its plan mode lets a second model decide about commands. Without the tools nothing can be changed at all.
        Mode::Look => all.extend([
            "--permission-mode=dontAsk".into(),
            "--tools=Read,Grep,Glob,WebFetch,WebSearch".into(),
            // Tools of MCP servers could change things, and it cannot tell.
            "--strict-mcp-config".into(),
        ]),
        Mode::Ask | Mode::All => {
            let name = if mode == Mode::All {
                "bypassPermissions"
            } else {
                "default"
            };
            all.push(format!("--permission-mode={name}"));
            // Questions belong into the text here, and the mode is the person's choice.
            all.push("--disallowedTools=AskUserQuestion,EnterPlanMode,ExitPlanMode".into());
        }
    }
    if !folder {
        all.push("--setting-sources=user".into());
    }
    all.push(format!("--append-system-prompt={BACKGROUND}"));
    if !model.is_empty() {
        all.push(format!("--model={model}"));
    }
    if let Some(old) = old {
        all.push(format!("--resume={old}"));
    }
    all
}

impl Claude {
    pub fn new(mode: Mode, folder: Folder, resumed: bool) -> Self {
        Self {
            mode,
            folder,
            resumed,
            out: Vec::new(),
            waiting: Vec::new(),
            tells_rest: false,
            session: String::new(),
            model: String::new(),
            used: 0,
            helpers: 0,
            commands: 0,
            wrote: false,
            trouble: None,
            asked: HashMap::new(),
        }
    }

    fn system(&mut self, line: &Value) -> Vec<Heard> {
        match line["subtype"].as_str().unwrap_or_default() {
            "init" => {
                self.model = plain(&line["model"]);
                let session = plain(&line["session_id"]);
                if session.is_empty() || session == self.session {
                    return Vec::new();
                }
                self.session.clone_from(&session);
                vec![Heard::Session(session)]
            }
            // The first try fails now and then. That is not worth a word.
            "api_retry" if line["attempt"].as_u64() > Some(1) => {
                let why = match line["error_status"].as_u64() {
                    Some(code) => format!("the service answers {code}"),
                    None => "no answer from the service".into(),
                };
                vec![Heard::Again(why)]
            }
            "background_tasks_changed" => {
                let tasks = line["tasks"].as_array().into_iter().flatten();
                let (commands, helpers): (Vec<_>, Vec<_>) =
                    tasks.partition(|t| t["task_type"] == "local_bash");
                (self.commands, self.helpers) = (commands.len(), helpers.len());
                Vec::new()
            }
            // In the middle of a turn, this is all it says about a message that a hook refused.
            "informational" if line["prevent_continuation"] == true => {
                self.wrote = true;
                vec![Heard::Wrote(plain(&line["content"]))]
            }
            "session_state_changed" => {
                self.tells_rest = true;
                self.over(line["state"] == "idle")
            }
            _ => Vec::new(),
        }
    }

    /// It is over when nothing is left to do and no message of ours is still on its way.
    fn over(&self, rests: bool) -> Vec<Heard> {
        let over = rests && self.waiting.is_empty();
        over.then_some(Heard::Over).into_iter().collect()
    }

    fn stream(&mut self, event: &Value) -> Vec<Heard> {
        let part = |value: &Value, make: fn(String) -> Heard| vec![make(plain(value))];
        match event["type"].as_str().unwrap_or_default() {
            "content_block_start" if event["content_block"]["type"] == "tool_use" => {
                let (tool, _) = self.ours(&event["content_block"]["name"], &Value::Null);
                vec![Heard::Tool(tool)]
            }
            "content_block_delta" => match event["delta"]["type"].as_str() {
                Some("text_delta") => part(&event["delta"]["text"], Heard::Text),
                Some("thinking_delta") => part(&event["delta"]["thinking"], Heard::Thinking),
                _ => Vec::new(),
            },
            "message_delta" => {
                let parts = [
                    "input_tokens",
                    "cache_read_input_tokens",
                    "cache_creation_input_tokens",
                    "output_tokens",
                ];
                let sum: u64 = parts
                    .iter()
                    .filter_map(|p| event["usage"][p].as_u64())
                    .sum();
                self.used = u32::try_from(sum).unwrap_or(0);
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn assistant(&mut self, line: &Value) -> Vec<Heard> {
        let content = &line["message"]["content"];
        if line["error"].is_string() {
            self.trouble = Some(plain(&line["error"]));
            return Vec::new();
        }
        let mut heard = Vec::new();
        for block in content.as_array().into_iter().flatten() {
            match block["type"].as_str().unwrap_or_default() {
                "text" => {
                    self.wrote = true;
                    heard.push(Heard::Wrote(plain(&block["text"])));
                }
                "thinking" => heard.push(Heard::Thought(plain(&block["thinking"]))),
                "tool_use" => {
                    let (tool, arguments) = self.ours(&block["name"], &block["input"]);
                    heard.push(Heard::Call {
                        key: plain(&block["id"]),
                        tool,
                        arguments,
                    });
                }
                _ => {}
            }
        }
        heard
    }

    fn begun_with(&mut self, name: &Value) -> Vec<Heard> {
        self.waiting.retain(|w| name != w.as_str());
        Vec::new()
    }

    fn user(&mut self, line: &Value) -> Vec<Heard> {
        if line["isReplay"] == true {
            return self.begun_with(&line["uuid"]);
        }
        let blocks = line["message"]["content"].as_array().into_iter().flatten();
        let results = blocks.filter(|b| b["type"] == "tool_result");
        let more = &line["tool_use_result"];
        results
            .map(|b| {
                let text = text_of(&b["content"]);
                let text = text
                    .trim()
                    .trim_start_matches("<tool_use_error>")
                    .trim_end_matches("</tool_use_error>");
                let text = if text.starts_with("Async agent launched") {
                    "It works in the background.".into()
                } else if more["backgroundTaskId"].is_string() {
                    // Its own words promise that the command goes on.
                    let printed = more["stdout"].as_str().unwrap_or_default();
                    format!("{}\n{BEHIND}", printed.trim_end())
                        .trim_start()
                        .into()
                } else if text.is_empty() {
                    "(no output)".into()
                } else {
                    text.to_string()
                };
                Heard::Answer {
                    key: plain(&b["tool_use_id"]),
                    ok: b["is_error"] != true,
                    text,
                }
            })
            .collect()
    }

    fn result(&mut self, line: &Value) -> Vec<Heard> {
        let text = match &line["result"] {
            Value::String(text) => text.clone(),
            _ => {
                let errors = line["errors"].as_array().into_iter().flatten();
                errors.map(plain).collect::<Vec<_>>().join(" ")
            }
        };
        // A failed run may still call itself a success.
        if line["is_error"] == true || line["subtype"] != "success" {
            if self.resumed && !self.waiting.is_empty() && text.contains("No conversation found") {
                return vec![Heard::Lost];
            }
            // It gives the same name to a refused account, and then its own words say more.
            if self.trouble.as_deref() == Some("authentication_failed")
                && text.starts_with("Not logged in")
            {
                return vec![Heard::NotSignedIn];
            }
            return vec![Heard::Failed(if text.is_empty() {
                plain(&line["subtype"])
            } else {
                text
            })];
        }
        let mut heard = Vec::new();
        // Commands such as "/usage" answer here and nowhere else.
        if !std::mem::take(&mut self.wrote) && !text.trim().is_empty() {
            heard.push(Heard::Wrote(text));
        }
        let models = &line["modelUsage"];
        let model = match &models[&self.model] {
            Value::Null => models.as_object().and_then(|m| m.values().next()),
            found => Some(found),
        };
        if let Some(window) = model.and_then(|m| m["contextWindow"].as_u64()) {
            heard.push(Heard::Meter {
                used: self.used,
                window: u32::try_from(window).unwrap_or(0),
            });
        }
        // A version that does not say when it rests ends like this, unless it goes on by itself.
        heard.extend(self.over(!self.tells_rest && self.helpers == 0));
        heard
    }

    fn control(&mut self, line: &Value) -> Vec<Heard> {
        let (id, request) = (plain(&line["request_id"]), &line["request"]);
        if request["subtype"] != "can_use_tool" {
            let answer =
                json!({"subtype": "error", "request_id": id, "error": "Novifex cannot do this."});
            self.out
                .push(json!({"type": "control_response", "response": answer}));
            return Vec::new();
        }
        let call = self.ours(&request["tool_name"], &request["input"]);
        // That a command needs a yes is what we say ourselves.
        let mut why =
            plain(&request["decision_reason"]).replace("This command requires approval", "");
        let once = request["input"]["dangerouslyDisableSandbox"] == true;
        if once {
            why = format!("{why} It wants to leave the sandbox.")
                .trim()
                .into();
        }
        self.asked.insert(id.clone(), request["input"].clone());
        vec![Heard::Ask {
            id,
            calls: vec![call],
            why,
            once,
        }]
    }

    /// Its tool as one of ours where we have the same, so that the screen can show it.
    fn ours(&self, name: &Value, input: &Value) -> (String, Value) {
        let name = plain(name);
        let path = |key: &str| match input[key].as_str() {
            Some(path) => json!(self.folder.shown(path)),
            None => json!("."),
        };
        let mut arguments = match name.as_str() {
            "Bash" | "PowerShell" => json!({"command": input["command"]}),
            "Read" => {
                json!({"path": path("file_path"), "from": input["offset"], "lines": input["limit"]})
            }
            "Write" => json!({"path": path("file_path"), "content": input["content"]}),
            "Edit" => {
                json!({"path": path("file_path"), "old": input["old_string"], "new": input["new_string"],
                    "all": input["replace_all"]})
            }
            "Glob" => json!({"path": path("path"), "files": input["pattern"]}),
            "Grep" => {
                json!({"text": input["pattern"], "path": path("path"), "files": input["glob"]})
            }
            "WebFetch" => json!({"url": input["url"]}),
            "WebSearch" => json!({"query": input["query"]}),
            "Task" | "Agent" => json!({"task": input["prompt"]}),
            _ => return (name, input.clone()),
        };
        if let Some(fields) = arguments.as_object_mut() {
            fields.retain(|_, v| !v.is_null() && *v != false);
        }
        let tool = match name.as_str() {
            "Bash" | "PowerShell" => "run",
            "Read" => "read",
            "Write" => "write",
            "Edit" => "edit",
            "Glob" => "list",
            "Grep" => "search",
            "WebFetch" => "fetch",
            "WebSearch" => "web_search",
            _ => "agent",
        };
        (tool.into(), arguments)
    }
}

impl Talk for Claude {
    fn say(&mut self, words: Words) {
        // It forgets a message whose name it has heard before.
        let name = clock::new_uuid();
        let pictures = words.pictures.iter().filter_map(|url| {
            let (kind, data) = url.strip_prefix("data:")?.split_once(";base64,")?;
            let source = json!({"type": "base64", "media_type": kind, "data": data});
            Some(json!({"type": "image", "source": source}))
        });
        let text = json!({"type": "text", "text": words.text});
        let content: Vec<Value> = pictures.chain([text]).collect();
        let message = json!({"role": "user", "content": content});
        self.out.push(
            json!({"type": "user", "message": message, "parent_tool_use_id": null, "session_id": "",
            "uuid": name}),
        );
        self.waiting.push(name);
    }

    fn hear(&mut self, line: &Value) -> Vec<Heard> {
        // What its helpers do is theirs. Only their report counts here.
        let own = line["parent_tool_use_id"].is_null();
        match line["type"].as_str() {
            Some("system") => self.system(line),
            Some("stream_event") if own => self.stream(&line["event"]),
            Some("assistant") if own => self.assistant(line),
            Some("user") if own => self.user(line),
            // A message that a hook of the person refuses is not sent back, but it says that it has begun with it.
            Some("command_lifecycle") if line["state"] == "started" => {
                self.begun_with(&line["command_uuid"])
            }
            Some("control_request") => self.control(line),
            Some("control_cancel_request") => vec![Heard::AskGone(plain(&line["request_id"]))],
            Some("result") => self.result(line),
            Some(_) => Vec::new(),
            None => vec![Heard::Strange(line.to_string())],
        }
    }

    fn decide(&mut self, id: &str, answer: Result<(), String>) {
        let Some(input) = self.asked.remove(id) else {
            return;
        };
        let answer = match answer {
            Ok(()) => json!({"behavior": "allow", "updatedInput": input}),
            Err(text) => json!({"behavior": "deny", "message": text}),
        };
        let response = json!({"subtype": "success", "request_id": id, "response": answer});
        self.out
            .push(json!({"type": "control_response", "response": response}));
    }

    fn ask_from_now_on(&mut self) {
        if self.mode == Mode::All {
            self.mode = Mode::Ask;
            let request = json!({"subtype": "set_permission_mode", "mode": "default"});
            self.out
                .push(json!({"type": "control_request", "request_id": "mode", "request": request}));
        }
    }

    fn left(&self) -> usize {
        self.waiting.len()
    }

    fn would_wake(&self) -> bool {
        self.commands + self.helpers > 0
    }

    fn out(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.out)
    }
}

fn plain(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Temp;

    fn claude(temp: &Temp) -> Claude {
        Claude::new(Mode::Ask, Folder::open(temp.path()).unwrap(), true)
    }

    fn assistant(block: Value) -> Value {
        json!({"type": "assistant", "message": {"content": [block]}, "parent_tool_use_id": null})
    }

    fn result(more: Value) -> Value {
        let mut line = json!({"type": "result", "subtype": "success", "is_error": false, "result": "", "modelUsage": {}});
        line.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        line
    }

    #[test]
    fn its_tools_become_ours_where_we_have_the_same() {
        let temp = Temp::new();
        let claude = claude(&temp);
        let ours = |name: &str, input: Value| claude.ours(&json!(name), &input);
        let path = temp.path().join("src").join("a.rs");
        let edit =
            json!({"file_path": path, "old_string": "a", "new_string": "b", "replace_all": false});
        assert_eq!(
            ours("Edit", edit),
            (
                "edit".into(),
                json!({"path": "src/a.rs", "old": "a", "new": "b"})
            )
        );
        assert_eq!(
            ours("Glob", json!({"pattern": "*.rs"})),
            ("list".into(), json!({"path": ".", "files": "*.rs"}))
        );
        assert_eq!(
            ours("PowerShell", json!({"command": "ls"})),
            ("run".into(), json!({"command": "ls"}))
        );
        let other = json!({"x": 1});
        assert_eq!(
            ours("mcp__a__b", other.clone()),
            ("mcp__a__b".into(), other)
        );
    }

    #[test]
    fn answers_a_question_with_the_untouched_input() {
        let temp = Temp::new();
        let mut claude = claude(&temp);
        let input = json!({"command": "rm x", "dangerouslyDisableSandbox": true});
        let ask = json!({"type": "control_request", "request_id": "r", "request": {"subtype": "can_use_tool",
            "tool_name": "Bash", "input": input, "permission_suggestions": [{"type": "addRules"}]}});
        assert_eq!(
            claude.hear(&ask),
            [Heard::Ask {
                id: "r".into(),
                calls: vec![("run".into(), json!({"command": "rm x"}))],
                why: "It wants to leave the sandbox.".into(),
                once: true,
            }]
        );
        claude.decide("r", Ok(()));
        // Its own suggestion would be written into the settings of the folder.
        let answer = json!({"behavior": "allow", "updatedInput": input});
        assert_eq!(claude.out()[0]["response"]["response"], answer);
        claude.hear(
            &json!({"type": "control_request", "request_id": "s", "request": {"subtype": "new"}}),
        );
        assert_eq!(claude.out()[0]["response"]["subtype"], "error");
    }

    #[test]
    fn a_failure_that_calls_itself_a_success_is_a_failure() {
        let temp = Temp::new();
        let error = |kind: &str| {
            let mut claude = claude(&temp);
            let mut line = assistant(json!({"type": "text", "text": "Not logged in"}));
            line["error"] = kind.into();
            assert_eq!(claude.hear(&line), []);
            claude.hear(&result(
                json!({"is_error": true, "result": "Not logged in"}),
            ))
        };
        assert_eq!(error("authentication_failed"), [Heard::NotSignedIn]);
        assert_eq!(
            error("billing_error"),
            [Heard::Failed("Not logged in".into())]
        );
        let lost = json!({"subtype": "error_during_execution", "is_error": true, "result": null,
            "errors": ["No conversation found with session ID: x"]});
        let mut claude = claude(&temp);
        claude.say("One".into());
        assert_eq!(claude.hear(&result(lost)), [Heard::Lost]);
    }

    /// Says something and returns the line with which the program shows that it has begun with it.
    fn said(claude: &mut Claude, text: &str) -> Value {
        claude.say(text.into());
        let name = claude.waiting.last().unwrap();
        json!({"type": "user", "isReplay": true, "uuid": name, "message": {}, "parent_tool_use_id": null})
    }

    /// In the first two, a result comes that is not the end: one about a command of the last time before it has even begun
    /// with our message, and one before a command in the background wakes it up. In the last one, a hook of the person
    /// refused the message, which is then never sent back.
    #[test]
    fn the_end_is_where_the_real_program_rests() {
        for lines in [
            include_str!("recorded/claude-resumed.jsonl"),
            include_str!("recorded/claude-woken.jsonl"),
            include_str!("recorded/claude-refused.jsonl"),
        ] {
            let temp = Temp::new();
            let mut claude = claude(&temp);
            let taken = said(&mut claude, "Now.");
            let lines: Vec<Value> = lines
                .replace("\"ours\"", &taken["uuid"].to_string())
                .lines()
                .map(|l| serde_json::from_str(l).unwrap())
                .collect();
            let is_end = |l: &Value| claude.hear(l).contains(&Heard::Over);
            let ends: Vec<bool> = lines.iter().map(is_end).collect();
            assert_eq!(ends.iter().position(|e| *e), Some(lines.len() - 1));
        }
    }

    #[test]
    fn a_picture_comes_before_its_words() {
        let mut claude = claude(&Temp::new());
        claude.out();
        claude.say(Words {
            text: "Look.".into(),
            pictures: vec!["data:image/png;base64,YWJj".into()],
        });
        assert_eq!(
            claude.out()[0]["message"]["content"],
            json!([
                {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "YWJj"}},
                {"type": "text", "text": "Look."},
            ])
        );
    }

    #[test]
    fn a_refused_message_is_answered_with_the_words_of_the_hook_once() {
        let temp = Temp::new();
        let mut claude = claude(&temp);
        let lines = include_str!("recorded/claude-refused.jsonl").lines();
        let heard = lines.flat_map(|l| claude.hear(&serde_json::from_str(l).unwrap()));
        let said: Vec<Heard> = heard.filter(|h| matches!(h, Heard::Wrote(_))).collect();
        assert!(
            matches!(&said[..], [Heard::Wrote(text)] if text.ends_with("no secrets please")),
            "{said:?}"
        );
    }

    #[test]
    fn a_message_on_its_way_is_not_left_behind() {
        let temp = Temp::new();
        let mut claude = claude(&temp);
        let rests = json!({"type": "system", "subtype": "session_state_changed", "state": "idle"});
        let first = said(&mut claude, "One");
        claude.hear(&first);
        let second = said(&mut claude, "Two");
        assert_eq!(claude.hear(&rests), []);
        claude.hear(&second);
        assert_eq!(claude.hear(&rests), [Heard::Over]);
    }

    #[test]
    fn a_command_in_the_background_does_not_promise_to_go_on() {
        let temp = Temp::new();
        let mut claude = claude(&temp);
        let line = json!({"type": "user", "parent_tool_use_id": null, "tool_use_result": {"stdout": "", "backgroundTaskId": "b"},
            "message": {"content": [{"type": "tool_result", "tool_use_id": "t", "content": "You will be notified."}]}});
        let (key, text) = ("t".into(), BEHIND.into());
        assert_eq!(
            claude.hear(&line),
            [Heard::Answer {
                key,
                ok: true,
                text
            }]
        );
    }

    #[test]
    fn an_older_version_is_over_when_every_message_was_taken_and_every_helper_is_done() {
        let temp = Temp::new();
        let mut claude = claude(&temp);
        let tasks = |tasks: Value| json!({"type": "system", "subtype": "background_tasks_changed", "tasks": tasks});
        let first = said(&mut claude, "One");
        // About something that it did before.
        assert_eq!(claude.hear(&result(json!({}))), []);
        claude.hear(&first);
        let second = said(&mut claude, "Two");
        assert_eq!(claude.hear(&result(json!({}))), []);
        claude.hear(&second);
        claude.hear(&tasks(
            json!([{"task_type": "local_agent"}, {"task_type": "local_bash"}]),
        ));
        assert_eq!(claude.hear(&result(json!({}))), []);
        claude.hear(&tasks(json!([{"task_type": "local_agent"}])));
        assert!(claude.would_wake());
        claude.hear(&tasks(json!([{"task_type": "local_bash"}])));
        // A command of its own, such as "/usage", answers only here.
        let end =
            result(json!({"result": "You used 3.", "modelUsage": {"m": {"contextWindow": 9}}}));
        assert_eq!(
            claude.hear(&end),
            [
                Heard::Wrote("You used 3.".into()),
                Heard::Meter { used: 0, window: 9 },
                Heard::Over
            ]
        );
    }

    #[test]
    fn what_its_helpers_do_stays_with_them() {
        let temp = Temp::new();
        let mut claude = claude(&temp);
        let mut line = assistant(json!({"type": "text", "text": "hm"}));
        line["parent_tool_use_id"] = "toolu_1".into();
        assert_eq!(claude.hear(&line), []);
        let launched = json!({"type": "user", "parent_tool_use_id": null, "message": {"content": [{"type": "tool_result",
            "tool_use_id": "toolu_1", "content": [{"type": "text", "text": "Async agent launched successfully. (internal)"}]}]}});
        let text = "It works in the background.".to_string();
        assert_eq!(
            claude.hear(&launched),
            [Heard::Answer {
                key: "toolu_1".into(),
                ok: true,
                text
            }]
        );
    }
}
