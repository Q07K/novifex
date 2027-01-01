//! What a hook is told, in the names of Claude Code.

use super::On;
use crate::exec::{Folder, Shell};
use crate::tools::{change, flag, number};
use novifex_rules::policy::Mode;
use serde_json::{Map, Value, json};
use std::path::Path;

/// Whose work it is.
#[derive(Clone)]
pub struct Who {
    /// The chat. For a helper, the one that gave it its work.
    pub session: String,
    /// Number and kind of a helper.
    pub agent: Option<(String, &'static str)>,
    /// For a helper, the message there that its work is for.
    pub prompt: Option<usize>,
}

impl Who {
    /// A chat that is no helper.
    pub fn main(chat: &str) -> Self {
        Self {
            session: chat.into(),
            agent: None,
            prompt: None,
        }
    }

    /// The chat that does the work.
    pub fn own(&self) -> &str {
        self.agent.as_ref().map_or(&self.session, |(id, _)| id)
    }

    /// The name of a message. `line` is the one in the chat that does the work.
    pub fn prompt_id(&self, line: usize) -> String {
        format!("{}-{}", self.session, self.prompt.unwrap_or(line))
    }
}

/// What every hook is told. `line` is the message that the work is about.
pub fn base(
    on: On,
    who: &Who,
    line: usize,
    cwd: &Path,
    mode: Mode,
    model: &str,
    transcript: &Path,
) -> Map<String, Value> {
    let mode = match mode {
        Mode::Look => "plan",
        Mode::Ask => "default",
        Mode::All => "bypassPermissions",
    };
    let mut told = Map::new();
    let mut say = |key: &str, value: &str| told.insert(key.into(), value.into());
    // These two first, because some hooks only look at the start.
    say("hook_event_name", on.name());
    say("session_id", &who.session);
    say("prompt_id", &who.prompt_id(line));
    say("transcript_path", &transcript.to_string_lossy());
    say("cwd", &cwd.to_string_lossy());
    say("permission_mode", mode);
    say("model", model);
    if let Some((id, kind)) = &who.agent {
        say("agent_id", id);
        say("agent_type", kind);
    }
    told
}

/// How hooks call a helper with this role.
pub fn agent_type(role: &str) -> &'static str {
    if role == "review" {
        "review"
    } else {
        "Explore"
    }
}

/// Name and input of a tool.
pub fn tool(name: &str, arguments: &Value, folder: &Folder, shell: &Shell) -> (String, Value) {
    let text = |key: &str| arguments[key].as_str().unwrap_or_default();
    let mut input = Map::new();
    let mut put = |key: &str, value: Value| {
        if !value.is_null() {
            input.insert(key.into(), value);
        }
    };
    let count = |key: &str| number(arguments, key).map_or(Value::Null, Value::from);
    let name = match name {
        "run" => {
            put("command", arguments["command"].clone());
            let seconds = number(arguments, "seconds");
            put(
                "timeout",
                seconds.map_or(Value::Null, |s| (s * 1000).into()),
            );
            match shell {
                Shell::Bash(_) => "Bash",
                Shell::PowerShell => "PowerShell",
            }
        }
        "write" => {
            put("file_path", full(arguments, folder).into());
            put(
                "content",
                change::content(arguments).unwrap_or_default().into(),
            );
            "Write"
        }
        "edit" => {
            put("file_path", full(arguments, folder).into());
            put("old_string", arguments["old"].clone());
            put("new_string", arguments["new"].clone());
            put("replace_all", flag(arguments, "all").into());
            "Edit"
        }
        "read" => {
            put("file_path", full(arguments, folder).into());
            put("offset", count("from"));
            put("limit", count("lines"));
            "Read"
        }
        "list" => {
            let files = Some(text("files")).filter(|f| !f.is_empty());
            put("pattern", files.unwrap_or("*").into());
            put("path", full(arguments, folder).into());
            "Glob"
        }
        "search" => {
            put("pattern", arguments["text"].clone());
            put("path", full(arguments, folder).into());
            put("glob", arguments["files"].clone());
            "Grep"
        }
        "helper" => {
            let task = text("task");
            let first = task.lines().next().unwrap_or_default();
            put("prompt", task.into());
            let short: String = first.chars().take(80).collect();
            put("description", short.into());
            put("subagent_type", agent_type(text("role")).into());
            "Agent"
        }
        "skill" => {
            put("skill", arguments["name"].clone());
            put("args", arguments["file"].clone());
            "Skill"
        }
        "mcp_call" => {
            let server = text("server");
            let server = match server.split_once(':') {
                Some((plugin, server)) => format!("plugin_{plugin}_{server}"),
                None => server.into(),
            };
            let inner = crate::extend::inner(arguments).unwrap_or_default();
            return (
                format!("mcp__{}__{}", plain(&server), plain(text("tool"))),
                inner,
            );
        }
        other => return (format!("mcp__novifex__{other}"), arguments.clone()),
    };
    (name.into(), Value::Object(input))
}

