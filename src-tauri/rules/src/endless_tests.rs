//! Models that never come to an end, and what the person chose last.

use crate::context::{Limits, Next, next};
use crate::record::{About, Call, Chat, Instruction, Kind, Line, Nudge};

fn chat(kind: Kind) -> Chat {
    let about = About {
        server: "http://old/v1".into(),
        model: "old".into(),
        kind,
        ..About::default()
    };
    let mut c = Chat::new(Instruction::new("Do it.").unwrap(), about);
    c.push(Line::Head {
        system: "You are a test.".into(),
        tools: vec![],
    })
    .unwrap();
    c
}

fn reply(c: &mut Chat, text: &str, calls: &[(&str, String)]) {
    let start = c.next_id();
    let calls: Vec<Call> = calls
        .iter()
        .zip(start..)
        .map(|((tool, arguments), id)| Call {
            id,
            tool: tool.to_string(),
            arguments: arguments.clone(),
        })
        .collect();
    let ids: Vec<u32> = calls.iter().map(|c| c.id).collect();
    c.push(Line::Replied {
        text: text.into(),
        thinking: String::new(),
        calls,
        usage: None,
    })
    .unwrap();
    for call in ids {
        c.push(Line::Started { call }).unwrap();
        c.push(Line::Answered {
            call,
            ok: true,
            text: "ok".into(),
            pictures: Vec::new(),
        })
        .unwrap();
    }
}

#[test]
fn the_model_stays_when_an_earlier_message_is_sent_again() {
    let mut c = chat(Kind::Main);
    reply(&mut c, "Hi.", &[]);
    c.push(Line::said("a")).unwrap();
    let said = c.lines().len() - 1;
    reply(&mut c, "One.", &[]);
    c.push(Line::Moved {
        server: "http://new/v1".into(),
        model: "new".into(),
        effort: None,
    })
    .unwrap();
    assert_eq!(c.about().model, "new");
    c.push(Line::Rewound { to: said - 1 }).unwrap();
    c.push(Line::said("b")).unwrap();
    assert_eq!(c.about().model, "new");
}

/// Plays a helper that makes a new call in every reply, whatever it is told.
#[test]
fn a_helper_that_ignores_its_limit_ends() {
    let mut c = chat(Kind::Agent);
    let limits = Limits::new(1_000_000);
    let (mut asked, mut told) = (0, 0);
    while asked < 200 {
        match next(&c, &limits, false) {
            Next::Ask { .. } => {
                asked += 1;
                let arguments = format!("{{\"path\": \"{asked}.txt\"}}");
                reply(&mut c, "", &[("read", arguments)]);
            }
            Next::Nudge(why, text) => {
                told += usize::from(why == Nudge::Report);
                c.push(Line::Nudged { why, text }).unwrap();
            }
            _ => break,
        }
    }
    assert!(
        asked < 60,
        "{asked} requests, and it was told {told} times to write its report"
    );
}

/// A model that says it is done, is reminded of its list, looks at one more file, and says again that it is done.
#[test]
fn reminders_of_the_list_end() {
    let mut c = chat(Kind::Main);
    reply(&mut c, "", &[("todo", r#"{"add": ["one", "two"]}"#.into())]);
    let limits = Limits::new(1_000_000);
    let (mut asked, mut told) = (0, 0);
    let mut done = false;
    while asked < 200 && !done {
        match next(&c, &limits, false) {
            Next::Ask { .. } => {
                asked += 1;
                if asked % 2 == 0 {
                    reply(&mut c, "Everything is finished.", &[]);
                } else {
                    let arguments = format!("{{\"path\": \"{asked}.txt\"}}");
                    reply(&mut c, "", &[("read", arguments)]);
                }
            }
            Next::Nudge(why, text) => {
                told += usize::from(why == Nudge::Todo);
                c.push(Line::Nudged { why, text }).unwrap();
            }
            Next::Done => done = true,
            other => panic!("{other:?}"),
        }
    }
    assert!(done, "{asked} requests and {told} reminders, and no end");
}
