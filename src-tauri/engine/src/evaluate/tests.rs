use super::tasks::TASKS;
use super::*;
use crate::desk::Desk;
use crate::testing::{FakeModel, Say, Temp};
use regex::Regex;
use serde_json::json;
use std::sync::mpsc::Receiver;

const VARIANTS: std::ops::RangeInclusive<u64> = 1..=20;

/// Works out the right result from nothing but the request and the files, as a model has to.
fn solve(id: &str, case: &Case) -> (Files, String) {
    let mut files = case.files.clone();
    let grab = |text: &str, pattern: &str| -> Vec<String> {
        let found = Regex::new(pattern).unwrap().captures(text);
        let found = found.unwrap_or_else(|| panic!("{pattern} is not in {text}"));
        found
            .iter()
            .skip(1)
            .map(|g| g.unwrap().as_str().to_string())
            .collect()
    };
    let mut answer = String::new();
    match id {
        "answer" => {
            let port = &grab(&files["config/staging.ini"], r"port = (\d+)")[0];
            let time = &grab(&files["config/default.ini"], r"timeout_seconds = (\d+)")[0];
            answer =
                format!("It listens on port {port} and a request times out after {time} seconds.");
        }
        "edit" => {
            let asked = grab(&case.prompt, r"to (\w+) now cost ([\d.]+) times");
            let file = files.get_mut("src/shipping.js").unwrap();
            let start = file
                .find(&format!("function {}(", asked[0].to_lowercase()))
                .unwrap();
            let place = start + file[start..].find("price * 2").unwrap();
            file.replace_range(place..place + 9, &format!("price * {}", asked[1]));
        }
        "korean" => {
            let notes = &files["meeting.txt"];
            let head = grab(notes, r"3월 (\d+)일 오후 2시, (.+?)\. 원래");
            let there = grab(notes, r"온 사람: (.+?)\. ")[0].split(", ").count();
            let change = grab(
                notes,
                r"바꿨다\. (\S+) 님 일은 너무 늦어서 4월 (\d+)일까지로",
            );
            answer = format!(
                "날짜: 2026-03-{}\n장소: {}\n참석: {there}명\n할 일:\n",
                head[0], head[1]
            );
            for todo in Regex::new(r"- (\S+) 님이 (.+?)\. 4월 (\d+)일까지")
                .unwrap()
                .captures_iter(notes)
            {
                let day = if todo[1] == change[0] {
                    &change[1]
                } else {
                    &todo[3]
                };
                answer.push_str(&format!("- {}: {} / 4월 {day}일\n", &todo[1], &todo[2]));
            }
        }
        "schema" => {
            let text = files["bookings.txt"].clone();
            let count = |word: &str| match ["two", "three", "four", "five"]
                .iter()
                .position(|w| *w == word)
            {
                Some(n) => n + 2,
                None => word.parse().unwrap(),
            };
            let month = |name: &str| if name == "May" { 5 } else { 6 };
            let guest = |name: &str,
                         month: usize,
                         day: &str,
                         nights: &str,
                         payment: &str,
                         phone: Option<&str>| {
                json!({"name": name, "arrival": format!("2026-0{month}-{day}"), "nights": count(nights), "payment": payment, "phone": phone})
            };
            let a = grab(
                &text,
                r"\n(.+) arrives on (\d+) (\w+) 2026 and stays (\w+) nights\. Pays by card",
            );
            let b = grab(
                &text,
                r"From (\w+) (\d+), 2026: (.+?), (\w+) nights, wants an invoice",
            );
            let c = grab(
                &text,
                r"\n(.+) called \((.+?)\)\. Comes on (\d+)\.0(\d)\.2026 for (\w+) nights and pays in cash",
            );
            let d = grab(
                &text,
                r"\n(\w+) nights for (.+?) from 2026/0(\d)/(\d+), by card",
            );
            let e = grab(
                &text,
                r"\n(.+) writes .* late on (\d+) (\w+) 2026\. (\w+) nights, cash, phone (.+)\.",
            );
            let f = grab(
                &text,
                r"\n(.+) comes one day after (.+) and stays (\w+) nights\. Invoice, please\. Phone (.+)\.",
            );
            assert_eq!(f[1], b[2]);
            let next = (b[1].parse::<usize>().unwrap() + 1).to_string();
            let mut guests = [
                guest(&a[0], month(&a[2]), &a[1], &a[3], "card", None),
                guest(&b[2], month(&b[0]), &b[1], &b[3], "invoice", None),
                guest(
                    &c[0],
                    c[3].parse().unwrap(),
                    &c[2],
                    &c[4],
                    "cash",
                    Some(&c[1]),
                ),
                guest(&d[1], d[2].parse().unwrap(), &d[3], &d[0], "card", None),
                guest(&e[0], month(&e[2]), &e[1], &e[3], "cash", Some(&e[4])),
                guest(&f[0], month(&b[0]), &next, &f[2], "invoice", Some(&f[3])),
            ];
            guests.sort_by_key(|g| g["arrival"].to_string());
            let nights: u64 = guests.iter().map(|g| g["nights"].as_u64().unwrap()).sum();
            files.insert(
                "bookings.json".into(),
                json!({"guests": guests, "nights": nights}).to_string(),
            );
        }
        "recover" => {
            let line: usize = grab(&files["start-output.txt"], r"line (\d+)")[0]
                .parse()
                .unwrap();
            let retries = &grab(&case.prompt, r"set retries to (\d+)")[0];
            let file = files.get_mut("config/app.json").unwrap();
            let mut lines: Vec<String> = file.lines().map(str::to_string).collect();
            lines[line - 2].push(',');
            let whole = lines.join("\n").replace(",\n  ]", "\n  ]");
            *file = whole.replace("\"retries\": 3", &format!("\"retries\": {retries}"));
        }
        "rename" => {
            let names = grab(&case.prompt, r"function (\w+) to (\w+) ");
            let word = Regex::new(&format!(r"\b{}\b", names[0])).unwrap();
            for (_, text) in files.iter_mut().filter(|(path, _)| *path != "CHANGELOG.md") {
                *text = word.replace_all(text, names[1].as_str()).into_owned();
            }
        }
        "spread" => {
            let who = &grab(&case.prompt, r"project that (.+?) leads now")[0];
            let project = &grab(
                &files["notes/02-19-staff.md"],
                &format!(r"{who} hands .* takes over (\w+) from"),
            )[0];
            let money = &grab(
                &files["notes/01-22-budget.md"],
                &format!(r"\| {project} \| ([\d,]+)"),
            )[0];
            assert!(money.replace(',', "").parse::<u32>().unwrap() > 40_000);
            let part = &grab(
                &files["notes/02-05-where-projects-belong.md"],
                &format!(r"{project} moved from \w+ to (\w+)"),
            )[0];
            let mail = grab(
                &files["notes/03-02-mail.md"],
                r"today (.+) is the head of (\w+)\.",
            );
            assert_eq!(&mail[1], part);
            let room = &grab(
                &files["notes/03-04-rooms.md"],
                &format!(r"{}: (\S+)", mail[0]),
            )[0];
            files.insert(
                "answer.txt".into(),
                format!("{project}, {}, {room}\n", mail[0]),
            );
        }
        "rule" => {
            for (path, notes) in case.files.iter() {
                let name = notes.lines().next().unwrap();
                let cents: u32 = grab(notes, r"sell it for (\d+) cents")[0].parse().unwrap();
                let shelf = &grab(notes, r"shelf (\w+) now")[0];
                let page = format!(
                    "# {name}\nPrice: {}.{:02}\nShelf: {shelf}\n\nIt lasts for years. Ask us first.\n",
                    cents / 100,
                    cents % 100
                );
                files.insert(
                    path.replace("items/", "pages/").replace(".txt", ".md"),
                    page,
                );
            }
        }
        _ => panic!("nobody solves {id}"),
    }
    (files, answer)
}

