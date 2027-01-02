//! Whole runs against a prepared model server, through the same door the app uses.

use super::*;
use crate::testing::{FakeModel, Say, Temp};
use novifex_wire::chat::{Command as C, Effort, Item, Mode as M, View, What, When};
use novifex_wire::work;
use serde_json::json;
use std::sync::mpsc::{Receiver, channel};

pub(crate) struct Try {
    pub desk: Desk,
    pub events: Receiver<Event>,
    pub model: FakeModel,
    pub work: Temp,
    pub home: Temp,
}

impl Try {
    pub fn new(window: u32, replies: Vec<Say>) -> Self {
        let (work, home) = (Temp::new(), Temp::new());
        let (send, events) = channel();
        let desk = Desk::open(home.path().into(), move |e| drop(send.send(e)));
        Self {
            desk,
            events,
            model: FakeModel::new(window, replies),
            work,
            home,
        }
    }

    /// Ends the program and starts it again.
    pub fn open_again(&mut self) {
        self.desk.close();
        let (send, events) = channel();
        self.desk = Desk::open(self.home.path().into(), move |e| drop(send.send(e)));
        self.events = events;
    }

    pub fn chat(&self, command: C) -> Result<Answer, String> {
        self.desk.order(Command::Chat(command))
    }

    pub fn start(&self, text: &str, mode: M) -> String {
        let folder = self.work.path().to_string_lossy().into();
        let start = Start {
            folder,
            text: text.into(),
            server: Some(self.model.address.clone()),
            mode: Some(mode),
            ..Start::default()
        };
        started(self.chat(C::Start(start)))
    }

    /// Works on a new message without the checks that a command gets.
    pub fn work_on(&self, id: &str, text: &str) {
        let (desk, stop) = (self.desk.inner(), Stop::default());
        let room = desk.room(id).unwrap();
        room.begin(stop.clone()).unwrap();
        let text = text.into();
        room.add(Line::Said {
            text,
            pictures: Vec::new(),
        })
        .unwrap();
        desk.work(&room, stop);
    }

    /// Waits for an event that fits.
    pub fn until<T>(&self, mut pick: impl FnMut(&Event) -> Option<T>) -> T {
        loop {
            let event = self
                .events
                .recv_timeout(Duration::from_secs(20))
                .expect("the event never came");
            if let Some(found) = pick(&event) {
                return found;
            }
        }
    }

    pub fn until_state(&self, id: &str, state: State) {
        self.until(|e| {
            matches!(e, Event::Chat(chat::Event::Card(c)) if c.id == id && c.state == state)
                .then_some(())
        });
    }

    pub fn until_asked(&self) -> chat::Ask {
        self.until(|e| {
            if let Event::Chat(chat::Event::Ask(ask)) = e {
                Some(ask.clone())
            } else {
                None
            }
        })
    }

    pub fn view(&self, id: &str) -> View {
        match self.chat(C::Open { chat: id.into() }) {
            Ok(Answer::Chat(chat::Answer::Chat(view))) => *view,
            other => panic!("{other:?}"),
        }
    }
}

pub(crate) fn started(answer: Result<Answer, String>) -> String {
    match answer {
        Ok(Answer::Chat(chat::Answer::Started { chat })) => chat,
        other => panic!("{other:?}"),
    }
}

fn answers(items: &[Item]) -> Vec<(bool, &str)> {
    let answer = |i: &Item| {
        if let What::Answered { ok, .. } = &i.what {
            Some(*ok)
        } else {
            None
        }
    };
    let text = |i: &'_ Item| {
        if let What::Answered { text, .. } = &i.what {
            text.as_str().to_owned().leak() as &str
        } else {
            ""
        }
    };
    items
        .iter()
        .filter_map(|i| Some((answer(i)?, text(i))))
        .collect()
}

#[test]
fn a_chat_that_could_only_look_gets_the_other_tools_when_it_may_do_more() {
    let t = Try::new(32768, vec![Say::Text("Done.")]);
    let id = t.start("Look.", M::Look);
    t.until_state(&id, State::Idle);
    let go = |mode| {
        let set = C::SetMode {
            chat: id.clone(),
            mode,
        };
        t.chat(set).unwrap();
        let send = C::Send {
            chat: id.clone(),
            text: "Go on.".into(),
            when: When::Now,
            seen: None,
            pictures: Vec::new(),
        };
        t.chat(send).unwrap();
        t.until_state(&id, State::Reading);
        t.until_state(&id, State::Idle);
        let seen = t.model.seen.lock().unwrap();
        seen.last().unwrap()["tools"].to_string()
    };
    let has = |tools: &str, name: &str| tools.contains(&format!("\"name\":\"{name}\""));
    let looking = go(M::Look);
    assert!(has(&looking, "read") && !has(&looking, "write") && !has(&looking, "run"));
    let more = go(M::Ask);
    assert!(has(&more, "write") && has(&more, "run"));
    // What the server has read stays as it is. The rules refuse the calls.
    assert_eq!(go(M::Look), more);
}

