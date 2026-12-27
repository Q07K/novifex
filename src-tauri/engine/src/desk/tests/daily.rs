//! What somebody met who used the app for everyday work: a server that breaks off or says nothing, a chat that goes on in
//! another program, a copy, and a review.

use super::*;

/// The lines of the record without their contents.
fn kinds(t: &Try, id: &str) -> Vec<String> {
    let chat = t.desk.inner().room(id).unwrap().chat();
    let kind = |line: &Line| {
        format!("{line:?}")
            .split([' ', '('])
            .next()
            .unwrap()
            .to_string()
    };
    chat.lines().iter().map(kind).collect()
}

fn troubles(t: &Try) -> Vec<String> {
    let trouble = |e| match e {
        Event::Chat(chat::Event::Trouble { why, .. }) => Some(why),
        _ => None,
    };
    t.events.try_iter().filter_map(trouble).collect()
}

/// Also what the person has read of a reply before the server was gone for good. This waits for every new try.
#[test]
fn words_that_arrived_stay_when_the_server_breaks_off_for_good() {
    let t = Try::new(
        32768,
        vec![Say::Broken("Half a word"), Say::Error(500, "out of memory")],
    );
    let id = t.start("Do it.", M::Ask);
    let mut reasons = Vec::new();
    loop {
        match t.events.recv_timeout(Duration::from_secs(60)).unwrap() {
            Event::Chat(chat::Event::Trouble { why, .. }) => {
                // The words are still on the screen.
                assert!(why.is_empty() || t.view(&id).draft.text == "Half a word");
                reasons.push(why);
            }
            Event::Chat(chat::Event::Card(c)) if c.state == State::Failed => break,
            _ => {}
        }
    }
    assert!(reasons[0].contains("broke"), "{reasons:?}");
    assert!(
        reasons[1].contains("500") && reasons[1].contains("out of memory"),
        "{reasons:?}"
    );
    assert_eq!(reasons.last().unwrap(), "");
    let view = t.view(&id);
    assert_eq!((view.draft.text.as_str(), view.trouble.as_str()), ("", ""));
    assert!(view.items.iter().any(
        |i| matches!(&i.what, What::Cut { text, why } if text == "Half a word" && why == "server")
    ));
    assert_eq!(kinds(&t, &id)[3..], ["Cut", "Failed"]);
}

#[test]
fn a_new_try_replaces_the_words_of_the_broken_one() {
    let t = Try::new(32768, vec![Say::Broken("Half"), Say::Text("Whole.")]);
    let id = t.start("Do it.", M::Ask);
    t.rest(&id);
    let view = t.view(&id);
    assert!(
        !view
            .items
            .iter()
            .any(|i| matches!(i.what, What::Cut { .. }))
    );
    let is_whole = |i: &Item| matches!(&i.what, What::Replied { text, .. } if text == "Whole.");
    assert!(view.items.last().is_some_and(is_whole), "{:?}", view.items);
    assert_eq!(view.trouble, "");
}

#[test]
fn a_server_that_says_nothing_more_is_noticed_and_not_broken_off() {
    let t = Try::new(32768, vec![Say::Hang]);
    let id = t.start("Do it.", M::Ask);
    let why = t.until(|e| match e {
        Event::Chat(chat::Event::Trouble { why, .. }) => Some(why.clone()),
        _ => None,
    });
    assert!(
        why.starts_with("Nothing new has come from the model server for "),
        "{why}"
    );
    // A window that opens the chat now shows it too.
    let view = t.view(&id);
    assert_eq!(
        (view.card.state, view.trouble.is_empty()),
        (State::Writing, false)
    );
    // More words end it.
    let room = t.desk.inner().room(&id).unwrap();
    room.delta(novifex_model::Delta::Arguments("{"));
    assert_eq!(troubles(&t).last().unwrap(), "");
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.rest(&id);
    assert_eq!(t.view(&id).trouble, "");
}