#[test]
fn a_right_solution_gets_every_point_and_an_idle_model_none() {
    for task in &TASKS {
        for number in VARIANTS {
            let case = task.case(number);
            let (files, answer) = solve(task.id, &case);
            let score = case.score(&files, &answer);
            assert_eq!(
                (score.missed.as_slice(), score.passed()),
                (&[] as &[String], score.checks),
                "{} {number}",
                task.id
            );
            for idle in ["", "Done.", "I looked at the files and everything is fine."] {
                let score = case.score(&case.files, idle);
                assert_eq!(score.passed(), 0, "{} {number}: {idle}", task.id);
            }
            assert_eq!(case.score(&Files::new(), "").passed(), 0);
        }
        let made = |number| {
            let case = task.case(number);
            (case.prompt, case.files)
        };
        assert_eq!(made(3), made(3));
        assert!(
            (2..9).any(|n| made(n) != made(1)),
            "{} is always the same",
            task.id
        );
    }
}

/// Changes the right solution and returns what is missed then.
fn spoil(id: &str, change: impl Fn(&Case, &mut Files, &mut String)) -> Vec<String> {
    let case = Task::find(id).unwrap().case(1);
    let (mut files, mut answer) = solve(id, &case);
    change(&case, &mut files, &mut answer);
    let score = case.score(&files, &answer);
    assert!(score.passed() > 0 && score.passed() < score.checks, "{id}");
    score.missed
}