#[test]
fn a_running_chat_gets_more_tools() {
    let look = Say::Calls(vec![("run", json!({"command": "echo a"}))]);
    let t = Try::new(
        32768,
        vec![Say::Text("a"), look, Say::Text("b"), Say::Text("c")],
    );
    let id = t.start("Hello.", M::Ask);
    t.until_state(&id, State::Idle);
    let give = |chat: &str, name: &str| {
        t.chat(C::Give {
            chat: chat.into(),
            with: vec![name.into()],
        })
    };
    let send = |chat: &str| {
        let send = C::Send {
            chat: chat.into(),
            text: "Go on.".into(),
            when: When::Now,
            seen: None,
            pictures: Vec::new(),
        };
        t.chat(send).unwrap();
    };
    let has = |n: usize, name: &str| {
        let seen = t.model.seen.lock().unwrap();
        let request = &seen[n];
        let tells = request["messages"][0].to_string().contains("canvas_look");
        assert_eq!(tells, request["tools"].to_string().contains("canvas_look"));
        request["tools"]
            .to_string()
            .contains(&format!("\"{name}\""))
    };
    assert!(give(&id, "nonsense").is_err());
    give(&id, "canvas").unwrap();
    assert_eq!(t.view(&id).card.with, ["canvas"]);
    send(&id);
    // In the middle of the work, too.
    let ask = t.until_asked();
    assert!(!has(0, "canvas_look") && has(1, "canvas_look") && !has(1, "browser_look"));
    give(&id, "browser").unwrap();
    t.chat(C::Decide {
        ask: ask.id,
        verdict: chat::Verdict::Once,
        note: String::new(),
    })
    .unwrap();
    t.until_state(&id, State::Idle);
    assert!(has(2, "canvas_change") && has(2, "browser_look"));
    // The record alone is enough to know them. A copy from before has them as well.
    let line = t.view(&id).items[0].line;
    let fork = started(t.chat(C::Fork {
        chat: id.clone(),
        line,
    }));
    assert_eq!(t.view(&fork).card.with, ["canvas", "browser"]);
    send(&fork);
    t.until_state(&fork, State::Idle);
    assert!(has(3, "canvas_look") && has(3, "browser_look"));
    let heads = |id: &str| {
        let text = std::fs::read_to_string(t.home.path().join(format!("chats/{id}.jsonl")));
        text.unwrap().matches("\"head\"").count()
    };
    assert_eq!((heads(&id), heads(&fork)), (3, 1));
    // A first message that is sent again begins a new chat. It gets what this one was given a moment ago.
    give(&id, "helper").unwrap();
    let again = started(t.chat(C::Resend {
        chat: id.clone(),
        line: 1,
        text: "Hello again.".into(),
        files: false,
        pictures: Vec::new(),
    }));
    assert_eq!(t.view(&again).card.with, ["canvas", "browser", "helper"]);
}

#[test]
fn works_until_the_model_is_done() {
    let t = Try::new(
        32768,
        vec![
            Say::Calls(vec![
                ("write", json!({"path": "a.txt", "content": "one\n"})),
                ("read", json!({"path": "a.txt"})),
            ]),
            Say::Calls(vec![
                ("run", json!({"command": "cat a.txt"})),
                ("nonsense", json!({})),
                ("read", json!("{\"path\": ")),
            ]),
            Say::Text("Done."),
        ],
    );
    let id = t.start("Write a file.", M::All);
    t.until_state(&id, State::Idle);
    let view = t.view(&id);
    let answers = answers(&view.items);
    assert_eq!(
        answers[..3],
        [
            (true, "Created a.txt (1 lines)."),
            (true, "one\n"),
            (true, "one")
        ]
    );
    assert!(
        answers[3].1.contains("no tool \"nonsense\"") && !answers[4].0,
        "{answers:?}"
    );
    assert!(
        matches!(&view.items.last().unwrap().what, What::Replied { text, .. } if text == "Done.")
    );
    assert_eq!(view.meter.used, 1010);
    let seen = t.model.seen.lock().unwrap();
    assert_eq!(seen.len(), 3);
    // Every request starts with the one before, so that the server can reuse its cache.
    let messages = |n: usize| seen[n]["messages"].as_array().unwrap().clone();
    assert_eq!(messages(2)[..messages(1).len()], messages(1)[..]);
    assert_eq!(messages(0)[1]["content"], "Write a file.");
    assert_eq!(seen[0]["tools"], seen[2]["tools"]);
}

#[test]
fn waits_for_nobody_as_soon_as_it_has_the_answer() {
    let call = Say::Calls(vec![("run", json!({"command": "echo a"}))]);
    let t = Try::new(32768, vec![call, Say::Text("ok")]);
    // The checkpoint fails and says so. That shows when it would have been made.
    std::fs::write(t.home.path().join("points"), "").unwrap();
    let id = t.start("x", M::Ask);
    let ask = t.until_asked().id;
    let (verdict, note) = (Verdict::Once, String::new());
    t.chat(C::Decide { ask, verdict, note }).unwrap();
    let first = t.until(|e| match e {
        Event::Chat(chat::Event::Card(c)) if c.id == id => Some(c.state),
        Event::Notice { text } => panic!("still waits: {text}"),
        _ => None,
    });
    assert_eq!(first, State::Running);
}

#[test]
fn asks_before_a_command_and_remembers_always() {
    let run = |c: &str| Say::Calls(vec![("run", json!({"command": c}))]);
    let t = Try::new(
        32768,
        vec![
            run("echo a\u{200b}"),
            run("echo b"),
            run("echo b"),
            Say::Text("ok"),
        ],
    );
    let id = t.start("x", M::Ask);
    let ask = t.until_asked();
    assert_eq!(
        (ask.detail.as_str(), ask.title.as_str()),
        ("echo a[U+200B]", "Run echo a[U+200B]")
    );
    assert_eq!(ask.always, ["only this same command"]);
    t.chat(C::Decide {
        ask: ask.id.clone(),
        verdict: Verdict::No,
        note: "use b".into(),
    })
    .unwrap();
    let again = t.chat(C::Decide {
        ask: ask.id,
        verdict: Verdict::Once,
        note: String::new(),
    });
    assert!(again.is_err(), "a question is answered once");
    let ask = t.until_asked();
    // The page of a website must not be able to press the button.
    assert!(
        t.chat(C::ToolDone {
            ask: ask.id.clone(),
            ok: true,
            text: String::new(),
            pictures: Vec::new(),
        })
        .is_err()
    );
    t.chat(C::Decide {
        ask: ask.id,
        verdict: Verdict::Always,
        note: String::new(),
    })
    .unwrap();
    t.until_state(&id, State::Idle);
    let view = t.view(&id);
    assert_eq!(
        answers(&view.items),
        [
            (false, "[The user did not allow this and says: use b]"),
            (true, "b"),
            (true, "b")
        ]
    );
}

