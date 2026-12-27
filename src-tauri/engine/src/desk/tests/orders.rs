//! Orders that meet: slow ones, broken ones, and messages that wait.

use super::*;
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};

impl Try {
    fn wait(&self, chat: &str, text: &str, when: When) {
        let (chat, text) = (chat.into(), text.into());
        let seen = None;
        self.chat(C::Send {
            chat,
            text,
            when,
            seen,
            pictures: Vec::new(),
        })
        .unwrap();
    }

    /// Closes the app in the middle of the work and opens it again.
    fn again(self) -> Self {
        self.desk.close();
        let (send, events) = channel();
        let desk = Desk::open(self.home.path().into(), move |e| drop(send.send(e)));
        Self {
            desk,
            events,
            ..self
        }
    }
}

fn waiting(view: &View) -> Vec<&str> {
    view.queue.iter().map(|q| q.text.as_str()).collect()
}

fn said(view: &View) -> Vec<&str> {
    let said = view.items.iter().filter_map(|i| match &i.what {
        What::Said { text, .. } => Some(text.as_str()),
        _ => None,
    });
    said.collect()
}

#[test]
fn messages_that_wait_are_sent_only_when_the_work_goes_on() {
    let t = Try::new(32768, vec![Say::Hang, Say::Text("Fine.")]);
    let id = t.start("Do it.", M::Ask);
    t.until_state(&id, State::Writing);
    t.wait(&id, "one", When::After);
    t.wait(&id, "two", When::After);
    let t = t.again();
    assert_eq!(waiting(&t.view(&id)), ["one", "two"]);
    let (chat, title) = (id.clone(), "A name".into());
    t.chat(C::Rename { chat, title }).unwrap();
    let (chat, mode) = (id.clone(), M::Look);
    t.chat(C::SetMode { chat, mode }).unwrap();
    assert!(!t.desk.inner().is_busy());
    let view = t.view(&id);
    let first = view.queue[0].place;
    assert_eq!(waiting(&view), ["one", "two"]);

    let (chat, place) = (id.clone(), first);
    t.chat(C::Unsend { chat, place }).unwrap();
    let (chat, place) = (id.clone(), first);
    assert!(t.chat(C::Unsend { chat, place }).is_err());
    let t = t.again();
    assert_eq!(waiting(&t.view(&id)), ["two"]);

    // A new message comes after those that were written before it.
    t.wait(&id, "three", When::After);
    t.until_state(&id, State::Idle);
    let view = t.view(&id);
    assert_eq!(said(&view), ["Do it.", "two", "three"]);
    assert!(view.queue.is_empty());
    let left = std::fs::read_dir(t.home.path().join("chats")).unwrap();
    let left = left
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "queue"));
    assert_eq!(left.count(), 0);
}

#[test]
fn a_message_that_could_not_be_written_down_waits_again() {
    let t = Try::new(32768, vec![Say::Hang]);
    let id = t.start("Do it.", M::Ask);
    t.until_state(&id, State::Writing);
    t.wait(&id, "one", When::Now);
    t.wait(&id, "two", When::Now);
    let room = t.desk.inner().room(&id).unwrap();
    let taken = room.take_now();
    assert_eq!([&taken[0].text, &taken[1].text], ["one", "two"]);
    assert!(room.view().queue.is_empty());
    room.add(Line::said("one")).unwrap();
    // Here the work ends, for example because the disk is full.
    t.desk.close();
    assert_eq!(waiting(&room.view()), ["two"]);
    assert_eq!(waiting(&t.again().view(&id)), ["two"]);
}

#[test]
fn a_stop_does_not_wait_for_a_server_that_says_nothing() {
    let t = Try::new(32768, vec![Say::Hang]);
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let id = t.start("Do it.", M::Ask);
    t.until_state(&id, State::Writing);
    let help = C::Help {
        chat: id.clone(),
        role: "explore".into(),
        text: "Find a.".into(),
        carry: false,
        server: Some(format!("http://{}/v1", silent.local_addr().unwrap())),
        model: Some("m".into()),
        pictures: Vec::new(),
    };
    let since = Instant::now();
    t.desk.take(1, Command::Chat(help));
    let (chat, title) = (id.clone(), "A name".into());
    t.desk.take(2, Command::Chat(C::Rename { chat, title }));
    t.desk.take(3, Command::Chat(C::Stop { chat: id.clone() }));
    t.until_state(&id, State::Stopped);
    assert!(since.elapsed() < Duration::from_secs(3));
}

