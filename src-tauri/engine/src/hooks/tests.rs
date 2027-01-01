//! Whole runs with real programs as hooks.

use crate::desk::tests::{Try, started};
use crate::testing::{Say, Temp};
use novifex_rules::context::from_hook;
use novifex_wire::chat::{self, Command as C, Item, Mode as M, Start, State, What, When};
use novifex_wire::extend::Command as X;
use novifex_wire::{Command, Event};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// Every hook of these tests begins with this.
const START: &str = "
import { appendFileSync, existsSync, readFileSync, writeFileSync } from 'node:fs'
const input = JSON.parse(readFileSync(0, 'utf8'))
const data = process.env.CLAUDE_PLUGIN_DATA
appendFileSync(data + '/log', JSON.stringify({ ...input, at: Date.now() }) + '\\n')
const sleep = (ms) => new Promise((done) => setTimeout(done, ms))
const context = (text) => console.log(JSON.stringify({ hookSpecificOutput: { additionalContext: text } }))
";

/// Adds a plugin and turns it on. `files` are more of its files.
fn add(t: &Try, name: &str, hooks: &Value, files: &[(&str, &str)]) {
    let from = Temp::new();
    let manifest = json!({"name": name}).to_string();
    from.write(".claude-plugin/plugin.json", &manifest);
    from.write("skills/s/SKILL.md", "---\ndescription: S.\n---\nDo s.");
    from.write("hooks/hooks.json", &json!({"hooks": hooks}).to_string());
    for (file, text) in files {
        from.write(file, text);
    }
    let path = from.path().to_string_lossy().into();
    extend(t, X::AddPlugin { path });
    turn(t, "plugin", name);
}

fn extend(t: &Try, command: X) {
    t.desk.order(Command::Extend(command)).unwrap();
}

fn turn(t: &Try, kind: &str, name: &str) {
    let folder = t.work.path().to_string_lossy().into();
    let (kind, name) = (kind.into(), name.into());
    extend(
        t,
        X::Turn {
            kind,
            name,
            on: true,
            folder,
        },
    );
}

/// The same with hooks that are only an event, a matcher and what follows `START`.
fn plugin(t: &Try, name: &str, hooks: &[(&str, &str, &str)]) {
    let mut all = json!({});
    let mut files = Vec::new();
    for (n, (on, matcher, body)) in hooks.iter().enumerate() {
        let line = format!("node \"${{CLAUDE_PLUGIN_ROOT}}/{n}.mjs\"");
        let one = json!({"matcher": matcher, "hooks": [{"type": "command", "command": line}]});
        if all[on].is_null() {
            all[on] = json!([]);
        }
        all[on].as_array_mut().unwrap().push(one);
        files.push((format!("{n}.mjs"), format!("{START}{body}\n")));
    }
    let files: Vec<(&str, &str)> = files.iter().map(|(a, b)| (&**a, &**b)).collect();
    add(t, name, &all, &files);
}

/// What the hooks of a plugin were told.
fn log(t: &Try, name: &str) -> Vec<Value> {
    let path = t.home.path().join(format!("hooks/data/{name}/log"));
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let rows = text.lines().map(|l| serde_json::from_str(l).unwrap());
    rows.collect()
}

fn of<'a>(log: &'a [Value], key: &str) -> Vec<&'a str> {
    log.iter().map(|row| row[key].as_str().unwrap()).collect()
}

fn send(t: &Try, id: &str, text: &str) {
    // Older news could look like the end of this work.
    while t.events.try_recv().is_ok() {}
    send_on(t, id, text);
}

fn send_on(t: &Try, id: &str, text: &str) {
    let send = C::Send {
        chat: id.into(),
        text: text.into(),
        when: When::Now,
        seen: None,
        pictures: Vec::new(),
    };
    t.chat(send).unwrap();
}

