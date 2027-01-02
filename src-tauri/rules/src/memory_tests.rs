//! What the model still knows after a long time: the newest wish, the skill it works by, and that results will go.

use crate::context::{
    Limits, Message, Next, SOON, asked, next, reading_room, request, size, soon_full, summary,
    weigh,
};
use crate::record::{About, Call, Chat, Instruction, Kind, Line, Nudge, Why};

const FIRST: &str = "Make every button blue.";

fn chat() -> Chat {
    chat_of(Kind::Main)
}

fn chat_of(kind: Kind) -> Chat {
    let about = About {
        kind,
        ..About::default()
    };
    let mut c = Chat::new(Instruction::new(FIRST).unwrap(), about);
    c.push(Line::Head {
        system: "You are a test.".into(),
        tools: vec![],
    })
    .unwrap();
    c
}

fn say(c: &mut Chat, text: &str) {
    c.push(Line::said(text)).unwrap();
}

/// One reply with one call and its result.
fn work(c: &mut Chat, tool: &str, arguments: &str, result: &str) {
    let id = c.next_id();
    c.push(Line::Replied {
        text: String::new(),
        thinking: String::new(),
        calls: vec![Call {
            id,
            tool: tool.into(),
            arguments: arguments.into(),
        }],
        usage: None,
    })
    .unwrap();
    c.push(Line::Started { call: id }).unwrap();
    c.push(Line::Answered {
        call: id,
        ok: true,
        text: result.into(),
        pictures: Vec::new(),
    })
    .unwrap();
}

fn done(c: &mut Chat) {
    c.push(Line::Replied {
        text: "Done.".into(),
        thinking: String::new(),
        calls: vec![],
        usage: None,
    })
    .unwrap();
}

/// What the model is told before a long job ends.
fn last_look(c: &Chat) -> String {
    match next(c, &Limits::new(32768), false) {
        Next::Nudge(Nudge::Check, text) => text,
        other => panic!("{other:?}"),
    }
}

/// Notes for everything so far.
fn notes(c: &Chat, window: u32) -> String {
    summary(c, c.lines().len(), "All went well.", &Limits::new(window))
}

#[test]
fn the_last_look_is_at_the_newest_wish() {
    let mut c = chat();
    for _ in 0..8 {
        work(&mut c, "edit", "{}", "ok");
    }
    done(&mut c);
    assert!(last_look(&c).contains("the first request"));
    say(&mut c, "Red is better.\nMake them all red.");
    for _ in 0..8 {
        work(&mut c, "edit", "{}", "ok");
    }
    done(&mut c);
    for forgot in [false, true] {
        if forgot {
            c.push(Line::Cleared { calls: vec![1] }).unwrap();
        }
        let told = last_look(&c);
        assert!(
            told.contains("\"Red is better. Make them all red.\""),
            "{told}"
        );
        assert!(told.contains("Never undo a later wish"), "{told}");
        assert!(told.contains("Earlier requests still hold"), "{told}");
        assert!(!told.contains("the first request"), "{told}");
        assert!(told.starts_with('[') && told.ends_with(']'));
        assert!(weigh(&told) < 150, "{}", weigh(&told));
    }
    // A helper that looks at the work has to know it as well.
    let about = asked(&c);
    assert!(about.starts_with("Red is better.") && about.ends_with(FIRST));
}

/// A long answer came twice, nearly the same, because the model was only told to write a final answer.
#[test]
fn the_last_look_does_not_ask_for_an_answer_that_was_read() {
    for (kind, read) in [
        (Kind::Main, true),
        (Kind::Fork, true),
        // Only the last reply of these is passed on or scored.
        (Kind::Agent, false),
        (Kind::Test, false),
    ] {
        let mut c = chat_of(kind);
        for _ in 0..8 {
            work(&mut c, "edit", "{}", "ok");
        }
        done(&mut c);
        for forgot in [false, true] {
            if forgot {
                c.push(Line::Cleared { calls: vec![1] }).unwrap();
            }
            let told = last_look(&c);
            assert_eq!(told.contains("do not write it again"), read, "{told}");
            assert_eq!(told.contains("complete final answer"), !read, "{told}");
        }
    }
}

