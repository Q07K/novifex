//! Which hooks a plugin brings, and which of them fit what happens.

use crate::exec::{Folder, with_slashes};
use crate::extend::json;
use ignore::gitignore::GitignoreBuilder;
use regex::Regex;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

const FILE: &str = "hooks/hooks.json";

/// When a hook runs. Claude Code has more of these, but plugins seldom use them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum On {
    SessionStart,
    UserPromptSubmit,
    UserPromptExpansion,
    PreToolUse,
    PermissionRequest,
    PostToolUse,
    PostToolUseFailure,
    SubagentStart,
    Stop,
    StopFailure,
}

impl On {
    pub const ALL: [Self; 10] = [
        Self::SessionStart,
        Self::UserPromptSubmit,
        Self::UserPromptExpansion,
        Self::PreToolUse,
        Self::PermissionRequest,
        Self::PostToolUse,
        Self::PostToolUseFailure,
        Self::SubagentStart,
        Self::Stop,
        Self::StopFailure,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::SessionStart => "SessionStart",
            Self::UserPromptSubmit => "UserPromptSubmit",
            Self::UserPromptExpansion => "UserPromptExpansion",
            Self::PreToolUse => "PreToolUse",
            Self::PermissionRequest => "PermissionRequest",
            Self::PostToolUse => "PostToolUse",
            Self::PostToolUseFailure => "PostToolUseFailure",
            Self::SubagentStart => "SubagentStart",
            Self::Stop => "Stop",
            Self::StopFailure => "StopFailure",
        }
    }

    fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|on| on.name() == name)
    }

    /// It is about one call of a tool.
    pub fn is_of_a_tool(self) -> bool {
        matches!(
            self,
            Self::PreToolUse
                | Self::PermissionRequest
                | Self::PostToolUse
                | Self::PostToolUseFailure
        )
    }

    fn has_matcher(self) -> bool {
        !matches!(self, Self::UserPromptSubmit | Self::Stop)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Run {
    /// In this shell, or in the usual one.
    Line {
        command: String,
        shell: Option<String>,
    },
    /// Without a shell.
    Program { command: String, args: Vec<String> },
}

/// Whether the work goes on while the hook runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Later {
    No,
    Async,
    /// It can also wake a chat that rests.
    Wake,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hook {
    pub plugin: String,
    /// The folder of the plugin.
    pub root: PathBuf,
    pub on: On,
    pub matcher: String,
    pub only_if: Option<String>,
    pub run: Run,
    pub limit: Duration,
    pub later: Later,
    /// A hook that guards something says with this that its own failure counts as a no.
    pub failure_blocks: bool,
}

/// Why a hook never runs here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Nothing here happens under this name.
    Event,
    /// It is no command.
    Kind,
    /// Its `matcher` cannot be read.
    Matcher,
    /// `if` only works for tools.
    If,
    /// Code for the screen of Claude Code.
    Modules,
    /// It stands in a skill.
    Skill,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Unused {
    pub on: String,
    pub what: String,
    pub why: Why,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub hooks: Vec<Hook>,
    pub unused: Vec<Unused>,
    pub problem: Option<String>,
}

/// The hooks of the plugin in this folder.
pub fn read(folder: &Folder, manifest: &Value, plugin: &str) -> Found {
    let mut found = Found::default();
    let mut lists = Vec::new();
    // One that leads out is there too, and reading it says so.
    let there = folder
        .place(FILE)
        .is_ok_and(|at| !at.inside || at.full.exists());
    if there {
        lists.push(json(folder, FILE));
    }
    let named = match &manifest["hooks"] {
        Value::Array(all) => all.as_slice(),
        Value::Null => &[],
        one => std::slice::from_ref(one),
    };
    for one in named {
        match one {
            Value::String(path) => lists.push(json(folder, path)),
            list => lists.push(Ok(list.clone())),
        }
    }
    for list in lists {
        let list = list.and_then(|list| {
            found.take_modules(&list);
            // In the manifest, the events can also stand there by themselves.
            let events = if list["hooks"].is_null() {
                &list
            } else {
                &list["hooks"]
            };
            let events = events.as_object().cloned();
            events.ok_or("There is no list of hooks in its file for them.".into())
        });
        match list {
            Ok(events) => {
                for (on, groups) in events.iter().filter(|(_, groups)| groups.is_array()) {
                    found.take(on, groups, folder.root(), plugin);
                }
            }
            Err(why) => found.problem = Some(why),
        }
    }
    found
}

impl Found {
    fn take_modules(&mut self, list: &Value) {
        for module in list["modules"].as_array().into_iter().flatten() {
            let what = module.as_str().unwrap_or_default();
            self.leave_out("", what, Why::Modules);
        }
    }

    fn leave_out(&mut self, on: &str, what: &str, why: Why) {
        let (on, what) = (on.to_string(), what.to_string());
        let one = Unused { on, what, why };
        if !self.unused.contains(&one) {
            self.unused.push(one);
        }
    }

    fn take(&mut self, event: &str, groups: &Value, root: &Path, plugin: &str) {
        for group in groups.as_array().into_iter().flatten() {
            let matcher = group["matcher"].as_str().unwrap_or_default();
            for hook in group["hooks"].as_array().into_iter().flatten() {
                let text = |key: &str| hook[key].as_str().map(str::to_string);
                let kind = text("type").unwrap_or_default();
                let command = text("command").filter(|c| !c.trim().is_empty());
                let what = command.clone().unwrap_or_else(|| kind.clone());
                let Some(on) = On::named(event) else {
                    self.leave_out(event, &what, Why::Event);
                    continue;
                };
                let Some(command) = command.filter(|_| kind == "command") else {
                    self.leave_out(event, &what, Why::Kind);
                    continue;
                };
                let matcher = if on.has_matcher() { matcher } else { "" };
                if Matcher::read(matcher).is_none() {
                    self.leave_out(event, &what, Why::Matcher);
                    continue;
                }
                let only_if = text("if").filter(|t| !t.trim().is_empty());
                if only_if.is_some() && !on.is_of_a_tool() {
                    self.leave_out(event, &what, Why::If);
                    continue;
                }
                let usual = if on == On::UserPromptSubmit {
                    30.0
                } else {
                    600.0
                };
                let limit = hook["timeout"].as_f64().filter(|t| *t > 0.0);
                let args = hook["args"].as_array().map(|args| {
                    let args = args.iter().filter_map(Value::as_str);
                    args.map(str::to_string).collect()
                });
                let hook = Hook {
                    plugin: plugin.into(),
                    root: root.into(),
                    on,
                    matcher: matcher.into(),
                    only_if,
                    run: match args {
                        Some(args) => Run::Program { command, args },
                        None => Run::Line {
                            command,
                            shell: text("shell"),
                        },
                    },
                    limit: Duration::from_secs_f64(limit.unwrap_or(usual).min(1e6)),
                    later: if hook["asyncRewake"] == true {
                        Later::Wake
                    } else if hook["async"] == true {
                        Later::Async
                    } else {
                        Later::No
                    },
                    failure_blocks: hook["onFailure"] == "block",
                };
                if !self.hooks.contains(&hook) {
                    self.hooks.push(hook);
                }
            }
        }
    }

    /// What the person says yes to. The same text as long as the same programs run at the same times.
    pub fn seen(&self) -> String {
        let one = |hook: &Hook| {
            let Hook {
                on,
                matcher,
                only_if,
                run,
                limit,
                later,
                failure_blocks,
                ..
            } = hook;
            format!("{on:?} {matcher:?} {only_if:?} {run:?} {limit:?} {later:?} {failure_blocks}")
        };
        let all: Vec<String> = self.hooks.iter().map(one).collect();
        all.join("\n")
    }
}

enum Matcher<'a> {
    All,
    Names(&'a str),
    Pattern(Regex),
}

impl<'a> Matcher<'a> {
    fn read(text: &'a str) -> Option<Self> {
        let plain = |c: char| c.is_ascii_alphanumeric() || "_- ,|".contains(c);
        Some(if text.trim().is_empty() || text == "*" {
            Self::All
        } else if text.chars().all(plain) {
            Self::Names(text)
        } else {
            Self::Pattern(Regex::new(text).ok()?)
        })
    }

    fn fits(&self, name: &str) -> bool {
        match self {
            Self::All => true,
            Self::Names(names) => names.split(['|', ',']).any(|n| n.trim() == name),
            Self::Pattern(pattern) => pattern.is_match(name),
        }
    }
}

impl Hook {
    /// Whether it runs for what happens now. `call` is the tool and its input, if it is about one.
    pub fn fits(&self, what: &str, call: Option<(&str, &Value)>, folder: &Path) -> bool {
        Matcher::read(&self.matcher).is_some_and(|matcher| matcher.fits(what))
            && match (&self.only_if, call) {
                (Some(only_if), Some((tool, input))) => is_met(only_if, tool, input, folder),
                _ => true,
            }
    }
}

/// Whether a condition such as `Bash(git push *)` fits this call. In doubt it does: a hook that guards something must
/// not be left out because we cannot read its condition.
fn is_met(condition: &str, tool: &str, input: &Value, folder: &Path) -> bool {
    let condition = condition.trim();
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let (name, rest) = condition.split_at(condition.find(|c| !word(c)).unwrap_or(condition.len()));
    let pattern = rest.strip_prefix('(').and_then(|p| p.strip_suffix(')'));
    if name.is_empty() || (pattern.is_none() && !rest.is_empty()) {
        return true;
    }
    if name != tool {
        return false;
    }
    let Some(pattern) = pattern else {
        return true;
    };
    match tool {
        "Bash" | "PowerShell" => {
            let line = input["command"].as_str().unwrap_or_default();
            commands(line).is_none_or(|all| all.iter().any(|one| is_like(one, pattern)))
        }
        "Read" | "Write" | "Edit" => {
            let path = input["file_path"].as_str().unwrap_or_default();
            is_file_like(Path::new(path), pattern, folder)
        }
        _ => true,
    }
}

/// The single commands of a line, without the variables that are set before them. None if that is not plain to see.
fn commands(line: &str) -> Option<Vec<String>> {
    let mut all = vec![String::new()];
    let mut quote = None;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        let last = all.last_mut().expect("there is always one");
        match (quote, c) {
            (Some('\''), '\'') | (Some('"'), '"') => quote = None,
            (None, '\'' | '"') => quote = Some(c),
            (Some('\''), _) => {}
            (_, '`') => return None,
            (Some('"'), '$') if chars.peek() == Some(&'(') => return None,
            // Commands in groups, blocks and functions.
            (None, '(' | ')') => return None,
            (None, '{')
                if chars.peek() != Some(&'}')
                    && last.chars().last().is_none_or(char::is_whitespace) =>
            {
                return None;
            }
            // One command on two lines.
            (_, '\\') if matches!(chars.peek(), Some('\n' | '\r')) => return None,
            (_, '\\') => {
                last.push(c);
                last.extend(chars.next());
                continue;
            }
            (None, ';' | '|' | '&' | '\n') => {
                all.push(String::new());
                continue;
            }
            _ => {}
        }
        last.push(c);
    }
    let set = Regex::new(r#"^\s*(?:[A-Za-z_]\w*=(?:'[^']*'|"[^"]*"|\S)*\s+)*"#)
        .expect("the pattern is fixed");
    let bare = |one: String| set.replace(&one, "").trim().to_string();
    let all: Vec<_> = all
        .into_iter()
        .map(bare)
        .filter(|c| !c.is_empty())
        .collect();
    let is_plain = |one: &String| {
        let first = one.split_whitespace().next().unwrap_or_default();
        !STARTS_OTHERS.contains(&first)
    };
    (quote.is_none() && all.iter().all(is_plain)).then_some(all)
}

/// What can stand before a command, or takes one as its words.
const STARTS_OTHERS: [&str; 32] = [
    "!",
    "if",
    "then",
    "elif",
    "else",
    "do",
    "while",
    "until",
    "time",
    "exec",
    "command",
    "builtin",
    "eval",
    "env",
    "sudo",
    "doas",
    "nohup",
    "nice",
    "timeout",
    "stdbuf",
    "setsid",
    "xargs",
    "sh",
    "bash",
    "zsh",
    "dash",
    "cmd",
    "cmd.exe",
    "pwsh",
    "powershell",
    "powershell.exe",
    "iex",
];

/// `*` stands for anything. At the end, after a blank or as `:*`, also for nothing at all.
fn is_like(command: &str, pattern: &str) -> bool {
    let pattern = pattern.trim();
    let start = pattern.strip_suffix(":*").or(pattern.strip_suffix(" *"));
    let (start, end) = match start {
        Some(start) => (start, r"(?:\s.*)?"),
        None => (pattern, ""),
    };
    let parts: Vec<String> = start.split('*').map(regex::escape).collect();
    Regex::new(&format!("(?s)^{}{end}$", parts.join(".*"))).is_ok_and(|like| like.is_match(command))
}

/// As `.gitignore` names files. It starts in the project.
fn is_file_like(path: &Path, pattern: &str, folder: &Path) -> bool {
    // Places outside of the project.
    if pattern.starts_with("//") || pattern.starts_with('~') {
        return true;
    }
    let mut like = GitignoreBuilder::new(folder);
    if like.add_line(None, pattern).is_err() {
        return true;
    }
    let Ok(like) = like.build() else {
        return true;
    };
    match Path::new(&with_slashes(path)).strip_prefix(with_slashes(folder)) {
        Ok(short) => like.matched_path_or_any_parents(short, false).is_ignore(),
        Err(_) => like.matched(path, false).is_ignore(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Temp;
    use serde_json::json;

    fn of(files: &[(&str, &str)], manifest: Value) -> Found {
        let temp = Temp::new();
        files.iter().for_each(|(name, text)| temp.write(name, text));
        read(&Folder::open(temp.path()).unwrap(), &manifest, "p")
    }

    fn one(on: &str, matcher: &str, hook: Value) -> Found {
        let all = json!({"hooks": {on: [{"matcher": matcher, "hooks": [hook]}]}});
        of(&[("hooks/hooks.json", &all.to_string())], json!({}))
    }

    fn lines(found: &Found) -> Vec<&str> {
        let line = |hook: &Hook| -> &str {
            let (Run::Line { command, .. } | Run::Program { command, .. }) = &hook.run;
            // The test only needs to look at them.
            Box::leak(command.clone().into_boxed_str())
        };
        found.hooks.iter().map(line).collect()
    }

    #[test]
    fn reads_both_places_and_the_manifest_itself() {
        let file = |line: &str| json!({"hooks": {"Stop": [{"hooks": [{"type": "command", "command": line}]}]}});
        let (a, b) = (file("a").to_string(), file("b").to_string());
        let files = [
            ("hooks/hooks.json", a.as_str()),
            ("more/b.json", b.as_str()),
        ];
        assert_eq!(lines(&of(&files, json!({}))), ["a"]);
        assert_eq!(
            lines(&of(&files, json!({"hooks": "./more/b.json"}))),
            ["a", "b"]
        );
        let list = json!({"hooks": ["./hooks/hooks.json", "more/b.json"]});
        assert_eq!(
            lines(&of(&files, list)),
            ["a", "b"],
            "the same file counts once"
        );
        assert_eq!(lines(&of(&files[1..], json!({"hooks": file("c")}))), ["c"]);
        let bare = json!({"hooks": file("d")["hooks"]});
        assert_eq!(lines(&of(&[], bare)), ["d"]);
    }

    #[test]
    fn names_what_it_does_not_use() {
        let command = json!({"type": "command", "command": "x"});
        let all = json!({
            "modules": ["./m.js"],
            "hooks": {
                "Notification": [{"hooks": [command]}],
                "PreToolUse": [
                    {"matcher": "Bash", "hooks": [{"type": "http", "url": "https://example.com"}]},
                    {"matcher": "(?=a)", "hooks": [command]},
                ],
                "Stop": [{"hooks": [{"type": "command", "command": "x", "if": "Bash(git *)"}]}],
            },
        });
        let found = of(&[("hooks/hooks.json", &all.to_string())], json!({}));
        assert!(
            found.hooks.is_empty() && found.problem.is_none(),
            "{found:?}"
        );
        let mut why: Vec<(&str, Why)> = found
            .unused
            .iter()
            .map(|u| (u.on.as_str(), u.why))
            .collect();
        why.sort_by_key(|(on, why)| (*on, format!("{why:?}")));
        assert_eq!(
            why,
            [
                ("", Why::Modules),
                ("Notification", Why::Event),
                ("PreToolUse", Why::Kind),
                ("PreToolUse", Why::Matcher),
                ("Stop", Why::If),
            ]
        );
    }

    #[test]
    fn a_file_that_cannot_be_read_is_a_problem() {
        let why = |files: &[(&str, &str)], manifest| of(files, manifest).problem.unwrap();
        assert!(why(&[], json!({"hooks": "../h.json"})).contains("leads out of the plugin"));
        assert!(why(&[("hooks/hooks.json", "{oops")], json!({})).contains("mistake"));
        assert!(why(&[("hooks/hooks.json", "[]")], json!({})).contains("no list of hooks"));
    }

    #[test]
    fn knows_how_to_run_them() {
        let hook = |on: &str, more: Value| {
            let mut all = json!({"type": "command", "command": "x"});
            all.as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            one(on, "", all).hooks.remove(0)
        };
        let limit = |on: &str, more| hook(on, more).limit.as_secs_f32();
        assert_eq!(limit("Stop", json!({})), 600.0);
        assert_eq!(limit("UserPromptSubmit", json!({})), 30.0);
        assert_eq!(limit("UserPromptSubmit", json!({"timeout": 10})), 10.0);
        assert_eq!(limit("Stop", json!({"timeout": 0.5})), 0.5);
        let later = |more| hook("Stop", more).later;
        assert_eq!(later(json!({})), Later::No);
        assert_eq!(later(json!({"async": true})), Later::Async);
        assert_eq!(later(json!({"asyncRewake": true})), Later::Wake);
        assert!(hook("PreToolUse", json!({"onFailure": "block"})).failure_blocks);
        assert!(!hook("PreToolUse", json!({"onFailure": "continue"})).failure_blocks);
        let shell = Some("powershell".to_string());
        assert_eq!(
            hook("Stop", json!({"shell": "powershell"})).run,
            Run::Line {
                command: "x".into(),
                shell
            }
        );
        assert_eq!(
            hook("Stop", json!({"args": ["a", "b c"]})).run,
            Run::Program {
                command: "x".into(),
                args: vec!["a".into(), "b c".into()]
            }
        );
    }

    #[test]
    fn what_the_person_said_yes_to_changes_with_every_part() {
        let command = |line: &str| json!({"type": "command", "command": line});
        let seen = |matcher: &str, hook| one("PreToolUse", matcher, hook).seen();
        assert_eq!(seen("Bash", command("a")), seen("Bash", command("a")));
        assert_ne!(seen("Bash", command("a")), seen("Bash", command("b")));
        assert_ne!(seen("Bash", command("a")), seen("Edit", command("a")));
        let wakes = json!({"type": "command", "command": "a", "asyncRewake": true});
        assert_ne!(seen("Bash", command("a")), seen("Bash", wakes));
    }

    #[test]
    fn matchers() {
        for (matcher, name, fits) in [
            ("", "Bash", true),
            ("*", "Bash", true),
            ("Write|Edit", "Edit", true),
            ("Write, Edit", "Edit", true),
            ("Edit", "NotebookEdit", false),
            ("^mcp__.*", "mcp__novifex__remember", true),
            ("mcp__a.*", "mcp__ab__c", true),
            ("^p:s$", "p:s", true),
            ("^p:s$", "p:st", false),
        ] {
            let found = one(
                "PreToolUse",
                matcher,
                json!({"type": "command", "command": "x"}),
            );
            let is = found.hooks[0].fits(name, None, Path::new("/"));
            assert_eq!(is, fits, "{matcher} {name}");
        }
        // These events have nothing to match, and Claude Code does not look at what is written there.
        let found = one("Stop", "Bash", json!({"type": "command", "command": "x"}));
        assert!(found.hooks[0].fits("", None, Path::new("/")));
    }

    #[test]
    fn conditions() {
        let temp = Temp::new();
        let bash = |line: &str| ("Bash", json!({"command": line}));
        let file = |tool, path: &str| {
            let path = temp.path().join(path);
            (tool, json!({"file_path": path.to_string_lossy()}))
        };
        for (only_if, (tool, input), fits) in [
            ("Bash(git push *)", bash("git push origin main"), true),
            ("Bash(git push *)", bash("git push"), true),
            ("Bash(git push:*)", bash("git push origin"), true),
            ("Bash(git push *)", bash("git pusher"), false),
            (
                "Bash(git push *)",
                bash("cd a && X=1 Y='a b' git push origin"),
                true,
            ),
            ("Bash(git push *)", bash("git pull"), false),
            ("Bash(git push *)", bash("echo 'a; git push b'"), false),
            ("Bash(git push *)", bash("echo $(x)"), true),
            ("Bash(git push *)", bash("echo `x`"), true),
            ("Bash(git push *)", bash("echo 'x"), true),
            ("Bash(*py* *s/*.py *)", bash("python3 /a/s/b.py c"), true),
            ("Bash(git push *)", bash("(cd a && git push)"), true),
            ("Bash(git push *)", bash("{ git push; }"), true),
            ("Bash(git push *)", bash("if x; then git push a; fi"), true),
            ("Bash(git push *)", bash("! time git push"), true),
            ("Bash(git push *)", bash("env A=1 git push"), true),
            ("Bash(git push *)", bash("bash -c 'git push'"), true),
            ("Bash(git push *)", bash("git \\\n push"), true),
            ("Bash(git push *)", bash("ls | % {git push}"), true),
            ("Bash(git push *)", bash("echo then git push"), false),
            ("Bash(git push *)", bash("git show stash@{0} '(a)'"), false),
            ("PowerShell(git push *)", bash("git push a"), false),
            ("Bash", bash("ls"), true),
            ("Edit(*.ts)", file("Edit", "src/a.ts"), true),
            ("Edit(src/**)", file("Edit", "src/b/a.ts"), true),
            ("Edit(*.ts)", file("Edit", "src/a.js"), false),
            ("Edit(*.ts)", file("Write", "src/a.ts"), false),
            ("Read(//etc/**)", file("Read", "a"), true),
            ("\u{c774}\u{c0c1}\u{d55c} \u{ae00}", bash("ls"), true),
        ] {
            let hook = json!({"type": "command", "command": "x", "if": only_if});
            let found = one("PreToolUse", "", hook);
            let is = found.hooks[0].fits(tool, Some((tool, &input)), temp.path());
            assert_eq!(is, fits, "{only_if} {input}");
        }
        // A file outside of the project.
        let hook = json!({"type": "command", "command": "x", "if": "Edit(*.ts)"});
        let other = Temp::new().path().join("a.ts");
        let input = json!({"file_path": other.to_string_lossy()});
        let found = one("PreToolUse", "", hook);
        assert!(found.hooks[0].fits("Edit", Some(("Edit", &input)), temp.path()));
    }
}