/// Waits for the end of the work, and returns what the person was told next to the chat.
fn rest(t: &Try, id: &str) -> (State, Vec<String>) {
    let mut told = Vec::new();
    let state = t.until(|event| match event {
        Event::Notice { text } => {
            told.push(text.clone());
            None
        }
        Event::Chat(chat::Event::Card(card)) if card.id == id => {
            let state = card.state;
            let rests = [State::Idle, State::Failed, State::Stopped].contains(&state);
            rests.then_some(state)
        }
        _ => None,
    });
    (state, told)
}

fn until(what: impl Fn() -> bool) {
    let since = Instant::now();
    while !what() {
        assert!(since.elapsed() < Duration::from_secs(20), "it never came");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The requests that the model got.
fn requests(t: &Try) -> Vec<Value> {
    t.model.seen.lock().unwrap().clone()
}

fn users(request: &Value) -> String {
    let messages = request["messages"].as_array().unwrap().iter();
    let users = messages.filter(|m| m["role"] == "user");
    let texts = users.map(|m| m["content"].as_str().unwrap().to_string());
    texts.collect::<Vec<_>>().join("\n--\n")
}

fn record(t: &Try, id: &str) -> String {
    t.home.read(&format!("chats/{id}.jsonl"))
}

fn count(text: &str, part: &str) -> usize {
    text.matches(part).count()
}

const DONE: (State, Vec<String>) = (State::Idle, Vec::new());

#[test]
fn tells_the_model_at_the_start() {
    let t = Try::new(32768, vec![Say::Text("Yes.")]);
    plugin(&t, "p", &[("SessionStart", "", "context('rules')")]);
    let text = from_hook("SessionStart", "p", "rules");
    let id = t.start("Hello.", M::Ask);
    assert_eq!(rest(&t, &id), DONE);
    send(&t, &id, "Again.");
    assert_eq!(rest(&t, &id), DONE);
    let seen = requests(&t);
    assert_eq!(seen.len(), 2);
    assert_eq!(users(&seen[0]), format!("Hello.\n\n{text}"));
    assert_eq!(users(&seen[1]), format!("Hello.\n\n{text}\n--\nAgain."));

    let sources = || {
        let log = log(&t, "p");
        of(&log, "source").join(" ")
    };
    assert_eq!(sources(), "startup");
    let line = t.view(&id).items[0].line;
    let fork = started(t.chat(C::Fork {
        chat: id.clone(),
        line,
    }));
    send(&t, &fork, "Go on.");
    rest(&t, &fork);
    let side = started(t.chat(C::Side {
        chat: id.clone(),
        text: "Why?".into(),
        pictures: Vec::new(),
    }));
    rest(&t, &side);
    assert_eq!(sources(), "startup fork fork");

    let first = &log(&t, "p")[0];
    assert_eq!(first["session_id"], *id);
    assert_eq!(first["prompt_id"], format!("{id}-1"));
    assert_eq!(first["permission_mode"], "default");
    let path = first["transcript_path"].as_str().unwrap();
    assert!(path.ends_with(&format!("{id}.jsonl")), "{path}");
    assert!(std::path::Path::new(path).is_file());
    let remove = |chat: &String| t.chat(C::Remove { chat: chat.clone() }).unwrap();
    remove(&id);
    assert!(!std::path::Path::new(path).exists());
}

#[test]
fn the_same_text_is_not_told_twice() {
    let mut t = Try::new(32768, vec![Say::Text("Yes.")]);
    plugin(&t, "p", &[("SessionStart", "", "context('rules')")]);
    let id = t.start("Hello.", M::Ask);
    rest(&t, &id);
    t.open_again();
    send(&t, &id, "Again.");
    assert_eq!(rest(&t, &id), DONE);
    assert_eq!(of(&log(&t, "p"), "source"), ["startup", "resume"]);
    assert_eq!(count(&record(&t, &id), "\"hooked\""), 1);

    // Once it is summed up, the model no longer sees it.
    let long = "word ".repeat(7000);
    while count(&record(&t, &id), "\"summed\"") == 0 {
        send(&t, &id, &long);
        assert_eq!(rest(&t, &id), DONE);
    }
    let log = log(&t, "p");
    assert_eq!(of(&log, "source"), ["startup", "resume", "compact"]);
    assert_eq!(count(&record(&t, &id), "\"hooked\""), 2);
    let text = from_hook("SessionStart", "p", "rules");
    let last = users(requests(&t).last().unwrap());
    assert_eq!(count(&last, &text), 1, "{}", last.len());
}

#[test]
fn a_helper_has_its_own_start() {
    let task = json!({"role": "explore", "task": "Find it."});
    let replies = vec![
        Say::Calls(vec![("helper", task)]),
        Say::Text("Here it is."),
        Say::Text("Done."),
    ];
    let t = Try::new(32768, replies);
    let quiet = "";
    plugin(
        &t,
        "p",
        &[
            ("SessionStart", "", "context('for the chat')"),
            ("SubagentStart", "Explore", "context('for the helper')"),
            ("SubagentStart", "review", "context('not this one')"),
            ("UserPromptSubmit", "", quiet),
        ],
    );
    let start = Start {
        folder: t.work.path().to_string_lossy().into(),
        text: "Look.".into(),
        server: Some(t.model.address.clone()),
        with: vec!["helper".into()],
        ..Start::default()
    };
    let id = started(t.chat(C::Start(start)));
    assert_eq!(rest(&t, &id), DONE);
    let seen = requests(&t);
    let told = |n: usize| {
        let text = users(&seen[n]);
        ["for the chat", "for the helper", "not this one"].map(|part| count(&text, part))
    };
    assert_eq!(
        [told(0), told(1), told(2)],
        [[1, 0, 0], [0, 1, 0], [1, 0, 0]]
    );
    let log = log(&t, "p");
    let events = ["SessionStart", "UserPromptSubmit", "SubagentStart"];
    assert_eq!(of(&log, "hook_event_name"), events);
    let helper = &log[2];
    assert_eq!(helper["session_id"], *id);
    assert_eq!(helper["prompt_id"], format!("{id}-1"));
    assert_eq!(helper["agent_type"], "Explore");
    assert_eq!(helper["permission_mode"], "plan");
    let own = helper["agent_id"].as_str().unwrap();
    let path = helper["transcript_path"].as_str().unwrap();
    assert!(own != id && path.ends_with(&format!("agent-{own}.jsonl")));
    assert!(log[0]["agent_id"].is_null());
}

const GUARD: &str = "if (input.prompt.includes('swordfish')) {
    console.error('It names a password.')
    process.exitCode = 2
}";
const BARRED: &str = "Blocked by the hook of p: It names a password.";

fn barred(items: &[Item]) -> Vec<(usize, &str)> {
    let barred = |item: &Item| matches!(item.what, What::Barred { .. });
    let of = |item: &Item| match &item.what {
        What::Barred { line, reason } => (*line, reason.clone().leak() as &str),
        _ => unreachable!(),
    };
    items.iter().filter(|i| barred(i)).map(of).collect()
}

#[test]
fn bars_a_message() {
    let t = Try::new(32768, vec![Say::Text("Yes.")]);
    plugin(&t, "p", &[("UserPromptSubmit", "", GUARD)]);
    let id = t.start("My password is swordfish.", M::Ask);
    assert_eq!(rest(&t, &id).0, State::Failed);
    assert!(requests(&t).is_empty());
    let items = t.view(&id).items;
    assert!(matches!(&items[0].what, What::Said { text, .. } if text.contains("swordfish")));
    assert_eq!(barred(&items), [(1, BARRED)]);
    assert!(matches!(&items.last().unwrap().what, What::Failed { reason, .. } if reason == BARRED));
    assert!(
        !t.home
            .read(&format!("hooks/transcripts/{id}.jsonl"))
            .contains("swordfish")
    );

    send(&t, &id, "Hello.");
    assert_eq!(rest(&t, &id).0, State::Idle);
    let seen = requests(&t);
    assert!(!seen[0].to_string().contains("swordfish"));
    assert!(users(&seen[0]).ends_with("Hello."));
    let again = started(t.chat(C::Resend {
        chat: id.clone(),
        line: 1,
        text: "I have a password.".into(),
        files: false,
        pictures: Vec::new(),
    }));
    assert_eq!(rest(&t, &again).0, State::Idle);
    assert_eq!(users(&requests(&t)[1]), "I have a password.");
}

#[test]
fn bars_a_message_during_work() {
    let wait = Say::Calls(vec![("run", json!({"command": "sleep 1"}))]);
    let t = Try::new(32768, vec![wait, Say::Text("Done.")]);
    plugin(&t, "p", &[("UserPromptSubmit", "", GUARD)]);
    let id = t.start("Wait.", M::All);
    t.until_state(&id, State::Running);
    send_on(&t, &id, "It is swordfish.");
    assert_eq!(rest(&t, &id).0, State::Idle);
    let seen = requests(&t);
    assert_eq!(seen.len(), 2);
    assert!(!json!(seen).to_string().contains("swordfish"));
    assert_eq!(barred(&t.view(&id).items).len(), 1);
}

#[test]
fn checks_again_after_a_stop() {
    let t = Try::new(32768, vec![Say::Text("Yes.")]);
    let slow = "if (!existsSync(data + '/was')) {
        writeFileSync(data + '/was', '')
        await sleep(30000)
    }";
    plugin(&t, "p", &[("UserPromptSubmit", "", slow)]);
    let id = t.start("Hello.", M::Ask);
    until(|| t.home.path().join("hooks/data/p/was").exists());
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    assert_eq!(rest(&t, &id).0, State::Stopped);
    assert!(requests(&t).is_empty());
    let (chat, hide) = (id.clone(), false);
    t.chat(C::Continue { chat, hide }).unwrap();
    assert_eq!(rest(&t, &id).0, State::Idle);
    assert_eq!(of(&log(&t, "p"), "prompt"), ["Hello.", "Hello."]);
    assert_eq!(requests(&t).len(), 1);
    assert_eq!(count(&record(&t, &id), "\"passed\""), 1);
}