/// The other program is a second desk with the same home. The first one gets no hint but the order to look.
#[test]
fn a_chat_that_goes_on_elsewhere_can_be_followed_to_its_end() {
    let t = Try::new(32768, vec![Say::Text("Fine."), Say::Hang]);
    let id = t.start("Look.", M::Ask);
    t.rest(&id);
    let (send, events) = channel();
    let app = Desk::open(t.home.path().into(), move |e| drop(send.send(e)));
    let follow = || {
        let chats = vec![id.clone()];
        app.order(Command::Chat(C::Follow { chats })).unwrap();
        events.try_iter().collect::<Vec<Event>>()
    };
    app.order(Command::Chat(C::Open { chat: id.clone() }))
        .unwrap();
    follow();
    assert_eq!(follow().len(), 0, "nothing has happened");
    let send = C::Send {
        chat: id.clone(),
        text: "More.".into(),
        pictures: Vec::new(),
        when: When::Now,
        seen: None,
    };
    t.chat(send).unwrap();
    t.until_state(&id, State::Writing);
    let news = follow();
    let state = |news: &[Event]| {
        news.iter().rev().find_map(|e| match e {
            Event::Chat(chat::Event::Card(c)) => Some(c.state),
            _ => None,
        })
    };
    let items = |news: &[Event]| {
        let is_item = |e: &&Event| matches!(e, Event::Chat(chat::Event::Item { .. }));
        news.iter().filter(is_item).count()
    };
    assert_eq!((state(&news), items(&news)), (Some(State::Elsewhere), 1));
    // A long chat is not sent as a whole each time.
    let is_view = |e: &Event| matches!(e, Event::Chat(chat::Event::View(_)));
    assert!(!news.iter().any(is_view), "{news:?}");
    assert_eq!(follow().len(), 0, "it still writes");
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.rest(&id);
    let news = follow();
    assert_eq!((state(&news), items(&news)), (Some(State::Stopped), 1));
    assert_eq!(follow().len(), 0);
}

#[test]
fn a_chat_that_another_program_starts_is_told_once() {
    let t = Try::new(
        32768,
        vec![Say::Text("Fine."), Say::Hang, Say::Text("Done.")],
    );
    let old = t.start("Look.", M::Ask);
    t.rest(&old);
    let (send, events) = channel();
    let app = Desk::open(t.home.path().into(), move |e| drop(send.send(e)));
    let follow = |chats: &[&String]| {
        let chats = chats.iter().map(|chat| chat.to_string()).collect();
        app.order(Command::Chat(C::Follow { chats })).unwrap();
        let card = |e| match e {
            Event::Chat(chat::Event::Card(c)) => Some((c.id, c.state)),
            _ => None,
        };
        events.try_iter().filter_map(card).collect::<Vec<_>>()
    };
    assert_eq!(follow(&[]), [], "nobody has asked for the chats yet");
    app.order(Command::Chat(C::List)).unwrap();
    assert_eq!(follow(&[]), [], "the list had it");
    let new = t.start("Look again.", M::Ask);
    t.until_state(&new, State::Writing);
    assert_eq!(follow(&[]), [(new.clone(), State::Elsewhere)]);
    assert_eq!(follow(&[]), []);
    t.chat(C::Stop { chat: new.clone() }).unwrap();
    t.rest(&new);
    assert_eq!(follow(&[&new]), [(new, State::Stopped)]);
    // One window asks for the list again. The others hear of a new chat all the same.
    let third = t.start("And again.", M::Ask);
    t.rest(&third);
    app.order(Command::Chat(C::List)).unwrap();
    assert_eq!(follow(&[]), [(third.clone(), State::Idle)]);
    // Something else may hold a new file for a moment.
    let file = |id: &str| t.home.path().join("chats").join(format!("{id}.jsonl"));
    std::fs::write(file("late"), "{").unwrap();
    assert_eq!(follow(&[]), []);
    std::fs::copy(file(&third), file("late")).unwrap();
    assert_eq!(follow(&[]), [("late".to_string(), State::Idle)]);
    assert_eq!(follow(&[]), []);
}

#[test]
fn a_chat_at_work_elsewhere_is_listed_as_such_before_anybody_opens_it() {
    let t = Try::new(32768, vec![Say::Hang]);
    let id = t.start("Look.", M::Ask);
    t.until_state(&id, State::Writing);
    let app = Desk::open(t.home.path().into(), |_| {});
    let state = || match app.order(Command::Chat(C::List)) {
        Ok(Answer::Chat(chat::Answer::List(cards))) => cards[0].state,
        other => panic!("{other:?}"),
    };
    assert_eq!(state(), State::Elsewhere);
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.rest(&id);
    assert_eq!(state(), State::Stopped);
}