/// Pieces such as a file stand before the words of the person, or after the name of a skill.
#[test]
fn the_last_look_names_the_wish_and_not_what_came_with_it() {
    let file = "[file | a.css | src/a.css:12]\n.a { color: red }\n[end]";
    for (said, named) in [
        (
            format!("{file}\n\n{file}\n\nMake it green."),
            "Make it green.",
        ),
        (format!("{file}\nMy comment on it: Too dark."), "Too dark."),
        (
            format!(
                "{file}\nMy comment on it: Dark.\n\n{file}\n\n{file}\nMy comment on it: Big.\n  \n  Very."
            ),
            "Dark. / Big. Very.",
        ),
        (
            format!("{file}\nMy comment on it: Dark.\n\n{file}\n\nBoth, please."),
            "Both, please.",
        ),
        (format!("{file}\n\n{file}"), "a.css"),
        (format!("/look Is it nice?\n\n{file}"), "/look Is it nice?"),
        (format!("{file}\nMy comment on it:  "), "a.css"),
        ("Do:\n\n[ ] this".into(), "Do: [ ] this"),
    ] {
        let mut c = chat();
        say(&mut c, &said);
        for _ in 0..8 {
            work(&mut c, "edit", "{}", "ok");
        }
        done(&mut c);
        let told = last_look(&c);
        assert!(told.contains(&format!("(\"{named}\")")), "{told}");
    }
}

#[test]
fn the_newest_job_stays_whole_after_notes() {
    let mut c = chat();
    say(&mut c, "Look at the menu first.");
    // About 3,000 tokens, more than one message could have before.
    let job: String = (1..=400).map(|n| format!("- rule {n} is kept\n")).collect();
    say(&mut c, &job);
    say(&mut c, "And hurry.");
    let text = notes(&c, 32768);
    for line in job.lines().chain(["Look at the menu first.", "And hurry."]) {
        assert!(
            text.contains(&format!("> {line}\n")) || text.ends_with(line),
            "{line}"
        );
    }
    assert!(text.contains("word for word") && !text.contains("cut here"));
    // In the order in which they were said.
    assert!(text.find("the menu").unwrap() < text.find("rule 1 ").unwrap());
    assert!(text.find("rule 400").unwrap() < text.find("And hurry").unwrap());
}

#[test]
fn what_is_cut_or_left_out_is_named() {
    let mut c = chat();
    say(&mut c, &"An old wish. ".repeat(1000));
    let job: String = (1..=4000).map(|n| format!("- rule {n}\n")).collect();
    say(&mut c, job.trim_end());
    let limits = Limits::new(16384);
    let text = notes(&c, 16384);
    assert!(
        text.contains("- rule 1\n") && text.contains("- rule 4000"),
        "{text}"
    );
    assert!(text.contains("characters are cut here"), "{text}");
    assert!(text.contains("left out: 1."), "{text}");
    assert!(!text.contains("An old wish") && !text.contains("word for word"));
    assert!(weigh(&text) < limits.usable() / 3, "{}", weigh(&text));
}

/// The more is left in the chat, the less room there is for what was said.
#[test]
fn a_full_chat_leaves_less_room() {
    let job = "one two three four five six\n".repeat(800);
    let mut c = chat();
    say(&mut c, &job);
    let upto = c.lines().len();
    let limits = Limits::new(16384);
    let alone = weigh(&summary(&c, upto, "", &limits));
    work(&mut c, "read", "{}", &"word ".repeat(6000));
    let beside = weigh(&summary(&c, upto, "", &limits));
    assert!(beside < alone / 2, "{beside} of {alone}");
    assert!(beside > limits.usable() / 20);
}

