//! What hooks leave in the record: words for the model, and messages that it must not see.

use crate::context::{
    BARRED, Limits, Message, Next, Request, from_hook, guess, next, request, stops, summary,
};
use crate::record::{About, Call, Chat, Instruction, Kind, Line, Nudge, Picture, Refused};
use crate::share::{What, shares, sum};
use crate::{context, suggest, title};

const SECRET: &str = "the password is swordfish";

fn chat_of(kind: Kind, first: &str) -> Chat {
    let about = About {
        kind,
        ..About::default()
    };
    let mut chat = Chat::new(Instruction::new(first).unwrap(), about);
    add(
        &mut chat,
        Line::Head {
            system: "You are a test.".into(),
            tools: vec![],
        },
    );
    chat
}

fn chat(first: &str) -> Chat {
    chat_of(Kind::Main, first)
}

/// Returns the number of the line.
fn add(chat: &mut Chat, line: Line) -> usize {
    chat.push(line).unwrap();
    chat.lines().len() - 1
}

fn say(chat: &mut Chat, text: &str) -> usize {
    add(chat, Line::said(text))
}

fn reply(chat: &mut Chat, text: &str, calls: u32) -> usize {
    let call = |id| Call {
        id,
        tool: "read".into(),
        arguments: "{}".into(),
    };
    let from = chat.next_id();
    add(
        chat,
        Line::Replied {
            text: text.into(),
            thinking: String::new(),
            calls: (from..from + calls).map(call).collect(),
            usage: None,
        },
    )
}

fn answer(chat: &mut Chat, call: u32) -> usize {
    add(
        chat,
        Line::Answered {
            call,
            ok: true,
            text: "result".into(),
            pictures: Vec::new(),
        },
    )
}

fn hooked(event: &str, text: &str) -> Line {
    Line::Hooked {
        event: event.into(),
        from: "p".into(),
        text: text.into(),
    }
}

fn skill(text: &str) -> Line {
    Line::Nudged {
        why: Nudge::Skill,
        text: text.into(),
    }
}

fn bar(chat: &mut Chat, line: usize) {
    let reason = "It names a password.".into();
    add(chat, Line::Barred { line, reason });
}

fn step(chat: &Chat) -> Next {
    next(chat, &Limits::new(32768), false)
}

fn all_text(request: &Request) -> String {
    format!("{request:?}")
}

fn users(request: &Request) -> Vec<&str> {
    let mut all = Vec::new();
    for message in &request.messages {
        if let Message::User(text) = message {
            all.push(text.as_str());
        }
    }
    all
}