#[test]
fn orders_for_one_chat_keep_their_order() {
    let t = Try::new(32768, vec![Say::Hang]);
    let id = t.start("Do it.", M::Ask);
    t.until_state(&id, State::Writing);
    let texts: Vec<String> = (0..30).map(|n| n.to_string()).collect();
    for (n, text) in (1..).zip(&texts) {
        let send = C::Send {
            chat: id.clone(),
            text: text.clone(),
            when: When::After,
            seen: None,
            pictures: Vec::new(),
        };
        t.desk.take(n, Command::Chat(send));
    }
    t.until(|e| matches!(e, Event::Done { id: 30, .. }).then_some(()));
    assert_eq!(waiting(&t.view(&id)), texts);
    t.desk.close();
}

#[test]
fn a_panic_ends_one_order_or_one_work_and_nothing_else() {
    static AT_ANSWER: AtomicBool = AtomicBool::new(false);
    static AT_WORK: AtomicBool = AtomicBool::new(false);
    static AT_LINE: AtomicBool = AtomicBool::new(false);
    let t = Try::new(32768, vec![Say::Text("Fine.")]);
    let id = t.start("Do it.", M::Ask);
    t.until_state(&id, State::Idle);
    let (send, events) = channel();
    // Whoever tells one of these panics while the chat is locked.
    let desk = Desk::open(t.home.path().into(), move |e| {
        let when = match e {
            Event::Done { .. } => &AT_ANSWER,
            Event::Chat(chat::Event::Draft { .. }) => &AT_WORK,
            Event::Chat(chat::Event::Item { .. }) => &AT_LINE,
            _ => return drop(send.send(e)),
        };
        assert!(!when.swap(false, Ordering::Relaxed), "a mistake of ours");
        drop(send.send(e));
    });
    let t = Try { desk, events, ..t };
    let open = |n: u64| {
        t.desk.take(n, Command::Chat(C::Open { chat: id.clone() }));
        t.until(|e| match e {
            Event::Done { .. } => Some(None),
            Event::Refused { why, .. } => Some(Some(why.clone())),
            _ => None,
        })
    };
    let why = "Internal error: a mistake of ours.";
    AT_ANSWER.store(true, Ordering::Relaxed);
    assert_eq!(open(1).as_deref(), Some(why));
    assert_eq!(open(2), None);
    AT_LINE.store(true, Ordering::Relaxed);
    let (chat, text) = (id.clone(), "Hello?".into());
    let (when, seen) = (When::Now, None);
    let send = Command::Chat(C::Send {
        chat,
        text,
        when,
        seen,
        pictures: Vec::new(),
    });
    t.desk.take(3, send);
    t.until(|e| matches!(e, Event::Refused { id: 3, .. }).then_some(()));
    assert!(!t.desk.inner().is_busy());
    AT_WORK.store(true, Ordering::Relaxed);
    t.wait(&id, "More.", When::Now);
    t.until_state(&id, State::Failed);
    let mut view = t.view(&id);
    assert_eq!(view.draft, chat::Draft::default());
    let last = &view.items.pop().unwrap().what;
    assert!(matches!(last, What::Failed { reason, .. } if reason == why));
    t.chat(C::Continue {
        chat: id.clone(),
        hide: false,
    })
    .unwrap();
    t.until_state(&id, State::Idle);
}

#[test]
fn a_new_message_comes_after_those_that_wait() {
    let t = Try::new(32768, vec![Say::Hang, Say::Text("Fine.")]);
    let id = t.start("Do it.", M::Ask);
    t.until_state(&id, State::Writing);
    t.wait(&id, "one", When::After);
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.until_state(&id, State::Stopped);
    // As the message box of a resting chat sends it.
    t.wait(&id, "two", When::Now);
    t.until_state(&id, State::Idle);
    assert_eq!(said(&t.view(&id)), ["Do it.", "one", "two"]);
}