#[test]
fn a_stop_ends_the_reply_and_continue_goes_on() {
    let t = Try::new(32768, vec![Say::Hang, Say::Text("Finished.")]);
    let id = t.start("x", M::All);
    t.until_state(&id, State::Writing);
    let since = Instant::now();
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.until_state(&id, State::Stopped);
    assert!(since.elapsed() < Duration::from_secs(2));
    assert!(
        matches!(&t.view(&id).items.last().unwrap().what, What::Cut { text, why } if text == "word" && why == "person")
    );
    t.chat(C::Continue {
        chat: id.clone(),
        hide: false,
    })
    .unwrap();
    t.until_state(&id, State::Idle);
}

#[test]
fn messages_wait_their_turn_and_an_old_screen_is_refused() {
    let t = Try::new(
        32768,
        vec![
            Say::Calls(vec![("run", json!({"command": "echo a"}))]),
            Say::Text("one"),
            Say::Text("two"),
            Say::Text("three"),
        ],
    );
    let id = t.start("x", M::Ask);
    let ask = t.until_asked();
    let send = |text: &str, when, seen| {
        t.chat(C::Send {
            chat: id.clone(),
            text: text.into(),
            when,
            seen,
            pictures: Vec::new(),
        })
    };
    send("later", When::After, None).unwrap();
    send("now", When::Now, None).unwrap();
    send("gone", When::Now, None).unwrap();
    t.chat(C::Unsend {
        chat: id.clone(),
        place: 2,
    })
    .unwrap();
    t.chat(C::Decide {
        ask: ask.id,
        verdict: Verdict::Once,
        note: String::new(),
    })
    .unwrap();
    t.until_state(&id, State::Idle);
    let view = t.view(&id);
    let said: Vec<&str> = view
        .items
        .iter()
        .filter_map(|i| {
            if let What::Said { text, .. } = &i.what {
                Some(text.as_str())
            } else {
                None
            }
        })
        .collect();
    assert_eq!(said, ["x", "now", "later"]);
    assert!(
        send("old", When::Now, Some(view.lines - 1))
            .unwrap_err()
            .contains("gone on")
    );
    // Another model adds a line to the record, but nothing that the person has to read first.
    t.chat(C::SetModel {
        chat: id.clone(),
        server: t.model.address.clone(),
        model: "other".into(),
    })
    .unwrap();
    send("new", When::Now, Some(view.lines)).unwrap();
    t.until_state(&id, State::Idle);
}

#[test]
fn goes_back_branches_and_asks_on_the_side() {
    let t = Try::new(32768, vec![Say::Text("a"), Say::Text("b"), Say::Text("c")]);
    let id = t.start("first", M::All);
    t.until_state(&id, State::Idle);
    t.chat(C::Send {
        chat: id.clone(),
        text: "second".into(),
        when: When::Now,
        seen: None,
        pictures: Vec::new(),
    })
    .unwrap();
    t.until_state(&id, State::Idle);
    let line = t.view(&id).items[2].line;
    t.chat(C::Resend {
        chat: id.clone(),
        line,
        text: "other".into(),
        files: false,
        pictures: Vec::new(),
    })
    .unwrap();
    t.until_state(&id, State::Idle);
    let view = t.view(&id);
    assert_eq!(view.items.len(), 4);
    assert!(matches!(&view.items[2].what, What::Said { text, .. } if text == "other"));

    let fork = started(t.chat(C::Fork {
        chat: id.clone(),
        line: view.items[1].line,
    }));
    let forked = t.view(&fork);
    assert_eq!(
        (forked.items.len(), forked.card.parent.as_deref()),
        (2, Some(id.as_str()))
    );

    let side = started(t.chat(C::Side {
        chat: id.clone(),
        text: "why?".into(),
        pictures: Vec::new(),
    }));
    t.until_state(&side, State::Idle);
    assert_eq!((t.view(&side).mode, t.view(&id).items.len()), (M::Look, 4));
    let seen = t.model.seen.lock().unwrap();
    // The side question starts with what the server has already read.
    let (main, side) = (&seen[2]["messages"], &seen[3]["messages"]);
    assert_eq!(
        main.as_array().unwrap()[..],
        side.as_array().unwrap()[..main.as_array().unwrap().len()]
    );
    drop(seen);
    let new = started(t.chat(C::Resend {
        chat: id.clone(),
        line: 1,
        text: "start anew".into(),
        files: false,
        pictures: Vec::new(),
    }));
    assert_ne!(new, id);
}

#[test]
fn a_chat_survives_a_crash_in_the_middle_of_a_tool() {
    let t = Try::new(32768, vec![Say::Text("ok")]);
    let mut chat = Chat::new(
        Instruction::new("x").unwrap(),
        About {
            folder: t.work.path().to_string_lossy().into(),
            server: t.model.address.clone(),
            model: "fake".into(),
            ..About::default()
        },
    );
    let call = novifex_rules::record::Call {
        id: 1,
        tool: "run".into(),
        arguments: "{\"command\":\"touch again\"}".into(),
    };
    chat.push(Line::Replied {
        text: String::new(),
        thinking: String::new(),
        calls: vec![call],
        usage: None,
    })
    .unwrap();
    chat.push(Line::Started { call: 1 }).unwrap();
    Store::new(t.home.path())
        .create("crashed", &chat, Vec::new())
        .unwrap();
    assert_eq!(t.view("crashed").card.state, State::Stopped);
    t.chat(C::Continue {
        chat: "crashed".into(),
        hide: false,
    })
    .unwrap();
    t.until_state("crashed", State::Idle);
    assert!(
        answers(&t.view("crashed").items)[0]
            .1
            .contains("Nobody knows")
    );
    assert!(
        !t.work.path().join("again").exists(),
        "a command must not run twice"
    );
}