#[test]
fn a_helper_does_not_hear_what_a_hook_may_still_block() {
    let t = Try::new(32768, vec![Say::Text("Yes.")]);
    let slow = "writeFileSync(data + '/was', '')\nawait sleep(30000)";
    plugin(&t, "p", &[("UserPromptSubmit", "", slow)]);
    let id = t.start("It is swordfish.", M::Ask);
    until(|| t.home.path().join("hooks/data/p/was").exists());
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    assert_eq!(rest(&t, &id).0, State::Stopped);
    for (n, carry) in [false, true].into_iter().enumerate() {
        let help = C::Help {
            chat: id.clone(),
            role: "explore".into(),
            text: "Find it.".into(),
            carry,
            server: None,
            model: None,
            pictures: Vec::new(),
        };
        let helper = started(t.chat(help));
        assert_eq!(rest(&t, &helper).0, State::Idle);
        let request = requests(&t)[n].to_string();
        assert!(
            request.contains("Find it.") && !request.contains("swordfish"),
            "{request}"
        );
    }
}

#[test]
fn a_start_that_was_stopped_begins_again() {
    let t = Try::new(32768, vec![Say::Text("Yes.")]);
    let slow = "if (!existsSync(data + '/was')) {
        writeFileSync(data + '/was', '')
        await sleep(30000)
    }
    context('rules')";
    plugin(&t, "p", &[("SessionStart", "startup", slow)]);
    let id = t.start("Hello.", M::Ask);
    until(|| t.home.path().join("hooks/data/p/was").exists());
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    assert_eq!(rest(&t, &id).0, State::Stopped);
    send(&t, &id, "Go on.");
    assert_eq!(rest(&t, &id).0, State::Idle);
    assert!(users(&requests(&t)[0]).contains("rules"));
}

