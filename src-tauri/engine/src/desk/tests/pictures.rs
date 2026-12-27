//! Pictures from the order of the person to the request that the model gets.

use super::*;
use crate::pictures::tests::png;
use novifex_rules::context::{TAKEN, UNSEEN};
use serde_json::Value;

impl Try {
    fn picture(&self, width: u32) -> String {
        let base64 = png(width, 100);
        match self.chat(C::AddPicture { base64 }) {
            Ok(Answer::Chat(chat::Answer::Added(picture))) => picture.name,
            other => panic!("{other:?}"),
        }
    }

    fn start_with(&self, text: &str, pictures: Vec<String>) -> String {
        started(self.chat(C::Start(Start {
            folder: self.work.path().to_string_lossy().into(),
            text: text.into(),
            server: Some(self.model.address.clone()),
            mode: Some(M::Look),
            pictures,
            ..Start::default()
        })))
    }

    fn show(&self, id: &str, text: &str, pictures: Vec<String>) {
        let send = C::Send {
            chat: id.into(),
            text: text.into(),
            when: When::After,
            seen: None,
            pictures,
        };
        self.chat(send).unwrap();
    }

    /// What the user says in the newest request.
    fn heard(&self) -> Vec<Value> {
        let seen = self.model.seen.lock().unwrap();
        let messages = seen.last().unwrap()["messages"].as_array().unwrap();
        let of_user = messages.iter().filter(|m| m["role"] == "user");
        of_user.map(|m| m["content"].clone()).collect()
    }
}

fn shown(view: &View) -> Vec<(String, Vec<u32>)> {
    let said = view.items.iter().filter_map(|i| match &i.what {
        What::Said { text, pictures } => {
            Some((text.clone(), pictures.iter().map(|p| p.width).collect()))
        }
        _ => None,
    });
    said.collect()
}

fn with(width: u32, text: &str) -> Value {
    let url = format!("data:image/png;base64,{}", png(width, 100));
    json!([{"type": "image_url", "image_url": {"url": url}}, {"type": "text", "text": text}])
}

#[test]
fn pictures_stay_in_a_chat_and_in_its_copies() {
    let t = Try::new(32768, vec![Say::Text("Nice.")]);
    let id = t.start_with("Look at this.", vec![t.picture(1)]);
    // This one waits until the work is over, or comes right after it.
    t.show(&id, "And this.", vec![t.picture(2), t.picture(3)]);
    let said = |id: &str| shown(&t.view(id));
    let rests = || t.until_state(&id, State::Idle);
    rests();
    if t.heard().len() < 2 {
        rests();
    }
    let all = t.heard();
    assert_eq!(all[0], with(1, "Look at this."));
    assert_eq!(all[1][1]["type"], "image_url");
    assert_eq!(all[1][2]["text"], "And this.");
    let both = [
        ("Look at this.".to_string(), vec![1]),
        ("And this.".to_string(), vec![2, 3]),
    ];
    assert_eq!(said(&id), both);

    let line = t.view(&id).lines - 1;
    let fork = started(t.chat(C::Fork {
        chat: id.clone(),
        line,
    }));
    assert_eq!(said(&fork), both);

    let line = t.view(&id).items[2].line;
    let again = |line, text: &str, pictures| C::Resend {
        chat: id.clone(),
        line,
        text: text.into(),
        files: false,
        pictures,
    };
    t.chat(again(line, "Only this.", vec![t.picture(3)]))
        .unwrap();
    rests();
    assert_eq!(t.heard()[1], with(3, "Only this."));
    // Another first message is another chat.
    let new = started(t.chat(again(1, "Or this?", vec![t.picture(4)])));
    t.until_state(&new, State::Idle);
    assert_eq!(t.heard(), [with(4, "Or this?")]);

    // After a restart everything is still there.
    let desk = Desk::open(t.home.path().into(), |_| {});
    let open = C::Open { chat: id.clone() };
    let Ok(Answer::Chat(chat::Answer::Chat(view))) = desk.order(Command::Chat(open)) else {
        panic!("no chat")
    };
    assert_eq!(
        shown(&view),
        [both[0].clone(), ("Only this.".into(), vec![3])]
    );
}

