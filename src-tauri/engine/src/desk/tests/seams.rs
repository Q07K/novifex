//! What happens at the seams: right after a stop, a failed write, a second window or a second program.

use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

impl Try {
    pub fn rest(&self, id: &str) {
        let room = self.desk.inner().room(id).unwrap();
        let since = Instant::now();
        while room.busy() {
            assert!(since.elapsed() < Duration::from_secs(20), "it never ends");
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    fn asked(&self) -> usize {
        self.model.seen.lock().unwrap().len()
    }

    fn move_to(&self, id: &str, model: &str) {
        let order = C::SetModel {
            chat: id.into(),
            server: self.model.address.clone(),
            model: model.into(),
        };
        self.chat(order).unwrap();
    }

    fn send(&self, id: &str, text: &str) {
        let order = C::Send {
            chat: id.into(),
            text: text.into(),
            when: When::Now,
            seen: None,
            pictures: Vec::new(),
        };
        self.chat(order).unwrap();
        self.rest(id);
    }
}

fn last(view: &View) -> String {
    format!("{:?}", view.items.last().map(|i| &i.what))
}

#[test]
fn try_again_with_another_model_asks_it() {
    let t = Try::new(
        32768,
        vec![Say::Error(404, "no such model"), Say::Text("Done.")],
    );
    let id = t.start("Do it.", M::All);
    t.rest(&id);
    t.move_to(&id, "other");
    t.chat(C::Continue {
        chat: id.clone(),
        hide: false,
    })
    .unwrap();
    t.rest(&id);
    let view = t.view(&id);
    assert_eq!(
        (t.asked(), view.card.state),
        (2, State::Idle),
        "requests and state; the last item is {}",
        last(&view)
    );
}

#[test]
fn go_on_after_a_stop_and_another_model_asks_it() {
    let t = Try::new(32768, vec![Say::Hang, Say::Text("Done.")]);
    let id = t.start("Do it.", M::All);
    t.until_state(&id, State::Writing);
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.rest(&id);
    t.move_to(&id, "other");
    t.chat(C::Continue {
        chat: id.clone(),
        hide: false,
    })
    .unwrap();
    t.rest(&id);
    let view = t.view(&id);
    assert_eq!(
        (t.asked(), view.card.state),
        (2, State::Idle),
        "requests and state; the last item is {}",
        last(&view)
    );
}

#[test]
fn nothing_goes_to_a_server_that_was_removed() {
    let run = Say::Calls(vec![("run", json!({"command": "echo hi"}))]);
    let t = Try::new(32768, vec![Say::Text("Done."), run, Say::Text("Bad.")]);
    let servers = |list: serde_json::Value| {
        let values = json!({"servers": list});
        let (scope, folder) = (novifex_wire::settings::Scope::Person, None);
        let write = novifex_wire::settings::Command::Write {
            scope,
            folder,
            values,
        };
        t.desk.order(Command::Settings(write)).unwrap();
    };
    servers(json!([{"address": t.model.address}]));
    let id = t.start("Do it.", M::Ask);
    t.rest(&id);
    // One that works at this moment ends, so that the next step does not go there either.
    let other = t.start("Run it.", M::Ask);
    t.until_asked();
    servers(json!([]));
    t.rest(&other);
    let before = t.asked();
    let lines = t.view(&id).items.len();
    let chat = || id.clone();
    let text = || "And now this.".to_string();
    for command in [
        C::Send {
            chat: chat(),
            text: text(),
            pictures: Vec::new(),
            when: When::Now,
            seen: None,
        },
        C::Continue {
            chat: chat(),
            hide: false,
        },
        C::Side {
            chat: chat(),
            text: text(),
            pictures: Vec::new(),
        },
        C::Help {
            chat: chat(),
            role: "explore".into(),
            text: text(),
            pictures: Vec::new(),
            carry: false,
            server: None,
            model: None,
        },
        C::Resend {
            chat: chat(),
            line: 1,
            text: text(),
            pictures: Vec::new(),
            files: false,
        },
    ] {
        let why = t.chat(command.clone()).unwrap_err();
        assert!(
            why.contains("no longer in your settings"),
            "{command:?}: {why}"
        );
    }
    let view = t.view(&id);
    assert_eq!((t.asked(), view.items.len()), (before, lines));
    assert_eq!(t.desk.inner().list().len(), 2, "no chat was made for it");
    servers(json!([{"address": t.model.address}]));
    t.send(&id, "And now this.");
    assert_eq!(t.asked(), before + 1);
}

/// The server was removed with a version that did not write that down.
#[test]
fn nothing_goes_to_a_server_that_was_removed_long_ago() {
    let t = Try::new(32768, vec![Say::Text("Done.")]);
    let id = t.start("Do it.", M::Ask);
    t.rest(&id);
    let list = r#"{"servers": [{"address": "http://other.example/v1"}]}"#;
    t.home.write("settings.json", list);
    t.desk
        .order(Command::Hello {
            version: VERSION,
            app: "test".into(),
        })
        .unwrap();
    let why = t
        .chat(C::Continue {
            chat: id,
            hide: false,
        })
        .unwrap_err();
    assert!(why.contains("no longer in your settings"), "{why}");
    assert_eq!(t.asked(), 1);
}

/// Each of the two saw that there is no such note yet.
#[test]
fn two_chats_that_keep_the_same_note_do_not_replace_it_unseen() {
    let keep = |text: &str| Say::Calls(vec![("remember", json!({"name": "a", "text": text}))]);
    let t = Try::new(32768, vec![keep("One."), keep("Two."), Say::Text("Done.")]);
    t.home.write("settings.json", r#"{"memory": true}"#);
    let (first, second) = (t.start("Keep it.", M::Ask), t.start("Keep it.", M::Ask));
    let asks = [t.until_asked(), t.until_asked()];
    for ask in &asks {
        assert!(ask.title.starts_with("Remember"), "{ask:?}");
        t.chat(C::Decide {
            ask: ask.id.clone(),
            verdict: chat::Verdict::Once,
            note: String::new(),
        })
        .unwrap();
        t.rest(&ask.chat);
    }
    let folder = crate::exec::Folder::open(t.work.path()).unwrap();
    let notes = crate::memory::list(t.home.path(), folder.root());
    assert_eq!(notes[0].text.trim(), asks[0].detail);
    let refused =
        |id: &str| format!("{:?}", t.view(id).items).contains("[Not run: what this would");
    assert_ne!(refused(&first), refused(&second), "only the later one");
}

/// The same without another model works, so the new model is what breaks it.
#[test]
fn control_try_again_with_the_same_model_works() {
    let t = Try::new(
        32768,
        vec![Say::Error(404, "no such model"), Say::Text("Done.")],
    );
    let id = t.start("Do it.", M::All);
    t.rest(&id);
    t.chat(C::Continue {
        chat: id.clone(),
        hide: false,
    })
    .unwrap();
    t.rest(&id);
    assert_eq!((t.asked(), t.view(&id).card.state), (2, State::Idle));
}

#[test]
fn a_stop_is_not_written_down_as_a_refusal() {
    let run = json!({"command": "echo hi"});
    let t = Try::new(32768, vec![Say::Calls(vec![("run", run)])]);
    let id = t.start("Run it.", M::Ask);
    t.until_asked();
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.rest(&id);
    let view = t.view(&id);
    let found = answers(&view.items);
    assert!(
        !found[0].1.contains("did not allow"),
        "the record says: {}",
        found[0].1
    );
}

#[test]
fn a_message_is_held_back_if_another_program_went_on() {
    let t = Try::new(32768, vec![Say::Text("Shall I delete the old files?")]);
    let id = t.start("Look.", M::Ask);
    t.rest(&id);
    // The app shows the chat and the person begins to write "yes".
    let app = Desk::open(t.home.path().into(), |_| {});
    let Ok(Answer::Chat(chat::Answer::Chat(shown))) =
        app.order(Command::Chat(C::Open { chat: id.clone() }))
    else {
        panic!()
    };
    // Meanwhile the chat goes on in the terminal.
    t.send(&id, "No. What else is there?");
    let sent = app.order(Command::Chat(C::Send {
        chat: id.clone(),
        text: "yes".into(),
        when: When::Now,
        seen: Some(shown.lines),
        pictures: Vec::new(),
    }));
    assert!(
        sent.is_err(),
        "sent, although the app had seen {} lines and the record has more",
        shown.lines
    );
}

#[test]
fn a_chat_at_work_in_another_program_is_not_removed() {
    let t = Try::new(32768, vec![Say::Hang]);
    let id = t.start("Look.", M::Ask);
    t.until_state(&id, State::Writing);
    let app = Desk::open(t.home.path().into(), |_| {});
    let removed = app.order(Command::Chat(C::Remove { chat: id.clone() }));
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.rest(&id);
    assert!(
        removed.is_err(),
        "it was removed while the other one worked"
    );
}

#[test]
fn a_name_given_in_the_middle_is_still_there_after_a_restart() {
    let t = Try::new(32768, vec![Say::Text("Fine.")]);
    let id = t.start("Look.", M::Ask);
    t.rest(&id);
    let store = &t.desk.inner().store;
    let add = |text: String| {
        store.append(&id, &Line::said(text)).unwrap();
    };
    (0..20).for_each(|_| add("x".repeat(3000)));
    let title = "My name".to_string();
    store.append(&id, &Line::Titled { title }).unwrap();
    (0..20).for_each(|_| add("x".repeat(3000)));
    let again = Desk::open(t.home.path().into(), |_| {});
    let Ok(Answer::Chat(chat::Answer::List(cards))) = again.order(Command::Chat(C::List)) else {
        panic!()
    };
    assert_eq!(cards[0].title, "My name");
}

#[test]
fn a_chat_with_a_long_last_reply_is_listed_as_finished() {
    let long: &'static str = "All of it is done. ".repeat(2500).leak();
    let t = Try::new(131_072, vec![Say::Text(long)]);
    let id = t.start("Write a long report.", M::Ask);
    t.rest(&id);
    assert_eq!(t.view(&id).card.state, State::Idle);
    let again = Desk::open(t.home.path().into(), |_| {});
    let Ok(Answer::Chat(chat::Answer::List(cards))) = again.order(Command::Chat(C::List)) else {
        panic!()
    };
    assert_eq!(cards[0].state, State::Idle);
}

/// Makes the file of a chat refuse every write, as a full disk or a program that holds it would.
fn refuse(t: &Try, id: &str) {
    let path = t.home.path().join(format!("chats/{id}.jsonl"));
    let mut rights = std::fs::metadata(&path).unwrap().permissions();
    rights.set_readonly(true);
    std::fs::set_permissions(&path, rights).unwrap();
}

fn at_a_question() -> (Try, String) {
    let run = json!({"command": "echo hi"});
    let t = Try::new(32768, vec![Say::Calls(vec![("run", run)])]);
    let id = t.start("Run it.", M::Ask);
    let ask = t.until_asked().id;
    refuse(&t, &id);
    let (verdict, note) = (chat::Verdict::Once, String::new());
    t.chat(C::Decide { ask, verdict, note }).unwrap();
    (t, id)
}

#[test]
fn the_person_hears_why_a_chat_could_not_be_saved() {
    let (t, id) = at_a_question();
    t.rest(&id);
    // Everything that came after the question.
    let short = |e: Event| match e {
        Event::Chat(chat::Event::Card(card)) => format!("card {:?}", card.state),
        other => format!("{other:?}"),
    };
    let rest: Vec<String> = t.events.try_iter().map(short).collect();
    assert!(
        rest.iter().any(|e| e.contains("could not be saved")),
        "all events after the question: {rest:?}"
    );
}

#[test]
fn a_chat_that_could_not_be_saved_can_still_be_opened() {
    let (t, id) = at_a_question();
    t.until_state(&id, State::Failed);
    let opened = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.view(&id)));
    let listed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.chat(C::List).is_ok()));
    assert!(
        opened.is_ok() && listed.is_ok(),
        "opening the chat panicked: {}; then the list of all chats panicked: {}",
        opened.is_err(),
        listed.is_err()
    );
}

