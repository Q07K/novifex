//! Checks against small servers that behave well or badly.

use super::*;
use crate::desk::Desk;
use crate::testing::Temp;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};

/// What a server says to a path and a body: a status and a text.
type Says = dyn Fn(&str, &Value) -> (u16, String) + Send + Sync;

/// Also returns every request: path, key and body.
fn serve(says: Box<Says>) -> (String, Receiver<(String, String, Value)>) {
    serve_as(says, false)
}

fn serve_as(says: Box<Says>, in_turns: bool) -> (String, Receiver<(String, String, Value)>) {
    let turn = Arc::new(Mutex::new(()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    let (tell, heard) = channel();
    let says = Arc::new(says);
    std::thread::spawn(move || {
        for mut tcp in listener.incoming().flatten() {
            let (tell, says, turn) = (tell.clone(), Arc::clone(&says), Arc::clone(&turn));
            std::thread::spawn(move || {
                let mut reader = BufReader::new(tcp.try_clone().unwrap());
                let mut head = Vec::new();
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
                        break;
                    }
                    head.push(line.trim().to_string());
                }
                let field = |name: &str| {
                    let line = head.iter().find_map(|l| l.strip_prefix(name));
                    line.unwrap_or_default().to_string()
                };
                let mut body = vec![0; field("Content-Length: ").parse().unwrap_or(0)];
                reader.read_exact(&mut body).unwrap();
                let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
                let path = head.first().map_or("", |l| l.split(' ').nth(1).unwrap());
                let _ = tell.send((path.into(), field("Authorization: "), body.clone()));
                let _turn = in_turns.then(|| turn.lock().unwrap());
                let (status, text) = says(path, &body);
                // Windows may end a connection with an error, so the client must not have to wait for its end.
                let _ = write!(
                    tcp,
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    text.len()
                );
                // In pieces and with time between them, as a model writes.
                for piece in text.split_inclusive("\n\n") {
                    let _ = tcp.write_all(piece.as_bytes());
                    std::thread::sleep(Duration::from_millis(3));
                }
            });
        }
    });
    (address, heard)
}

fn stream(deltas: &[Value], end: &str) -> String {
    let event = |delta: &Value, end: Value| {
        let choices = json!([{"index": 0, "delta": delta, "finish_reason": end}]);
        format!("data: {}\n\n", json!({ "choices": choices }))
    };
    let mut out: String = deltas.iter().map(|d| event(d, Value::Null)).collect();
    out += &event(&json!({}), json!(end));
    let usage = json!({"choices": [], "usage": {"prompt_tokens": 2400, "completion_tokens": 40}});
    out + &format!("data: {usage}\n\ndata: [DONE]\n\n")
}

fn words(text: &str) -> String {
    let words = text.split_inclusive(' ');
    stream(
        &words.map(|w| json!({"content": w})).collect::<Vec<_>>(),
        "stop",
    )
}

fn models(more: Value) -> (u16, String) {
    let mut model = json!({"id": "m", "owned_by": "vllm"});
    for (key, value) in more.as_object().unwrap() {
        model[key] = value.clone();
    }
    (200, json!({"data": [model]}).to_string())
}