#[test]
fn makes_room_when_the_server_refuses() {
    let long = Say::Error(
        400,
        "This model's maximum context length is 32768 tokens. However, your messages resulted in 40000 tokens.",
    );
    let read = || Say::Calls(vec![("read", json!({"path": "big.txt"}))]);
    let t = Try::new(
        32768,
        vec![read(), read(), long, Say::Text("notes or answer")],
    );
    t.work.write("big.txt", &"line of text\n".repeat(3000));
    let id = t.start("x", M::All);
    t.until_state(&id, State::Idle);
    assert!(
        t.view(&id)
            .items
            .iter()
            .any(|i| matches!(i.what, What::Cleared { .. } | What::Summed { .. }))
    );
}

#[test]
fn only_one_program_works_on_a_chat() {
    let t = Try::new(32768, vec![Say::Hang]);
    let id = t.start("x", M::All);
    t.until_state(&id, State::Writing);
    let other = Desk::open(t.home.path().into(), |_| {});
    let open = other.order(Command::Chat(C::Open { chat: id.clone() }));
    assert!(
        matches!(open, Ok(Answer::Chat(chat::Answer::Chat(v))) if v.card.state == State::Elsewhere)
    );
    let send = other.order(Command::Chat(C::Send {
        chat: id.clone(),
        text: "y".into(),
        when: When::Now,
        seen: None,
        pictures: Vec::new(),
    }));
    assert!(send.unwrap_err().contains("Another program"));
    t.desk.close();
    assert!(other.order(Command::Chat(C::Remove { chat: id })).is_ok());
}

#[test]
fn a_repeating_model_is_warned_and_stopped() {
    let t = Try::new(32768, vec![Say::Calls(vec![("list", json!({}))])]);
    let id = t.start("x", M::All);
    t.until_state(&id, State::Failed);
    let view = t.view(&id);
    assert_eq!(answers(&view.items).len(), novifex_rules::repeat::STOP);
    assert!(answers(&view.items)[4].1.contains("5 times in a row"));
}

#[test]
fn a_helper_looks_and_only_its_report_comes_back() {
    let t = Try::new(
        32768,
        vec![
            Say::Calls(vec![(
                "helper",
                json!({"role": "explore", "task": "Find a."}),
            )]),
            Say::Calls(vec![("write", json!({"path": "a.txt", "content": "x"}))]),
            Say::Text("a is in b.rs:3."),
            Say::Text("Found."),
        ],
    );
    let folder = t.work.path().to_string_lossy().into();
    let id = started(t.chat(C::Start(Start {
        folder,
        text: "Where is a?".into(),
        server: Some(t.model.address.clone()),
        mode: Some(M::All),
        with: vec!["helper".into()],
        ..Start::default()
    })));
    t.until_state(&id, State::Idle);
    assert_eq!(answers(&t.view(&id).items), [(true, "a is in b.rs:3.")]);
    // Even with everything allowed, a helper changes nothing.
    assert!(!t.work.path().join("a.txt").exists());
    let seen = t.model.seen.lock().unwrap();
    let first = seen[1]["messages"][1]["content"].as_str().unwrap();
    assert!(
        first.contains("Find a.") && first.contains("Where is a?"),
        "{first}"
    );
}

#[test]
fn a_helper_has_the_model_that_was_set_for_its_role() {
    let t = Try::new(32768, vec![Say::Text("main")]);
    let other = FakeModel::new(16384, vec![Say::Text("report")]);
    let id = t.start("Do it", M::Ask);
    t.until_state(&id, State::Idle);
    let help = |model: Option<&str>| {
        t.chat(C::Help {
            chat: id.clone(),
            role: "explore".into(),
            text: "Find a.".into(),
            carry: false,
            server: Some(other.address.clone()),
            model: model.map(String::from),
            pictures: Vec::new(),
        })
    };
    let set = |model: &str| {
        let roles = json!({"explore": {"server": other.address, "model": model}});
        let write = novifex_wire::settings::Command::Write {
            scope: novifex_wire::settings::Scope::Folder,
            folder: Some(t.work.path().to_string_lossy().into()),
            values: json!({"roles": roles}),
        };
        t.desk.order(Command::Settings(write)).unwrap();
    };
    let card = |id: &str| {
        t.until_state(id, State::Idle);
        let card = t.view(id).card;
        (card.server == other.address, card.chosen)
    };
    assert_eq!(card(&started(help(None))), (false, None));
    set("fake");
    assert_eq!(card(&started(help(None))), (true, Some("folder".into())));
    set("gone");
    assert_eq!(card(&started(help(None))), (false, Some("missing".into())));
    // What the person picks by hand is never replaced in silence.
    assert_eq!(
        card(&started(help(Some("fake")))),
        (true, Some("hand".into()))
    );
    assert!(help(Some("gone")).unwrap_err().contains("gone"));
    assert_eq!(other.seen.lock().unwrap().len(), 2);
}

#[test]
fn a_helper_that_knows_the_chat_reuses_what_the_server_has_read() {
    let t = Try::new(32768, vec![Say::Text("main"), Say::Text("report")]);
    let id = t.start("Do it", M::All);
    t.until_state(&id, State::Idle);
    let helper = started(t.chat(C::Help {
        chat: id.clone(),
        role: "review".into(),
        text: "Is it right?".into(),
        carry: true,
        server: None,
        model: None,
        pictures: Vec::new(),
    }));
    t.until_state(&helper, State::Idle);
    let view = t.view(&helper);
    assert_eq!((view.mode, view.card.parent), (M::Look, Some(id)));
    let seen = t.model.seen.lock().unwrap();
    assert_eq!(seen[0]["tools"], seen[1]["tools"]);
    let (before, after) = (
        seen[0]["messages"].as_array().unwrap(),
        seen[1]["messages"].as_array().unwrap(),
    );
    assert_eq!(before[..], after[..before.len()]);
}