#[test]
fn a_helper_ends_after_its_steps() {
    let mut replies = vec![Say::Text("Hi.")];
    for n in 0..70 {
        let path = format!("{n}.txt");
        replies.push(Say::Calls(vec![("read", json!({"path": path}))]));
    }
    replies.push(Say::Text("Report."));
    let t = Try::new(131_072, replies);
    let id = t.start("Hello.", M::Ask);
    t.rest(&id);
    let helper = started(t.chat(C::Help {
        chat: id,
        role: "explore".into(),
        text: "Look around.".into(),
        carry: false,
        server: None,
        model: None,
        pictures: Vec::new(),
    }));
    t.rest(&helper);
    assert!(t.asked() < 40, "{} requests", t.asked() - 1);
}

#[test]
fn stopping_a_helper_leaves_the_chat_at_work() {
    let task = json!({"role": "explore", "task": "Look around."});
    let t = Try::new(
        32768,
        vec![
            Say::Calls(vec![("helper", task)]),
            Say::Hang,
            Say::Text("Then I do it myself."),
        ],
    );
    let id = started(t.chat(C::Start(Start {
        folder: t.work.path().to_string_lossy().into(),
        text: "Do it.".into(),
        server: Some(t.model.address.clone()),
        mode: Some(M::All),
        with: vec!["helper".into()],
        ..Start::default()
    })));
    let helper = t.until(|e| match e {
        Event::Chat(chat::Event::Card(c)) if c.id != id && c.state == State::Writing => {
            Some(c.id.clone())
        }
        _ => None,
    });
    t.chat(C::Stop { chat: helper }).unwrap();
    t.rest(&id);
    assert_eq!(t.view(&id).card.state, State::Idle);
}

