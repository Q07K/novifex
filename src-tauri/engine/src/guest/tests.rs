//! Whole runs with a small program that speaks like the real ones, through the same door the app uses.

use crate::desk::Desk;
use crate::testing::Temp;
use novifex_wire::chat::{self, Ask, Command as C, Item, Mode, Start, State, Verdict, What, When};
use novifex_wire::{Answer, Command, Event};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const BOTH: [&str; 2] = ["codex", "claude"];

struct Try {
    desk: Desk,
    events: Receiver<Event>,
    work: Temp,
    home: Temp,
    program: &'static str,
}

fn open(home: &Temp) -> (Desk, Receiver<Event>) {
    let (send, events) = channel();
    let desk = Desk::open(home.path().into(), move |e| drop(send.send(e)));
    (desk, events)
}

/// Puts the stand-in where only tests look for programs.
fn install(home: &Temp, program: &str) {
    home.write("bin/fake.mjs", include_str!("fake.mjs"));
    if cfg!(windows) {
        let start = format!("@node \"%~dp0fake.mjs\" {program} %*\r\n");
        return home.write(&format!("bin/{program}.cmd"), &start);
    }
    let start = format!("#!/bin/sh\nexec node \"$(dirname \"$0\")/fake.mjs\" {program} \"$@\"\n");
    home.write(&format!("bin/{program}"), &start);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let file = home.path().join("bin").join(program);
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

impl Try {
    fn new(program: &'static str) -> Self {
        let (work, home) = (Temp::new(), Temp::new());
        install(&home, program);
        let (desk, events) = open(&home);
        Self {
            desk,
            events,
            work,
            home,
            program,
        }
    }

    fn chat(&self, command: C) -> Result<Answer, String> {
        self.desk.order(Command::Chat(command))
    }

    fn start(&self, text: &str, mode: Mode) -> String {
        started(self.chat(C::Start(Start {
            folder: self.work.path().to_string_lossy().into(),
            text: text.into(),
            guest: Some(self.program.into()),
            mode: Some(mode),
            ..Start::default()
        })))
    }

    fn send(&self, chat: &str, text: &str, when: When) {
        let (chat, text) = (chat.into(), text.into());
        self.chat(C::Send {
            chat,
            text,
            when,
            seen: None,
            pictures: Vec::new(),
        })
        .unwrap();
    }

    fn until<T>(&self, pick: impl Fn(&Event) -> Option<T>) -> T {
        loop {
            let event = self
                .events
                .recv_timeout(Duration::from_secs(40))
                .expect("the event never came");
            if let Some(found) = pick(&event) {
                return found;
            }
        }
    }

    fn until_state(&self, id: &str, state: State) {
        self.until(|e| {
            matches!(e, Event::Chat(chat::Event::Card(c)) if c.id == id && c.state == state)
                .then_some(())
        });
    }

    fn until_notice(&self) -> String {
        self.until(|e| match e {
            Event::Notice { text } => Some(text.clone()),
            _ => None,
        })
    }

    fn until_asked(&self) -> Ask {
        self.until(|e| match e {
            Event::Chat(chat::Event::Ask(ask)) => Some(ask.clone()),
            _ => None,
        })
    }

    fn decide(&self, ask: &Ask, verdict: Verdict, note: &str) {
        let (ask, note) = (ask.id.clone(), note.into());
        self.chat(C::Decide { ask, verdict, note }).unwrap();
    }

    fn items(&self, id: &str) -> Vec<Item> {
        match self.chat(C::Open { chat: id.into() }) {
            Ok(Answer::Chat(chat::Answer::Chat(view))) => view.items,
            other => panic!("{other:?}"),
        }
    }

    /// The chat as short lines.
    fn told(&self, id: &str) -> Vec<String> {
        let short = |item: Item| match item.what {
            What::Said { text, .. } => format!("said {text}"),
            What::Replied { text, calls, .. } => {
                let calls: Vec<_> = calls.iter().map(|c| format!("[{}]", c.title)).collect();
                format!("{text}{}", calls.concat())
            }
            What::Answered { ok, text, .. } => format!("{ok} {text}"),
            What::Cut { text, why } => format!("cut {why} {text}"),
            What::Failed { reason, .. } => format!("failed {reason}"),
            other => format!("{other:?}"),
        };
        self.items(id).into_iter().map(short).collect()
    }

    fn last(&self, id: &str) -> String {
        self.told(id).pop().unwrap()
    }

    /// How often the program was started to work.
    fn runs(&self) -> usize {
        self.home.read("starts").lines().count()
    }

    fn wait_for_file(&self, name: &str) {
        let since = Instant::now();
        while !self.work.path().join(name).exists() {
            assert!(since.elapsed() < Duration::from_secs(30), "no {name}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn started(answer: Result<Answer, String>) -> String {
    match answer {
        Ok(Answer::Chat(chat::Answer::Started { chat })) => chat,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_chat_changes_a_file_after_asking_and_ends() {
    for program in BOTH {
        let t = Try::new(program);
        let id = t.start(
            "think hm\nsay I write it.\nwrite a.txt hello\nsay All done.",
            Mode::Ask,
        );
        let ask = t.until_asked();
        assert_eq!(ask.title, "Write a.txt");
        assert!(ask.detail.contains("hello"), "{}", ask.detail);
        assert!(!t.work.path().join("a.txt").exists());
        t.decide(&ask, Verdict::Once, "");
        t.until_state(&id, State::Idle);
        assert_eq!(t.work.read("a.txt"), "hello\n");
        let told = t.told(&id);
        assert_eq!(told[1], "I write it.[Write a.txt]", "{told:?}");
        assert!(told[2].starts_with("true "));
        assert_eq!(told[3], "All done.");
        assert_eq!(told.len(), 4);
        let thought =
            |i: &Item| matches!(&i.what, What::Replied { thinking, .. } if thinking == "hm");
        assert!(t.items(&id).iter().any(thought));
        let Ok(Answer::Chat(chat::Answer::Chat(view))) = t.chat(C::Open { chat: id }) else {
            panic!()
        };
        assert_eq!((view.meter.used, view.meter.window), (1200, 9000));
        // It makes room by its own rules.
        assert_eq!((view.meter.clears_at, view.meter.sums_at), (0, 0));
        assert_eq!(view.card.guest.as_deref(), Some(program));
    }
}

#[test]
fn no_and_always_reach_the_program() {
    for program in BOTH {
        let t = Try::new(program);
        let text = "write a.txt 1\nwrite b.txt 1\nwrite b.txt 2\nsay Done.";
        let id = t.start(text, Mode::Ask);
        t.decide(&t.until_asked(), Verdict::No, "use b.txt");
        let ask = t.until_asked();
        assert_eq!(ask.title, "Write b.txt");
        assert_eq!(ask.always, ["changing b.txt"]);
        t.decide(&ask, Verdict::Always, "");
        t.until_state(&id, State::Idle);
        assert!(!t.work.path().join("a.txt").exists());
        assert_eq!(t.work.read("b.txt"), "2\n");
        let told = t.told(&id);
        assert_eq!(
            told[2], "false [The user did not allow this and says: use b.txt]",
            "{told:?}"
        );
    }
}

#[test]
fn always_does_not_cover_the_same_command_without_its_sandbox() {
    for program in BOTH {
        let t = Try::new(program);
        let id = t.start(
            "run a.txt\nrun a.txt\nbeyond a.txt\nbeyond a.txt\nrun a.txt\nsay Done.",
            Mode::Ask,
        );
        let first = t.until_asked();
        assert_eq!(first.always, ["only this same command"]);
        t.decide(&first, Verdict::Always, "");
        // The second one is covered. The third one asks, and offers nothing for later.
        for _ in 0..2 {
            let beyond = t.until_asked();
            assert_eq!(beyond.title, first.title);
            assert_eq!(beyond.always, [""; 0]);
            t.decide(&beyond, Verdict::Always, "");
        }
        t.until_state(&id, State::Idle);
        assert_eq!(t.last(&id), "Done.");
    }
}

#[test]
fn two_calls_at_once_become_one_step_and_both_are_asked_about() {
    for program in BOTH {
        let t = Try::new(program);
        let id = t.start("both a.txt b.txt\nsay Done.", Mode::Ask);
        t.decide(&t.until_asked(), Verdict::Once, "");
        t.decide(&t.until_asked(), Verdict::No, "");
        t.until_state(&id, State::Idle);
        let told = t.told(&id);
        assert_eq!(told[1], "[Run grow a.txt][Run grow b.txt]", "{told:?}");
        let ended = |start: &str| told.iter().filter(|l| l.starts_with(start)).count();
        assert_eq!((ended("true"), ended("false")), (1, 1), "{told:?}");
        assert_eq!(told.last().unwrap(), "Done.");
    }
}

#[test]
fn stop_leaves_nothing_running() {
    for program in BOTH {
        let t = Try::new(program);
        let id = t.start("say I start it.\nrun long.txt", Mode::All);
        t.wait_for_file("long.txt");
        let since = Instant::now();
        t.chat(C::Stop { chat: id.clone() }).unwrap();
        t.until_state(&id, State::Stopped);
        assert!(since.elapsed() < Duration::from_secs(3));
        let size = t.work.read("long.txt").len();
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(t.work.read("long.txt").len(), size, "it still runs");
        let told = t.told(&id);
        assert!(
            told[2].starts_with("false ") && told[2].contains("[The user stopped"),
            "{program} {told:?}"
        );
        assert!(told[3].starts_with("cut person"));
        // A question that is open goes away too.
        let id = t.start("write a.txt x", Mode::Ask);
        t.until_asked();
        t.chat(C::Stop { chat: id.clone() }).unwrap();
        t.until_state(&id, State::Stopped);
    }
}

#[test]
fn a_restart_of_the_engine_goes_on_in_the_same_session() {
    for program in BOTH {
        let mut t = Try::new(program);
        let id = t.start("say One.", Mode::All);
        t.until_state(&id, State::Idle);
        t.desk.close();
        (t.desk, t.events) = open(&t.home);
        t.send(&id, "heard", When::After);
        t.until_state(&id, State::Idle);
        assert_eq!(t.last(&id), "heard [\"say One.\",\"heard\"]");
    }
}

#[test]
fn a_program_gets_its_own_commands() {
    for program in BOTH {
        let t = Try::new(program);
        t.home.write("skills/check/SKILL.md", "Look twice.");
        let id = t.start(&format!("/{program}:check a\nsay One."), Mode::All);
        t.until_state(&id, State::Idle);
        t.send(&id, &format!("/{program}:check b\nsay Two."), When::After);
        t.until_state(&id, State::Idle);
        t.send(&id, "/other:check c\nsay Three.", When::After);
        t.until_state(&id, State::Idle);
        t.send(&id, "/check d\nsay Four.", When::After);
        t.until_state(&id, State::Idle);
        t.send(&id, "heard", When::After);
        t.until_state(&id, State::Idle);
        let heard = t.last(&id);
        for text in [
            "[\"/check a\\n",
            "\"/check b\\n",
            "\"/other:check c\\n",
            "\"/check d\\n",
        ] {
            assert!(heard.contains(text), "{text} is not in {heard}");
        }
        assert_eq!(heard.matches("Look twice.").count(), 1, "{heard}");
        assert!(
            t.told(&id)
                .contains(&format!("said /{program}:check b\nsay Two."))
        );
    }
}

#[test]
fn a_changed_past_starts_a_new_session_with_the_story() {
    for program in BOTH {
        let t = Try::new(program);
        let id = t.start("write a.txt x\nsay One.", Mode::All);
        t.until_state(&id, State::Idle);
        t.send(&id, "say Two.", When::After);
        t.until_state(&id, State::Idle);
        let line = |text: &str| {
            let is = |i: &&Item| matches!(&i.what, What::Said { text: t, .. } | What::Replied { text: t, .. } if t == text);
            t.items(&id).iter().find(is).unwrap().line
        };
        let fork = started(t.chat(C::Fork {
            chat: id.clone(),
            line: line("One."),
        }));
        t.send(&fork, "heard", When::After);
        t.until_state(&fork, State::Reading);
        t.until_state(&fork, State::Idle);
        let heard = t.last(&fork);
        assert!(heard.contains("User: write a.txt x"), "{program} {heard}");
        assert!(heard.contains("[Write a.txt]") && heard.contains("You: One."));
        assert!(!heard.contains("Two."), "{heard}");

        let side = started(t.chat(C::Side {
            chat: id.clone(),
            text: "heard\nmode".into(),
            pictures: Vec::new(),
        }));
        t.until_state(&side, State::Idle);
        assert!(t.told(&side).iter().any(|l| l.contains("Two.")));
        let mode = t.last(&side);
        assert!(mode.contains("never readOnly") || mode.contains("dontAsk Read,Grep"));

        let command = C::Resend {
            chat: id.clone(),
            line: line("say Two."),
            text: "heard".into(),
            files: false,
            pictures: Vec::new(),
        };
        t.chat(command).unwrap();
        t.until_state(&id, State::Idle);
        let heard = t.last(&id);
        assert!(
            heard.contains("You: One.") && !heard.contains("Two."),
            "{heard}"
        );
        // From here on it is the new session.
        t.send(&id, "heard", When::After);
        t.until_state(&id, State::Idle);
        let heard = t.last(&id);
        assert_eq!(heard.matches("You: One.").count(), 1);
        assert!(heard.ends_with(",\"heard\"]"), "{heard}");
    }
}

#[test]
fn a_session_that_is_gone_is_replaced() {
    for program in BOTH {
        let t = Try::new(program);
        let id = t.start("say One.", Mode::All);
        t.until_state(&id, State::Idle);
        std::fs::remove_dir_all(t.home.path().join("sessions")).unwrap();
        t.send(&id, "heard", When::After);
        assert!(t.until_notice().contains("no longer has this conversation"));
        t.until_state(&id, State::Idle);
        assert!(t.last(&id).contains("You: One."));
    }
}

#[test]
fn messages_reach_it_while_it_works_and_afterwards() {
    for program in BOTH {
        let t = Try::new(program);
        let id = t.start("run a.txt\nsay One.", Mode::All);
        t.wait_for_file("a.txt");
        t.send(&id, "say Now.", When::Now);
        t.send(&id, "say Later.", When::After);
        t.until_state(&id, State::Idle);
        let told = t.told(&id);
        let place = |text: &str| {
            let place = told.iter().position(|l| l == text);
            place.unwrap_or_else(|| panic!("no {text} in {told:?}"))
        };
        assert!(place("Now.") < place("said say Later."), "{told:?}");
        assert!(place("said say Later.") < place("Later."));
        assert_eq!(t.runs(), 1);
    }
    // This program may keep a message for a turn of its own.
    let t = Try::new("claude");
    let id = t.start("run a.txt\nsay One.", Mode::All);
    t.wait_for_file("a.txt");
    t.send(&id, "late say Two.", When::Now);
    // On a busy computer the first turn may be over before the message is there. It must not get lost then either.
    while t.last(&id) != "Two." {
        t.until_state(&id, State::Idle);
    }
}

#[test]
fn the_permission_mode_is_passed_on() {
    let modes = |program| {
        let t = Try::new(program);
        [Mode::Look, Mode::Ask, Mode::All].map(|mode| {
            let id = t.start("mode", mode);
            t.until_state(&id, State::Idle);
            t.last(&id)
        })
    };
    assert_eq!(
        modes("codex"),
        [
            "mode never readOnly",
            "mode untrusted workspaceWrite",
            "mode never dangerFullAccess"
        ]
    );
    assert_eq!(
        modes("claude"),
        [
            "mode dontAsk Read,Grep,Glob,WebFetch,WebSearch every",
            "mode default all every",
            "mode bypassPermissions all every"
        ]
    );
}

#[test]
fn a_change_of_mode_counts_at_once_where_that_is_possible() {
    let change = |t: &Try, from, to| {
        let _ = std::fs::remove_file(t.work.path().join("a.txt"));
        let id = t.start("run a.txt\nwrite b.txt x\nsay Done.\nmode", from);
        t.wait_for_file("a.txt");
        let (chat, mode) = (id.clone(), to);
        t.chat(C::SetMode { chat, mode }).unwrap();
        id
    };
    for program in BOTH {
        // The command that runs already may finish.
        let t = Try::new(program);
        let id = change(&t, Mode::All, Mode::Ask);
        let ask = t.until_asked();
        assert_eq!(ask.title, "Write b.txt");
        t.decide(&ask, Verdict::No, "");
        t.until_state(&id, State::Idle);
        assert!(!t.work.path().join("b.txt").exists());
        let mode = t.last(&id);
        assert!(
            mode.contains("untrusted") || mode.contains("default"),
            "{mode}"
        );
        assert!(t.told(&id).contains(&"true growing".to_string()));
        assert_eq!(t.runs(), 1);
        // Nothing may change any more.
        let id = change(&t, Mode::All, Mode::Look);
        t.until_state(&id, State::Idle);
        assert!(!t.work.path().join("b.txt").exists());
    }
    for program in BOTH {
        let t = Try::new(program);
        let id = t.start("write a.txt x\nwrite b.txt x\nsay Done.", Mode::Ask);
        let ask = t.until_asked();
        let (chat, mode) = (id.clone(), Mode::All);
        t.chat(C::SetMode { chat, mode }).unwrap();
        t.decide(&ask, Verdict::Once, "");
        t.until_state(&id, State::Idle);
        assert_eq!(t.work.read("b.txt"), "x\n");
    }
}

#[test]
fn what_a_folder_brings_is_only_used_after_a_yes() {
    let t = Try::new("claude");
    t.work.write(".claude/settings.json", "{}");
    let id = t.start("mode", Mode::Ask);
    let ask = t.until_asked();
    assert!(ask.detail.contains(".claude"), "{}", ask.detail);
    t.decide(&ask, Verdict::No, "");
    t.until_state(&id, State::Idle);
    assert_eq!(t.last(&id), "mode default all user");
    // The answer holds for this chat, also when it may do everything.
    let (chat, mode) = (id.clone(), Mode::All);
    t.chat(C::SetMode { chat, mode }).unwrap();
    t.send(&id, "mode", When::After);
    t.until_state(&id, State::Idle);
    assert_eq!(t.last(&id), "mode bypassPermissions all user");
    let id = t.start("mode", Mode::Ask);
    t.decide(&t.until_asked(), Verdict::Once, "");
    t.until_state(&id, State::Idle);
    assert_eq!(t.last(&id), "mode default all every");
    let id = t.start("mode", Mode::Look);
    t.until_state(&id, State::Idle);
    assert!(t.last(&id).ends_with(" user"));
}

#[test]
fn every_trouble_gives_a_sentence() {
    let cases = [
        ("signed out", "say x", "is not signed in"),
        (
            "dies",
            "say x",
            "(exit code 7). It said: ERROR the disk is full",
        ),
        ("hangs", "say x", "did not begin within"),
        ("rubbish", "say x", "does not understand"),
        ("newer", "say x", "does not understand"),
        (
            "",
            "say Half.\ndie",
            "ended before it was done (exit code 5)",
        ),
        ("", "fail No credit left.", "No credit left."),
        ("", "hang", "has said nothing for"),
    ];
    let try_one = |program, (trouble, text, why): (&str, &str, &str)| {
        let t = Try::new(program);
        t.home.write("trouble", trouble);
        let id = t.start(text, Mode::All);
        t.until_state(&id, State::Failed);
        let last = t.last(&id);
        assert!(
            last.starts_with("failed ") && last.contains(why),
            "{program} {trouble}: {last}"
        );
        // It never tries again by itself, but the person can.
        assert_eq!(t.runs(), 1);
        if trouble == "dies" {
            t.home.write("trouble", "");
            t.chat(C::Continue {
                chat: id.clone(),
                hide: false,
            })
            .unwrap();
            t.until_state(&id, State::Idle);
            assert_eq!(t.last(&id), "x");
        }
    };
    // These only wait, so they do it side by side.
    let (slow, quick): (Vec<_>, Vec<_>) = cases
        .into_iter()
        .partition(|c| c.0 == "hangs" || c.1 == "hang");
    std::thread::scope(|threads| {
        for program in BOTH {
            for &case in &slow {
                threads.spawn(move || try_one(program, case));
            }
            for &case in &quick {
                try_one(program, case);
            }
        }
    });
}

#[test]
fn a_program_gets_the_pictures() {
    for program in BOTH {
        let t = Try::new(program);
        let picture = || {
            let base64 = crate::pictures::tests::png(8, 8);
            match t.chat(C::AddPicture { base64 }) {
                Ok(Answer::Chat(chat::Answer::Added(picture))) => vec![picture.name],
                other => panic!("{other:?}"),
            }
        };
        let id = started(t.chat(C::Start(Start {
            folder: t.work.path().to_string_lossy().into(),
            text: "say One.".into(),
            guest: Some(program.into()),
            mode: Some(Mode::All),
            pictures: picture(),
            ..Start::default()
        })));
        t.until_state(&id, State::Idle);
        let send = |text: &str, pictures| {
            let (chat, text, when, seen) = (id.clone(), text.into(), When::Now, None);
            t.chat(C::Send {
                chat,
                text,
                when,
                seen,
                pictures,
            })
            .unwrap();
            t.until_state(&id, State::Idle);
        };
        send("say Two.", picture());
        send("heard", Vec::new());
        let told = t.told(&id).join("\n");
        let heard = r#"heard ["[image]\nsay One.","[image]\nsay Two.","heard"]"#;
        assert!(told.contains(heard), "{told}");
    }
}

/// The program remembers a picture that its model refused, so it has to begin anew without it.
#[test]
fn a_program_goes_on_without_the_pictures() {
    for program in BOTH {
        let t = Try::new(program);
        let base64 = crate::pictures::tests::png(8, 8);
        let Ok(Answer::Chat(chat::Answer::Added(picture))) = t.chat(C::AddPicture { base64 })
        else {
            panic!("no picture")
        };
        let id = started(t.chat(C::Start(Start {
            folder: t.work.path().to_string_lossy().into(),
            text: "say One.".into(),
            guest: Some(program.into()),
            mode: Some(Mode::All),
            pictures: vec![picture.name.clone()],
            ..Start::default()
        })));
        t.until_state(&id, State::Idle);
        let send = |text: &str, pictures| C::Send {
            chat: id.clone(),
            text: text.into(),
            when: When::Now,
            seen: None,
            pictures,
        };
        t.home.write("trouble", "dies");
        t.chat(send("say Two.", vec![picture.name.clone()]))
            .unwrap();
        t.until_state(&id, State::Failed);
        t.home.write("trouble", "");
        let on = C::Continue {
            chat: id.clone(),
            hide: true,
        };
        t.chat(on).unwrap();
        t.until_state(&id, State::Idle);
        t.chat(send("heard", Vec::new())).unwrap();
        t.until_state(&id, State::Idle);
        let heard = t.last(&id);
        assert!(!heard.contains("[image]"), "{heard}");
        assert!(heard.contains("You: One."), "{heard}");
        assert_eq!(
            heard.matches(novifex_rules::context::UNSEEN).count(),
            2,
            "{heard}"
        );
    }
}

#[test]
fn says_which_programs_can_be_used() {
    let home = Temp::new();
    let look = || super::list(home.path());
    let problem = |n: usize| look()[n].problem.clone().unwrap_or_default();
    assert!(look().iter().all(|g| g.version.is_none()));
    assert!(problem(0).starts_with("Codex CLI was not found"));
    BOTH.iter().for_each(|p| install(&home, p));
    for (guest, title) in look().iter().zip(["Codex CLI", "Claude Code"]) {
        assert_eq!(guest.title, title);
        assert_eq!(guest.version.as_deref(), Some("9.8.7"));
        assert_eq!(guest.problem, None);
    }
    home.write("trouble", "signed out");
    assert!(problem(0).contains("run \"codex login\""));
    assert!(problem(1).contains("run \"claude auth login\""));
    home.write("trouble", "broken");
    assert!(problem(1).contains("does not start (exit code 3)"));
}

#[test]
fn a_program_that_is_gone_is_a_reason_not_a_crash() {
    let t = Try::new("codex");
    std::fs::remove_dir_all(t.home.path().join("bin")).unwrap();
    let id = t.start("say x", Mode::Ask);
    t.until_state(&id, State::Failed);
    assert!(t.last(&id).contains("was not found on this computer"));
}

#[test]
fn what_waited_through_a_stop_reaches_it_in_order() {
    for program in BOTH {
        let t = Try::new(program);
        let id = t.start("say I start it.\nrun long.txt", Mode::All);
        t.wait_for_file("long.txt");
        t.send(&id, "say One.", When::After);
        t.chat(C::Stop { chat: id.clone() }).unwrap();
        t.until_state(&id, State::Stopped);
        t.send(&id, "say Two.", When::Now);
        t.until_state(&id, State::Idle);
        let told = t.told(&id);
        let place = |what: &str| told.iter().position(|line| line == what);
        assert!(place("said say One.") < place("said say Two."));
        assert!(told.last().unwrap().contains("Two."), "{told:?}");
    }
}

#[test]
fn what_it_does_before_it_takes_the_message_is_not_the_end() {
    for trouble in ["", "older"] {
        let t = Try::new("claude");
        t.home.write("trouble", trouble);
        let id = t.start("behind\nsay One.", Mode::All);
        t.until_state(&id, State::Idle);
        t.send(&id, "write a.txt x\nsay Two.", When::After);
        t.until_state(&id, State::Idle);
        let told = t.told(&id);
        assert!(told.contains(&"[Write a.txt]".to_string()), "{told:?}");
        assert_eq!(told.last().unwrap(), "Two.", "{trouble}: {told:?}");
    }
}

#[test]
fn a_program_that_ends_before_it_takes_the_message_is_a_failure() {
    let t = Try::new("claude");
    let id = t.start("behind\nsay One.", Mode::All);
    t.until_state(&id, State::Idle);
    t.home.write("trouble", "deaf");
    t.send(&id, "say Two.", When::After);
    t.until_state(&id, State::Failed);
    assert!(t.last(&id).contains("ended before it was done"));
    t.home.write("trouble", "");
    t.chat(C::Continue {
        chat: id.clone(),
        hide: false,
    })
    .unwrap();
    t.until_state(&id, State::Idle);
    assert_eq!(t.last(&id), "Two.");
}

#[test]
fn a_message_that_it_never_took_waits_again() {
    for end in ["run long.txt", "die"] {
        let t = Try::new("claude");
        let id = t.start(&format!("run a.txt\nsay One.\n{end}"), Mode::All);
        t.wait_for_file("a.txt");
        t.send(&id, "late say Two.", When::Now);
        if end == "die" {
            t.until_state(&id, State::Failed);
            t.chat(C::Continue {
                chat: id.clone(),
                hide: false,
            })
            .unwrap();
        } else {
            t.wait_for_file("long.txt");
            t.chat(C::Stop { chat: id.clone() }).unwrap();
            t.until_state(&id, State::Stopped);
            t.send(&id, "say Three.", When::After);
        }
        t.until_state(&id, State::Idle);
        let told = t.told(&id);
        assert!(told.contains(&"Two.".to_string()), "{end}: {told:?}");
    }
}

#[test]
fn what_it_begins_by_itself_is_part_of_the_answer() {
    let t = Try::new("claude");
    let id = t.start("wakes\nsay One.", Mode::All);
    t.until_state(&id, State::Idle);
    assert_eq!(t.last(&id), "The command has ended.");
}

#[test]
fn a_command_in_the_background_ends_with_the_answer() {
    for program in BOTH {
        let t = Try::new(program);
        let id = t.start("behind\nsay One.", Mode::All);
        t.until_state(&id, State::Idle);
        let told = t.told(&id);
        assert!(
            told[2].contains("stopped when this answer ends"),
            "{told:?}"
        );
        assert_eq!(told.last().unwrap(), "One.");
        // It would go on by itself as soon as that command ends.
        std::thread::sleep(Duration::from_millis(600));
        assert!(!t.work.path().join("unseen.txt").exists());
    }
}

#[test]
fn trouble_with_the_service_belongs_to_its_chat() {
    for program in BOTH {
        let t = Try::new(program);
        let id = t.start("again\nsay One.", Mode::All);
        t.until(|e| match e {
            Event::Notice { text } => panic!("{text}"),
            Event::Chat(chat::Event::Card(c)) => (c.state == State::Retrying).then_some(()),
            _ => None,
        });
        t.until_state(&id, State::Idle);
        assert_eq!(t.last(&id), "One.");
    }
}

#[test]
fn a_question_says_what_makes_a_file_special() {
    for program in BOTH {
        let t = Try::new(program);
        let id = t.start("write .env x\nsay Done.", Mode::Ask);
        let ask = t.until_asked();
        assert_eq!(ask.why, "This file may hold passwords or keys.");
        let mark = if program == "codex" { "\n+ x" } else { "\n\nx" };
        assert_eq!(ask.detail.trim_end(), format!(".env{mark}"));
        t.decide(&ask, Verdict::No, "");
        t.until_state(&id, State::Idle);
    }
}

#[test]
fn words_that_arrived_stay_when_the_app_dies() {
    for program in BOTH {
        let t = Try::new(program);
        let id = t.start("say One.\nhang", Mode::All);
        let file = |kind: &str| format!("chats/{id}.{kind}");
        t.wait_for_file(&t.home.path().join(file("half")).to_string_lossy());
        // What another program finds after this one died: the same files, and nobody holds the lock.
        let home = Temp::new();
        for kind in ["jsonl", "half"] {
            let text = std::fs::read_to_string(t.home.path().join(file(kind))).unwrap();
            home.write(&file(kind), &text);
        }
        let desk = open(&home).0;
        let last = match desk.order(Command::Chat(C::Open { chat: id.clone() })) {
            Ok(Answer::Chat(chat::Answer::Chat(mut view))) => view.items.pop().unwrap().what,
            other => panic!("{other:?}"),
        };
        let kept = matches!(&last, What::Cut { text, why } if text == "One." && why == "server");
        assert!(kept, "{program}: {last:?}");
        t.chat(C::Stop { chat: id.clone() }).unwrap();
        t.until_state(&id, State::Stopped);
        assert!(!t.home.path().join(file("half")).exists());
    }
}

/// A hook has blocked it while our own model worked on the chat. Another program must not get it either.
#[test]
fn a_blocked_message_does_not_reach_another_program() {
    use novifex_rules::record::{About, Chat, Instruction, Line, Nudge, Picture};
    let picture = Picture {
        name: "secret.png".into(),
        width: 9,
        height: 9,
    };
    let first = Instruction::new("swordfish").unwrap();
    let mut chat = Chat::new(first, About::default()).with_pictures(vec![picture.clone()]);
    let mut add = |line| {
        chat.push(line).unwrap();
        chat.lines().len() - 1
    };
    let bar = |line| Line::Barred {
        line,
        reason: "no".into(),
    };
    add(bar(1));
    add(Line::said("Hello."));
    add(Line::Replied {
        text: "Hi.".into(),
        thinking: String::new(),
        calls: Vec::new(),
        usage: None,
    });
    let secret = add(Line::Said {
        text: "swordfish".into(),
        pictures: vec![picture],
    });
    add(Line::Nudged {
        why: Nudge::Skill,
        text: "swordfish skill".into(),
    });
    add(bar(secret));
    add(Line::said("Go on."));
    let story = super::story(&chat);
    assert!(!story.contains("swordfish"), "{story}");
    assert!(
        story.contains("User: Hello.") && story.ends_with("Go on."),
        "{story}"
    );
    assert!(super::shown(&chat, true).is_empty());
}