#[test]
fn a_copy_keeps_the_times_of_its_messages() {
    let t = Try::new(32768, vec![Say::Text("Fine.")]);
    let id = t.start("Look.", M::Ask);
    t.rest(&id);
    std::thread::sleep(Duration::from_millis(30));
    let line = t.view(&id).lines - 1;
    let copy = started(t.chat(C::Fork {
        chat: id.clone(),
        line,
    }));
    let times = |id: &str| -> Vec<u64> { t.view(id).items.iter().map(|i| i.at).collect() };
    assert_eq!(times(&copy), times(&id));
    // It is the newest chat all the same, also after a restart.
    let again = Desk::open(t.home.path().into(), |_| {});
    let Ok(Answer::Chat(chat::Answer::List(cards))) = again.order(Command::Chat(C::List)) else {
        panic!()
    };
    assert_eq!(cards[0].id, copy);
    assert!(
        cards[0].changed >= times(&id).last().unwrap() + 30,
        "{cards:?}"
    );
}

#[test]
fn how_full_the_context_is_is_known_after_a_restart() {
    let t = Try::new(32768, vec![Say::Text("Fine.")]);
    let id = t.start("Look.", M::Ask);
    t.rest(&id);
    let meter = t.view(&id).meter;
    assert_eq!((meter.used, meter.window), (1010, 32768));
    let again = Desk::open(t.home.path().into(), |_| {});
    let Ok(Answer::Chat(chat::Answer::Chat(view))) =
        again.order(Command::Chat(C::Open { chat: id }))
    else {
        panic!()
    };
    assert_eq!(view.meter, meter);
}

/// From the message, from the button of the changes, and when the model asks for it.
#[test]
fn whoever_reviews_gets_the_changes() {
    let write = json!({"path": "a.txt", "content": "one\ntwo\n"});
    let ask = json!({"role": "review", "task": "Is it right?"});
    let t = Try::new(
        32768,
        vec![
            Say::Calls(vec![("write", write)]),
            Say::Calls(vec![("helper", ask)]),
            Say::Text("Report."),
        ],
    );
    let id = started(t.chat(C::Start(Start {
        folder: t.work.path().to_string_lossy().into(),
        text: "Write a file.".into(),
        server: Some(t.model.address.clone()),
        mode: Some(M::All),
        with: vec!["helper".into()],
        ..Start::default()
    })));
    t.rest(&id);
    let help = |role: &str, carry| {
        let help = C::Help {
            chat: id.clone(),
            role: role.into(),
            text: "Look at it.".into(),
            pictures: Vec::new(),
            carry,
            server: None,
            model: None,
        };
        t.rest(&started(t.chat(help)));
    };
    help("review", false);
    help("review", true);
    help("explore", false);
    let seen = t.model.seen.lock().unwrap();
    // The third one is the helper that the model asked for, and then the chat itself goes on.
    let has: Vec<bool> = [2, 4, 5, 6]
        .iter()
        .map(|n| {
            let messages = seen[*n]["messages"].as_array().unwrap();
            let has = |m: &serde_json::Value| {
                let text = m["content"].as_str().unwrap_or_default();
                text.contains("a.txt (added, +2 -0)\n@@ -1 +1 @@\n+one\n+two")
            };
            messages.iter().any(has)
        })
        .collect();
    assert_eq!(has, [true, true, true, false]);
}

/// How much the first server of the person can take in says nothing about another program.
#[test]
fn a_reviewer_of_another_program_does_not_depend_on_a_model_server() {
    let write = json!({"path": "a.txt", "content": "some words\n".repeat(4000)});
    let t = Try::new(
        4096,
        vec![Say::Calls(vec![("write", write)]), Say::Text("Fine.")],
    );
    let servers = json!({"servers": [{"address": t.model.address}]});
    t.home.write("settings.json", &servers.to_string());
    let id = t.start("Write a file.", M::All);
    t.rest(&id);
    let size = |guest: Option<String>| {
        let about = About {
            guest,
            ..About::default()
        };
        let text = t.desk.inner().changes_of(&id, &about, &Stop::default());
        context::weigh(&text)
    };
    assert!(size(None) < 1000, "{}", size(None));
    assert!(size(Some("claude".into())) > 6000);
}

#[test]
fn words_that_arrived_stay_when_the_person_stops_between_two_tries() {
    let t = Try::new(32768, vec![Say::Broken("Half a word"), Say::Hang]);
    let id = t.start("Do it.", M::Ask);
    t.until_state(&id, State::Retrying);
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.rest(&id);
    let view = t.view(&id);
    assert!(matches!(
        &view.items.last().unwrap().what,
        What::Cut { text, why } if text == "Half a word" && why == "person"
    ));
    assert_eq!((view.draft, view.trouble.as_str()), Default::default());
}