#[test]
fn the_skill_in_use_stays_after_notes() {
    let skill = |text: &str| Line::Nudged {
        why: Nudge::Skill,
        text: text.into(),
    };
    let mut c = chat();
    c.push(skill("[Skill one.]\nLook twice.")).unwrap();
    work(&mut c, "read", "{}", "x");
    assert!(notes(&c, 16384).contains("Look twice."));
    // The model chose this one itself, and then read another file of it.
    work(
        &mut c,
        "skill",
        r#"{"name":"two"}"#,
        "[Skill two.]\nCut once.",
    );
    work(
        &mut c,
        "skill",
        r#"{"name":"two","file":"a.md"}"#,
        "Only an example.",
    );
    let text = notes(&c, 16384);
    assert!(text.contains("Cut once."), "{text}");
    assert!(!text.contains("Look twice.") && !text.contains("Only an example."));
    // A newer one that is still in the chat takes its place.
    let upto = c.lines().len();
    c.push(skill("[Skill three.]")).unwrap();
    let text = summary(&c, upto, "", &Limits::new(16384));
    assert!(!text.contains("Cut once."));
}

/// "Go on" is the newest message then, and the job is the one before.
#[test]
fn a_long_skill_does_not_push_out_the_job() {
    let mut c = chat();
    let job: String = (1..=100).map(|n| format!("- rule {n} is kept\n")).collect();
    say(&mut c, &job);
    c.push(Line::Nudged {
        why: Nudge::Skill,
        text: format!("[Skill.]\n{}", "step ".repeat(6000)),
    })
    .unwrap();
    work(&mut c, "read", "{}", "x");
    say(&mut c, "Go on.");
    let text = notes(&c, 16384);
    assert!(text.contains("- rule 1 is") && text.contains("- rule 100 is"));
    assert!(text.contains("[Skill.]") && text.contains("Go on."));
    // It gets all the room that nobody else needs.
    let most = Limits::new(16384).usable() / 5;
    assert!(weigh(&text) > most, "{}", weigh(&text));
}