#[test]
fn a_model_that_cannot_see_gets_only_the_words() {
    let t = Try::new(32768, vec![Say::Text("I cannot see it.")]);
    let server = Server {
        address: t.model.address.clone(),
        model: "fake".into(),
        ..Server::default()
    };
    let known = Probe {
        window: Some(32768),
        pictures: Some(false),
        ..Probe::default()
    };
    t.desk.inner().learn(&server, &known);
    let id = t.start_with("Look at this.", vec![t.picture(1)]);
    t.until_state(&id, State::Idle);
    assert_eq!(t.heard(), [json!(format!("{UNSEEN}\n\nLook at this."))]);
}

/// Only their words are sent, so only these take room.
#[test]
fn pictures_that_nobody_sees_do_not_fill_a_small_window() {
    let t = Try::new(8192, vec![Say::Text("I cannot see them.")]);
    let server = Server {
        address: t.model.address.clone(),
        model: "fake".into(),
        ..Server::default()
    };
    let known = Probe {
        window: Some(8192),
        pictures: Some(false),
        ..Probe::default()
    };
    t.desk.inner().learn(&server, &known);
    let large = || match t.chat(C::AddPicture {
        base64: png(1600, 1200),
    }) {
        Ok(Answer::Chat(chat::Answer::Added(picture))) => picture.name,
        other => panic!("{other:?}"),
    };
    let id = t.start_with("Look at these.", vec![large(), large(), large()]);
    t.until_state(&id, State::Idle);
    let unseen = format!("{UNSEEN}\n\nLook at these.");
    assert_eq!(t.heard(), [json!(unseen)]);
}

#[test]
fn a_refused_picture_does_not_hold_the_chat() {
    let no = "image input is not supported - hint: you may need to provide the mmproj";
    let t = Try::new(32768, vec![Say::Error(500, no), Say::Text("Fine.")]);
    let since = Instant::now();
    let id = t.start_with("Look at this.", vec![t.picture(1)]);
    t.until_state(&id, State::Failed);
    // A server that will never take it is not asked again and again.
    assert!(since.elapsed() < Duration::from_secs(1) * 5);
    let view = t.view(&id);
    let failed = |i: &Item| matches!(&i.what, What::Failed { reason, pictures: true } if reason.contains(no));
    assert!(view.items.iter().any(failed));
    let on = C::Continue {
        chat: id.clone(),
        hide: true,
    };
    t.chat(on).unwrap();
    t.until_state(&id, State::Idle);
    assert_eq!(t.heard(), [json!(format!("{UNSEEN}\n\nLook at this."))]);
    // The person still sees it.
    assert_eq!(shown(&t.view(&id)), [("Look at this.".into(), vec![1])]);
    t.show(&id, "Go on.", vec![]);
    t.until_state(&id, State::Idle);
    assert!(t.heard().iter().all(Value::is_string));
}

/// Orders and records can come from anywhere.
#[test]
fn a_name_never_leads_to_another_file() {
    let t = Try::new(32768, vec![Say::Text("Nice.")]);
    let secret = t.home.path().join("secret.png");
    std::fs::write(&secret, "the secret").unwrap();
    let whole = secret.to_string_lossy().to_string();
    let id = t.start_with("Hi.", vec![]);
    t.until_state(&id, State::Idle);
    for name in ["../secret.png", "../../secret.png", &whole] {
        let send = C::Send {
            chat: id.clone(),
            text: "Look.".into(),
            when: When::Now,
            seen: None,
            pictures: vec![name.into()],
        };
        t.chat(send).unwrap_err();
        t.chat(C::Picture { name: name.into() }).unwrap_err();
        let forged = Line::Said {
            text: "Look.".into(),
            pictures: vec![Picture {
                name: name.into(),
                width: 1,
                height: 1,
            }],
        };
        t.desk.inner().store.append(&id, &forged).unwrap();
    }
    t.show(&id, "And?", vec![]);
    t.until_state(&id, State::Idle);
    let asked = t.heard();
    let text = asked.last().unwrap().as_str().unwrap();
    assert_eq!(text.matches(UNSEEN).count(), 3);
    let seen = t.model.seen.lock().unwrap();
    assert!(!seen.last().unwrap().to_string().contains("base64"));
}