#[test]
fn what_waits_can_be_sent_without_going_on_with_what_was_stopped() {
    let t = Try::new(32768, vec![Say::Hang, Say::Text("Fine.")]);
    let id = t.start("Do it.", M::Ask);
    t.until_state(&id, State::Writing);
    let nothing = || C::Send {
        chat: id.clone(),
        text: " ".into(),
        when: When::Now,
        seen: None,
        pictures: Vec::new(),
    };
    assert_eq!(t.chat(nothing()).unwrap_err(), "The message is empty.");
    t.wait(&id, "Do something else.", When::After);
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.until_state(&id, State::Stopped);
    t.chat(nothing()).unwrap();
    t.until_state(&id, State::Idle);
    let view = t.view(&id);
    assert_eq!(said(&view), ["Do it.", "Do something else."]);
    assert!(!format!("{:?}", view.items).contains("Continued"));
    assert_eq!(t.chat(nothing()).unwrap_err(), "The message is empty.");
}

#[test]
fn what_was_ordered_right_before_the_end_is_done() {
    let t = Try::new(32768, vec![Say::Hang]);
    let start = Start {
        folder: t.work.path().to_string_lossy().into(),
        text: "Do it.".into(),
        server: Some(t.model.address.clone()),
        ..Start::default()
    };
    t.desk.take(1, Command::Chat(C::Start(start)));
    t.desk.close();
    assert!(!t.desk.inner().is_busy());
    assert_eq!(t.desk.inner().store.list().len(), 1);
}

#[test]
fn an_answer_to_a_busy_chat_keeps_nobody_waiting() {
    let call = ("run", json!({"command": "echo hi"}));
    let t = Try::new(32768, vec![Say::Calls(vec![call]), Say::Text("Fine.")]);
    let id = t.start("Do it.", M::Ask);
    let ask = t.until_asked().id;
    let room = t.desk.inner().room(&id).unwrap();
    std::thread::scope(|threads| {
        let (held, wait) = channel();
        // Stands in for a disk that takes its time while the chat is locked.
        threads.spawn(move || {
            room.show(|_| {
                held.send(()).unwrap();
                std::thread::sleep(Duration::from_secs(2));
                Event::SettingsChanged
            })
        });
        wait.recv().unwrap();
        let (verdict, note) = (Verdict::Once, String::new());
        let since = Instant::now();
        let decide = C::Decide { ask, verdict, note };
        t.desk.take(1, Command::Chat(decide));
        assert!(since.elapsed() < Duration::from_secs(1));
    });
    t.until_state(&id, State::Idle);
}

#[test]
fn a_stop_right_after_an_answer_stops() {
    for _ in 0..8 {
        let call = ("run", json!({"command": "echo hi > made.txt"}));
        let t = Try::new(32768, vec![Say::Calls(vec![call]), Say::Text("Fine.")]);
        let id = t.start("Do it.", M::Ask);
        let ask = t.until_asked().id;
        let (verdict, note) = (Verdict::Once, String::new());
        let decide = C::Decide { ask, verdict, note };
        t.desk.take(1, Command::Chat(decide));
        t.desk.take(2, Command::Chat(C::Stop { chat: id.clone() }));
        let (mut late, mut ended) = (None, false);
        while late.is_none() || !ended {
            t.until(|e| {
                match e {
                    Event::Done { id: 1, .. } => late = Some(false),
                    Event::Refused { id: 1, .. } => late = Some(true),
                    Event::Chat(chat::Event::Card(c)) if c.state == State::Stopped => ended = true,
                    _ => return None,
                }
                Some(())
            });
        }
        // An answer that came too late runs nothing.
        assert!(late == Some(false) || !t.work.path().join("made.txt").exists());
        let record = format!("{:?}", t.view(&id).items);
        assert!(!record.contains("did not allow"), "{record}");
        assert_eq!(t.view(&id).card.state, State::Stopped);
    }
}

#[test]
fn a_chat_is_free_in_the_list_once_the_other_program_ended() {
    let t = Try::new(32768, vec![Say::Text("Fine.")]);
    let id = t.start("Do it.", M::Ask);
    t.until_state(&id, State::Idle);
    let state = || match t.chat(C::List) {
        Ok(Answer::Chat(chat::Answer::List(cards))) => cards[0].state,
        other => panic!("{other:?}"),
    };
    let other = Desk::open(t.home.path().into(), |_| {});
    let lock = other.inner().store.lock(&id).unwrap().unwrap();
    assert_eq!(t.view(&id).card.state, State::Elsewhere);
    assert_eq!(state(), State::Elsewhere);
    drop(lock);
    assert_eq!(state(), State::Idle);
}