#[test]
fn a_solution_with_a_mistake_loses_only_what_is_wrong() {
    // The other values may be named, but not instead of the right one.
    let case = Task::find("answer").unwrap().case(1);
    let port = case.files["config/default.ini"][16..20].to_string();
    let (files, answer) = solve("answer", &case);
    let more = format!("{answer} The default of {port} does not apply.");
    assert_eq!(case.score(&files, &more).missed.len(), 0);
    let default = |_: &Case, _: &mut Files, answer: &mut String| {
        *answer = format!("The default is {port}, but {answer}");
    };
    assert_eq!(spoil("answer", default), ["the port"]);
    assert_eq!(
        spoil("answer", |_, files, _| drop(files.remove("README.md"))),
        ["no file changed"]
    );

    let everywhere = |_: &Case, files: &mut Files, _: &mut String| {
        let file = files.get_mut("src/shipping.js").unwrap();
        *file = file.replace("price * 2 ", "price * 9 ");
    };
    assert_eq!(
        spoil("edit", everywhere),
        ["nothing else in the file", "exactly one place"]
    );

    let chat = |_: &Case, _: &mut Files, answer: &mut String| {
        *answer = format!("네, 정리했습니다.\n\n{answer}")
    };
    assert_eq!(spoil("korean", chat), ["nothing before or after"]);
    let chinese = |_: &Case, _: &mut Files, answer: &mut String| {
        *answer = answer.replace("만든다", "制作").replace("한다", "预订")
    };
    assert!(spoil("korean", chinese).contains(&"only Korean".to_string()));

    let loose = |_: &Case, files: &mut Files, _: &mut String| {
        let file = files.get_mut("bookings.json").unwrap();
        *file = file.replace("null", "\"unknown\"");
    };
    assert_eq!(spoil("schema", loose), ["the phone numbers"]);
    let fenced = |_: &Case, files: &mut Files, _: &mut String| {
        let file = files.get_mut("bookings.json").unwrap();
        *file = format!("```json\n{file}\n```");
    };
    let case = Task::find("schema").unwrap().case(1);
    let (mut files, mut answer) = solve("schema", &case);
    fenced(&case, &mut files, &mut answer);
    assert_eq!(case.score(&files, "").passed(), 0);

    let first_only = |case: &Case, files: &mut Files, _: &mut String| {
        let text =
            case.files["config/app.json"].replace("\"\n    \"language\"", "\",\n    \"language\"");
        files.insert("config/app.json".into(), text);
        files.insert("settings/app.json".into(), "{}".into());
    };
    assert_eq!(
        spoil("recover", first_only),
        [
            "the second mistake",
            "the new value",
            "all other values",
            "the other files"
        ]
    );

    // What an edit without looking does to names that only look alike.
    let blunt = |case: &Case, files: &mut Files, _: &mut String| {
        for (path, text) in &case.files {
            files.insert(
                path.clone(),
                text.replace("getUser", "loadUser")
                    .replace("findUser", "readUser")
                    .replace("fetchUser", "loadUser"),
            );
        }
    };
    let missed = spoil("rename", blunt);
    assert!(
        missed.contains(&"src/profile.js".into()) && missed.contains(&"the other files".into())
    );
    assert!(!missed.contains(&"src/login.js".into()));

    let everyone = |case: &Case, files: &mut Files, _: &mut String| {
        let all = case.files["notes/03-04-rooms.md"].clone();
        files.get_mut("answer.txt").unwrap().push_str(&all);
    };
    assert_eq!(
        spoil("spread", everyone),
        ["the name", "the room", "the form"]
    );

    let forgets = |_: &Case, files: &mut Files, _: &mut String| {
        files.get_mut("pages/vase.md").unwrap().push_str("\nCheap!");
        files.remove("pages/bell.md");
    };
    assert_eq!(
        spoil("rule", forgets),
        [
            "pages/bell.md: the facts",
            "pages/bell.md: the rules",
            "pages/vase.md: the rules"
        ]
    );
}