/// The model says this, and it is known whether it sees.
fn who(sees: Option<bool>, says: Vec<Say>) -> Try {
    let t = Try::new(32768, says);
    let server = Server {
        address: t.model.address.clone(),
        model: "fake".into(),
        ..Server::default()
    };
    let known = Probe {
        window: Some(32768),
        pictures: sees,
        ..Probe::default()
    };
    t.desk.inner().learn(&server, &known);
    t
}

/// What the model gets of a page when the app answers with a picture of it.
fn page(sees: Option<bool>, more: Vec<Say>) -> (Try, String, Value) {
    let look = Say::Calls(vec![(
        "browser_open",
        json!({"url": "http://localhost:3000/"}),
    )]);
    let mut says = vec![look, Say::Text("A red page.")];
    says.extend(more);
    let t = who(sees, says);
    let id = started(t.chat(C::Start(Start {
        folder: t.work.path().to_string_lossy().into(),
        text: "Open it.".into(),
        server: Some(t.model.address.clone()),
        mode: Some(M::All),
        with: vec!["browser".into()],
        ..Start::default()
    })));
    let (ask, arguments) = t.until(|e| match e {
        Event::Chat(chat::Event::AppTool { ask, arguments, .. }) => {
            Some((ask.clone(), arguments.clone()))
        }
        _ => None,
    });
    let arguments: Value = serde_json::from_str(&arguments).unwrap();
    let wanted = arguments["picture"] == true;
    let pictures = Vec::from_iter(wanted.then(|| t.picture(7)));
    let text = "The page".into();
    let done = C::ToolDone {
        ask,
        ok: true,
        text,
        pictures,
    };
    t.chat(done).unwrap();
    t.until_state(&id, State::Idle);
    (t, id, arguments)
}

#[test]
fn a_model_that_sees_gets_the_picture_of_a_page_after_the_answer() {
    let (t, id, arguments) = page(Some(true), vec![]);
    assert_eq!(arguments["picture"], true);
    let messages = t.model.seen.lock().unwrap().last().unwrap()["messages"].clone();
    let [.., result, seen] = &messages.as_array().unwrap()[..] else {
        panic!("{messages}")
    };
    assert_eq!(result["role"], "tool");
    assert!(result["content"].as_str().unwrap().contains("The page"));
    assert_eq!(*seen, json!({"role": "user", "content": with(7, TAKEN)}));
    // The person can see what the model saw.
    let of = |i: &Item| match &i.what {
        What::Answered { pictures, .. } => Some(pictures.iter().map(|p| p.width).collect()),
        _ => None,
    };
    let seen: Vec<Vec<u32>> = t.view(&id).items.iter().filter_map(of).collect();
    assert_eq!(seen, [[7]]);
}

/// Some servers fail at every request with a picture, so nobody tries whether this one does.
#[test]
fn no_picture_is_taken_if_nobody_knows_that_the_model_sees() {
    for sees in [None, Some(false)] {
        let (t, _, arguments) = page(sees, vec![]);
        assert_eq!(arguments.get("picture"), None);
        let seen = t.model.seen.lock().unwrap();
        assert!(!seen.last().unwrap().to_string().contains("image_url"));
    }
}

/// A server can say that its model sees and still refuse. After "go on without pictures", no tool takes new ones.
#[test]
fn a_chat_without_pictures_gets_none_of_pages() {
    let look = Say::Calls(vec![("browser_look", json!({}))]);
    let (t, id, _) = page(Some(true), vec![look, Say::Text("Fine.")]);
    let hidden = Line::Hidden;
    t.desk.inner().room(&id).unwrap().add(hidden).unwrap();
    t.show(&id, "Again.", vec![]);
    let mut looked = None;
    while looked.is_none() {
        let (ask, tool, arguments) = t.until(|e| match e {
            Event::Chat(chat::Event::AppTool {
                ask,
                tool,
                arguments,
                ..
            }) => Some((ask.clone(), tool.clone(), arguments.clone())),
            _ => None,
        });
        let text = if tool == "browser_where" {
            json!({"site": "", "may": true}).to_string()
        } else {
            looked = Some(arguments);
            "The page".into()
        };
        let done = C::ToolDone {
            ask,
            ok: true,
            text,
            pictures: Vec::new(),
        };
        t.chat(done).unwrap();
    }
    assert!(!looked.unwrap().contains("picture"));
    t.until_state(&id, State::Idle);
}