#[test]
fn a_damaged_chat_can_still_be_removed() {
    let t = Try::new(32768, vec![Say::Text("Fine.")]);
    let id = t.start("Do it.", M::Ask);
    t.until_state(&id, State::Idle);
    let path = t.home.path().join(format!("chats/{id}.jsonl"));
    let mut text = std::fs::read(&path).unwrap();
    text.extend(b"{\"at\":1,\"line\":{\"type\":\"new\"}}\n");
    std::fs::write(&path, text).unwrap();
    let t = t.again();
    assert!(t.chat(C::Open { chat: id.clone() }).is_err());
    t.chat(C::Remove { chat: id }).unwrap();
    assert!(!path.exists());
}

#[test]
fn a_chat_that_comes_back_still_has_what_was_not_sent() {
    let t = Try::new(32768, vec![Say::Text("Fine.")]);
    let id = t.start("Do it.", M::Ask);
    t.until_state(&id, State::Idle);
    let draft = serde_json::json!({"text": "And then", "pieces": []});
    t.chat(C::Keep {
        name: id.clone(),
        draft: Some(draft.clone()),
    })
    .unwrap();
    let drafts = |t: &Try| match t.chat(C::Drafts) {
        Ok(Answer::Chat(chat::Answer::Drafts(drafts))) => drafts,
        other => panic!("{other:?}"),
    };
    t.chat(C::Remove { chat: id.clone() }).unwrap();
    assert!(drafts(&t).is_empty());
    t.chat(C::Unremove { chat: id.clone() }).unwrap();
    assert_eq!(drafts(&t.again())[&id], draft);
}

#[test]
fn looking_at_a_chat_twice_at_once_does_not_look_like_another_program() {
    let t = Try::new(32768, vec![Say::Text("Fine.")]);
    let id = t.start("Do it.", M::Ask);
    t.until_state(&id, State::Idle);
    let mut t = t;
    for _ in 0..60 {
        t = t.again();
        for n in 0..8 {
            t.desk.take(n, Command::Chat(C::Open { chat: id.clone() }));
        }
        for _ in 0..8 {
            let state = t.until(|e| match e {
                Event::Done {
                    answer: Answer::Chat(chat::Answer::Chat(view)),
                    ..
                } => Some(view.card.state),
                _ => None,
            });
            assert_eq!(state, State::Idle);
        }
    }
}

#[test]
fn a_look_from_another_program_does_not_keep_the_person_out() {
    let t = Try::new(32768, vec![Say::Text("Fine.")]);
    let id = t.start("Do it.", M::Ask);
    t.until_state(&id, State::Idle);
    let other = Desk::open(t.home.path().into(), |_| {});
    let over = AtomicBool::new(false);
    std::thread::scope(|threads| {
        threads.spawn(|| {
            while !over.load(Ordering::Relaxed) {
                let open = Command::Chat(C::Open { chat: id.clone() });
                other.order(open).unwrap();
            }
        });
        let mut refused = Vec::new();
        for n in 0..300 {
            let (chat, title) = (id.clone(), n.to_string());
            refused.extend(t.chat(C::Rename { chat, title }).err());
        }
        over.store(true, Ordering::Relaxed);
        assert_eq!(refused, Vec::<String>::new());
    });
}

#[test]
fn the_end_waits_for_files_that_are_put_back() {
    let edit = json!({"path": "a.txt", "content": "new"});
    let replies = vec![Say::Calls(vec![("write", edit)]), Say::Text("Fine.")];
    let t = Try::new(32768, replies);
    t.work.write("a.txt", "old");
    let id = t.start("Do it.", M::Ask);
    t.until_state(&id, State::Idle);
    assert_eq!(t.work.read("a.txt"), "new");
    // Stands in for a slow disk: nothing can be put back while somebody else holds this.
    let held = std::fs::File::open(t.home.path().join("points/lock")).unwrap();
    held.lock().unwrap();
    let revert = work::Command::Revert {
        chat: id,
        paths: vec!["a.txt".into()],
        yours: work::Yours::Ask,
    };
    t.desk.take(1, Command::Work(revert));
    std::thread::scope(|threads| {
        threads.spawn(|| {
            std::thread::sleep(Duration::from_millis(500));
            held.unlock().unwrap();
        });
        t.desk.close();
    });
    assert_eq!(t.work.read("a.txt"), "old");
}