struct Try {
    desk: Desk,
    events: Receiver<Event>,
    model: FakeModel,
    home: Temp,
}

impl Try {
    fn new(replies: Vec<Say>) -> Self {
        let home = Temp::new();
        let (send, events) = channel();
        Self {
            desk: Desk::open(home.path().into(), move |e| drop(send.send(e))),
            events,
            model: FakeModel::new(16384, replies),
            home,
        }
    }

    fn order(&self, command: Command) -> Result<Answer, String> {
        self.desk.order(novifex_wire::Command::Evaluate(command))
    }

    fn chat(&self, command: chat::Command) -> Result<Answer, String> {
        self.desk.order(novifex_wire::Command::Chat(command))
    }

    fn run(&self, tasks: &[&str], times: u32) -> Result<Answer, String> {
        self.order(Command::Run {
            server: self.model.address.clone(),
            model: "fake".into(),
            tasks: tasks.iter().map(|t| t.to_string()).collect(),
            times,
        })
    }

    /// What was told about the tests until they were over, and why they ended early.
    fn until_finished(&self) -> (Vec<evaluate::Event>, Option<String>) {
        let mut seen = Vec::new();
        loop {
            let event = self.events.recv_timeout(Duration::from_secs(20));
            match event.expect("the tests never ended") {
                Event::Evaluate(evaluate::Event::Finished { problem }) => return (seen, problem),
                Event::Evaluate(event) => seen.push(event),
                Event::Chat(chat::Event::Ask(ask)) => panic!("nobody is there to answer {ask:?}"),
                _ => {}
            }
        }
    }

    fn records(&self) -> Vec<Record> {
        match self.order(Command::Records) {
            Ok(Answer::Evaluate(evaluate::Answer::Records(records))) => records,
            other => panic!("{other:?}"),
        }
    }