#[test]
fn the_written_shape() {
    for (line, json) in [
        (
            hooked("Stop", "t"),
            r#"{"type":"hooked","event":"Stop","from":"p","text":"t"}"#,
        ),
        (Line::Passed { line: 1 }, r#"{"type":"passed","line":1}"#),
        (
            Line::Barred {
                line: 1,
                reason: "r".into(),
            },
            r#"{"type":"barred","line":1,"reason":"r"}"#,
        ),
    ] {
        assert_eq!(serde_json::to_string(&line).unwrap(), json);
        assert_eq!(serde_json::from_str::<Line>(json).unwrap(), line);
        assert_eq!(line.is_aside(), !matches!(line, Line::Hooked { .. }));
    }
}

#[test]
fn only_messages_can_be_judged() {
    let mut c = chat("a");
    let answer = reply(&mut c, "b", 0);
    for line in [0, 2, answer, 99] {
        let reason = String::new();
        for judged in [
            Line::Passed { line },
            Line::Barred {
                line,
                reason: reason.clone(),
            },
        ] {
            assert_eq!(c.check(&judged), Err(Refused::NoMessage(line)));
        }
    }
    let second = say(&mut c, "c");
    for line in [1, second] {
        assert!(c.check(&Line::Passed { line }).is_ok());
    }
}

#[test]
fn a_message_is_checked_once() {
    let mut c = chat("a");
    assert_eq!(c.unchecked(), [1]);
    add(&mut c, Line::Passed { line: 1 });
    assert!(c.unchecked().is_empty());
    reply(&mut c, "b", 1);
    let (second, third) = (say(&mut c, "c"), say(&mut c, "d"));
    answer(&mut c, 1);
    assert_eq!(c.unchecked(), [second, third]);
    add(&mut c, Line::Passed { line: second });
    bar(&mut c, third);
    assert!(c.unchecked().is_empty());
    // The model has answered the rest, whatever the hooks would have said.
    let old = say(&mut c, "e");
    assert_eq!(c.unchecked(), [old]);
    reply(&mut c, "f", 0);
    assert!(c.unchecked().is_empty());
    // A stop says nothing about hooks.
    let last = say(&mut c, "g");
    let why = crate::record::Why::Person;
    add(
        &mut c,
        Line::Cut {
            text: String::new(),
            why,
        },
    );
    assert_eq!(c.unchecked(), [last]);
}

#[test]
fn a_copy_still_knows_what_was_barred() {
    let mut c = chat("a");
    reply(&mut c, "b", 0);
    let wrong = say(&mut c, "not this way");
    add(&mut c, Line::Titled { title: "t".into() });
    add(&mut c, Line::Rewound { to: wrong - 1 });
    let second = say(&mut c, SECRET);
    add(&mut c, skill("the steps of a skill"));
    bar(&mut c, second);
    let third = say(&mut c, "c");
    add(&mut c, Line::Passed { line: third });
    let to = c.lines().len() - 1;
    let (copy, _) = c.copy(to, About::default()).unwrap();
    let barred = |c: &Chat| -> Vec<Line> {
        let mut lines: Vec<usize> = c.barred().into_iter().collect();
        lines.sort_unstable();
        lines.iter().map(|n| c.lines()[*n].clone()).collect()
    };
    assert_eq!(
        barred(&copy),
        [Line::said(SECRET), skill("the steps of a skill")]
    );
    assert_ne!(copy.barred(), c.barred(), "the numbers are others");
    assert!(copy.unchecked().is_empty());
    // Before it was judged, it was not barred. It will be asked about again.
    let (early, _) = c.copy(second, About::default()).unwrap();
    assert!(early.barred().is_empty() && early.unchecked().len() == 1);
}

#[test]
fn a_barred_message_is_nowhere() {
    let mut c = chat("Move all files.");
    reply(&mut c, "Done.", 0);
    let second = add(
        &mut c,
        Line::Said {
            text: SECRET.into(),
            pictures: vec![Picture {
                name: "secret.png".into(),
                width: 100,
                height: 100,
            }],
        },
    );
    add(&mut c, skill("swordfish skill"));
    bar(&mut c, second);
    say(&mut c, "Go on.");
    reply(&mut c, "Gone on.", 0);
    let limits = Limits::new(32768);
    let clean = |text: String| {
        assert!(
            !text.contains("swordfish") && !text.contains("secret.png"),
            "{text}"
        );
    };
    clean(all_text(&request(&c)));
    clean(summary(&c, c.lines().len(), "notes", &limits));
    clean(context::asked(&c));
    clean(all_text(&title::inside(&c)));
    clean(all_text(&title::apart(&c)));
    clean(all_text(&suggest::inside(&c)));
    clean(format!("{:?}", shares(&c)));
    assert_eq!(sum(&shares(&c)), guess(&request(&c)));

    let mut newest = c.clone();
    let line = say(&mut newest, SECRET);
    bar(&mut newest, line);
    assert!(context::asked(&newest).starts_with("Go on."));
}

#[test]
fn a_barred_first_message_leaves_a_mark() {
    let about = About::default();
    let picture = Picture {
        name: "secret.png".into(),
        width: 100,
        height: 100,
    };
    let first = Instruction::new(SECRET).unwrap();
    let mut c = Chat::new(first, about).with_pictures(vec![picture]);
    add(&mut c, skill("swordfish skill"));
    assert_eq!(c.opening(), SECRET);
    bar(&mut c, 1);
    say(&mut c, "Hello.");
    assert_eq!(c.opening(), BARRED);
    let sent = request(&c);
    assert_eq!(users(&sent), [format!("{BARRED}\n\nHello.")]);
    assert_eq!(sum(&shares(&c)), guess(&sent));
    for text in [
        all_text(&sent),
        all_text(&title::apart(&c)),
        context::asked(&c),
        format!("{:?}", shares(&c)),
    ] {
        assert!(
            !text.contains("swordfish") && !text.contains("secret.png"),
            "{text}"
        );
    }
}

#[test]
fn there_must_be_something_to_answer() {
    let is_barred = |c: &Chat| {
        let step = step(c);
        assert!(
            matches!(&step, Next::Barred(why) if why == "It names a password."),
            "{step:?}"
        );
    };
    let asks = |c: &Chat| {
        let step = step(c);
        assert!(matches!(step, Next::Ask { .. }), "{step:?}");
    };
    let mut c = chat(SECRET);
    add(&mut c, skill("x"));
    bar(&mut c, 1);
    is_barred(&c);
    let mut told = c.clone();
    add(&mut told, hooked("SessionStart", "rules"));
    is_barred(&told);
    add(&mut told, hooked("PostToolUse", "look at this"));
    asks(&told);
    let mut again = c.clone();
    add(
        &mut again,
        Line::Failed {
            reason: "barred".into(),
        },
    );
    add(&mut again, Line::Continued);
    is_barred(&again);
    say(&mut c, "Hello.");
    asks(&c);

    // The work before it goes on.
    let mut works = chat("a");
    reply(&mut works, "", 1);
    let line = say(&mut works, SECRET);
    answer(&mut works, 1);
    bar(&mut works, line);
    asks(&works);

    // It had ended, and the new message is nothing to work on.
    let mut done = chat("a");
    reply(&mut done, "b", 0);
    let line = say(&mut done, SECRET);
    bar(&mut done, line);
    is_barred(&done);
}

#[test]
fn words_of_a_hook_are_something_to_answer() {
    let mut c = chat("a");
    reply(&mut c, "b", 0);
    assert_eq!(step(&c), Next::Done);
    add(&mut c, hooked("Stop", "Not yet."));
    let Next::Ask { request, .. } = step(&c) else {
        panic!()
    };
    let text = from_hook("Stop", "p", "Not yet.");
    assert_eq!(
        text,
        "[Hook of the plugin p, Stop]\nNot yet.\n[end of the hook]"
    );
    assert_eq!(users(&request), ["a", &text]);
}

#[test]
fn a_helper_still_has_to_end() {
    let mut c = chat_of(Kind::Agent, "Look.");
    add(&mut c, hooked("SubagentStart", "rules"));
    for _ in 0..24 {
        let call = c.next_id();
        reply(&mut c, "", 1);
        answer(&mut c, call);
        add(&mut c, hooked("PostToolUse", "nice"));
    }
    assert!(matches!(step(&c), Next::Nudge(Nudge::Report, _)));
}

#[test]
fn the_request_only_grows() {
    let mut c = chat("a");
    let mut before = request(&c);
    let mut grows = |c: &Chat| {
        let now = request(c);
        let (old, new) = (&before.messages, &now.messages);
        for (n, one) in old.iter().enumerate() {
            let fits = match (one, &new[n]) {
                (Message::User(old), Message::User(new)) => new.starts_with(old.as_str()),
                (old, new) => old == new,
            };
            assert!(fits, "{old:?} {new:?}");
        }
        before = now;
    };
    add(&mut c, Line::Passed { line: 1 });
    add(&mut c, hooked("SessionStart", "rules"));
    grows(&c);
    reply(&mut c, "", 2);
    answer(&mut c, 1);
    add(&mut c, hooked("PostToolUse", "after one"));
    answer(&mut c, 2);
    grows(&c);
    let sent = request(&c);
    let results = sent
        .messages
        .iter()
        .rposition(|m| matches!(m, Message::Result { .. }));
    let told = Message::User(from_hook("PostToolUse", "p", "after one"));
    assert_eq!(sent.messages[results.unwrap() + 1..], [told]);
    let line = say(&mut c, "b");
    add(&mut c, Line::Passed { line });
    grows(&c);
}

#[test]
fn weighs_the_same_as_it_sends() {
    let mut c = chat("가나다");
    let same = |c: &Chat| assert_eq!(sum(&shares(c)), guess(&request(c)));
    add(&mut c, hooked("SessionStart", "규칙과 rules"));
    same(&c);
    reply(&mut c, "", 2);
    answer(&mut c, 1);
    add(&mut c, hooked("PostToolUse", "after"));
    let line = say(&mut c, SECRET);
    same(&c);
    answer(&mut c, 2);
    same(&c);
    bar(&mut c, line);
    same(&c);
    let all = shares(&c);
    let hooks: Vec<&str> = all
        .iter()
        .filter_map(|s| match s.what {
            What::Hook(text) => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(hooks, ["규칙과 rules", "after"]);
}

#[test]
fn knows_what_the_model_still_gets() {
    let mut c = chat("a");
    let line = hooked("SessionStart", "rules");
    let has = |c: &Chat| context::still_has(c, &line);
    assert!(!has(&c));
    let before = reply(&mut c, "b", 0);
    add(&mut c, line.clone());
    assert!(has(&c) && !context::still_has(&c, &hooked("SessionStart", "other")));
    let mut back = c.clone();
    add(&mut back, Line::Rewound { to: before });
    assert!(!has(&back));
    let upto = say(&mut c, "c");
    let text = "notes".into();
    add(&mut c, Line::Summed { upto, text });
    assert!(!has(&c));
}

#[test]
fn counts_how_often_the_end_was_refused() {
    let mut c = chat("a");
    for n in 0..3 {
        assert_eq!(stops(&c), n);
        reply(&mut c, "b", 0);
        add(&mut c, hooked("Stop", "no"));
        // Two plugins can speak up at the same end.
        add(&mut c, hooked("Stop", "no"));
    }
    add(&mut c, hooked("SessionStart", "x"));
    assert_eq!(stops(&c), 3);
    let call = c.next_id();
    reply(&mut c, "", 1);
    answer(&mut c, call);
    assert_eq!(stops(&c), 0);
    // One that nobody waited for.
    add(&mut c, hooked("Stop", "late"));
    assert_eq!(stops(&c), 0);
    reply(&mut c, "b", 0);
    add(&mut c, hooked("Stop", "no"));
    assert_eq!(stops(&c), 1);
    say(&mut c, "Enough.");
    assert_eq!(stops(&c), 0);
}
