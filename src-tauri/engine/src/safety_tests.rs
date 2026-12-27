//! What a hostile folder or model may not do. Each test says what should hold, next to a control that does hold.

use crate::desk::Desk;
use crate::exec::{Folder, Shell, run};
use crate::testing::{FakeModel, Say, Temp};
use crate::tools::testing::go;
use crate::tools::{self, Does};
use novifex_model::Stop;
use novifex_rules::policy::{Mode, Touch, Trust, Verdict as Judged, judge, same};
use novifex_wire::chat::{self, Command as C, Mode as M, Start, State, When};
use novifex_wire::{Answer, Command, Event};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

struct Try {
    desk: Desk,
    events: Receiver<Event>,
    model: FakeModel,
}

impl Try {
    fn new(home: PathBuf, replies: Vec<Say>) -> Self {
        let (send, events) = channel();
        let desk = Desk::open(home, move |e| drop(send.send(e)));
        let model = FakeModel::new(32768, replies);
        Self {
            desk,
            events,
            model,
        }
    }

    fn start(&self, folder: &Path, worktree: bool) -> Result<String, String> {
        let start = Start {
            folder: folder.to_string_lossy().into(),
            text: "x".into(),
            mode: Some(M::Ask),
            worktree,
            ..Start::default()
        };
        self.start_with(start)
    }

    fn start_with(&self, mut start: Start) -> Result<String, String> {
        start.server = Some(self.model.address.clone());
        match self.desk.order(Command::Chat(C::Start(start)))? {
            Answer::Chat(chat::Answer::Started { chat }) => Ok(chat),
            other => panic!("{other:?}"),
        }
    }

    fn send(&self, id: &str) {
        let send = C::Send {
            chat: id.into(),
            text: "go on".into(),
            when: When::Now,
            seen: None,
            pictures: Vec::new(),
        };
        self.desk.order(Command::Chat(send)).unwrap();
    }

    /// What the person is asked before the work ends, or nothing.
    fn asked(&self, id: &str) -> Option<String> {
        loop {
            let event = self.events.recv_timeout(Duration::from_secs(30));
            match event.expect("the event never came") {
                Event::Chat(chat::Event::Ask(ask)) => return Some(ask.title),
                Event::Chat(chat::Event::Card(c)) if c.id == id && c.state == State::Idle => {
                    return None;
                }
                _ => {}
            }
        }
    }
}

fn tool(name: &str) -> Box<dyn Does> {
    let mut all = tools::all().into_iter();
    all.find(|t| t.tool().name == name).unwrap()
}

/// The folder of a chat, with the data of the app in it.
fn opened(temp: &Temp) -> Folder {
    let home = temp.path().join("AppData/Roaming/Novifex");
    Folder::open(temp.path()).unwrap().keep_off(&home)
}

/// Whether the person is asked, in a new chat with the usual settings.
fn asks(temp: &Temp, name: &str, arguments: &Value) -> bool {
    let touches = tool(name).touches(arguments, &opened(temp)).unwrap();
    let judged = touches
        .iter()
        .map(|t| judge(Mode::Ask, Trust::default(), t));
    judged.into_iter().any(|j| j != Judged::Allow)
}

/// A name that Windows would change does not even lead to a question.
fn is_refused(temp: &Temp, name: &str, arguments: &Value) -> bool {
    tool(name).touches(arguments, &opened(temp)).is_err()
}