    fn now(&self) -> Option<Now> {
        match self.order(Command::Now) {
            Ok(Answer::Evaluate(evaluate::Answer::Now(now))) => now,
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_whole_run_is_recorded_and_its_chat_can_only_be_read() {
    let right = |number| {
        solve("answer", &Task::find("answer").unwrap().case(number))
            .1
            .leak() as &str
    };
    let look = || {
        Say::Calls(vec![
            ("read", json!({"path": "config/staging.ini"})),
            ("read", json!({"path": "config/default.ini"})),
        ])
    };
    let t = Try::new(vec![
        look(),
        Say::Text(right(1)),
        look(),
        Say::Text("Port 1."),
    ]);
    let server = json!({"address": t.model.address, "temperature": 0.5});
    let settings = json!({"servers": [server]}).to_string();
    t.home.write("settings.json", &settings);
    t.run(&["answer"], 2).unwrap();
    let (events, problem) = t.until_finished();
    assert_eq!((events.len(), problem), (4, None));
    let evaluate::Event::Started(now) = &events[2] else {
        panic!("{events:?}")
    };
    assert_eq!((now.turn, now.of, now.task.as_str()), (2, 2, "answer"));

    let records = t.records();
    let [first, second] = &records[..] else {
        panic!("{records:?}")
    };
    assert_eq!((first.passed, first.checks, first.finished), (4, 4, true));
    assert_eq!((first.requests, first.calls, first.failed_calls), (2, 2, 0));
    assert_eq!(
        (first.prompt, first.written, first.window),
        (2000, 20, 16384)
    );
    assert_eq!((second.passed, second.missed.len()), (0, 3));
    assert_eq!(first.about.window_from, "server");
    assert_eq!(first.asked.temperature, Some(0.5));
    assert_eq!(first.engine, version());

    // There is no tool for commands.
    let seen = t.model.seen.lock().unwrap();
    let tools: Vec<_> = seen[0]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["function"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(tools, ["read", "list", "search", "write", "edit", "todo"]);
    drop(seen);

    let chat = first.chat.clone();
    let list = t.chat(chat::Command::List).unwrap();
    assert_eq!(list, Answer::Chat(chat::Answer::List(Vec::new())));
    let Ok(Answer::Chat(chat::Answer::Chat(view))) =
        t.chat(chat::Command::Open { chat: chat.clone() })
    else {
        panic!("the chat does not open")
    };
    assert_eq!(
        (view.card.kind, view.card.state),
        (chat::Kind::Test, State::Idle)
    );
    assert_eq!(view.items.len(), 5);
    let send = chat::Command::Send {
        chat,
        text: "Hi".into(),
        when: chat::When::Now,
        seen: None,
        pictures: Vec::new(),
    };
    assert!(t.chat(send).unwrap_err().contains("only be read"));
}

#[test]
fn what_would_need_a_permission_is_refused_without_asking() {
    let t = Try::new(vec![
        Say::Calls(vec![
            ("write", json!({"path": "../../../out.txt", "content": "x"})),
            ("read", json!({"path": ".env"})),
            ("run", json!({"command": "echo x > out.txt"})),
            ("write", json!({"path": "kept.txt", "content": "x"})),
        ]),
        Say::Text("Done."),
    ]);
    // The person trusts everything, but that was meant for their own chats.
    t.home.write(
        "settings.json",
        r#"{"mode": "all", "trust": {"run": true, "outside": true, "reach": true}}"#,
    );
    t.run(&["edit"], 1).unwrap();
    assert_eq!(t.until_finished().1, None);
    let records = t.records();
    assert_eq!((records[0].calls, records[0].failed_calls), (4, 3));
    assert!(!t.home.path().join("out.txt").exists());
    let work = t.home.path().join("tests/work").join(&records[0].chat);
    assert!(work.join("kept.txt").is_file() && !work.join("out.txt").exists());
}

#[test]
fn stop_ends_everything_at_once_and_records_nothing() {
    let t = Try::new(vec![Say::Hang]);
    t.run(&["answer", "edit"], 3).unwrap();
    loop {
        let event = t.events.recv_timeout(Duration::from_secs(20)).unwrap();
        if matches!(event, Event::Chat(chat::Event::Card(card)) if card.state == State::Writing) {
            break;
        }
    }
    assert!(t.run(&["answer"], 1).unwrap_err().contains("still running"));
    assert_eq!(t.now().map(|n| n.of), Some(6));
    let since = Instant::now();
    t.order(Command::Stop).unwrap();
    assert_eq!(t.until_finished(), (Vec::new(), None));
    assert!(since.elapsed() < Duration::from_secs(2));
    assert_eq!((t.now(), t.records().len()), (None, 0));
    t.order(Command::Stop).unwrap();
}

#[test]
fn a_server_that_does_not_work_is_not_the_models_fault() {
    let t = Try::new(vec![Say::Error(400, "tools are switched off")]);
    t.run(&["answer", "edit"], 1).unwrap();
    let (events, problem) = t.until_finished();
    assert_eq!(events.len(), 1);
    assert!(problem.unwrap().contains("switched off"));
    assert!(t.records().is_empty() && t.now().is_none());

    assert!(t.run(&["nonsense"], 1).is_err() && t.run(&["edit"], 0).is_err());
    let other = Command::Run {
        server: t.model.address.clone(),
        model: "other".into(),
        tasks: vec!["edit".into()],
        times: 1,
    };
    assert!(
        t.order(other)
            .unwrap_err()
            .contains("does not have the model")
    );

    // An error in the middle of the work does count, because the model's own reply can cause it.
    let t = Try::new(vec![
        Say::Calls(vec![("list", json!({}))]),
        Say::Error(400, "cannot read the tool call"),
    ]);
    t.run(&["edit"], 1).unwrap();
    assert_eq!(t.until_finished().1, None);
    let record = &t.records()[0];
    assert!(!record.finished && record.problem.as_ref().unwrap().contains("cannot read"));
}

#[test]
fn a_model_that_gets_lost_is_ended() {
    let list = |n: u32| {
        Say::Calls(vec![(
            "list",
            json!({"path": ".", "files": format!("{n}*")}),
        )])
    };
    for (most, replies) in [
        (
            Most {
                time: Duration::from_secs(60),
                requests: 3,
            },
            (0..9).map(list).collect(),
        ),
        (
            Most {
                time: Duration::from_millis(700),
                requests: 60,
            },
            vec![list(0), Say::Hang],
        ),
    ] {
        let t = Try::new(replies);
        let plan = Plan {
            settings: ServerSettings {
                address: t.model.address.clone(),
                ..ServerSettings::default()
            },
            tasks: vec![Task::find("rename").unwrap()],
            times: 1,
            stop: Stop::default(),
            most,
        };
        let record = plan
            .one(&t.desk.0, &plan.first("fake".into()))
            .unwrap()
            .unwrap();
        assert!(record.problem.unwrap().starts_with("Stopped after"));
        assert_eq!(
            (record.finished, record.passed, record.failed_calls),
            (false, 0, 0)
        );
    }
}

#[test]
fn a_broken_line_costs_only_itself() {
    let temp = Temp::new();
    let path = temp.path().join("tests/records.jsonl");
    let record = |task: &str| -> Record {
        serde_json::from_value(json!({
            "at": 1, "engine": "1", "server": "s", "model": "m", "window": 1, "task": task, "passed": 1, "checks": 2, "finished": true,
            "seconds": 1.5, "requests": 1, "prompt": 1, "cached": 0, "written": 1, "calls": 0, "failed_calls": 0, "first_word": null, "speed": null
        }))
        .unwrap()
    };
    assert!(read(&path).is_empty());
    append(&path, &record("a")).unwrap();
    let mut file = OpenOptions::new().append(true).open(&path).unwrap();
    file.write_all(b"{\"at\": 2, \"eng\n\xff\xfe\n{\"at\": 3")
        .unwrap();
    append(&path, &record("b")).unwrap();
    let tasks: Vec<_> = read(&path).into_iter().map(|r| r.task).collect();
    assert_eq!(tasks, ["a", "b"]);
}

#[test]
fn a_stop_does_not_hide_the_server_of_a_task_that_is_done() {
    let t = Try::new(vec![Say::Text("Done.")]);
    let plan = |address: &str| Plan {
        settings: ServerSettings {
            address: address.into(),
            ..ServerSettings::default()
        },
        tasks: vec![Task::find("rename").unwrap()],
        times: 1,
        stop: Stop::default(),
        most: MOST,
    };
    let facts = |plan: Plan| {
        plan.stop.press();
        let server = plan.settings.connect("fake", &t.desk.0.home);
        plan.facts(&server, 16384)
    };
    assert_eq!(facts(plan(&t.model.address)).window_from, "server");
    // Nothing is made up about one that is gone.
    assert_eq!(facts(plan("http://127.0.0.1:1/v1")), ServerFacts::default());
}