/// What a window shows of a reply that is being written: the view, and then the pieces that come after it.
#[test]
fn a_view_in_the_middle_of_a_reply_does_not_double_words() {
    let t = Try::new(32768, vec![Say::Text("Hi.")]);
    let id = t.start("Hello.", M::Ask);
    t.rest(&id);
    t.events.try_iter().count();
    let room = t.desk.inner().room(&id).unwrap();
    use novifex_model::Delta;
    room.delta(Delta::Text("One "));
    room.delta(Delta::Text("two "));
    room.delta(Delta::Text("three "));
    // Another window opens the chat now, or the person changes what the chat may do.
    let mut shown = t.view(&id).draft.text;
    t.events.try_iter().count();
    std::thread::sleep(Duration::from_millis(60));
    room.delta(Delta::Text("four."));
    for event in t.events.try_iter() {
        if let Event::Chat(chat::Event::Draft { text, .. }) = event {
            shown.push_str(&text);
        }
    }
    assert_eq!(shown, t.view(&id).draft.text);
}

/// The thread that sends a view may have to wait between reading the chat and sending what it read. Here it waits longer
/// than usual, so that the order is always the same. The rest does what src/store.js does.
#[test]
fn a_view_that_is_sent_late_does_not_hide_a_line() {
    let (send, events) = channel();
    let reading = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&reading);
    let (work, home) = (Temp::new(), Temp::new());
    let desk = Desk::open(home.path().into(), move |event| {
        if matches!(event, Event::Chat(chat::Event::View(_))) {
            seen.store(true, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(200));
        }
        drop(send.send(event));
    });
    let about = About {
        folder: work.path().to_string_lossy().into(),
        ..About::default()
    };
    let chat = Chat::new(Instruction::new("Hello.").unwrap(), about);
    let room = desk
        .inner()
        .create("a1".into(), chat, Mode::Ask, Vec::new())
        .unwrap();
    std::thread::scope(|threads| {
        threads.spawn(|| room.set_mode(Mode::Look));
        while !reading.load(Ordering::SeqCst) {
            std::thread::yield_now();
        }
        room.add(Line::said("one")).unwrap();
    });
    room.add(Line::said("two")).unwrap();
    let mut shown: Vec<usize> = Vec::new();
    let mut lines = 0;
    for event in events.try_iter() {
        match event {
            Event::Chat(chat::Event::View(view)) => {
                shown = view.items.iter().map(|i| i.line).collect();
                lines = view.lines;
            }
            Event::Chat(chat::Event::Item { item, .. }) if item.line >= lines => {
                lines = item.line + 1;
                shown.push(item.line);
            }
            _ => {}
        }
    }
    let real: Vec<usize> = room.view().items.iter().map(|i| i.line).collect();
    assert_eq!(shown, real, "lines on the screen and in the record");
}