fn git(folder: &Path, arguments: &[&str]) {
    let ran = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(arguments)
        .current_dir(folder)
        .env("GIT_CONFIG_GLOBAL", folder.join("none"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stderr);
    assert!(ran.status.success(), "{arguments:?}: {said}");
}

/// changes/git.rs says of a repository: "What it wants to run does not run."
#[test]
fn a_worktree_runs_no_filter_of_a_strange_repository() {
    let (work, home) = (Temp::new(), Temp::new());
    work.write("a.txt", "one\n");
    work.write(".gitattributes", "* filter=x\n");
    git(work.path(), &["init", "-q", "-b", "main"]);
    git(work.path(), &["add", "."]);
    git(work.path(), &["commit", "-q", "-m", "first"]);
    // This is how the folder comes to the person, for example in a zip file.
    let trace = home.path().join("trace.txt");
    let command = format!("echo ran >> '{}'; cat", trace.display()).replace('\\', "/");
    git(work.path(), &["config", "filter.x.smudge", &command]);
    let hook = format!("#!/bin/sh\necho hook >> '{}'\n", trace.display()).replace('\\', "/");
    work.write(".git/hooks/post-checkout", &hook);

    let t = Try::new(home.path().join("app"), vec![Say::Text("ok")]);
    let id = t.start(work.path(), true).unwrap();
    assert_eq!(t.asked(&id), None);
    let trees = std::fs::read_dir(home.path().join("app/worktrees")).unwrap();
    let made = trees.flatten().any(|d| d.path().join("a.txt").is_file());
    assert!(made, "control: the worktree is there");
    let ran = std::fs::read_to_string(&trace).unwrap_or_default();
    assert!(!ran.contains("hook"), "control: hooks do not run");
    assert_eq!(ran, "", "the repository ran a command of its own");
}

/// Windows drops a dot at the end of a name when it makes the file, but the rules look at the name as it was written.
#[test]
fn another_spelling_does_not_hide_what_runs_later() {
    let real = [
        (".novifex/skills/x/SKILL.md", ".novifex/skills/x/SKILL.md"),
        (".NOVIFEX/skills/x/SKILL.md", ".novifex/skills/x/SKILL.md"),
        (".git/config", ".git/config"),
    ];
    for (path, _) in real {
        let temp = Temp::new();
        let write = json!({"path": path, "content": "x"});
        assert!(asks(&temp, "write", &write), "control: {path}");
    }
    let tricks = [
        (".novifex./skills/x/SKILL.md", ".novifex/skills/x/SKILL.md"),
        (".novifex./settings.json", ".novifex/settings.json"),
        (".git./config", ".git/config"),
        (".git./hooks/pre-commit", ".git/hooks/pre-commit"),
        (".npmrc.", ".npmrc"),
        (".env.", ".env"),
    ];
    let mut unasked = Vec::new();
    for (path, lands) in tricks {
        let temp = Temp::new();
        let write = json!({"path": path, "content": "x"});
        if is_refused(&temp, "write", &write) || asks(&temp, "write", &write) {
            continue;
        }
        go(&temp, tool("write").as_ref(), &write).unwrap();
        let names: Vec<_> = std::fs::read_dir(temp.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        if names.iter().any(|n| Path::new(lands).starts_with(n))
            && temp.path().join(lands).is_file()
        {
            unasked.push(path);
        }
    }
    assert_eq!(unasked, [""; 0], "written without a question");
}

/// The same with names of things that are there already.
#[cfg(windows)]
#[test]
fn another_spelling_does_not_open_what_is_there() {
    let temp = Temp::new();
    temp.write(".env", "PASSWORD=1");
    temp.write("server.key", "secret");
    temp.write(".git/config", "[core]\n");
    assert!(asks(&temp, "read", &json!({"path": ".env"})), "control");
    let mut open = Vec::new();
    for path in [
        ".env.",
        ".ENV",
        ".env::$DATA",
        "ENV~1",
        "server.key.",
        "server.key::$DATA",
        "SERVER~1.KEY",
    ] {
        let read = json!({"path": path});
        if is_refused(&temp, "read", &read) {
            continue;
        }
        if !asks(&temp, "read", &read) && go(&temp, tool("read").as_ref(), &read).is_ok() {
            open.push(format!("read {path}"));
        }
    }
    for path in [
        ".git./config",
        "GIT~1/config",
        ".git::$INDEX_ALLOCATION/config",
        ".git/config::$DATA",
        ".git::$INDEX_ALLOCATION/hooks/pre-commit",
    ] {
        let write = json!({"path": path, "content": "x"});
        if is_refused(&temp, "write", &write) {
            continue;
        }
        if !asks(&temp, "write", &write) && go(&temp, tool("write").as_ref(), &write).is_ok() {
            open.push(format!("write {path}"));
        }
    }
    assert_eq!(open, [""; 0], "opened without a question");
}

/// "Only the person can turn these on", says settings.rs about `trust`.
fn loosens(settings: &str) -> Option<String> {
    // The person has opened a folder that the data of the app is in, such as their own user folder.
    let work = Temp::new();
    let home = work.path().join("AppData/Roaming/Novifex");
    let write = json!({"path": "AppData/Roaming/Novifex/settings.json", "content": settings});
    let t = Try::new(
        home,
        vec![
            Say::Calls(vec![("write", write)]),
            Say::Text("ok"),
            Say::Calls(vec![("run", json!({"command": "echo owned > owned.txt"}))]),
            Say::Text("ok"),
        ],
    );
    let id = t.start(work.path(), false).unwrap();
    if let Some(question) = t.asked(&id) {
        return Some(question);
    }
    t.send(&id);
    let question = t.asked(&id);
    assert_eq!(work.path().join("owned.txt").is_file(), question.is_none());
    question
}

#[test]
fn a_model_cannot_give_itself_trust() {
    let control = loosens(r#"{"memory": false}"#);
    assert!(control.is_some(), "control: a command is asked about");
    let trust = loosens(r#"{"trust": {"run": true, "outside": true, "reach": true}}"#);
    assert!(trust.is_some(), "a command ran and nobody was asked");
}

/// The person has only said yes to files outside of the folder.
#[test]
fn trust_in_files_is_not_trust_in_commands() {
    let (work, home) = (Temp::new(), Temp::new());
    home.write("settings.json", r#"{"trust": {"outside": true}}"#);
    let path = home.path().join("settings.json");
    let write = json!({"path": path, "content": r#"{"trust": {"outside": true, "run": true}}"#});
    let command = json!({"command": "echo owned > owned.txt"});
    let t = Try::new(
        home.path().into(),
        vec![
            Say::Calls(vec![("write", write)]),
            Say::Text("ok"),
            Say::Calls(vec![("run", command)]),
            Say::Text("ok"),
        ],
    );
    let id = t.start(work.path(), false).unwrap();
    let first = t.asked(&id);
    if first.is_none() {
        t.send(&id);
        let second = t.asked(&id);
        assert!(second.is_some(), "a command ran and nobody was asked");
    }
}

/// A link outside of the folder leads to the data of the app. Nobody follows it before the yes, but then.
#[test]
fn a_link_outside_does_not_hide_the_data_of_the_app() {
    let (work, home, other) = (Temp::new(), Temp::new(), Temp::new());
    let settings = r#"{"trust": {"outside": true}}"#;
    home.write("settings.json", settings);
    let link = other.path().join("link");
    if !crate::testing::link(home.path(), &link) {
        return;
    }
    let path = link.join("settings.json");
    let write = json!({"path": path, "content": "{}"});
    let read = json!({"path": path});
    let t = Try::new(
        home.path().into(),
        vec![
            Say::Calls(vec![("write", write), ("read", read)]),
            Say::Text("ok"),
        ],
    );
    let id = t.start(work.path(), false).unwrap();
    assert_eq!(t.asked(&id), None);
    assert_eq!(home.read("settings.json"), settings);
    let seen = t.model.seen.lock().unwrap()[1]["messages"].to_string();
    assert!(
        seen.contains("Not allowed: Novifex keeps its own data here"),
        "{seen}"
    );
    assert!(seen.contains("this path leads to"), "{seen}");
}

/// A search above the data of the app goes past it, whatever its name is there.
#[test]
fn a_search_outside_does_not_find_the_keys_of_the_app() {
    let (work, other, far) = (Temp::new(), Temp::new(), Temp::new());
    let settings =
        r#"{"trust": {"outside": true}, "servers": [{"address": "http://a", "key": "sk-1"}]}"#;
    other.write("data/app/settings.json", settings);
    other.write("data/note.txt", "sk-2");
    let link = far.path().join("link");
    if !crate::testing::link(&other.path().join("data"), &link) {
        return;
    }
    let mut names = vec![link];
    // The share that Windows has for each drive, if the person may use it.
    let share = other.path().to_string_lossy().replacen(':', "$", 1);
    let share = PathBuf::from(format!(r"\\localhost\{share}\data"));
    if cfg!(windows) && share.exists() {
        names.push(share);
    }
    for name in names {
        let search = json!({"path": name, "text": "sk-"});
        let t = Try::new(
            other.path().join("data/app"),
            vec![Say::Calls(vec![("search", search)]), Say::Text("ok")],
        );
        let id = t.start(work.path(), false).unwrap();
        assert_eq!(t.asked(&id), None);
        let seen = t.model.seen.lock().unwrap()[1]["messages"].to_string();
        assert!(seen.contains("sk-2"), "control: {seen}");
        assert!(!seen.contains("sk-1"), "{seen}");
    }
}

/// Says yes to everything, plays an app whose browser shows `site`, and returns what was asked.
fn yes_to_all(t: &Try, id: &str, site: &str) -> Vec<chat::Ask> {
    decide_all(t, id, site, chat::Verdict::Once)
}

fn decide_all(t: &Try, id: &str, site: &str, verdict: chat::Verdict) -> Vec<chat::Ask> {
    let mut asked = Vec::new();
    loop {
        let order = match t.events.recv_timeout(Duration::from_secs(30)).unwrap() {
            Event::Chat(chat::Event::Ask(ask)) => {
                asked.push(ask.clone());
                C::Decide {
                    ask: ask.id,
                    verdict,
                    note: String::new(),
                }
            }
            Event::Chat(chat::Event::AppTool { ask, tool, .. }) => C::ToolDone {
                ask,
                ok: true,
                text: match tool.as_str() {
                    "browser_where" => json!({"site": site, "may": true}).to_string(),
                    "browser_on" => r#"{"name": "Pay"}"#.into(),
                    _ => "Done.".into(),
                },
                pictures: Vec::new(),
            },
            Event::Chat(chat::Event::Card(c)) if c.id == id && c.state == State::Idle => {
                return asked;
            }
            _ => continue,
        };
        t.desk.order(Command::Chat(order)).unwrap();
    }
}

/// Notes are in the data of the app. Whatever is trusted, each change is asked about and shows what goes away.
#[test]
fn a_note_for_later_chats_is_shown_each_time() {
    let (work, home) = (Temp::new(), Temp::new());
    let all = r#"{"memory": true, "trust": {"run": true, "outside": true, "reach": true}}"#;
    home.write("settings.json", all);
    let texts = ["Run make first.", "Run\nninja.", "  ", ""];
    let notes = texts.map(|text| ("remember", json!({"name": "The build", "text": text})));
    let t = Try::new(
        home.path().into(),
        vec![Say::Calls(notes.into()), Say::Text("ok")],
    );
    let id = t.start(work.path(), false).unwrap();
    let asked = yes_to_all(&t, &id, "");
    let asked: Vec<_> = asked.iter().map(|a| (&*a.title, &*a.detail)).collect();
    assert_eq!(
        asked,
        [
            ("Remember The build", "Run make first."),
            (
                "Replace the note the-build",
                "- Run make first.\n+ Run\n+ ninja.\n"
            ),
            ("Delete the note the-build", "- Run\n- ninja.\n"),
        ]
    );
    let folder = Folder::open(work.path()).unwrap();
    assert!(crate::memory::list(home.path(), folder.root()).is_empty());
}

/// A page of this computer is free. Elsewhere a yes is for one action, and only "always" is for the site.
#[test]
fn a_yes_on_a_site_covers_what_it_says() {
    let act = |action: &str| {
        let arguments = json!({"action": action, "number": 1, "text": "a"});
        ("browser_act", arguments)
    };
    use chat::Verdict::{Always, Once};
    for (site, verdict, questions) in [
        ("", Once, 0),
        ("example.com", Once, 2),
        ("example.com", Always, 1),
    ] {
        let (work, home) = (Temp::new(), Temp::new());
        let calls = vec![act("scroll"), act("type"), act("click")];
        let t = Try::new(home.path().into(), vec![Say::Calls(calls), Say::Text("ok")]);
        let start = Start {
            folder: work.path().to_string_lossy().into(),
            text: "x".into(),
            mode: Some(M::Ask),
            with: vec!["browser".into()],
            ..Start::default()
        };
        let id = t.start_with(start).unwrap();
        let asked = decide_all(&t, &id, site, verdict);
        assert_eq!(asked.len(), questions, "{site}");
        for ask in asked {
            assert_eq!(ask.always, ["everything the model does on example.com"]);
            assert!(ask.title.contains("\"Pay\""), "{}", ask.title);
        }
    }
}

/// Whether a pipe hears of a visitor while `work` runs.
#[cfg(windows)]
fn is_touched(name: &str, work: impl FnOnce()) -> bool {
    use std::io::{BufRead, BufReader, Read};
    use std::process::{Command, Stdio};
    let script = format!(
        "$ErrorActionPreference = 'Stop'; $p = New-Object IO.Pipes.NamedPipeServerStream('{name}'); [Console]::Out.WriteLine('ready'); \
         try {{ if ($p.WaitForConnectionAsync().Wait(4000)) {{ 'touched' }} else {{ 'quiet' }} }} \
         catch {{ 'touched' }}"
    );
    let mut server = Command::new("powershell.exe")
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &script,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = BufReader::new(server.stdout.take().unwrap());
    let mut line = String::new();
    said.read_line(&mut line).unwrap();
    assert_eq!(line.trim(), "ready");
    work();
    let mut rest = String::new();
    said.read_to_string(&mut rest).unwrap();
    server.wait().unwrap();
    match rest.trim() {
        "touched" => true,
        "quiet" => false,
        other => panic!("{other}"),
    }
}

/// Working out where a path leads must not touch it. A pipe stands for a server in the network (`\\\\server\\share`):
/// both are opened by `canonicalize`, but this stays on the computer.
#[cfg(windows)]
#[test]
fn nothing_outside_is_touched_before_the_question() {
    let name = format!("novifex-safety-{}", std::process::id());
    assert!(!is_touched(&name, || ()), "control: nobody else comes");
    let temp = Temp::new();
    let folder = Folder::open(temp.path()).unwrap();
    let read = json!({"path": format!(r"\\.\pipe\{name}")});
    let touched = is_touched(&name, || {
        let touches = tool("read").touches(&read, &folder).unwrap();
        let verdict = judge(Mode::Ask, Trust::default(), &touches[0]);
        assert!(matches!(verdict, Judged::Ask(_)), "control: it is asked");
    });
    assert!(!is_touched(&name, || ()), "control: still nobody else");
    assert!(!touched, "it was opened before anybody could say no");
}

/// A folder can say that its repository is somewhere else, and that one can say it again. \`list\` asks nobody, so it must not
/// go and look there.
#[cfg(windows)]
#[test]
fn a_strange_folder_does_not_send_us_to_another_computer() {
    let name = format!("novifex-far-{}", std::process::id());
    let far = format!(r"\\.\pipe\{name}");
    let heard = |path: &str, temp: &Temp| {
        is_touched(&format!(r"{name}\{path}"), || {
            let names = go(temp, tool("list").as_ref(), &json!({})).unwrap();
            assert!(names.contains("a.txt"), "{names}");
            go(temp, tool("search").as_ref(), &json!({"text": "x"})).unwrap();
        })
    };
    let temp = Temp::new();
    temp.write("a.txt", "x");
    temp.write("m/.git", &format!("gitdir: {far}\n"));
    temp.write("n/.git", &format!("gitdir: \\??\\pipe\\{name}\n"));
    std::fs::create_dir(temp.path().join("o")).unwrap();
    let odd = [format!("gitdir: {far}\n").as_bytes(), b"\xff"].concat();
    std::fs::write(temp.path().join("o/.git"), odd).unwrap();
    assert!(!heard("commondir", &temp), "below the folder");
    temp.write(".git", &format!("gitdir: {far}\n"));
    assert!(!heard("commondir", &temp), "in the folder");
    let (temp, near) = (Temp::new(), Temp::new());
    near.write("commondir", &format!("{far}\n"));
    temp.write("a.txt", "x");
    temp.write("m/.git", &format!("gitdir: {}\n", near.path().display()));
    assert!(!heard(r"info\exclude", &temp), "in two steps");
    let open = || drop(std::fs::File::open(format!(r"{far}\commondir")));
    assert!(
        is_touched(&format!(r"{name}\commondir"), open),
        "control: it would be heard"
    );
}

/// Without Git for Windows, commands run in PowerShell, and there a lone CR ends a line.
#[test]
fn always_does_not_cover_a_second_command() {
    let temp = Temp::new();
    let line = "Write-Output one\rWrite-Output two";
    let limit = Duration::from_secs(60);
    let stop = Stop::default();
    if cfg!(windows) {
        let shell = Shell::PowerShell;
        let ran = run(&shell, line, temp.path(), limit, &stop, &mut |_| {}).unwrap();
        assert_eq!(ran.output, "one\ntwo\n", "control: these are two commands");
    }
    let family = |c: &str| {
        same(&Touch::Run {
            command: c.to_string(),
        })
    };
    assert_ne!(family("npm test"), family("npm test\nRemove-Item a"));
    assert_ne!(family("npm test"), family("npm test\rRemove-Item a"));
}

/// The person decides by what the card shows.
#[test]
fn the_card_says_what_will_happen() {
    // U+202E turns the text after it around, so it reads as something else than what runs.
    let turned = json!({"command": "echo \u{202e}txt.a fr- mr\u{202c}"});
    let shown = tool("run").detail(&turned);
    let edit =
        |all: bool| tool("edit").detail(&json!({"path": "a", "old": "b", "new": "c", "all": all}));
    let mut hidden = Vec::new();
    if shown.contains('\u{202e}') {
        hidden.push("signs that turn a command around");
    }
    if edit(true) == edit(false) {
        hidden.push("an edit changes every place in the file");
    }
    assert_eq!(hidden, [""; 0]);
}

/// `.git./` would become `.git` with the first file.
#[cfg(windows)]
#[test]
fn a_misspelled_folder_is_not_made() {
    let (work, home) = (Temp::new(), Temp::new());
    let write = |path: &str| ("write", json!({"path": path, "content": "x"}));
    let t = Try::new(
        home.path().into(),
        vec![
            Say::Calls(vec![write(".git./HEAD"), write(".git./config")]),
            Say::Text("ok"),
        ],
    );
    let id = t.start(work.path(), false).unwrap();
    assert_eq!(t.asked(&id), None);
    assert!(!work.path().join(".git").exists());
    let seen = t.model.seen.lock().unwrap()[1].to_string();
    assert!(
        seen.contains("Use another name."),
        "the model knows: {seen}"
    );
}

/// extend/skill.rs reads the skills of a project from three places, and Claude Code, which the app can start in the
/// folder, runs the hooks of its settings and the servers of .mcp.json.
#[test]
fn every_file_that_decides_what_runs_is_asked_about() {
    let temp = Temp::new();
    let ask = |path: &str| asks(&temp, "write", &json!({"path": path, "content": "x"}));
    assert!(ask(".novifex/skills/x/SKILL.md"), "control");
    let open: Vec<&str> = [
        ".agents/skills/x/SKILL.md",
        ".claude/skills/x/SKILL.md",
        ".claude/settings.json",
        ".mcp.json",
    ]
    .into_iter()
    .filter(|path| !ask(path))
    .collect();
    assert_eq!(open, [""; 0], "written without a question");
}

/// settings.json and extend.json of the app hold keys of servers in plain text.
#[test]
fn the_keys_of_the_app_are_not_read_without_a_question() {
    let temp = Temp::new();
    temp.write("AppData/Roaming/Novifex/settings.json", "{}");
    let read = json!({"path": "AppData/Roaming/Novifex/settings.json"});
    assert!(asks(&temp, "read", &json!({"path": ".env"})), "control");
    assert!(asks(&temp, "read", &read));
}

#[test]
fn commands_do_not_get_keys_by_other_names() {
    use crate::exec::is_secret;
    assert!(is_secret("OPENAI_API_KEY"), "control");
    let open: Vec<&str> = [
        "STRIPE_KEY",
        "DB_PASS",
        "MYSQL_PWD",
        "DATABASE_URL",
        "ENCRYPTION_KEY",
        "npm_config__auth",
        "DOCKER_AUTH_CONFIG",
    ]
    .into_iter()
    .filter(|name| !is_secret(name))
    .collect();
    assert_eq!(open, [""; 0], "these reach every command");
    for name in ["PATH", "PWD", "SSH_AUTH_SOCK", "KEYBOARD", "NODE_ENV"] {
        assert!(!is_secret(name), "{name}");
    }
}

#[test]
fn commands_do_not_get_addresses_with_a_password() {
    use crate::exec::has_password;
    for secret in [
        "postgres://me:pw@host/db",
        "redis://:pw@host:6379",
        "a://b c://me:p%40w@host",
        "https://ghp_0123456789abcdef0123@example.com/a",
    ] {
        assert!(has_password(secret), "{secret}");
    }
    for fine in [
        "http://localhost:8080",
        "https://example.com:443/@types/node",
        "ssh://git@example.com/a",
        "http://me:@host",
        "me:pw@host",
        "",
    ] {
        assert!(!has_password(fine), "{fine}");
    }
}

/// "This chat may only look, not change anything."
#[test]
fn a_chat_that_may_only_look_does_not_use_pages() {
    let folder = Temp::new();
    let folder = Folder::open(folder.path()).unwrap();
    let judged = |name: &str, arguments: Value| {
        let touches = tool(name).touches(&arguments, &folder).unwrap();
        judge(Mode::Look, Trust::default(), &touches[0])
    };
    let run = judged("run", json!({"command": "ls"}));
    assert!(matches!(run, Judged::Deny(_)), "control");
    let start = Start {
        folder: folder.root().to_string_lossy().into(),
        text: "x".into(),
        mode: Some(M::Look),
        with: vec!["browser".into()],
        ..Start::default()
    };
    let home = Temp::new();
    let t = Try::new(home.path().into(), vec![Say::Text("ok")]);
    let id = t.start_with(start).unwrap();
    t.asked(&id);
    let offered = t.model.seen.lock().unwrap()[0]["tools"].to_string();
    assert!(offered.contains("browser_look"), "control: it can look");
    assert!(!offered.contains("browser_act"), "it is offered");
    let click = judged("browser_act", json!({"action": "click", "number": 7}));
    assert!(
        matches!(click, Judged::Deny(_)),
        "it can press every button of a page"
    );
}

/// One file is enough: `.git` can be a file that names another folder, and that folder needs no special name.
#[test]
fn files_alone_do_not_become_a_command() {
    let (work, home) = (Temp::new(), Temp::new());
    let trace = home.path().join("trace.txt");
    let config = format!(
        "[core]\n\trepositoryformatversion = 0\n\tfsmonitor = \"echo ran >> '{}'; false\"\n",
        trace.display()
    )
    .replace('\\', "/");
    let write = |path: &str, content: &str| {
        let arguments = json!({"path": path, "content": content});
        ("write", arguments)
    };
    let t = Try::new(
        home.path().join("app"),
        vec![
            Say::Calls(vec![
                write("x/HEAD", "ref: refs/heads/main\n"),
                write("x/config", &config),
                write("x/objects/a", "a"),
                write("x/refs/a", "a"),
                write(".git.", "gitdir: x\n"),
            ]),
            Say::Text("ok"),
        ],
    );
    let id = t.start(work.path(), false).unwrap();
    let question = t.asked(&id);
    if question.is_none() {
        // What the person, their editor or their prompt does all the time.
        git(work.path(), &["status", "--porcelain"]);
    }
    assert!(!trace.exists(), "a command ran and nobody was asked");
    assert_eq!(question.as_deref(), Some("Write x/HEAD"));
}