#[test]
fn a_restart_keeps_what_a_chat_may_do_but_never_allow_all() {
    let t = Try::new(32768, vec![Say::Text("Done.")]);
    let id = t.start("x", M::Look);
    t.until_state(&id, State::Idle);
    let title = "A name".into();
    let chat = id.clone();
    t.chat(C::Rename { chat, title }).unwrap();
    let after_restart = || {
        let desk = Desk::open(t.home.path().into(), |_| {});
        match desk.order(Command::Chat(C::Open { chat: id.clone() })) {
            Ok(Answer::Chat(chat::Answer::Chat(view))) => (view.mode, view.card.state),
            other => panic!("{other:?}"),
        }
    };
    // The name came after the last reply. The work is still done.
    assert_eq!(after_restart(), (M::Look, State::Idle));
    let set = |mode| {
        t.chat(C::SetMode {
            chat: id.clone(),
            mode,
        })
        .unwrap()
    };
    set(M::All);
    assert_eq!(t.view(&id).mode, M::All);
    assert_eq!(after_restart(), (M::Ask, State::Idle));
}

#[test]
fn a_new_chat_gets_a_title_and_new_work_goes_first() {
    let replies = vec![
        Say::Text("Done."),
        // The first try for a title is still running when the next message comes.
        Say::Hang,
        Say::Text("Done again."),
        Say::Text("\"Fix the login\""),
    ];
    let t = Try::new(32768, replies);
    let hello = Command::Hello {
        app: "test".into(),
        version: VERSION,
    };
    t.desk.order(hello).unwrap();
    let id = t.start("The login is broken, please repair it", M::Ask);
    t.until_state(&id, State::Idle);
    let seen = |n: usize| {
        let since = Instant::now();
        while t.model.seen.lock().unwrap().len() < n {
            assert!(since.elapsed() < Duration::from_secs(20), "request {n}");
            std::thread::sleep(Duration::from_millis(5));
        }
        t.model.seen.lock().unwrap().clone()
    };
    seen(2);
    let send = C::Send {
        chat: id.clone(),
        text: "And the logout".into(),
        when: When::After,
        seen: None,
        pictures: Vec::new(),
    };
    t.chat(send).unwrap();
    t.until(|e| {
        matches!(e, Event::Chat(chat::Event::Card(c)) if c.title == "Fix the login").then_some(())
    });
    let seen = seen(4);
    let messages = |n: usize| seen[n]["messages"].as_array().unwrap().clone();
    // The title costs little, because its request starts with what the server has just read.
    assert!(messages(3).starts_with(&messages(2)));
    assert_eq!(seen[3]["tools"], seen[2]["tools"]);
    let items = t.view(&id).items;
    let said = |text: &str| {
        items
            .iter()
            .any(|i| matches!(&i.what, What::Replied { text: t, .. } if t == text))
    };
    assert!(said("Done again.") && !said("\"Fix the login\""));
    // What the title cost is counted. The try that was stopped has no numbers.
    assert_eq!(spent(&t.desk.inner().room(&id).unwrap().chat()), [1000]);
}