#[test]
fn another_task_for_a_helper_leaves_it_a_helper() {
    let write = json!({"path": "a.txt", "content": "one\ntwo\n"});
    let t = Try::new(
        32768,
        vec![Say::Calls(vec![("write", write)]), Say::Text("Fine.")],
    );
    let id = t.start("Write a file.", M::All);
    t.rest(&id);
    let helper = started(t.chat(C::Help {
        chat: id,
        role: "review".into(),
        text: "Look at it.".into(),
        pictures: Vec::new(),
        carry: false,
        server: None,
        model: None,
    }));
    t.rest(&helper);
    let again = started(t.chat(C::Resend {
        chat: helper,
        line: 1,
        text: "Look at the names.".into(),
        pictures: Vec::new(),
        files: false,
    }));
    t.rest(&again);
    assert_eq!(t.view(&again).card.title, "/review Look at the names.");
    let seen = t.model.seen.lock().unwrap();
    let text = seen.last().unwrap()["messages"][1]["content"].to_string();
    for part in [
        "You are a helper.",
        "Your task:\\nLook at the names.\\n\\nEnd with",
        "+two",
    ] {
        assert!(text.contains(part), "{text}");
    }
    assert!(!text.contains("Look at it."), "{text}");
}

/// The home as another program finds it after this one has died in the middle of its work. Nobody holds the locks there.
fn after_a_crash(t: &Try) -> (Temp, Desk) {
    let home = Temp::new();
    std::fs::create_dir(home.path().join("chats")).unwrap();
    let file = |from: &str, to: &str| {
        std::fs::copy(t.home.path().join(from), home.path().join(to)).unwrap();
    };
    file("settings.json", "settings.json");
    for entry in std::fs::read_dir(t.home.path().join("chats")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if name.ends_with(".jsonl") || name.ends_with(".half") {
            file(&format!("chats/{name}"), &format!("chats/{name}"));
        }
    }
    let desk = Desk::open(home.path().into(), |_| {});
    (home, desk)
}

fn half_of(home: &Temp, id: &str) -> PathBuf {
    home.path().join(format!("chats/{id}.half"))
}