#[test]
fn taking_back_a_message_takes_the_one_that_was_shown() {
    let t = Try::new(32768, vec![Say::Hang]);
    let id = t.start("Hello.", M::Ask);
    t.until_state(&id, State::Writing);
    let room = t.desk.inner().room(&id).unwrap();
    room.enqueue("now".into(), Vec::new(), When::Now).unwrap();
    room.enqueue("later".into(), Vec::new(), When::After)
        .unwrap();
    let shown = room.view().queue;
    // The work takes the first one just before the person presses "Take back" on it.
    assert_eq!(room.take_now()[0].text, "now");
    let taken = room.unqueue(0);
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.rest(&id);
    assert_ne!(
        taken.as_deref(),
        Ok("later"),
        "the person pressed it on \"{}\"",
        shown[0].text
    );
}

/// A small window, long replies: the engine asks for notes. Every request costs tokens, also this one.
#[test]
fn every_request_is_counted() {
    let long: &'static str = "Some words about it. ".repeat(120).leak();
    let t = Try::new(4096, vec![Say::Text(long)]);
    let id = t.start("Hello.", M::Ask);
    t.rest(&id);
    (0..9).for_each(|n| t.send(&id, &format!("More {n}")));
    let chat = t.desk.inner().room(&id).unwrap().chat();
    let summed = chat
        .lines()
        .iter()
        .filter(|l| matches!(l, Line::Summed { .. }));
    let summed = summed.count();
    assert!(summed > 0, "this test needs notes: {}", last(&t.view(&id)));
    let counted: u32 = chat
        .lines()
        .iter()
        .filter_map(|l| match l {
            Line::Replied { usage, .. } => usage.map(|u| u.prompt),
            Line::Spent { usage } => Some(usage.prompt),
            _ => None,
        })
        .sum();
    assert_eq!(
        counted,
        1000 * t.asked() as u32,
        "tokens in the record and tokens the server counted, with {summed} notes"
    );
}