/// A server whose request was stopped may read the whole chat again.
#[test]
fn a_message_waits_for_a_title_that_is_nearly_there() {
    let replies = vec![
        Say::Text("Done."),
        Say::Late("Fix the login"),
        Say::Text("Done again."),
    ];
    let t = Try::new(32768, replies);
    let hello = Command::Hello {
        app: "test".into(),
        version: VERSION,
    };
    t.desk.order(hello).unwrap();
    let id = t.start("The login is broken", M::Ask);
    t.until_state(&id, State::Idle);
    let since = Instant::now();
    while t.model.seen.lock().unwrap().len() < 2 {
        assert!(since.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
    }
    let send = C::Send {
        chat: id.clone(),
        text: "And the logout".into(),
        when: When::After,
        seen: None,
        pictures: Vec::new(),
    };
    t.chat(send).unwrap();
    // The person sees the message at once, and the model gets it after the title.
    let shown =
        |i: &chat::Item| matches!(&i.what, What::Said { text, .. } if text == "And the logout");
    assert!(t.view(&id).items.iter().any(shown));
    assert_eq!(t.model.seen.lock().unwrap().len(), 2);
    t.until(|e| {
        matches!(e, Event::Chat(chat::Event::Card(c)) if c.title == "Fix the login" && c.state == State::Idle)
            .then_some(())
    });
    // The title was not asked for twice.
    assert_eq!(t.model.seen.lock().unwrap().len(), 3);
}

/// vLLM keeps what it has read, so waiting would win nothing.
#[test]
fn on_vllm_a_message_goes_out_at_once_and_the_title_is_asked_for_again() {
    let replies = vec![
        Say::Text("Done."),
        Say::Late("Too late"),
        Say::Text("Done again."),
        Say::Text("Fix the login"),
    ];
    let mut t = Try::new(32768, Vec::new());
    t.model = FakeModel::made_by("vllm", 32768, replies);
    let hello = Command::Hello {
        app: "test".into(),
        version: VERSION,
    };
    t.desk.order(hello).unwrap();
    let id = t.start("The login is broken", M::Ask);
    let since = Instant::now();
    while t.model.seen.lock().unwrap().len() < 2 {
        assert!(since.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
    }
    let send = C::Send {
        chat: id.clone(),
        text: "And the logout".into(),
        when: When::After,
        seen: None,
        pictures: Vec::new(),
    };
    t.chat(send).unwrap();
    let title = t.until(|e| match e {
        Event::Chat(chat::Event::Card(c)) if ["Too late", "Fix the login"].contains(&&*c.title) => {
            Some(c.title.clone())
        }
        _ => None,
    });
    assert_eq!(title, "Fix the login");
}

#[test]
fn a_title_by_another_model_says_nothing_about_the_speed_of_this_one() {
    let t = Try::new(32768, vec![Say::Text("Done."), Say::Text("Fix the login")]);
    let title = json!({"server": t.model.address, "model": "tiny"});
    let settings = json!({"roles": {"title": title}});
    t.home.write("settings.json", &settings.to_string());
    let hello = Command::Hello {
        app: "test".into(),
        version: VERSION,
    };
    t.desk.order(hello).unwrap();
    let id = t.start("The login is broken", M::Ask);
    t.until(|e| {
        matches!(e, Event::Chat(chat::Event::Card(c)) if c.title == "Fix the login").then_some(())
    });
    let chat = t.desk.inner().room(&id).unwrap().chat();
    assert_eq!(spent(&chat), [1000]);
    let took = |line: &Line| match line {
        Line::Replied { usage, .. } => usage.map(|usage| usage.took.is_some()),
        Line::Spent { usage } => Some(usage.took.is_some()),
        _ => None,
    };
    let timed: Vec<bool> = chat.lines().iter().filter_map(took).collect();
    assert_eq!(timed, [true, false]);
}

/// Tokens of requests whose replies are not in the record.
fn spent(chat: &Chat) -> Vec<u32> {
    let lines = chat.lines().iter();
    lines
        .filter_map(|l| match l {
            Line::Spent { usage } => Some(usage.prompt),
            _ => None,
        })
        .collect()
}

#[test]
fn a_reply_that_was_cut_is_counted_too() {
    let t = Try::new(32768, vec![Say::Cut("Half a"), Say::Text("Done.")]);
    let id = t.start("x", M::All);
    t.until_state(&id, State::Idle);
    assert_eq!(spent(&t.desk.inner().room(&id).unwrap().chat()), [1000]);
}

#[test]
fn another_model_takes_over_at_the_next_step() {
    let run = json!({"command": "echo a"});
    let t = Try::new(32768, vec![Say::Calls(vec![("run", run)]), Say::Text("ok")]);
    let other = FakeModel::new(16384, vec![Say::Text("Done.")]);
    let id = t.start("x", M::Ask);
    let ask = t.until_asked().id;
    let order = C::SetModel {
        chat: id.clone(),
        server: other.address.clone(),
        model: "other".into(),
    };
    t.chat(order).unwrap();
    let (verdict, note) = (Verdict::Once, String::new());
    t.chat(C::Decide { ask, verdict, note }).unwrap();
    t.until_state(&id, State::Idle);
    let seen = other.seen.lock().unwrap();
    assert_eq!((t.model.seen.lock().unwrap().len(), seen.len()), (1, 1));
    assert_eq!(seen[0]["model"], "other");
    // 16,384 less what is kept for the reply; then three quarters, and 88 percent.
    let meter = t.view(&id).meter;
    assert_eq!(
        (meter.window, meter.clears_at, meter.sums_at),
        (16384, 9216, 10813)
    );
}

#[test]
fn the_chosen_effort_counts_from_the_next_request_on() {
    let run = json!({"command": "echo a"});
    let t = Try::new(32768, vec![Say::Calls(vec![("run", run)]), Say::Text("ok")]);
    let id = started(t.chat(C::Start(Start {
        folder: t.work.path().to_string_lossy().into(),
        text: "x".into(),
        server: Some(t.model.address.clone()),
        mode: Some(M::Ask),
        effort: Some(Effort::Low),
        ..Start::default()
    })));
    let ask = t.until_asked().id;
    let chat = id.clone();
    let set = |effort| {
        let chat = chat.clone();
        t.chat(C::SetEffort { chat, effort }).unwrap();
    };
    set(Some(Effort::High));
    let view = t.view(&id);
    // What the server has read is still that of the former one.
    let told = (view.card.effort, view.meter.effort);
    assert_eq!(told, (Some(Effort::High), Some(Effort::Low)));
    let (verdict, note) = (Verdict::Once, String::new());
    t.chat(C::Decide { ask, verdict, note }).unwrap();
    t.until_state(&id, State::Idle);
    assert_eq!(t.view(&id).meter.effort, Some(Effort::High));
    // Whatever begins with this chat goes on with its effort, or the server would read all of it again.
    let side = started(t.chat(C::Side {
        chat: id.clone(),
        text: "why?".into(),
        pictures: Vec::new(),
    }));
    t.until_state(&side, State::Idle);
    set(None);
    let lines = t.desk.inner().room(&id).unwrap().chat().lines().len();
    set(None);
    let again = t.desk.inner().room(&id).unwrap().chat().lines().len();
    assert_eq!(lines, again, "the same choice is not noted twice");
    t.chat(C::Send {
        chat: id.clone(),
        text: "And now".into(),
        when: When::Now,
        seen: None,
        pictures: Vec::new(),
    })
    .unwrap();
    // Every choice told that the chat rests, too.
    t.until_state(&id, State::Reading);
    t.until_state(&id, State::Idle);
    // The server may still have what it read with each of them.
    let earlier = [Some(Effort::High), Some(Effort::Low)];
    assert_eq!(t.view(&id).meter.earlier, earlier);
    let chat = t.desk.inner().room(&id).unwrap().chat();
    assert_eq!(show::meter(&chat).earlier, earlier, "opened again");
    let seen = t.model.seen.lock().unwrap();
    let sent: Vec<_> = seen.iter().map(|r| r["reasoning_effort"].clone()).collect();
    assert_eq!(
        sent,
        [json!("low"), json!("high"), json!("high"), json!(null)]
    );
}

#[test]
fn a_server_that_refuses_the_effort_is_told_so() {
    let refused = Say::Error(
        400,
        "reasoning_effort: Input should be 'low', 'medium' or 'high'",
    );
    let t = Try::new(32768, vec![refused]);
    let id = started(t.chat(C::Start(Start {
        folder: t.work.path().to_string_lossy().into(),
        text: "x".into(),
        server: Some(t.model.address.clone()),
        effort: Some(Effort::Xhigh),
        ..Start::default()
    })));
    t.until_state(&id, State::Failed);
    let chat = t.desk.inner().room(&id).unwrap().chat();
    assert!(
        matches!(chat.last(), Line::Failed { reason } if reason.starts_with("The model does not take this thinking level. ")),
        "{:?}",
        chat.last()
    );
}

#[test]
fn another_model_begins_with_the_effort_of_its_server() {
    let t = Try::new(32768, vec![Say::Text("Done.")]);
    let id = t.start("x", M::All);
    t.until_state(&id, State::Idle);
    let effort = Some(Effort::Low);
    let chat = id.clone();
    t.chat(C::SetEffort { chat, effort }).unwrap();
    let model = t.view(&id).card.model;
    let to = |model: &str| C::SetModel {
        chat: id.clone(),
        server: t.model.address.clone(),
        model: model.into(),
    };
    t.chat(to(&model)).unwrap();
    assert_eq!(t.view(&id).card.effort, effort);
    t.chat(to("other")).unwrap();
    assert_eq!(t.view(&id).card.effort, None);
    assert_eq!(t.view(&id).meter.earlier, []);
}

#[test]
fn a_title_is_asked_for_with_the_effort_of_the_chat() {
    let t = Try::new(32768, vec![Say::Text("Done."), Say::Text("Fix the login")]);
    let hello = Command::Hello {
        app: "test".into(),
        version: VERSION,
    };
    t.desk.order(hello).unwrap();
    started(t.chat(C::Start(Start {
        folder: t.work.path().to_string_lossy().into(),
        text: "The login is broken".into(),
        server: Some(t.model.address.clone()),
        effort: Some(Effort::Medium),
        ..Start::default()
    })));
    t.until(|e| {
        matches!(e, Event::Chat(chat::Event::Card(c)) if c.title == "Fix the login").then_some(())
    });
    let seen = t.model.seen.lock().unwrap();
    let sent: Vec<_> = seen.iter().map(|r| r["reasoning_effort"].clone()).collect();
    assert_eq!(sent, ["medium", "medium"]);
}

#[test]
fn a_large_window_is_used_whole_before_room_is_made() {
    let t = Try::new(1 << 20, vec![Say::Text("Done.")]);
    let id = t.start("x", M::All);
    t.until_state(&id, State::Idle);
    let meter = t.view(&id).meter;
    let starts = (meter.window, meter.clears_at, meter.sums_at);
    assert_eq!(starts, (1 << 20, 780_432, 915_706));
    // The record knows it, too, for when the chat is opened again.
    let chat = t.desk.inner().room(&id).unwrap().chat();
    let again = crate::show::meter(&chat);
    assert_eq!((again.window, again.clears_at, again.sums_at), starts);
}

/// Starts a chat whose model hands work to a helper right away.
fn with_helper(t: &Try) -> String {
    started(t.chat(C::Start(Start {
        folder: t.work.path().to_string_lossy().into(),
        text: "Do it.".into(),
        server: Some(t.model.address.clone()),
        mode: Some(M::All),
        with: vec!["helper".into()],
        ..Start::default()
    })))
}

#[test]
fn stopping_a_chat_stops_its_helper() {
    let task = json!({"role": "explore", "task": "Look around."});
    let t = Try::new(32768, vec![Say::Calls(vec![("helper", task)]), Say::Hang]);
    let id = with_helper(&t);
    let helper = t.until(|e| match e {
        Event::Chat(chat::Event::Card(c)) if c.id != id && c.state == State::Writing => {
            Some(c.id.clone())
        }
        _ => None,
    });
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.until_state(&helper, State::Stopped);
    t.until_state(&id, State::Stopped);
    assert_eq!(t.model.seen.lock().unwrap().len(), 2);
}

#[test]
fn stopping_a_chat_stops_the_helpers_of_the_person_too() {
    let t = Try::new(32768, vec![Say::Text("Done."), Say::Hang]);
    let id = t.start("x", M::All);
    t.until_state(&id, State::Idle);
    let helper = started(t.chat(C::Help {
        chat: id.clone(),
        role: "explore".into(),
        text: "Look around.".into(),
        carry: false,
        server: None,
        model: None,
        pictures: Vec::new(),
    }));
    t.until_state(&helper, State::Writing);
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.until_state(&helper, State::Stopped);
    // The chat itself was finished and stays so.
    assert_eq!(t.view(&id).card.state, State::Idle);
}

#[test]
fn a_helper_without_an_end_gives_back_what_it_has() {
    let task = json!({"role": "explore", "task": "Look around."});
    let mut replies = vec![Say::Calls(vec![("helper", task)])];
    for n in 0..26 {
        let path = format!("{n}.txt");
        replies.push(Say::Calls(vec![("read", json!({"path": path}))]));
    }
    replies.push(Say::Text("Then I do it myself."));
    let t = Try::new(131_072, replies);
    let id = with_helper(&t);
    t.until_state(&id, State::Idle);
    let view = t.view(&id);
    let (ok, text) = answers(&view.items)[0];
    assert!(!ok && text.contains("used up its steps"), "{text}");
    let seen = t.model.seen.lock().unwrap();
    // The first of the chat, all of the helper, the second of the chat.
    assert_eq!(seen.len(), 28);
    assert!(seen[25]["tools"].is_array() && seen[26]["tools"].is_null());
    assert!(seen[27]["tools"].is_array());
}

#[test]
fn a_helper_is_shown_at_work_from_its_start() {
    let task = json!({"role": "explore", "task": "Look around."});
    let replies = vec![
        Say::Calls(vec![("helper", task)]),
        Say::Text("Report."),
        Say::Text("Done."),
    ];
    let t = Try::new(32768, replies);
    let id = with_helper(&t);
    let first = t.until(|e| match e {
        Event::Chat(chat::Event::Card(c)) if c.id != id => Some(c.state),
        _ => None,
    });
    assert_eq!(first, State::Reading);
}

#[test]
fn a_call_written_as_text_is_no_report() {
    let call = |n: usize| -> &'static str {
        let call = json!({"name": "read", "arguments": {"path": format!("{n}.txt")}});
        format!("<tool_call>\n{call}\n</tool_call>").leak()
    };
    let task = json!({"role": "explore", "task": "Look around."});
    let first = "In a.rs it is good. <tool_call>{\"name\": \"read\", \"arguments\": {\"path\": \"b\"}}</tool_call>";
    let mut replies = vec![Say::Calls(vec![("helper", task)]), Say::Text(first)];
    // The server does not read the calls of this model, so they come as text, also the one after it lost its tools.
    replies.extend((0..25).map(|n| Say::Text(call(n))));
    replies.push(Say::Text("Then I do it myself."));
    let t = Try::new(131_072, replies);
    let id = with_helper(&t);
    t.until_state(&id, State::Idle);
    let view = t.view(&id);
    let (ok, text) = answers(&view.items)[0];
    assert!(!ok && text.contains("used up its steps"), "{ok} {text}");
    assert!(text.contains("In a.rs it is good."), "{text}");
}

#[test]
fn a_copy_from_the_middle_of_the_work_stands_the_same_after_a_restart() {
    let run = json!({"command": "echo a"});
    let t = Try::new(32768, vec![Say::Calls(vec![("run", run)]), Say::Text("ok")]);
    let id = t.start("x", M::All);
    t.until_state(&id, State::Idle);
    let reply = t.view(&id).items[1].line;
    let fork = started(t.chat(C::Fork {
        chat: id.clone(),
        line: reply,
    }));
    let listed = |desk: &Desk| match desk.order(Command::Chat(C::List)) {
        Ok(Answer::Chat(chat::Answer::List(cards))) => cards,
        other => panic!("{other:?}"),
    };
    let long = "A name of more than eighty letters "
        .repeat(3)
        .trim()
        .to_string();
    t.chat(C::Rename {
        chat: id,
        title: long,
    })
    .unwrap();
    let before = listed(&t.desk);
    assert_eq!(before, listed(&Desk::open(t.home.path().into(), |_| {})));
    // It can go on from there.
    assert_eq!(t.view(&fork).card.state, State::Stopped);
}

mod daily;
mod orders;
mod pictures;
mod seams;
mod suggestions;

#[test]
fn tokens_count_as_soon_as_the_server_names_any() {
    let reply = |prompt, written| novifex_model::Reply {
        prompt,
        written,
        ..Default::default()
    };
    let counted = |prompt, written| {
        crate::drive::usage(&reply(prompt, written), 5, &Limits::new(4096), None).is_some()
    };
    // Some name no prompt if they still knew all of it.
    assert!(counted(0, 9) && counted(9, 0));
    assert!(!counted(0, 0));
}

#[test]
fn a_chat_goes_on_after_its_copy_was_removed() {
    let write = || {
        let arguments = serde_json::json!({"path": "b.txt", "content": "b\n"});
        Say::Calls(vec![("write", arguments)])
    };
    let replies = vec![
        write(),
        Say::Text("Done."),
        Say::Text("Here."),
        Say::Text("There."),
    ];
    let t = Try::new(32768, replies);
    let git = |line: &str| {
        let ran = std::process::Command::new("git")
            .args(line.split(' '))
            .current_dir(t.work.path())
            .output();
        assert!(ran.unwrap().status.success(), "{line}");
    };
    git("init -q -b main");
    git("config user.name T");
    git("config user.email t@example.com");
    git("config commit.gpgsign false");
    t.work.write("a.txt", "a\n");
    git("add .");
    git("commit -q -m first");
    let start = Start {
        folder: t.work.path().to_string_lossy().into(),
        text: "Write b".into(),
        server: Some(t.model.address.clone()),
        mode: Some(M::All),
        worktree: true,
        ..Start::default()
    };
    let id = started(t.chat(C::Start(start)));
    t.until_state(&id, State::Idle);
    let card = t.view(&id).card;
    let copy = std::path::PathBuf::from(&card.folder);
    assert!(!card.gone && copy.join("b.txt").exists());
    let go_on = |copy| {
        t.chat(C::GoOn {
            chat: id.clone(),
            copy,
        })
    };
    assert!(go_on(true).is_err(), "its copy is still there");
    let remove = || {
        t.desk.0.quiet(&t.desk.0.room(&id).unwrap()).unwrap();
        let path = card.folder.clone();
        let remove = work::Command::RemoveWorktree { path, force: true };
        t.desk.order(Command::Work(remove)).unwrap();
    };
    remove();
    t.until(|e| {
        matches!(e, Event::Chat(chat::Event::Card(c)) if c.id == id && c.gone).then_some(())
    });

    let send = |chat: &str| {
        let send = C::Send {
            chat: chat.into(),
            text: "Go on".into(),
            when: When::Now,
            seen: None,
            pictures: Vec::new(),
        };
        t.chat(send).unwrap();
        t.until_state(chat, State::Idle);
        let seen = t.model.seen.lock().unwrap();
        seen.last().unwrap()["messages"][0]["content"].to_string()
    };
    assert_eq!(started(go_on(true)), id);
    assert!(!t.view(&id).card.gone && copy.join("a.txt").exists());
    assert!(send(&id).contains("worktrees"));

    remove();
    let other = started(go_on(false));
    let card = t.view(&other).card;
    assert_eq!((card.gone, card.copy_of), (false, None));
    // The model works where the chat is now, so it has to know that.
    assert!(!send(&other).contains("worktrees"));
}