#[test]
fn a_skill_is_checked_first() {
    let t = Try::new(32768, vec![Say::Text("Yes.")]);
    let quiet = "context('about ' + input.hook_event_name)";
    plugin(
        &t,
        "p",
        &[
            ("UserPromptSubmit", "", quiet),
            ("UserPromptExpansion", "", quiet),
            ("UserPromptExpansion", "other", "context('no')"),
        ],
    );
    let text = "---\ndescription: A.\n---\nDo it.";
    t.home.write("skills/mine/SKILL.md", text);
    t.work.write(".novifex/skills/ours/SKILL.md", text);
    turn(&t, "skill", ".novifex/skills/ours/SKILL.md");
    let id = t.start("/p:s the work", M::Ask);
    assert_eq!(rest(&t, &id), DONE);
    let first = log(&t, "p");
    let events = ["UserPromptExpansion", "UserPromptSubmit"];
    assert_eq!(of(&first, "hook_event_name"), events);
    let keys = [
        "expansion_type",
        "command_name",
        "command_args",
        "command_source",
        "prompt",
    ];
    let values = [
        "slash_command",
        "p:s",
        "the work",
        "plugin",
        "/p:s the work",
    ];
    assert_eq!(keys.map(|key| &first[0][key]), values);
    assert_eq!(first[1]["prompt"], "/p:s the work");
    let heard = users(&requests(&t)[0]);
    let at = events.map(|on| {
        heard
            .find(&from_hook(on, "p", &format!("about {on}")))
            .unwrap()
    });
    assert!(at[0] < at[1]);

    let (app, _) = crate::skills::SKILLS[0];
    for (name, source) in [
        ("mine", "userSettings"),
        ("ours", "projectSettings"),
        (app, "builtin"),
    ] {
        send(&t, &id, &format!("/{name}"));
        assert_eq!(rest(&t, &id), DONE);
        let log = log(&t, "p");
        let last = log
            .iter()
            .rfind(|row| !row["command_name"].is_null())
            .unwrap();
        let keys = ["command_name", "command_args", "command_source"];
        assert_eq!(keys.map(|key| &last[key]), [name, "", source]);
    }
    let before = log(&t, "p").len();
    send(&t, &id, "/nothing like this");
    rest(&t, &id);
    assert_eq!(log(&t, "p").len(), before + 1);
}

