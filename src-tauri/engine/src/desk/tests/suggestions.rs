//! The guess at the next message. It costs a request after each reply, so it is made only where the person wants it.

use super::*;

fn hello(t: &Try) {
    let hello = Command::Hello {
        app: "test".into(),
        version: VERSION,
    };
    t.desk.order(hello).unwrap();
}

/// The settings with the switch of the project on.
fn wanted(t: &Try) {
    let folder = t.work.path().to_string_lossy().to_string();
    let look = json!({"folder": folder, "suggest": true});
    let settings = json!({"projects": {"the/key/of/the/screens/": look}});
    t.home.write("settings.json", &settings.to_string());
    hello(t);
}

fn send(t: &Try, id: &str, text: &str) {
    let send = C::Send {
        chat: id.into(),
        text: text.into(),
        when: When::After,
        seen: None,
        pictures: Vec::new(),
    };
    t.chat(send).unwrap();
}

/// What the model has got, once it is `n` requests.
fn requests(t: &Try, n: usize) -> Vec<serde_json::Value> {
    let since = Instant::now();
    while t.model.seen.lock().unwrap().len() < n {
        assert!(since.elapsed() < Duration::from_secs(20), "request {n}");
        std::thread::sleep(Duration::from_millis(5));
    }
    t.model.seen.lock().unwrap().clone()
}

fn suggestion(e: &Event) -> Option<String> {
    match e {
        Event::Chat(chat::Event::Suggestion { text, .. }) => Some(text.clone()),
        _ => None,
    }
}

#[test]
fn a_reply_is_followed_by_a_suggestion_that_reuses_what_the_server_has_read() {
    let replies = vec![
        Say::Text("Done."),
        Say::Text("Fix the login"),
        Say::Text("Run the tests"),
        Say::Text("They pass."),
        Say::Text("NONE"),
    ];
    let t = Try::new(32768, replies);
    wanted(&t);
    let id = t.start("The login is broken", M::Ask);
    assert_eq!(t.until(suggestion), "Run the tests");
    // It is no part of the chat.
    let items = format!("{:?}", t.view(&id).items);
    assert!(!items.contains("Run the tests"), "{items}");
    send(&t, &id, "And the logout");
    let seen = requests(&t, 5);
    let messages = |n: usize| seen[n]["messages"].as_array().unwrap().clone();
    assert!(messages(2).starts_with(&messages(0)));
    assert!(messages(4).starts_with(&messages(3)));
    assert_eq!(seen[4]["tools"], seen[3]["tools"]);
    // The next message does not carry the question for the suggestion.
    assert!(!seen[3].to_string().contains("Guess the next message"));
    // Nothing is said if the model has no idea, and what all this cost is counted.
    let since = Instant::now();
    while spent(&t.desk.inner().room(&id).unwrap().chat()).len() < 3 {
        assert!(since.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(100));
    assert!(t.events.try_iter().all(|e| suggestion(&e).is_none()));
}

#[test]
fn without_the_switch_nothing_more_is_asked() {
    let t = Try::new(32768, vec![Say::Text("Done."), Say::Text("Fix the login")]);
    hello(&t);
    let id = t.start("The login is broken", M::Ask);
    t.until(|e| {
        matches!(e, Event::Chat(chat::Event::Card(c)) if c.title == "Fix the login").then_some(())
    });
    send(&t, &id, "And the logout");
    t.until_state(&id, State::Reading);
    t.until_state(&id, State::Idle);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(requests(&t, 3).len(), 3);
}

/// A server whose request was stopped may read the whole chat again.
#[test]
fn a_message_waits_for_a_suggestion_that_is_nearly_there_and_makes_it_worthless() {
    let replies = vec![
        Say::Text("Done."),
        Say::Text("Fix the login"),
        Say::Late("Run the tests"),
        Say::Text("Done again."),
        Say::Text("Commit it"),
    ];
    let t = Try::new(32768, replies);
    wanted(&t);
    let id = t.start("The login is broken", M::Ask);
    requests(&t, 3);
    send(&t, &id, "And the logout");
    // The first one never comes, because the person has gone on.
    assert_eq!(t.until(suggestion), "Commit it");
    let seen = requests(&t, 5);
    assert_eq!(seen.len(), 5);
    let last = |n: usize| {
        seen[n]["messages"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .to_string()
    };
    assert!(last(3).contains("And the logout"));
}

/// vLLM keeps what it has read, so waiting would win nothing.
#[test]
fn on_vllm_a_message_goes_out_at_once_and_the_suggestion_is_dropped() {
    let replies = vec![
        Say::Text("Done."),
        Say::Text("Fix the login"),
        Say::Late("Run the tests"),
        Say::Text("Done again."),
        Say::Text("Commit it"),
    ];
    let mut t = Try::new(32768, Vec::new());
    t.model = FakeModel::made_by("vllm", 32768, replies);
    wanted(&t);
    let id = t.start("The login is broken", M::Ask);
    requests(&t, 3);
    send(&t, &id, "And the logout");
    assert_eq!(t.until(suggestion), "Commit it");
    // The title and the second suggestion. The first one was stopped before its answer was there.
    let chat = t.desk.inner().room(&id).unwrap().chat();
    assert_eq!(spent(&chat).len(), 2);
}

#[test]
fn a_stopped_chat_gets_none() {
    let t = Try::new(
        32768,
        vec![
            Say::Text("Done."),
            Say::Text("Fix it"),
            Say::Text("Go on"),
            Say::Hang,
        ],
    );
    wanted(&t);
    let id = t.start("The login is broken", M::Ask);
    t.until(suggestion);
    send(&t, &id, "More");
    requests(&t, 4);
    t.chat(C::Stop { chat: id.clone() }).unwrap();
    t.until_state(&id, State::Stopped);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(requests(&t, 4).len(), 4);
}