fn wait_for(what: impl Fn() -> bool) {
    let since = Instant::now();
    while !what() {
        assert!(since.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Goes on in the same way as after a server that broke off, see `words_that_arrived_stay_when_the_server_breaks_off_for_good`.
#[test]
fn words_that_arrived_stay_when_the_app_dies() {
    let t = Try::new(32768, vec![Say::Hang, Say::Text("Done.")]);
    let servers = json!({"servers": [{"address": t.model.address}]});
    t.home.write("settings.json", &servers.to_string());
    let id = t.start("Do it.", M::Ask);
    wait_for(|| half_of(&t.home, &id).exists());

    let (home, desk) = after_a_crash(&t);
    let view = |desk: &Desk| match desk.order(Command::Chat(C::Open { chat: id.clone() })) {
        Ok(Answer::Chat(chat::Answer::Chat(view))) => *view,
        other => panic!("{other:?}"),
    };
    let seen = view(&desk);
    assert!(
        matches!(&seen.items.last().unwrap().what, What::Cut { text, why } if text == "word" && why == "server")
    );
    assert_eq!(seen.card.state, State::Stopped);
    // It is taken over once, whoever opens the chat next.
    assert!(!half_of(&home, &id).exists());
    let again = Desk::open(home.path().into(), |_| {});
    assert_eq!(view(&again).items, seen.items);

    let go_on = C::Continue {
        chat: id.clone(),
        hide: false,
    };
    desk.order(Command::Chat(go_on)).unwrap();
    wait_for(|| view(&desk).card.state == State::Idle);
    let asked = t.model.seen.lock().unwrap();
    let roles: Vec<(&str, &str)> = asked[1]["messages"].as_array().unwrap()[1..]
        .iter()
        .map(|m| (m["role"].as_str().unwrap(), m["content"].as_str().unwrap()))
        .collect();
    let mut cut = Chat::new(
        Instruction::new("Do it.").unwrap(),
        desk.inner().room(&id).unwrap().chat().about(),
    );
    for line in [
        Line::Cut {
            text: "word".into(),
            why: novifex_rules::record::Why::Server,
        },
        Line::Failed {
            reason: "The connection broke.".into(),
        },
        Line::Continued,
    ] {
        cut.push(line).unwrap();
    }
    let same: Vec<(&str, String)> = context::request(&cut)
        .messages
        .into_iter()
        .map(|m| match m {
            context::Message::User(text) => ("user", text),
            context::Message::Model { text, .. } => ("assistant", text),
            other => panic!("{other:?}"),
        })
        .collect();
    let same: Vec<(&str, &str)> = same.iter().map(|(r, t)| (*r, t.as_str())).collect();
    assert_eq!(roles, same);
    drop(asked);

    // The first program is still alive here, and nobody took anything from it.
    assert_eq!(t.view(&id).draft.text, "word");
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.rest(&id);
    assert!(!half_of(&t.home, &id).exists());
}

#[test]
fn a_half_reply_is_left_alone_while_it_is_written_and_when_the_chat_went_on() {
    let t = Try::new(32768, vec![Say::Hang]);
    let servers = json!({"servers": [{"address": t.model.address}]});
    t.home.write("settings.json", &servers.to_string());
    let id = t.start("Do it.", M::Ask);
    wait_for(|| half_of(&t.home, &id).exists());
    // Another program looks at the chat meanwhile.
    let other = Desk::open(t.home.path().into(), |_| {});
    let lines = |desk: &Desk| match desk.order(Command::Chat(C::Open { chat: id.clone() })) {
        Ok(Answer::Chat(chat::Answer::Chat(view))) => view.lines,
        other => panic!("{other:?}"),
    };
    let before = lines(&other);
    assert!(half_of(&t.home, &id).exists());
    // What was written down after it was kept is newer.
    let (home, desk) = after_a_crash(&t);
    let title = "Newer".into();
    Store::new(home.path())
        .append(&id, &Line::Titled { title })
        .unwrap();
    assert_eq!(lines(&desk), before + 1);
    assert!(!half_of(&home, &id).exists());
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.rest(&id);
}

/// If they stood in the chat, the model would go on writing notes.
#[test]
fn notes_for_the_model_are_not_kept_as_a_half_reply() {
    let long = Say::Error(
        400,
        "This model's maximum context length is 32768 tokens. However, your messages resulted in 40000 tokens.",
    );
    let fine = || Say::Text("Fine.");
    let t = Try::new(32768, vec![fine(), fine(), fine(), fine(), long, Say::Hang]);
    let id = t.start("Look.", M::Ask);
    t.rest(&id);
    for n in 0..4 {
        let send = C::Send {
            chat: id.clone(),
            text: format!("{n} {}", "many words ".repeat(1000)),
            pictures: Vec::new(),
            when: When::Now,
            seen: None,
        };
        t.chat(send).unwrap();
        if n < 3 {
            t.rest(&id);
        }
    }
    wait_for(|| t.model.seen.lock().unwrap().len() == 6);
    t.until_state(&id, State::Writing);
    let chat = t.desk.inner().room(&id).unwrap().chat();
    let next = context::next(&chat, &Limits::new(32768), true);
    assert!(matches!(next, context::Next::Sum { .. }), "{next:?}");
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!(t.view(&id).draft.text, "word");
    assert!(!half_of(&t.home, &id).exists());
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.rest(&id);
}

#[test]
fn a_file_that_the_model_writes_is_named_and_counted() {
    use novifex_model::Delta;
    let t = Try::new(32768, vec![Say::Text("Hi.")]);
    let id = t.start("Hello.", M::Ask);
    t.rest(&id);
    t.events.try_iter().count();
    let room = t.desk.inner().room(&id).unwrap();
    let coming = || -> Vec<(String, usize)> {
        let coming = |e| match e {
            Event::Chat(chat::Event::Coming { path, lines, .. }) => Some((path, lines)),
            _ => None,
        };
        t.events.try_iter().filter_map(coming).collect()
    };
    room.delta(Delta::Tool("write"));
    room.delta(Delta::Arguments("{\"path\":\"src/a"));
    assert_eq!(coming(), []);
    room.delta(Delta::Arguments(".js\",\"content\":\""));
    assert_eq!(coming(), [("src/a.js".into(), 0)]);
    // Five thousand lines at once are a few words for the screen.
    for _ in 0..5000 {
        room.delta(Delta::Arguments("let a\\n"));
    }
    std::thread::sleep(Duration::from_millis(250));
    room.delta(Delta::Arguments("let b\\n"));
    let told = coming();
    assert_eq!(told.last().unwrap(), &("src/a.js".into(), 5001));
    assert!(told.len() < 100, "{}", told.len());
    // The next call begins anew, and the first one keeps what is known of it.
    room.delta(Delta::Tool("read"));
    room.delta(Delta::Arguments("{\"path\":\"b\"}"));
    let tools = t.view(&id).draft.tools;
    let known: Vec<_> = tools.iter().map(|c| (c.path.as_str(), c.lines)).collect();
    assert_eq!(known, [("src/a.js", 5001), ("b", 0)]);
}