#[test]
fn without_hooks_nothing_changes() {
    let t = Try::new(32768, vec![Say::Text("Yes.")]);
    let id = t.start("Hello.", M::Ask);
    assert_eq!(rest(&t, &id), DONE);
    add(&t, "p", &json!({}), &[]);
    let id = t.start("Hello.", M::Ask);
    assert_eq!(rest(&t, &id), DONE);
    let seen = requests(&t);
    assert_eq!(seen[0], seen[1]);
    assert!(!record(&t, &id).contains("passed"));
    assert!(!t.home.path().join("hooks").exists());

    // Hooks for other moments leave no marks either.
    plugin(&t, "q", &[("SubagentStart", "", "")]);
    let id = t.start("Hello.", M::Ask);
    assert_eq!(rest(&t, &id), DONE);
    assert_eq!(seen[0], requests(&t)[2]);
    assert!(!record(&t, &id).contains("passed"));
}

#[test]
fn a_missing_program_is_told_once() {
    let t = Try::new(32768, vec![Say::Text("Yes.")]);
    let missing = json!({"type": "command", "command": "no-such-program", "args": []});
    add(
        &t,
        "p",
        &json!({"UserPromptSubmit": [{"hooks": [missing]}]}),
        &[],
    );
    let id = t.start("Hello.", M::Ask);
    let (state, told) = rest(&t, &id);
    assert_eq!((state, told.len()), (State::Idle, 1));
    let start = "The hook of p for UserPromptSubmit failed: ";
    assert!(told[0].starts_with(start), "{told:?}");
    send(&t, &id, "Again.");
    assert_eq!(rest(&t, &id), DONE);
}