/// Notes cost a long reply and lose more than old results do. A long message must not make them the rule.
#[test]
fn a_long_message_does_not_lead_to_notes_all_the_time() {
    let limits = Limits::new(16384);
    let mut c = chat();
    // As long as the real one with its tools.
    c.push(Line::Head {
        system: "rule ".repeat(800),
        tools: vec![],
    })
    .unwrap();
    say(&mut c, &"wish ".repeat(2400));
    let (mut asks, mut sums) = (0, 0);
    while asks < 60 {
        match next(&c, &limits, false) {
            Next::Ask { .. } => {
                asks += 1;
                work(&mut c, "read", &format!("[{asks}]"), &"word ".repeat(300));
            }
            Next::Clear(calls) => c.push(Line::Cleared { calls }).unwrap(),
            Next::Sum { upto, .. } => {
                sums += 1;
                let text = summary(&c, upto, &"note ".repeat(600), &limits);
                c.push(Line::Summed { upto, text }).unwrap();
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(sums <= 3, "{sums}");
}

/// The instructions that the model works by are not an old result.
#[test]
fn the_skill_in_use_is_not_cleared() {
    let limits = Limits::new(16384);
    let mut c = chat();
    for name in ["one", "two"] {
        let arguments = format!("{{\"name\":\"{name}\"}}");
        work(&mut c, "skill", &arguments, &"step ".repeat(200));
    }
    let gone = loop {
        match next(&c, &limits, false) {
            Next::Ask { .. } => work(&mut c, "read", "{}", &"word ".repeat(1000)),
            Next::Clear(calls) => break calls,
            other => panic!("{other:?}"),
        }
    };
    // The one before it has done its work.
    assert!(gone.contains(&1) && !gone.contains(&2), "{gone:?}");
    // If nothing else helps, it goes as well.
    c.push(Line::Cleared { calls: gone }).unwrap();
    let Next::Clear(rest) = next(&c, &limits, true) else {
        panic!()
    };
    assert!(rest.contains(&2), "{rest:?}");
}

/// Long messages, a skill and long instructions in small windows: there is always room to go on.
#[test]
fn what_stays_after_notes_never_fills_the_window() {
    for window in [8192, 16384, 32768] {
        let limits = Limits::new(window);
        let mut c = Chat::new(
            Instruction::new("first ".repeat(200)).unwrap(),
            About::default(),
        );
        c.push(Line::Head {
            system: "rule ".repeat(1500),
            tools: vec![],
        })
        .unwrap();
        c.push(Line::Nudged {
            why: Nudge::Skill,
            text: "step ".repeat(1000),
        })
        .unwrap();
        let (mut asks, mut makes_room) = (0, 0);
        while asks < 60 {
            match next(&c, &limits, false) {
                Next::Ask { request, .. } => {
                    asks += 1;
                    assert!(size(&c, &request) + 512 <= window);
                    if asks % 10 == 5 {
                        say(&mut c, &format!("{asks} {}", "wish ".repeat(1500)));
                    }
                    work(&mut c, "read", &format!("[{asks}]"), &"word ".repeat(300));
                }
                Next::Clear(calls) => {
                    makes_room += 1;
                    c.push(Line::Cleared { calls }).unwrap();
                }
                Next::Sum { upto, .. } => {
                    makes_room += 1;
                    let text = summary(&c, upto, &"note ".repeat(300), &limits);
                    c.push(Line::Summed { upto, text }).unwrap();
                }
                other => panic!("{window}: {other:?} after {asks}"),
            }
        }
        // The smallest one has hardly any room beside wishes as long as these.
        assert!(
            window == 8192 || makes_room <= 30,
            "{window}: {makes_room} times for {asks}"
        );
    }
}

/// The app told a helper who it is. That holds until the end.
#[test]
fn a_helper_with_a_copy_of_the_chat_stays_a_helper() {
    let mut c = chat();
    c.push(Line::Nudged {
        why: Nudge::Handed,
        text: "[You are now a helper.]".into(),
    })
    .unwrap();
    say(&mut c, "Count the buttons.");
    work(&mut c, "read", "{}", "x");
    let text = notes(&c, 16384);
    let (role, task) = (text.find("now a helper"), text.find("> Count the buttons."));
    assert!(role.is_some() && role < task, "{text}");
}

/// Plays reads of one size until results went a few times, and writes down what happens: `t`old, `a`sked, `c`leared.
fn play(window: u32, words: usize) -> String {
    let limits = Limits::new(window);
    let mut c = chat();
    let mut seen = String::new();
    while seen.matches('c').count() < 4 && seen.len() < 100 {
        match next(&c, &limits, false) {
            Next::Ask { .. } => {
                seen.push('a');
                let id = c.next_id();
                let call = Call {
                    id,
                    tool: "read".into(),
                    arguments: format!("{{\"n\":{id}}}"),
                };
                c.push(Line::Replied {
                    text: String::new(),
                    thinking: String::new(),
                    calls: vec![call],
                    usage: None,
                })
                .unwrap();
            }
            Next::Run(calls) => {
                let mut text = "word ".repeat(words);
                if soon_full(&c, &limits, calls[0].id, &text, &[]) {
                    seen.push('t');
                    text.push_str(SOON);
                }
                c.push(Line::Answered {
                    call: calls[0].id,
                    ok: true,
                    text,
                    pictures: Vec::new(),
                })
                .unwrap();
            }
            Next::Clear(calls) => {
                seen.push('c');
                c.push(Line::Cleared { calls }).unwrap();
            }
            _ => break,
        }
    }
    seen
}

#[test]
fn the_model_hears_of_it_one_reply_before_results_go() {
    for (window, words) in [(8192, 500), (16384, 700), (32768, 2800), (131_072, 9000)] {
        let seen = play(window, words);
        for what in ["tac", "t", "c"] {
            assert_eq!(seen.matches(what).count(), 4, "{window}: {seen}");
        }
    }
}

/// A chat in which the model has just heard that results will go.
fn told(limits: &Limits) -> Chat {
    let mut c = chat();
    loop {
        let id = c.next_id();
        c.push(asks_to_read(id)).unwrap();
        let mut text = "word ".repeat(1000);
        let told = soon_full(&c, limits, id, &text, &[]);
        if told {
            text.push_str(SOON);
        }
        c.push(Line::Answered {
            call: id,
            ok: true,
            text,
            pictures: Vec::new(),
        })
        .unwrap();
        if told {
            return c;
        }
    }
}

fn asks_to_read(id: u32) -> Line {
    Line::Replied {
        text: String::new(),
        thinking: String::new(),
        calls: vec![Call {
            id,
            tool: "read".into(),
            arguments: "{}".into(),
        }],
        usage: None,
    }
}

/// The person stops it or the server goes away at that very moment, and then it goes on.
#[test]
fn a_stop_does_not_take_the_reply_in_which_facts_are_saved() {
    let limits = Limits::new(16384);
    for why in [Why::Person, Why::Server] {
        let mut c = told(&limits);
        c.push(Line::Cut {
            text: "The".into(),
            why,
        })
        .unwrap();
        c.push(Line::Continued).unwrap();
        assert!(matches!(next(&c, &limits, false), Next::Ask { .. }));
        done(&mut c);
        say(&mut c, "And now?");
        assert!(matches!(next(&c, &limits, false), Next::Clear(_)));
    }
}

/// What goes before the next request takes no room from the results that come now.
#[test]
fn there_is_room_to_read_while_results_are_about_to_go() {
    let limits = Limits::new(16384);
    let mut c = told(&limits);
    let id = c.next_id();
    c.push(asks_to_read(id)).unwrap();
    let room = reading_room(&c, &limits);
    assert_eq!(room, reading_room(&chat(), &limits));
    let text = "word ".repeat(room / 5);
    c.push(Line::Answered {
        call: id,
        ok: true,
        text,
        pictures: Vec::new(),
    })
    .unwrap();
    let Next::Clear(calls) = next(&c, &limits, false) else {
        panic!()
    };
    c.push(Line::Cleared { calls }).unwrap();
    assert!(matches!(next(&c, &limits, false), Next::Ask { .. }));
}

#[test]
fn nobody_is_warned_when_nothing_would_go() {
    let limits = Limits::new(16384);
    let mut c = chat();
    // Three quarters full, but with words and not with results.
    for _ in 0..4 {
        say(&mut c, &"word ".repeat(1600));
        done(&mut c);
    }
    say(&mut c, "Go on.");
    work(&mut c, "read", "{}", "x");
    let id = c.next_id();
    let call = Call {
        id,
        tool: "read".into(),
        arguments: "{}".into(),
    };
    c.push(Line::Replied {
        text: String::new(),
        thinking: String::new(),
        calls: vec![call],
        usage: None,
    })
    .unwrap();
    assert!(!soon_full(&c, &limits, id, "x", &[]));
}

/// Servers know the beginning of a chat again only if not one letter of it changes.
#[test]
fn without_notes_a_request_is_what_was_written() {
    let mut c = chat();
    work(&mut c, "read", "{}", "x");
    say(&mut c, "Red is better.");
    let sent = request(&c);
    assert_eq!(sent.system, "You are a test.");
    assert!(matches!(&sent.messages[0], Message::User(text) if text == FIRST));
    assert!(matches!(&sent.messages[2], Message::Result { text, .. } if text == "x"));
    assert!(matches!(&sent.messages[3], Message::User(text) if text == "Red is better."));
    assert_eq!(sent.messages.len(), 4);
}