#[test]
fn an_edit_changes_only_what_it_names() {
    let temp = Temp::new();
    temp.write("a.txt", "one\r\ntwo\nthree\nfour\n");
    let edit = json!({"path": "a.txt", "old": "two", "new": "2"});
    crate::tools::testing::go(&temp, &crate::tools::change::Edit, &edit).unwrap();
    assert_eq!(temp.read("a.txt"), "one\r\n2\nthree\nfour\n");
}

#[test]
fn a_file_in_another_encoding_is_not_called_new() {
    let temp = Temp::new();
    // Korean in code page 949, as older programs on Windows write it.
    std::fs::write(temp.path().join("a.txt"), b"\xb0\xa1\xb3\xaa\r\n").unwrap();
    let write = json!({"path": "a.txt", "content": "new"});
    let said = crate::tools::testing::go(&temp, &crate::tools::change::Write, &write).unwrap();
    assert!(!said.starts_with("Created"), "it said: {said}");
}

/// Another model does not break a chat for good: a new message reaches it. Only "Continue" does not.
#[test]
fn control_a_message_after_another_model_works() {
    let t = Try::new(
        32768,
        vec![Say::Error(404, "no such model"), Say::Text("Done.")],
    );
    let id = t.start("Do it.", M::All);
    t.rest(&id);
    t.move_to(&id, "other");
    t.send(&id, "Go on.");
    assert_eq!((t.asked(), t.view(&id).card.state), (2, State::Idle));
}

