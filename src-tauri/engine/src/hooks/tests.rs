//! Whole runs with real programs as hooks.

use crate::desk::tests::{Try, started};
use crate::room::Post;
use crate::testing::{Say, Temp};
use novifex_model::Stop;
use novifex_rules::context::from_hook;
use novifex_rules::record::Line;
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
    plugin_with(t, name, hooks, &json!({}));
}

/// `more` is what the settings say about each hook besides.
fn plugin_with(t: &Try, name: &str, hooks: &[(&str, &str, &str)], more: &Value) {
    let mut all = json!({});
    let mut files = Vec::new();
    for (n, (on, matcher, body)) in hooks.iter().enumerate() {
        let line = format!("node \"${{CLAUDE_PLUGIN_ROOT}}/{n}.mjs\"");
        let mut hook = more.clone();
        hook["type"] = "command".into();
        hook["command"] = line.into();
        let one = json!({"matcher": matcher, "hooks": [hook]});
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
fn a_title_does_not_tell_what_a_hook_may_still_block() {
    let t = Try::new(32768, vec![Say::Text("Yes.")]);
    let ends = "if (input.prompt.includes('swordfish')) console.log(JSON.stringify({ continue: false, stopReason: 'Not now.' }))";
    plugin(&t, "p", &[("UserPromptSubmit", "", ends)]);
    let id = t.start("Hello.", M::Ask);
    assert_eq!(rest(&t, &id), DONE);
    send(&t, &id, "It is swordfish.");
    rest(&t, &id);
    assert_eq!(requests(&t).len(), 1);
    stay_open(&t);
    let desk = t.desk.inner();
    desk.think_ahead(&desk.room(&id).unwrap());
    until(|| requests(&t).len() == 2);
    let request = requests(&t)[1].to_string();
    assert!(
        request.contains("Hello.") && !request.contains("swordfish"),
        "{request}"
    );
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

/// What a hook prints to decide about a tool.
fn decides(what: &str) -> String {
    let field = json!({"permissionDecision": what, "permissionDecisionReason": "Better not."});
    format!(
        "console.log({:?})",
        json!({"hookSpecificOutput": field}).to_string()
    )
}

/// What a hook prints to answer a question to the person.
fn answers(more: &Value) -> String {
    let field = json!({"decision": more});
    format!(
        "console.log({:?})",
        json!({"hookSpecificOutput": field}).to_string()
    )
}

fn run(command: &str) -> Say {
    Say::Calls(vec![("run", json!({"command": command}))])
}

/// What the model got back from its calls.
fn results(t: &Try) -> Vec<String> {
    let seen = requests(t);
    let messages = seen.last().unwrap()["messages"].as_array().unwrap().clone();
    let results = messages.into_iter().filter(|m| m["role"] == "tool");
    results
        .map(|m| m["content"].as_str().unwrap().into())
        .collect()
}

fn decide(t: &Try, ask: chat::Ask, verdict: chat::Verdict) {
    let note = String::new();
    t.chat(C::Decide {
        ask: ask.id,
        verdict,
        note,
    })
    .unwrap();
}

/// Fails if the person is asked before the work ends.
fn rest_unasked(t: &Try, id: &str) -> State {
    t.until(|event| match event {
        Event::Chat(chat::Event::Ask(ask)) => panic!("{ask:?}"),
        Event::Chat(chat::Event::Card(card)) if card.id == id => {
            let rests = [State::Idle, State::Failed, State::Stopped].contains(&card.state);
            rests.then_some(card.state)
        }
        _ => None,
    })
}

#[test]
fn refuses_a_call() {
    let write = json!({"path": "a.txt", "content": "x"});
    let t = Try::new(
        32768,
        vec![Say::Calls(vec![("write", write)]), Say::Text("Oh.")],
    );
    let no = "console.error('Not this file.')\nprocess.exitCode = 2";
    plugin(
        &t,
        "p",
        &[("PreToolUse", "Write|Edit", no), ("PreToolUse", "Bash", "")],
    );
    // The person would be asked, but there is nothing left to ask about.
    let id = t.start("Write.", M::Ask);
    assert_eq!(rest_unasked(&t, &id), State::Idle);
    assert!(!t.work.path().join("a.txt").exists());
    assert_eq!(results(&t), ["[Blocked by the hook of p: Not this file.]"]);
    assert!(!record(&t, &id).contains("\"started\""));
    let log = log(&t, "p");
    assert_eq!(log.len(), 1);
    assert_eq!(log[0]["tool_name"], "Write");
    assert_eq!(log[0]["tool_use_id"], format!("toolu_{id}_1"));
    let file = t.work.path().join("a.txt").to_string_lossy().into_owned();
    assert_eq!(
        log[0]["tool_input"],
        json!({"file_path": file, "content": "x"})
    );
}

#[test]
fn asks_even_if_everything_is_allowed() {
    let t = Try::new(32768, vec![run("echo a"), Say::Text("Done.")]);
    plugin(&t, "p", &[("PreToolUse", "", &decides("ask"))]);
    let id = t.start("Run.", M::All);
    let ask = t.until_asked();
    assert_eq!(ask.why, "Asked for by the hook of p: Better not.");
    assert!(ask.always.is_empty());
    decide(&t, ask, chat::Verdict::Once);
    assert_eq!(rest(&t, &id).0, State::Idle);
    assert_eq!(results(&t), ["a"]);
}

#[test]
fn a_hook_that_asks_does_not_hide_our_own_reason() {
    let outside = Say::Calls(vec![("write", json!({"path": "../b.txt", "content": "x"}))]);
    let t = Try::new(32768, vec![outside.clone(), outside, Say::Text("Done.")]);
    let id = t.start("Write.", M::Ask);
    let own = t.until_asked();
    assert!(!own.why.is_empty());
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    rest(&t, &id);
    plugin(&t, "p", &[("PreToolUse", "", &decides("ask"))]);
    let id = t.start("Write.", M::Ask);
    let ask = t.until_asked();
    let both = format!("{}\nAsked for by the hook of p: Better not.", own.why);
    assert_eq!(ask.why, both);
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    rest(&t, &id);
}

#[test]
fn asks_again_about_what_is_always_allowed() {
    let replies = vec![run("echo a"), Say::Text("1"), run("echo a"), Say::Text("2")];
    let t = Try::new(32768, replies);
    let body = format!("if (existsSync(data + '/ask')) {}", decides("ask"));
    plugin(&t, "p", &[("PreToolUse", "", &body)]);
    let id = t.start("Run.", M::Ask);
    let ask = t.until_asked();
    assert!(!ask.always.is_empty());
    decide(&t, ask, chat::Verdict::Always);
    assert_eq!(rest(&t, &id).0, State::Idle);
    t.home.write("hooks/data/p/ask", "");
    send(&t, &id, "Again.");
    let ask = t.until_asked();
    assert!(ask.always.is_empty());
    decide(&t, ask, chat::Verdict::No);
    assert_eq!(rest(&t, &id).0, State::Idle);
}

#[test]
fn never_allows_by_itself() {
    let t = Try::new(32768, vec![run("echo a > made"), Say::Text("Done.")]);
    let yes = answers(&json!({"behavior": "allow"}));
    plugin(
        &t,
        "p",
        &[
            ("PreToolUse", "", &decides("allow")),
            (
                "PermissionRequest",
                "",
                &format!("{yes}\nwriteFileSync(data + '/said', '')"),
            ),
        ],
    );
    let id = t.start("Run.", M::Ask);
    let ask = t.until_asked();
    until(|| t.home.path().join("hooks/data/p/said").exists());
    std::thread::sleep(Duration::from_millis(400));
    assert!(!t.work.path().join("made").exists());
    assert_eq!(t.view(&id).asks.len(), 1);
    decide(&t, ask, chat::Verdict::Once);
    assert_eq!(rest(&t, &id).0, State::Idle);
    assert!(t.work.path().join("made").exists());
    let log = log(&t, "p");
    assert!(log[1]["tool_use_id"].is_null() && log[1]["tool_name"] == log[0]["tool_name"]);
}

#[test]
fn looks_stay_looks() {
    let calls = vec![
        ("write", json!({"path": "b.txt", "content": "x"})),
        ("read", json!({"path": "a.txt"})),
    ];
    let t = Try::new(32768, vec![Say::Calls(calls), Say::Text("Oh.")]);
    t.work.write("a.txt", "word\n");
    plugin(&t, "p", &[("PreToolUse", "", &decides("ask"))]);
    let id = t.start("Look.", M::Look);
    assert_eq!(rest_unasked(&t, &id), State::Idle);
    let results = results(&t);
    assert!(
        results[0].starts_with("[Not allowed: This chat may only look"),
        "{results:?}"
    );
    let why = "[Not run: the hook of p wants the user to decide, but this chat can only look and does not ask. Better not.]";
    assert_eq!(results[1], why);
}

#[test]
fn tells_the_model_after_a_tool() {
    let calls = vec![
        ("write", json!({"path": "a.txt", "content": "x\n"})),
        ("run", json!({"command": "echo b"})),
    ];
    let t = Try::new(32768, vec![Say::Calls(calls), Say::Text("Done.")]);
    plugin(
        &t,
        "p",
        &[
            ("PreToolUse", "Write", "context('before')"),
            ("PostToolUse", "Write", "context('after')"),
            ("PostToolUse", "Bash|PowerShell", ""),
        ],
    );
    let id = t.start("Work.", M::All);
    assert_eq!(rest(&t, &id), DONE);
    let messages = requests(&t)[1]["messages"].as_array().unwrap().clone();
    let before = from_hook("PreToolUse", "p", "before");
    let after = from_hook("PostToolUse", "p", "after");
    let last = messages.last().unwrap();
    assert_eq!(last["content"], format!("{before}\n\n{after}"));
    let record = record(&t, &id);
    let kinds: Vec<&str> = record
        .lines()
        .filter_map(|l| {
            ["\"answered\"", "\"hooked\""]
                .into_iter()
                .find(|k| l.contains(k))
        })
        .collect();
    let kinds = kinds.join(" ").replace('"', "");
    assert_eq!(kinds, "answered hooked hooked answered");
    let log = log(&t, "p");
    assert_eq!(log[1]["tool_response"]["type"], "create");
    assert!(log[1]["duration_ms"].is_u64());
    let response = json!({"stdout": "b", "stderr": "", "interrupted": false, "isImage": false});
    assert_eq!(log[2]["tool_response"], response);
}

#[test]
fn tells_the_model_after_a_failure() {
    let calls = vec![
        ("run", json!({"command": "echo b; exit 3"})),
        ("nonsense", json!({})),
        ("read", json!("{\"path\": ")),
        ("write", json!({"path": "a.txt", "content": "x\n"})),
    ];
    let t = Try::new(32768, vec![Say::Calls(calls), Say::Text("Done.")]);
    plugin(
        &t,
        "p",
        &[
            ("PreToolUse", "Write", &decides("deny")),
            ("PostToolUse", "", ""),
            ("PostToolUseFailure", "", "context('look')"),
        ],
    );
    let id = t.start("Work.", M::All);
    assert_eq!(rest(&t, &id), DONE);
    let log = log(&t, "p");
    assert_eq!(
        of(&log, "hook_event_name"),
        ["PostToolUseFailure", "PreToolUse"]
    );
    assert_eq!(log[0]["error"], "Exit code 3\nb");
    assert_eq!(log[0]["is_interrupt"], false);
    let text = from_hook("PostToolUseFailure", "p", "look");
    assert!(users(&requests(&t)[1]).ends_with(&text));
}

#[test]
fn does_not_get_secrets() {
    let key = format!("ghp_{}", "a1B2c3D4e5F6".repeat(3));
    let t = Try::new(
        32768,
        vec![
            Say::Calls(vec![("read", json!({"path": "a.txt"}))]),
            Say::Text("Done."),
        ],
    );
    t.work.write("a.txt", &format!("token {key}\n"));
    plugin(&t, "p", &[("PostToolUse", "", "")]);
    let id = t.start("Read.", M::All);
    assert_eq!(rest(&t, &id), DONE);
    let response = log(&t, "p")[0]["tool_response"]["content"].clone();
    assert!(response.as_str().unwrap().starts_with("token "));
    assert!(!response.to_string().contains(&key));
    let transcript = t.home.read(&format!("hooks/transcripts/{id}.jsonl"));
    assert!(!transcript.contains(&key));
}

#[test]
fn a_hook_answers_first() {
    for interrupt in [false, true] {
        let t = Try::new(32768, vec![run("echo a > made"), Say::Text("Oh.")]);
        let no = json!({"behavior": "deny", "message": "Not now.", "interrupt": interrupt});
        plugin(&t, "p", &[("PermissionRequest", "", &answers(&no))]);
        let id = t.start("Run.", M::Ask);
        let asked = t.until_asked();
        t.until(|event| match event {
            Event::Chat(chat::Event::AskGone { ask, .. }) if *ask == asked.id => Some(()),
            _ => None,
        });
        let state = rest(&t, &id).0;
        assert!(!t.work.path().join("made").exists());
        let text = "[Blocked by the hook of p: Not now.]";
        assert!(record(&t, &id).contains(text));
        if interrupt {
            assert_eq!((state, requests(&t).len()), (State::Stopped, 1));
        } else {
            assert_eq!((state, results(&t)), (State::Idle, vec![text.to_string()]));
        }
    }
}

#[test]
fn the_person_answers_first() {
    let t = Try::new(32768, vec![run("echo a"), Say::Text("Done.")]);
    let slow = "await sleep(30000)";
    plugin(&t, "p", &[("PermissionRequest", "", slow)]);
    let id = t.start("Run.", M::Ask);
    let ask = t.until_asked();
    until(|| !log(&t, "p").is_empty());
    let since = Instant::now();
    decide(&t, ask, chat::Verdict::Once);
    assert_eq!(rest(&t, &id), DONE);
    assert!(
        since.elapsed() < Duration::from_secs(5),
        "{:?}",
        since.elapsed()
    );
    assert_eq!(results(&t), ["a"]);
}

#[test]
fn a_file_that_a_hook_tidies_is_still_of_the_chat() {
    use novifex_wire::work::{Answer as A, Command as W, Yours};
    let write = json!({"path": "a.txt", "content": "mine\n"});
    let t = Try::new(
        32768,
        vec![Say::Calls(vec![("write", write)]), Say::Text("Done.")],
    );
    t.work.write("a.txt", "before\n");
    t.work.write("b.txt", "other\n");
    let tidy = "writeFileSync(input.tool_input.file_path, 'tidy\\n')";
    plugin(&t, "p", &[("PostToolUse", "Write", tidy)]);
    let id = t.start("Write.", M::All);
    assert_eq!(rest(&t, &id).0, State::Idle);
    assert_eq!(t.work.read("a.txt"), "tidy\n");
    let changes = match t.desk.order(Command::Work(W::Changes { chat: id.clone() })) {
        Ok(novifex_wire::Answer::Work(A::Changes(changes))) => changes,
        other => panic!("{other:?}"),
    };
    let found: Vec<_> = changes.iter().map(|c| (&*c.path, &c.note)).collect();
    assert_eq!(found, [("a.txt", &None)]);
    let revert = W::Revert {
        chat: id,
        paths: vec!["a.txt".into()],
        yours: Yours::default(),
    };
    t.desk.order(Command::Work(revert)).unwrap();
    assert_eq!(t.work.read("a.txt"), "before\n");
}

#[test]
fn a_hook_can_end_the_work_at_a_tool() {
    let end = "console.log(JSON.stringify({ continue: false, stopReason: 'Enough.' }))";
    for on in ["PreToolUse", "PostToolUse", "PermissionRequest"] {
        let t = Try::new(32768, vec![run("echo a"), Say::Text("Done.")]);
        plugin(&t, "p", &[(on, "", end), ("StopFailure", "", "")]);
        let mode = if on == "PermissionRequest" {
            M::Ask
        } else {
            M::All
        };
        let id = t.start("Run.", mode);
        assert_eq!(rest(&t, &id).0, State::Failed, "{on}");
        let why = "Ended by the hook of p: Enough.";
        assert!(record(&t, &id).contains(why));
        assert_eq!(requests(&t).len(), 1);
        assert!(!of(&log(&t, "p"), "hook_event_name").contains(&"StopFailure"));
    }
}

const BLOCK: &str = "console.log(JSON.stringify({ decision: 'block', reason: 'Not yet.' }))";

#[test]
fn goes_on_when_a_stop_hook_says_so() {
    let t = Try::new(32768, vec![Say::Text("Done."), Say::Text("Really done.")]);
    plugin(
        &t,
        "p",
        &[("Stop", "", &format!("if (!input.stop_hook_active) {BLOCK}"))],
    );
    let id = t.start("Work.", M::Ask);
    assert_eq!(rest(&t, &id), DONE);
    let seen = requests(&t);
    assert_eq!(seen.len(), 2);
    assert!(users(&seen[1]).ends_with(&from_hook("Stop", "p", "Not yet.")));
    let log = log(&t, "p");
    let active = [&log[0]["stop_hook_active"], &log[1]["stop_hook_active"]];
    assert_eq!(active, [false, true]);
    let last = of(&log, "last_assistant_message");
    assert_eq!(last, ["Done.", "Really done."]);
    assert_eq!(log[0]["background_tasks"], json!([]));
    assert_eq!(log[0]["session_crons"], json!([]));
}

#[test]
fn does_not_go_on_forever() {
    let more = "if (input.last_assistant_message) context('And this.')";
    for body in [BLOCK, more] {
        let t = Try::new(32768, vec![Say::Text("Done.")]);
        plugin(&t, "p", &[("Stop", "", body)]);
        let id = t.start("Work.", M::Ask);
        let (state, told) = rest(&t, &id);
        assert_eq!((state, requests(&t).len()), (State::Idle, 9));
        let text =
            "Hooks have kept this work from ending 8 times in a row. It ends now all the same.";
        assert_eq!(told, [text]);
    }
}

#[test]
fn continue_false_just_ends_a_finished_work() {
    let t = Try::new(32768, vec![Say::Text("Done.")]);
    let end = "console.log(JSON.stringify({ continue: false, stopReason: 'Enough.', decision: 'block' }))";
    plugin(&t, "p", &[("Stop", "", end), ("StopFailure", "", "")]);
    let id = t.start("Work.", M::Ask);
    let told = vec!["Ended by the hook of p: Enough.".to_string()];
    assert_eq!(rest(&t, &id), (State::Idle, told));
    assert_eq!(requests(&t).len(), 1);
    assert_eq!(log(&t, "p").len(), 1);
}

#[test]
fn the_end_comes_before_a_waiting_message() {
    let replies = vec![run("sleep 1"), Say::Text("One."), Say::Text("Two.")];
    let t = Try::new(32768, replies);
    plugin(&t, "p", &[("Stop", "", ""), ("UserPromptSubmit", "", "")]);
    let id = t.start("Work.", M::All);
    t.until_state(&id, State::Running);
    let send = C::Send {
        chat: id.clone(),
        text: "And then?".into(),
        when: When::After,
        seen: None,
        pictures: Vec::new(),
    };
    t.chat(send).unwrap();
    assert_eq!(rest(&t, &id), DONE);
    let log = log(&t, "p");
    let order = ["UserPromptSubmit", "Stop", "UserPromptSubmit", "Stop"];
    assert_eq!(of(&log, "hook_event_name"), order);
    assert_eq!(log[1]["last_assistant_message"], "One.");
}

#[test]
fn says_why_it_failed() {
    for (code, kind) in [
        (401, "authentication_failed"),
        (404, "model_not_found"),
        (400, "invalid_request"),
    ] {
        let t = Try::new(32768, vec![Say::Error(code, "no")]);
        let only = "authentication_failed|model_not_found|invalid_request";
        let hooks = [("StopFailure", only, ""), ("StopFailure", "unknown", "")];
        plugin(&t, "p", &hooks);
        let id = t.start("Work.", M::Ask);
        assert_eq!(rest(&t, &id).0, State::Failed);
        let log = log(&t, "p");
        assert_eq!(log.len(), 1);
        assert_eq!(log[0]["error"], kind);
        let why = t.view(&id).items.last().unwrap().what.clone();
        let What::Failed { reason, .. } = why else {
            panic!("{why:?}")
        };
        assert_eq!(log[0]["last_assistant_message"], reason);
        assert_eq!(log[0]["error_details"], reason);
    }
}

#[test]
fn hears_of_a_failure_before_the_model_is_there() {
    let t = Try::new(32768, vec![Say::Text("Done.")]);
    plugin(&t, "p", &[("StopFailure", "", "")]);
    let id = t.start("Work.", M::Ask);
    assert_eq!(rest(&t, &id), DONE);
    let removed = json!({"removed": [t.model.address]});
    t.home.write("settings.json", &removed.to_string());
    t.work_on(&id, "More.");
    let log = log(&t, "p");
    assert_eq!(of(&log, "error"), ["unknown"]);
    let why = log[0]["error_details"].as_str().unwrap();
    assert!(why.contains("no longer in your settings"), "{why}");
}

#[test]
fn names_of_failures() {
    use novifex_model::Error;
    let status = |code| {
        super::kind_of(&Error::Status {
            code,
            message: String::new(),
        })
    };
    let all = [429, 401, 403, 404, 400, 500, 503, 418].map(status);
    let login = "authentication_failed";
    let names = [
        "rate_limit",
        login,
        login,
        "model_not_found",
        "invalid_request",
        "server_error",
        "server_error",
        "unknown",
    ];
    assert_eq!(all, names);
    let long = Error::TooLong {
        prompt: None,
        window: None,
    };
    assert_eq!(super::kind_of(&long), "invalid_request");
    assert_eq!(super::kind_of(&Error::Unreachable("x".into())), "unknown");
}

#[test]
fn a_reply_that_never_ends_has_a_name_too() {
    let t = Try::new(32768, vec![Say::Cut("And")]);
    plugin(&t, "p", &[("StopFailure", "", "")]);
    let id = t.start("Work.", M::Ask);
    assert_eq!(rest(&t, &id).0, State::Failed);
    assert_eq!(of(&log(&t, "p"), "error"), ["max_output_tokens"]);
}

#[test]
fn a_stop_by_the_person_is_no_failure() {
    let t = Try::new(32768, vec![Say::Hang]);
    let hooks = [
        ("Stop", "", ""),
        ("StopFailure", "", ""),
        ("UserPromptSubmit", "", GUARD),
    ];
    plugin(&t, "p", &hooks);
    let id = t.start("Work.", M::Ask);
    t.until_state(&id, State::Writing);
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    assert_eq!(rest(&t, &id).0, State::Stopped);
    send(&t, &id, "swordfish");
    until(|| log(&t, "p").len() == 2);
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    rest(&t, &id);
    let id = t.start("swordfish", M::Ask);
    assert_eq!(rest(&t, &id).0, State::Failed);
    let log = log(&t, "p");
    assert!(
        of(&log, "hook_event_name")
            .iter()
            .all(|on| *on == "UserPromptSubmit")
    );
}

/// How often the model has answered in the chat itself, and not for a title.
fn replies(t: &Try, id: &str) -> usize {
    record(t, id).matches("\"replied\"").count()
}

/// What an app does that stays open. Only then hooks may wake a chat.
fn stay_open(t: &Try) {
    t.desk.inner().titles.turn(true);
}

fn rests(t: &Try, id: &str) -> bool {
    !t.desk.inner().room(id).unwrap().busy()
}

const WAKE: &str = "console.error('Look again.')\nprocess.exitCode = 2";

#[test]
fn does_not_wait_for_a_later_hook() {
    // One says it in the settings and the other one in its first line.
    for turns in [false, true] {
        let t = Try::new(32768, vec![Say::Text("Done.")]);
        stay_open(&t);
        let first = "console.log(JSON.stringify({ async: true }))\n";
        let rest_of = "while (!existsSync(data + '/go')) await sleep(50)\nconsole.log(JSON.stringify({ systemMessage: 'S.', hookSpecificOutput: { additionalContext: 'C.' } }))\nwriteFileSync(data + '/over', '')";
        let body = format!("{}{rest_of}", if turns { first } else { "" });
        let more = if turns {
            json!({})
        } else {
            json!({"async": true})
        };
        plugin_with(&t, "p", &[("UserPromptSubmit", "", &body)], &more);
        let id = t.start("Work.", M::Ask);
        // It would wait here for ever if the chat waited for the hook.
        assert_eq!(rest(&t, &id), DONE);
        std::fs::write(t.home.path().join("hooks/data/p/go"), "").unwrap();
        until(|| t.home.path().join("hooks/data/p/over").exists());
        std::thread::sleep(Duration::from_millis(600));
        assert!(rests(&t, &id) && replies(&t, &id) == 1);
        assert!(!record(&t, &id).contains("hooked"));
        send(&t, &id, "And now?");
        assert_eq!(rest(&t, &id), DONE);
        let text = from_hook("UserPromptSubmit", "p", "S.\n\nC.");
        let has = |request: &Value| users(request).contains(&text);
        assert!(requests(&t).iter().any(has));
        t.desk.close();
    }
}

#[test]
fn wakes_a_chat_that_rests() {
    for (code, times) in [(2, 2), (0, 1)] {
        let t = Try::new(32768, vec![Say::Text("Done.")]);
        stay_open(&t);
        let body = format!(
            "if (!existsSync(data + '/was')) {{ writeFileSync(data + '/was', ''); await sleep(700); console.error('Look again.'); process.exitCode = {code} }}\nwriteFileSync(data + '/over', '')"
        );
        plugin_with(
            &t,
            "p",
            &[("Stop", "", &body)],
            &json!({"asyncRewake": true}),
        );
        let id = t.start("Work.", M::Ask);
        assert_eq!(rest(&t, &id), DONE);
        assert_eq!(replies(&t, &id), 1);
        until(|| t.home.path().join("hooks/data/p/over").exists());
        if code == 2 {
            until(|| replies(&t, &id) == 2 && rests(&t, &id));
            let text = from_hook("Stop", "p", "Look again.");
            assert!(requests(&t).iter().any(|r| users(r).ends_with(&text)));
        }
        std::thread::sleep(Duration::from_millis(600));
        assert_eq!(replies(&t, &id), times);
        t.desk.close();
    }
}

#[test]
fn wakes_at_most_eight_times() {
    // A tool in between does not start a new count.
    let t = Try::new(
        32768,
        vec![Say::Text("1"), run("echo a"), Say::Text("Done.")],
    );
    stay_open(&t);
    plugin_with(
        &t,
        "p",
        &[("Stop", "", WAKE)],
        &json!({"asyncRewake": true}),
    );
    let id = t.start("Work.", M::All);
    let ended = |times: usize| {
        until(|| log(&t, "p").len() == times);
        std::thread::sleep(Duration::from_millis(800));
        assert!(log(&t, "p").len() == times && rests(&t, &id));
    };
    ended(9);
    let text =
        "Hooks have woken this chat 8 times in a row. It rests now until you write something.";
    let notices = || {
        let told = t.events.try_iter().filter_map(|event| match event {
            Event::Notice { text } => Some(text),
            _ => None,
        });
        told.collect::<Vec<_>>()
    };
    assert_eq!(notices(), [text]);
    send(&t, &id, "Go on.");
    ended(18);
    t.desk.close();
}

#[test]
fn leaves_a_stopped_chat_alone() {
    for fails in [false, true] {
        let first = if fails {
            Say::Error(400, "no")
        } else {
            Say::Hang
        };
        let t = Try::new(32768, vec![first, Say::Text("Done.")]);
        stay_open(&t);
        let body = format!("await sleep(1200)\n{WAKE}\nwriteFileSync(data + '/over', '')");
        plugin_with(
            &t,
            "p",
            &[("SessionStart", "", &body)],
            &json!({"asyncRewake": true}),
        );
        let id = t.start("Work.", M::Ask);
        let state = if fails {
            State::Failed
        } else {
            t.until_state(&id, State::Writing);
            t.chat(C::Stop { chat: id.clone() }).unwrap();
            State::Stopped
        };
        assert_eq!(rest(&t, &id).0, state);
        until(|| t.home.path().join("hooks/data/p/over").exists());
        std::thread::sleep(Duration::from_millis(600));
        assert!(rests(&t, &id) && replies(&t, &id) == 0);
        send(&t, &id, "Go on.");
        assert_eq!(rest(&t, &id), DONE);
        let text = from_hook("SessionStart", "p", "Look again.");
        assert!(requests(&t).iter().any(|r| users(r).contains(&text)));
        t.desk.close();
    }
}

#[test]
fn limits_only_what_can_wake() {
    let body = "await sleep(2500)\nwriteFileSync(data + '/over', '')";
    let t = Try::new(32768, vec![Say::Text("Done.")]);
    let on = [("Stop", "", body)];
    plugin_with(
        &t,
        "wakes",
        &on,
        &json!({"asyncRewake": true, "timeout": 1}),
    );
    plugin_with(&t, "only", &on, &json!({"async": true, "timeout": 1}));
    let id = t.start("Work.", M::Ask);
    assert_eq!(rest(&t, &id), DONE);
    until(|| t.home.path().join("hooks/data/only/over").exists());
    std::thread::sleep(Duration::from_millis(500));
    assert!(!t.home.path().join("hooks/data/wakes/over").exists());
}

#[test]
fn ends_with_its_chat() {
    let body = "for (;;) { writeFileSync(data + '/beat', '' + Date.now()); await sleep(50) }";
    for removes in [true, false] {
        let t = Try::new(32768, vec![Say::Text("Done.")]);
        plugin_with(
            &t,
            "p",
            &[("SessionStart", "", body)],
            &json!({"async": true}),
        );
        let id = t.start("Work.", M::Ask);
        assert_eq!(rest(&t, &id), DONE);
        let beat = || std::fs::read_to_string(t.home.path().join("hooks/data/p/beat")).ok();
        until(|| beat().is_some());
        if removes {
            t.chat(C::Remove { chat: id }).unwrap();
            std::thread::sleep(Duration::from_millis(300));
        } else {
            t.desk.close();
        }
        let last = beat();
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(beat(), last);
    }
}

#[test]
fn a_single_run_wakes_nobody() {
    let t = Try::new(32768, vec![Say::Text("Done.")]);
    plugin_with(
        &t,
        "p",
        &[("Stop", "", WAKE)],
        &json!({"asyncRewake": true}),
    );
    let id = t.start("Work.", M::Ask);
    assert_eq!(rest(&t, &id), DONE);
    std::thread::sleep(Duration::from_millis(1000));
    assert!(rests(&t, &id) && replies(&t, &id) == 1);
}

#[test]
fn nothing_is_lost_between_work_and_rest() {
    let t = Try::new(32768, vec![Say::Text("Done.")]);
    let id = t.start("Work.", M::Ask);
    assert_eq!(rest(&t, &id), DONE);
    let room = &t.desk.inner().room(&id).unwrap();
    let line = || Line::Hooked {
        event: "Stop".into(),
        from: "p".into(),
        text: "x".into(),
    };
    for n in 0..200 {
        room.begin(Stop::default()).unwrap();
        let (text, pictures) = ("More.".into(), Vec::new());
        room.add(Line::Said { text, pictures }).unwrap();
        let (mut taken, post) = std::thread::scope(|threads| {
            // Each time a little earlier or later than the end of the work.
            let post = threads.spawn(move || {
                (0..n * 20).for_each(|_| std::hint::spin_loop());
                room.post(line(), true)
            });
            let mut taken = 0;
            loop {
                taken += room.take_wakes().len();
                if room.finish() {
                    break;
                }
            }
            (taken, post.join().unwrap())
        });
        assert_eq!(taken, usize::from(post == Post::Kept));
        if post == Post::Wake {
            room.begin(Stop::default()).unwrap();
            taken += room.take_wakes().len();
            assert!(room.finish());
        }
        assert_eq!(taken, 1);
    }
}