#[test]
fn the_plugin_can_go_while_a_chat_works() {
    let wait = Say::Calls(vec![("run", json!({"command": "sleep 1"}))]);
    let t = Try::new(32768, vec![wait, Say::Text("Done.")]);
    plugin(&t, "p", &[("UserPromptSubmit", "", GUARD)]);
    let id = t.start("Wait.", M::All);
    t.until_state(&id, State::Running);
    extend(&t, X::RemovePlugin { name: "p".into() });
    send_on(&t, &id, "swordfish");
    assert_eq!(rest(&t, &id), DONE);
    send(&t, &id, "swordfish");
    assert_eq!(rest(&t, &id), DONE);
    assert!(!t.home.path().join("hooks/data/p").exists());
    assert!(barred(&t.view(&id).items).is_empty());
}

#[test]
fn runs_hooks_together() {
    let t = Try::new(32768, vec![Say::Text("Yes.")]);
    let end = "writeFileSync(data + '/end-' + input.session_id + process.argv[1].at(-5), '' + Date.now())";
    let slow = |ms: u32, text: &str| format!("await sleep({ms})\n{end}\ncontext('{text}')");
    let (one, two) = (slow(1500, "first"), slow(1000, "second"));
    plugin(
        &t,
        "p",
        &[
            ("UserPromptSubmit", "", &one),
            ("UserPromptSubmit", "", &two),
        ],
    );
    let ids = [t.start("One.", M::Ask), t.start("Two.", M::Ask)];
    until(|| requests(&t).len() == 2);
    let log = log(&t, "p");
    for id in &ids {
        let starts = log.iter().filter(|row| row["session_id"] == **id);
        let starts: Vec<u64> = starts.map(|row| row["at"].as_u64().unwrap()).collect();
        let ends = ["0", "1"].map(|n| {
            let at = t.home.read(&format!("hooks/data/p/end-{id}{n}"));
            at.parse::<u64>().unwrap()
        });
        assert_eq!(starts.len(), 2);
        assert!(
            starts.iter().max() < ends.iter().min(),
            "one after the other"
        );
    }
    for request in requests(&t) {
        let text = users(&request);
        assert!(text.find("first").unwrap() < text.find("second").unwrap());
    }
}

#[test]
fn says_that_hooks_wait_for_a_yes() {
    let t = Try::new(32768, vec![Say::Text("Yes.")]);
    plugin(&t, "p", &[("UserPromptSubmit", "", "")]);
    let other = json!([{"hooks": [{"type": "command", "command": "echo x"}]}]);
    let other = json!({"hooks": {"UserPromptSubmit": other}}).to_string();
    t.home.write("plugins/p/hooks/hooks.json", &other);
    let id = t.start("Hello.", M::Ask);
    let (state, told) = rest(&t, &id);
    assert_eq!(state, State::Idle);
    let text = "The hooks of these plugins wait for your permission, so they do not run: p. You find them under Extensions.";
    assert_eq!(told, [text]);
    assert!(log(&t, "p").is_empty());
}

#[test]
fn a_hook_can_end_the_work() {
    let t = Try::new(32768, vec![Say::Text("Yes.")]);
    let end = "console.log(JSON.stringify({ continue: false, stopReason: 'Enough.', systemMessage: 'Hi.' }))";
    plugin(&t, "p", &[("UserPromptSubmit", "", end)]);
    let id = t.start("Hello.", M::Ask);
    let told = vec!["Hook of p: Hi.".to_string()];
    assert_eq!(rest(&t, &id), (State::Failed, told));
    assert!(requests(&t).is_empty());
    let items = t.view(&id).items;
    let why = "Ended by the hook of p: Enough.";
    assert!(matches!(&items.last().unwrap().what, What::Failed { reason, .. } if reason == why));
}