/// A server and a model that do everything right.
fn good(path: &str, body: &Value) -> (u16, String) {
    if path.ends_with("/models") {
        return models(json!({"max_model_len": 65536}));
    }
    if !path.ends_with("/chat/completions") {
        return (404, "{}".into());
    }
    let messages = body["messages"].as_array().unwrap();
    let last = messages.last().unwrap()["content"].as_str().unwrap();
    if messages.last().unwrap()["role"] == "tool" {
        let word = last.split(' ').next_back().unwrap().trim();
        return (200, words(&format!("The code word is {word}.")));
    }
    if body["tools"].is_array() {
        let call = json!({"tool_calls": [{"index": 0, "function": {"name": "read", "arguments": r#"{"path": "notes/plan.txt"}"#}}]});
        return (200, stream(&[call], "tool_calls"));
    }
    let numbers: Vec<String> = (1..=40).map(|n| n.to_string()).collect();
    (200, words(&numbers.join(" ")))
}

struct Try {
    desk: Desk,
    events: Receiver<Event>,
    _home: Temp,
}

impl Try {
    fn new(settings: &Value) -> Self {
        let home = Temp::new();
        home.write("settings.json", &settings.to_string());
        let (send, events) = channel();
        let desk = Desk::open(home.path().into(), move |e| drop(send.send(e)));
        Self {
            desk,
            events,
            _home: home,
        }
    }

    fn order(&self, command: Command) -> Result<A, String> {
        match self.desk.order(novifex_wire::Command::Model(command))? {
            Answer::Model(answer) => Ok(answer),
            other => panic!("{other:?}"),
        }
    }

    /// Without a model it is only looked at.
    fn check(&self, address: &str, key: Option<&str>, model: &str) -> Report {
        let check = Command::Check {
            address: address.into(),
            key: key.map(str::to_string),
            model: model.into(),
            quick: model.is_empty(),
            window: None,
        };
        match self.order(check).unwrap() {
            A::Report(report) => report,
            other => panic!("{other:?}"),
        }
    }
}

fn check(says: impl Fn(&str, &Value) -> (u16, String) + Send + Sync + 'static) -> Report {
    let (address, _heard) = serve(Box::new(says));
    Try::new(&json!({})).check(&address, None, "m")
}

fn ids(report: &Report) -> Vec<&str> {
    report.findings.iter().map(|f| f.id.as_str()).collect()
}

fn fix(report: &Report, id: &str) -> String {
    let found = report.findings.iter().find(|f| f.id == id);
    let found = found.unwrap_or_else(|| panic!("{id} is not in {:?}", ids(report)));
    found.fix.clone().unwrap_or_default()
}

#[test]
fn a_good_server_gets_a_good_report() {
    let (address, _heard) = serve(Box::new(good));
    let t = Try::new(&json!({}));
    let report = t.check(&address, None, "m");
    // How fast this small server is depends on what else the computer does.
    let mut others = report.findings.iter().filter(|f| f.title != "Speed");
    assert!(
        others.all(|f| f.level == Level::Good),
        "{:?}",
        report.findings
    );
    for id in [
        "answer.good",
        "tools.good",
        "result.good",
        "window.good",
        "many.more",
    ] {
        assert!(ids(&report).contains(&id), "{id}: {:?}", ids(&report));
    }
    assert_eq!(
        (report.kind.as_str(), report.window, report.at_once),
        ("vLLM", Some(65536), Some(4))
    );
    assert!(report.writes.is_some_and(|w| w > 1.0) && report.reads.is_some());
    let steps: Vec<Step> = t
        .events
        .try_iter()
        .filter_map(|e| match e {
            Event::Model(Told::Checking { step, .. }) => Some(step),
            _ => None,
        })
        .collect();
    let all = [
        Step::Look,
        Step::Answer,
        Step::Tools,
        Step::Result,
        Step::Many,
    ];
    assert_eq!(steps, all);
}

/// Leaves the server in one piece.
fn at_once(text: &str) -> String {
    text.replace("\n\n", "\n\r\n")
}

#[test]
fn an_answer_that_came_at_once_only_the_first_time_is_a_good_one() {
    // This is what the check sees if the computer was too busy to let it read while the server wrote.
    let asked = std::sync::atomic::AtomicU32::new(0);
    let report = check(move |path, body| {
        let (status, text) = good(path, body);
        let is_first = path.ends_with("/chat/completions")
            && asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 0;
        (status, if is_first { at_once(&text) } else { text })
    });
    assert!(ids(&report).contains(&"answer.good"), "{:?}", ids(&report));
    assert!(report.writes.is_some());
}

#[test]
fn notices_a_server_that_holds_its_answers_back() {
    let report = check(|path, body| {
        let (status, text) = good(path, body);
        (status, at_once(&text))
    });
    assert!(fix(&report, "answer.whole").contains("buffering"));
    // Nothing is known about what cannot be seen.
    assert!(!ids(&report).iter().any(|id| id.starts_with("many")));
    assert_eq!((report.at_once, report.writes), (None, None));
    // Two pieces are never a busy computer. The server is not asked again.
    let (address, heard) = serve(Box::new(|path, body| {
        if path.ends_with("/chat/completions") && !body["tools"].is_array() {
            let all: Vec<String> = (1..=40).map(|n| n.to_string()).collect();
            return (200, stream(&[json!({"content": all.join(" ")})], "stop"));
        }
        good(path, body)
    }));
    let report = Try::new(&json!({})).check(&address, None, "m");
    assert!(ids(&report).contains(&"answer.whole"));
    let counts = |body: &Value| body["messages"][0]["content"] == COUNT;
    assert_eq!(heard.try_iter().filter(|(.., b)| counts(b)).count(), 1);
}

#[test]
fn one_slow_answer_does_not_mean_that_a_server_forgets() {
    // Reading everything takes a second, and the very first time even longer. So many of the answers after the first
    // call and its result take it too.
    let slow = |longer: u64, late: usize, status: u16| {
        let (after, first) = (AtomicUsize::new(0), AtomicU64::new(longer));
        check(move |path, body| {
            let messages = body["messages"].as_array().map_or(0, Vec::len);
            let is_after = messages > 4;
            if body["tools"].is_array()
                && (!is_after || after.fetch_add(1, Ordering::Relaxed) < late)
            {
                let longer = first.swap(0, Ordering::Relaxed);
                std::thread::sleep(Duration::from_secs(1 + longer));
            }
            if is_after {
                return (status, words("As I said."));
            }
            good(path, body)
        })
    };
    let cases: [(u64, usize, u16, &[&str]); 5] = [
        (0, 0, 200, &["cache.good"]),
        (0, 1, 200, &["cache.good"]),
        (0, usize::MAX, 200, &["cache.none"]),
        (2, usize::MAX, 200, &["cache.none"]),
        // An error says nothing about it.
        (0, 0, 400, &[]),
    ];
    std::thread::scope(|scope| {
        for (longer, late, status, expected) in cases {
            scope.spawn(move || {
                let mut report = slow(longer, late, status);
                report.findings.retain(|f| f.id.starts_with("cache"));
                assert_eq!(ids(&report), expected, "{longer} {late} {status}");
            });
        }
    });
}

#[test]
fn says_how_fast_a_server_is_and_what_that_means() {
    let t = Try::new(&json!({}));
    let speed = |writes: f64, reads: Option<f64>| {
        let mut check = Check {
            desk: t.desk.inner(),
            server: Server::default(),
            stop: Stop::default(),
            quick: false,
            typed: None,
            report: Report {
                writes: Some(writes),
                reads,
                ..t.check("nonsense", None, "")
            },
        };
        check.report.findings.clear();
        check.speed();
        check.report.findings.remove(0)
    };
    let found = speed(42.4, Some(1234.0));
    assert_eq!(
        (found.id.as_str(), found.level),
        ("speed.good", Level::Good)
    );
    assert!(
        found.text.contains("about 42 and reads about 1,200"),
        "{}",
        found.text
    );
    assert_eq!(speed(42.0, None).id, "speed.writes");
    assert_eq!(speed(42.0, Some(150.0)).id, "speed.slow");
    let found = speed(8.24, None);
    assert_eq!(
        (found.id.as_str(), found.level),
        ("speed.slowly", Level::Warning)
    );
    assert!(found.fix.is_some() && found.text.contains("about 8.2 tokens"));
}

#[test]
fn a_server_that_takes_turns_is_seen_as_one() {
    let (address, _heard) = serve_as(Box::new(good), true);
    let report = Try::new(&json!({})).check(&address, None, "m");
    assert_eq!(report.at_once, Some(1), "{:?}", ids(&report));
}

#[test]
fn says_what_is_wrong_with_tools_and_how_to_change_it() {
    // The call arrives as text, as from a server without the right settings.
    let report = check(|path, body| {
        let asks = body["tools"].is_array() && body["messages"].as_array().unwrap().len() == 2;
        if asks {
            let call = r#"<tool_call>{"name": "read", "arguments": {"path": "notes/plan.txt"}}</tool_call>"#;
            return (200, words(call));
        }
        good(path, body)
    });
    // Nobody can tell from a name like "m" which parser it needs.
    let told = fix(&report, "tools.text");
    assert!(told.contains("--enable-auto-tool-choice") && told.contains("\"Tool Calling\""));

    let refuse = |why: &'static str| {
        check(move |path, body| {
            if body["tools"].is_array() {
                return (400, json!({"error": {"message": why}}).to_string());
            }
            good(path, body)
        })
    };
    let report = refuse("tools param requires --jinja flag");
    assert!(fix(&report, "tools.jinja").contains("`--jinja`"));
    assert!(!ids(&report).contains(&"result.good"));
    let report = refuse(r#""auto" tool choice requires --enable-auto-tool-choice"#);
    assert!(fix(&report, "tools.vllm").contains("--tool-call-parser"));
    let coder = |path: &str, body: &Value| {
        if path.ends_with("/models") {
            return models(
                json!({"id": "Qwen/Qwen3-Coder-30B-A3B-Instruct", "max_model_len": 65536}),
            );
        }
        if body["tools"].is_array() {
            let why = "\"auto\" tool choice requires --tool-call-parser";
            return (400, json!({"error": {"message": why}}).to_string());
        }
        good(path, body)
    };
    let (address, _heard) = serve(Box::new(coder));
    let name = "Qwen/Qwen3-Coder-30B-A3B-Instruct";
    let report = Try::new(&json!({})).check(&address, None, name);
    assert!(fix(&report, "tools.vllm").contains("--tool-call-parser qwen3_xml`"));
    let report = refuse("m does not support tools");
    assert!(ids(&report).contains(&"tools.unable"));

    let report = check(|path, body| {
        if body["tools"].is_array() {
            return (200, words("I would read the file {notes}."));
        }
        good(path, body)
    });
    assert!(ids(&report).contains(&"tools.none") && ids(&report).contains(&"result.missed"));
}

#[test]
fn names_a_window_that_is_too_small() {
    let window = |more: Value| {
        check(move |path, body| {
            if path.ends_with("/models") {
                return models(more.clone());
            }
            good(path, body)
        })
    };
    let report = window(json!({"max_model_len": 8192}));
    assert!(fix(&report, "window.tiny").contains("`--max-model-len 32768`"));
    let report = window(json!({"max_model_len": 262_144}));
    let large = report.findings.iter().find(|f| f.id == "window.large");
    let text = &large.unwrap().text;
    assert!(text.contains("262,144") && text.contains("all of them") && !text.contains("131,072"));
    let report = window(json!({"owned_by": "sglang", "max_model_len": 8192}));
    assert!(fix(&report, "window.tiny").contains("`--context-length 32768`"));
    assert!(ids(&window(json!({"owned_by": "x"}))).contains(&"window.unknown"));
}

#[test]
fn a_window_that_was_entered_counts_if_the_server_does_not_tell() {
    let silent = |path: &str, body: &Value| {
        if path.ends_with("/models") {
            return models(json!({"owned_by": "x"}));
        }
        good(path, body)
    };
    let (address, _heard) = serve(Box::new(silent));
    let check = |t: &Try, window| {
        let command = Command::Check {
            address: address.clone(),
            key: None,
            model: "m".into(),
            quick: false,
            window,
        };
        let Ok(A::Report(report)) = t.order(command) else {
            panic!()
        };
        let found = report.findings.into_iter();
        let found = found.filter(|f| f.id.starts_with("window."));
        found.map(|f| (f.id, f.text)).collect::<Vec<_>>()
    };
    let ids = |found: &[(String, String)]| {
        let ids: Vec<&str> = found.iter().map(|(id, _)| id.as_str()).collect();
        ids.join(" ")
    };
    let new = Try::new(&json!({}));
    let typed = check(&new, Some(40_000));
    assert_eq!(ids(&typed), "window.typed");
    assert!(typed[0].1.contains("40,000"));
    assert_eq!(ids(&check(&new, None)), "window.unknown");
    // A small one is as bad as a small one that the server tells.
    assert_eq!(ids(&check(&new, Some(8192))), "window.typed window.tiny");
    assert_eq!(ids(&check(&new, Some(20_000))), "window.typed window.small");
    let saved = json!({"servers": [{"address": address, "model": "m", "window": 40_960}]});
    let saved = Try::new(&saved);
    assert!(check(&saved, None)[0].1.contains("40,960"));
    // The person has emptied the field.
    assert_eq!(ids(&check(&saved, Some(0))), "window.unknown");
}

/// Some of it has to be typed as it is, with its brackets.
#[test]
fn advice_reaches_the_person_as_it_was_written() {
    for (name, text) in FIXES {
        let told = finding("x", Level::Bad, "", "", name, &[]).fix.unwrap();
        assert_eq!(told, text);
    }
    let values = [("parser", "hermes".into()), ("message", "{parser}".into())];
    let told = finding("x", Level::Bad, "", "{message}", "vllm_parser", &values);
    assert!(told.fix.unwrap().contains("--tool-call-parser hermes`"));
    assert_eq!(told.text, "{parser}");
}

#[test]
fn knows_the_parser_by_the_name_of_the_model() {
    for (model, wanted) in [
        ("Qwen/Qwen2.5-Coder-32B-Instruct-AWQ", "hermes"),
        ("Qwen/Qwen3-8B", "hermes"),
        ("Qwen/Qwen3-30B-A3B", "hermes"),
        ("Qwen/Qwen3-Coder-30B-A3B-Instruct", "qwen3_xml"),
        ("openai/gpt-oss-20b", "openai"),
        ("mistralai/Ministral-3-8B-Instruct", "mistral"),
        ("NousResearch/Hermes-3-Llama-3.1-8B", "hermes"),
        ("Qwen/Qwen4-35B-A3B", "qwen4 --reasoning-parser qwen4"),
        ("Qwen/Qwen3.5-27B", "qwen3_coder --reasoning-parser qwen3"),
        (
            "Qwen/Qwen3.6-35B-A3B-FP8",
            "qwen3_coder --reasoning-parser qwen3",
        ),
        (
            "MiniMaxAI/MiniMax-M2.5",
            "minimax_m2 --reasoning-parser minimax_m2_append_think",
        ),
    ] {
        assert_eq!(parser(model), Some(wanted), "{model}");
    }
    let llama = parser("meta-llama/Llama-3.1-8B-Instruct").unwrap();
    assert!(llama.starts_with("llama3_json --chat-template examples/"));
    // Nothing that was read names a parser for these.
    for model in ["m", "Qwen/Qwen3.7-27B", "meta-llama/Llama-3.3-70B-Instruct"] {
        assert_eq!(parser(model), None, "{model}");
    }
}

#[test]
fn ollama_tells_its_window_only_after_the_first_answer() {
    let loaded = std::sync::atomic::AtomicBool::new(false);
    let report = check(move |path, body| {
        use std::sync::atomic::Ordering::Relaxed;
        if path.ends_with("/models") {
            return models(json!({"owned_by": "library"}));
        }
        if path.ends_with("/api/ps") {
            let running =
                json!([{"name": "m", "size": 10, "size_vram": 5, "context_length": 4096}]);
            let running = if loaded.load(Relaxed) {
                running
            } else {
                json!([])
            };
            return (200, json!({ "models": running }).to_string());
        }
        loaded.fetch_or(path.ends_with("/chat/completions"), Relaxed);
        good(path, body)
    });
    assert!(fix(&report, "window.tiny").contains("OLLAMA_CONTEXT_LENGTH=32768"));
    assert!(ids(&report).contains(&"memory.split"));
}

#[test]
fn every_wrong_address_gets_a_sentence_that_helps() {
    let look = |address: &str, key: Option<&str>| {
        let report = Try::new(&json!({})).check(address, key, "");
        assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
        assert!(report.findings[0].fix.is_some());
        report.findings[0].id.clone()
    };
    let with =
        |status: u16, text: &'static str| serve(Box::new(move |_, _| (status, text.into()))).0;
    assert_eq!(look(&with(401, r#"{"error": "no"}"#), None), "reach.key");
    assert_eq!(look(&with(401, "{}"), Some("k")), "reach.badkey");
    assert_eq!(look(&with(200, "<html></html>"), None), "reach.page");
    assert_eq!(look(&with(404, "<html></html>"), None), "reach.page");
    assert_eq!(look(&with(404, "{}"), None), "reach.missing");
    assert_eq!(look(&with(503, "{}"), None), "reach.loading");
    assert_eq!(look(&with(200, r#"{"data": []}"#), None), "reach.empty");
    assert_eq!(look(&with(200, "hello"), None), "reach.other");
    assert_eq!(look("nonsense", None), "reach.address");
    // No name may be this long, so nobody has to be asked.
    let long = format!("http://{}/v1", "a".repeat(70));
    assert_eq!(look(&long, None), "reach.unknown");
    let free = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    assert_eq!(look(&format!("http://{free}/v1"), None), "reach.nobody");
    let plain = with(200, "{}").replace("http://", "https://");
    assert_eq!(look(&plain, None), "reach.secure");
    // The same words for the order that only lists models.
    let models = Command::Models {
        address: with(401, "{}"),
        key: None,
    };
    let why = Try::new(&json!({})).order(models).unwrap_err();
    assert!(why.contains("wants an API key"), "{why}");
}

#[test]
fn a_saved_key_goes_only_to_the_address_it_was_saved_with() {
    let (mine, at_mine) = serve(Box::new(good));
    let (other, at_other) = serve(Box::new(good));
    let settings = json!({"servers": [{"address": mine, "key": "secret", "extra": {"seed": 7}}]});
    let t = Try::new(&settings);
    t.check(&mine, Some(SAVED), "m");
    t.check(&other, Some(SAVED), "m");
    let models = |address: &str| Command::Models {
        address: address.into(),
        key: None,
    };
    t.order(models(&mine)).unwrap();
    t.order(models(&other)).unwrap();
    let all: Vec<_> = at_mine.try_iter().collect();
    assert!(all.iter().all(|(_, key, _)| key == "Bearer secret"));
    // The other settings of the server count too, because chats use them.
    let asked = |(path, _, body): &(String, String, Value)| {
        !path.ends_with("/chat/completions") || body["seed"] == 7
    };
    assert!(all.iter().all(asked));
    let mut others = at_other.try_iter().peekable();
    assert!(others.peek().is_some() && others.all(|(_, key, _)| key.is_empty()));
}

#[test]
fn a_stop_ends_the_check_and_keeps_what_was_found() {
    let (address, heard) = serve(Box::new(|path, body| {
        if body["tools"].is_array() {
            std::thread::sleep(Duration::from_secs(60));
        }
        good(path, body)
    }));
    let t = Arc::new(Try::new(&json!({})).desk);
    let (desk, to) = (Arc::clone(&t), address.clone());
    let check = std::thread::spawn(move || {
        desk.order(novifex_wire::Command::Model(Command::Check {
            address: to,
            key: None,
            model: "m".into(),
            quick: false,
            window: None,
        }))
    });
    while !heard.recv().unwrap().2["tools"].is_array() {}
    let since = Instant::now();
    t.order(novifex_wire::Command::Model(Command::Stop { address }))
        .unwrap();
    let Ok(Answer::Model(A::Report(report))) = check.join().unwrap() else {
        panic!()
    };
    // Far less than the server takes, also on a busy computer.
    assert!(since.elapsed() < Duration::from_secs(20));
    assert_eq!(ids(&report), ["answer.good"]);
}

#[test]
fn numbers_are_easy_to_read() {
    assert_eq!(
        [grouped(512), grouped(8192), grouped(1_000_000)],
        ["512", "8,192", "1,000,000"]
    );
}