/// Names of MCP tools have no other letters there.
fn plain(name: &str) -> String {
    let fits = |c: char| c.is_ascii_alphanumeric() || "_-".contains(c);
    name.chars()
        .map(|c| if fits(c) { c } else { '_' })
        .collect()
}

/// The whole path of what a call names. Without one, it is about the project.
fn full(arguments: &Value, folder: &Folder) -> String {
    let path = arguments["path"].as_str();
    match folder.place(path.unwrap_or(".")) {
        Ok(place) => place.full.to_string_lossy().into(),
        Err(_) => path.unwrap_or_default().into(),
    }
}

/// What came of a call that worked.
pub fn response(name: &str, arguments: &Value, text: &str, folder: &Folder) -> Value {
    match name {
        "run" => json!({"stdout": text, "stderr": "", "interrupted": false, "isImage": false}),
        "write" => {
            let kind = if text.starts_with("Created ") {
                "create"
            } else {
                "update"
            };
            json!({"filePath": full(arguments, folder), "type": kind, "content": text})
        }
        _ => json!({"content": text}),
    }
}

/// What came of one that did not. For a command, hooks look for its exit code at the start.
pub fn error(name: &str, text: &str) -> String {
    let code = text.rsplit_once("\n[exit code ").filter(|_| name == "run");
    match code.and_then(|(output, code)| Some((output, code.strip_suffix(']')?))) {
        Some(("(no output)", code)) => format!("Exit code {code}"),
        Some((output, code)) => format!("Exit code {code}\n{output}"),
        None => text.into(),
    }
}