/// A chat whose model reads this file, which is a picture.
fn reads_a_picture(sees: Option<bool>) -> (Try, String) {
    let look = Say::Calls(vec![("read", json!({"path": "a.webp"}))]);
    let t = who(sees, vec![look, Say::Text("A cat.")]);
    std::fs::write(t.work.path().join("a.webp"), b"RIFF\x04\0\0\0WEBP").unwrap();
    let id = started(t.chat(C::Start(Start {
        folder: t.work.path().to_string_lossy().into(),
        text: "What is on it?".into(),
        server: Some(t.model.address.clone()),
        ..Start::default()
    })));
    (t, id)
}

#[test]
fn a_model_that_sees_can_look_at_a_picture_file() {
    let (t, id) = reads_a_picture(Some(true));
    let (ask, tool, arguments) = t.until(|e| match e {
        Event::Chat(chat::Event::AppTool {
            ask,
            tool,
            arguments,
            ..
        }) => Some((ask.clone(), tool.clone(), arguments.clone())),
        _ => None,
    });
    assert_eq!(tool, "app_picture");
    let arguments: Value = serde_json::from_str(&arguments).unwrap();
    let base64 = novifex_model::base64(b"RIFF\x04\0\0\0WEBP");
    assert_eq!(arguments, json!({"kind": "image/webp", "base64": base64}));
    let done = C::ToolDone {
        ask,
        ok: true,
        text: "7 x 100 pixels".into(),
        pictures: vec![t.picture(7)],
    };
    t.chat(done).unwrap();
    t.until_state(&id, State::Idle);
    let messages = t.model.seen.lock().unwrap().last().unwrap()["messages"].clone();
    let [.., result, seen] = &messages.as_array().unwrap()[..] else {
        panic!("{messages}")
    };
    let text = result["content"].as_str().unwrap();
    assert!(
        text.contains("a.webp is a picture (7 x 100 pixels)"),
        "{text}"
    );
    assert_eq!(*seen, json!({"role": "user", "content": with(7, TAKEN)}));
}

#[test]
fn a_model_that_does_not_see_hears_that_a_file_is_a_picture() {
    for sees in [None, Some(false)] {
        let (t, id) = reads_a_picture(sees);
        t.until_state(&id, State::Idle);
        let seen = t.model.seen.lock().unwrap().last().unwrap().to_string();
        assert!(
            seen.contains("a.webp is a picture, and you cannot see pictures"),
            "{seen}"
        );
        assert!(!seen.contains("image_url"));
    }
}

#[test]
fn a_reply_that_reads_many_pictures_gets_only_as_many_as_fit() {
    let names: Vec<String> = (0..20).map(|n| format!("{n}.webp")).collect();
    let calls = names.iter().map(|name| ("read", json!({"path": name})));
    let t = who(
        Some(true),
        vec![Say::Calls(calls.collect()), Say::Text("Cats.")],
    );
    for name in &names {
        std::fs::write(t.work.path().join(name), b"RIFF\x04\0\0\0WEBP").unwrap();
    }
    let id = started(t.chat(C::Start(Start {
        folder: t.work.path().to_string_lossy().into(),
        text: "What is on them?".into(),
        server: Some(t.model.address.clone()),
        ..Start::default()
    })));
    let mut seen = 0;
    while let Some(ask) = t.until(|e| match e {
        Event::Chat(chat::Event::AppTool { ask, .. }) => Some(Some(ask.clone())),
        Event::Chat(chat::Event::Card(c)) if c.id == id && c.state == State::Idle => Some(None),
        _ => None,
    }) {
        seen += 1;
        let base64 = png(1280, 1280);
        let Ok(Answer::Chat(chat::Answer::Added(picture))) = t.chat(C::AddPicture { base64 })
        else {
            panic!("not kept")
        };
        let done = C::ToolDone {
            ask,
            ok: true,
            text: "1280 x 1280 pixels".into(),
            pictures: vec![picture.name],
        };
        t.chat(done).unwrap();
    }
    assert!((2..12).contains(&seen), "{seen}");
    let items = t.view(&id).items;
    let not_run =
        |i: &&Item| matches!(&i.what, What::Answered { text, .. } if text.starts_with("[Not run"));
    assert_eq!(items.iter().filter(not_run).count(), 20 - seen);
}