/// `.siloroot/shared/design/engine-layers.md`: a message that waits must not be lost with the engine.
#[test]
fn a_message_that_waits_is_still_there_after_a_restart() {
    let t = Try::new(32768, vec![Say::Hang]);
    let id = t.start("Do it.", M::All);
    t.until_state(&id, State::Writing);
    let order = C::Send {
        chat: id.clone(),
        text: "Then write the tests.".into(),
        when: When::After,
        seen: None,
        pictures: Vec::new(),
    };
    t.chat(order).unwrap();
    t.desk.close();
    t.rest(&id);
    let again = Desk::open(t.home.path().into(), |_| {});
    let Ok(Answer::Chat(chat::Answer::Chat(view))) =
        again.order(Command::Chat(C::Open { chat: id }))
    else {
        panic!()
    };
    let all = format!("{:?} {:?}", view.items, view.queue);
    assert!(
        all.contains("Then write the tests."),
        "{} lines, {} waiting messages",
        view.items.len(),
        view.queue.len()
    );
}

#[test]
fn a_chat_that_went_on_elsewhere_is_shown_as_it_is() {
    let t = Try::new(32768, vec![Say::Text("Fine.")]);
    let id = t.start("Look.", M::Ask);
    t.rest(&id);
    let app = Desk::open(t.home.path().into(), |_| {});
    let look = || match app.order(Command::Chat(C::Open { chat: id.clone() })) {
        Ok(Answer::Chat(chat::Answer::Chat(view))) => view.lines,
        other => panic!("{other:?}"),
    };
    look();
    t.send(&id, "More.");
    assert_eq!(
        look(),
        t.view(&id).lines,
        "lines in the app and in the file"
    );
}

/// `novifex run` prints these pieces and nothing else (cli/src/run.rs), so what is missing here is missing in the terminal.
#[test]
fn every_word_of_a_reply_is_told_while_it_is_written() {
    let t = Try::new(32768, vec![Say::Text("Hi.")]);
    let id = t.start("Hello.", M::Ask);
    t.rest(&id);
    t.events.try_iter().count();
    let room = t.desk.inner().room(&id).unwrap();
    use novifex_model::Delta;
    for word in ["All ", "tests ", "pass ", "now."] {
        room.delta(Delta::Text(word));
    }
    // This is how a finished reply ends, see `take` in drive.rs.
    room.forget_draft();
    let told = t.events.try_iter().filter_map(|e| match e {
        Event::Chat(chat::Event::Draft { text, .. }) => Some(text),
        _ => None,
    });
    assert_eq!(told.collect::<String>(), "All tests pass now.");
}

/// The person stops the work because it asks too often, allows more, and lets it go on.
#[test]
fn go_on_after_a_stop_and_another_mode_works() {
    let t = Try::new(32768, vec![Say::Hang, Say::Text("Done.")]);
    let id = t.start("Do it.", M::Ask);
    t.until_state(&id, State::Writing);
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.rest(&id);
    let (chat, mode) = (id.clone(), M::All);
    t.chat(C::SetMode { chat, mode }).unwrap();
    t.chat(C::Continue {
        chat: id.clone(),
        hide: false,
    })
    .unwrap();
    t.rest(&id);
    assert_eq!((t.asked(), t.view(&id).card.state), (2, State::Idle));
}

#[test]
fn go_on_after_a_stop_and_a_new_name_works() {
    let t = Try::new(32768, vec![Say::Hang, Say::Text("Done.")]);
    let id = t.start("Do it.", M::Ask);
    t.until_state(&id, State::Writing);
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.rest(&id);
    let (chat, title) = (id.clone(), "My name".into());
    t.chat(C::Rename { chat, title }).unwrap();
    t.chat(C::Continue {
        chat: id.clone(),
        hide: false,
    })
    .unwrap();
    t.rest(&id);
    assert_eq!((t.asked(), t.view(&id).card.state), (2, State::Idle));
}