/// The same for everything that is about one call.
pub fn call_id(chat: &str, call: u32) -> String {
    format!("toolu_{chat}_{call}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Temp;

    const PROJECT: &str = "/work/a";

    fn named(who: &Who, mode: Mode) -> Map<String, Value> {
        let (cwd, transcript) = (Path::new(PROJECT), Path::new("/home/t.jsonl"));
        base(On::Stop, who, 7, cwd, mode, "m", transcript)
    }

    #[test]
    fn says_who_and_where() {
        let main = Who::main("c1");
        let told = named(&main, Mode::Ask);
        let text = Value::Object(told.clone()).to_string();
        let start = r#"{"hook_event_name":"Stop","session_id":"c1","#;
        assert!(text.starts_with(start), "{text}");
        assert_eq!(told["prompt_id"], "c1-7");
        assert_eq!(told["cwd"], PROJECT);
        assert_eq!(told["model"], "m");
        assert_eq!(told["transcript_path"], "/home/t.jsonl");
        assert!(!told.contains_key("agent_id") && !told.contains_key("agent_type"));

        let helper = Who {
            session: "c1".into(),
            agent: Some(("h2".into(), "Explore")),
            prompt: Some(3),
        };
        let told = named(&helper, Mode::Look);
        let ids = ["session_id", "prompt_id", "agent_id", "agent_type"].map(|key| &told[key]);
        assert_eq!(ids, ["c1", "c1-3", "h2", "Explore"]);
    }

    #[test]
    fn modes() {
        let who = Who::main("c");
        let of = |mode| named(&who, mode)["permission_mode"].clone();
        let all = [Mode::Look, Mode::Ask, Mode::All].map(of);
        assert_eq!(all, ["plan", "default", "bypassPermissions"]);
    }

    #[test]
    fn every_tool_has_a_name_there() {
        let temp = Temp::new();
        let folder = Folder::open(temp.path()).unwrap();
        let known = [
            "run", "write", "edit", "read", "list", "search", "helper", "skill", "mcp_call",
        ];
        let given = json!({"path": "a", "x": 1});
        for one in crate::tools::all() {
            let name = one.tool().name;
            let (there, input) = tool(&name, &given, &folder, &Shell::PowerShell);
            if known.contains(&name.as_str()) {
                assert!(!there.contains("novifex"), "{name}");
            } else {
                assert_eq!((there, &input), (format!("mcp__novifex__{name}"), &given));
            }
        }
    }

    #[test]
    fn translates() {
        let temp = Temp::new();
        let folder = Folder::open(temp.path()).unwrap();
        let bash = Shell::Bash("bash".into());
        let to = |name: &str, arguments: Value| tool(name, &arguments, &folder, &bash);
        let root = folder.root().to_string_lossy().into_owned();
        let file = folder.root().join("a.ts").to_string_lossy().into_owned();
        let is = |name: &str, input: Value| (name.to_string(), input);

        assert_eq!(
            to("run", json!({"command": "ls", "seconds": 5})),
            is("Bash", json!({"command": "ls", "timeout": 5000}))
        );
        let (shell, input) = tool(
            "run",
            &json!({"command": "ls"}),
            &folder,
            &Shell::PowerShell,
        );
        assert_eq!((shell, input), is("PowerShell", json!({"command": "ls"})));
        assert_eq!(
            to("write", json!({"path": "a.ts", "content": "x"})),
            is("Write", json!({"file_path": file, "content": "x"}))
        );
        assert_eq!(
            to(
                "edit",
                json!({"path": "a.ts", "old": "x", "new": "y", "all": true})
            ),
            is(
                "Edit",
                json!({"file_path": file, "old_string": "x", "new_string": "y", "replace_all": true})
            )
        );
        assert_eq!(
            to("read", json!({"path": "a.ts", "from": 3, "lines": 9})),
            is("Read", json!({"file_path": file, "offset": 3, "limit": 9}))
        );
        assert_eq!(
            to("list", json!({})),
            is("Glob", json!({"pattern": "*", "path": root}))
        );
        assert_eq!(
            to("search", json!({"text": "x", "files": "*.ts"})),
            is(
                "Grep",
                json!({"pattern": "x", "path": root, "glob": "*.ts"})
            )
        );
        let (name, input) = to("helper", json!({"role": "explore", "task": "Look.\nMore."}));
        assert_eq!(name, "Agent");
        assert_eq!(
            input,
            json!({"prompt": "Look.\nMore.", "description": "Look.", "subagent_type": "Explore"})
        );
        assert_eq!(
            to("skill", json!({"name": "p:s"})),
            is("Skill", json!({"skill": "p:s"}))
        );
        let call = |server: &str| json!({"server": server, "tool": "t", "arguments": {"a": 1}});
        assert_eq!(
            to("mcp_call", call("p:s")),
            is("mcp__plugin_p_s__t", json!({"a": 1}))
        );
        assert_eq!(to("mcp_call", call("my s")).0, "mcp__my_s__t");
        // Models also send the arguments as a text.
        let as_text = json!({"server": "s", "tool": "t", "arguments": "{\"a\": 1}"});
        assert_eq!(to("mcp_call", as_text).1, json!({"a": 1}));
        // A path that makes no sense is still shown. The tool will say what is wrong with it.
        if cfg!(windows) {
            assert_eq!(to("read", json!({"path": "a:b"})).1["file_path"], "a:b");
        }
    }

    #[test]
    fn says_what_came_of_it() {
        let temp = Temp::new();
        let folder = Folder::open(temp.path()).unwrap();
        let file = folder.root().join("a").to_string_lossy().into_owned();
        assert_eq!(
            response("run", &json!({"command": "ls"}), "out", &folder),
            json!({"stdout": "out", "stderr": "", "interrupted": false, "isImage": false})
        );
        let write = json!({"path": "a", "content": "x"});
        let made = |text: &str| response("write", &write, text, &folder);
        assert_eq!(
            made("Created a."),
            json!({"filePath": file, "type": "create", "content": "Created a."})
        );
        assert_eq!(made("Replaced a.")["type"], "update");
        assert_eq!(
            response("list", &json!({}), "x", &folder),
            json!({"content": "x"})
        );

        assert_eq!(error("run", "out\n[exit code 3]"), "Exit code 3\nout");
        assert_eq!(error("run", "(no output)\n[exit code 1]"), "Exit code 1");
        assert_eq!(error("run", "x\n[stopped]"), "x\n[stopped]");
        assert_eq!(error("read", "a\n[exit code 3]"), "a\n[exit code 3]");
        assert_eq!(call_id("c1", 4), "toolu_c1_4");
    }
}
