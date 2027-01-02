//! One task from the terminal.

use novifex_engine::Desk;
use novifex_wire::chat::{self, Item, Mode, Start, State, Verdict, View, What};
use novifex_wire::{Answer, Command, Event};
use std::io::{BufRead, IsTerminal, Write};
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, channel};

#[derive(Default)]
struct Options {
    start: Start,
    chat: Option<String>,
    json: bool,
}

fn parse(mut arguments: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut options = Options::default();
    let mut words = Vec::new();
    while let Some(argument) = arguments.next() {
        let mut value = || {
            let value = arguments.next().filter(|v| !v.trim().is_empty());
            value.ok_or(format!("{argument} needs a value."))
        };
        match argument.as_str() {
            "--server" => options.start.server = Some(value()?),
            "--model" => options.start.model = Some(value()?),
            "--folder" => options.start.folder = value()?,
            "--chat" => options.chat = Some(value()?),
            "--yes" => options.start.mode = Some(Mode::All),
            "--look" => options.start.mode = Some(Mode::Look),
            "--json" => options.json = true,
            "--" => words.extend(arguments.by_ref()),
            other if other.starts_with("--") => return Err(format!("There is no option {other}.")),
            _ => words.push(argument),
        }
    }
    options.start.text = words.join(" ");
    // A long task can come from a file or another program.
    if options.start.text.is_empty() && !std::io::stdin().is_terminal() {
        options.start.text =
            std::io::read_to_string(std::io::stdin()).map_err(|e| e.to_string())?;
    }
    if options.chat.is_some() {
        if !options.start.folder.is_empty() {
            return Err("A chat stays in its folder. Leave out --folder, or start a new chat without --chat.".into());
        }
        if options.start.server.is_some() && options.start.model.is_none() {
            return Err(
                "Say which model of this server the chat should go on with: --model <name>.".into(),
            );
        }
    }
    if options.start.text.trim().is_empty() {
        return Err("Say what to do, for example: novifex run \"Fix the failing test\"".into());
    }
    if options.start.folder.is_empty() {
        options.start.folder = std::env::current_dir()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .into();
    }
    Ok(options)
}

pub fn run(arguments: impl Iterator<Item = String>) -> ExitCode {
    let options = match parse(arguments) {
        Ok(options) => options,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::from(2);
        }
    };
    let (send, events) = channel();
    let desk = Desk::open(novifex_engine::default_home(), move |event| {
        drop(send.send(event))
    });
    match begin(&desk, &options) {
        Ok(chat) => {
            let mut out = std::io::stdout();
            let code = follow(&desk, &chat, &events, options.json, &mut out);
            // Some hooks go on after the work, and nobody would hear them any more.
            desk.close();
            code
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::from(2)
        }
    }
}

fn begin(desk: &Desk, options: &Options) -> Result<String, String> {
    let Some(chat) = &options.chat else {
        return match desk.order(Command::Chat(chat::Command::Start(options.start.clone())))? {
            Answer::Chat(chat::Answer::Started { chat }) => Ok(chat),
            other => Err(format!("Unexpected answer: {other:?}")),
        };
    };
    if let Some(model) = options.start.model.clone() {
        let server = match options.start.server.clone() {
            Some(server) => server,
            None => open(desk, chat)?.card.server,
        };
        desk.order(Command::Chat(chat::Command::SetModel {
            chat: chat.clone(),
            server,
            model,
        }))?;
    }
    if let Some(mode) = options.start.mode {
        desk.order(Command::Chat(chat::Command::SetMode {
            chat: chat.clone(),
            mode,
        }))?;
    }
    let text = options.start.text.clone();
    desk.order(Command::Chat(chat::Command::Send {
        chat: chat.clone(),
        text,
        when: chat::When::Now,
        seen: None,
        pictures: Vec::new(),
    }))?;
    Ok(chat.clone())
}

fn open(desk: &Desk, chat: &str) -> Result<Box<View>, String> {
    let chat = chat.to_string();
    match desk.order(Command::Chat(chat::Command::Open { chat }))? {
        Answer::Chat(chat::Answer::Chat(view)) => Ok(view),
        other => Err(format!("Unexpected answer: {other:?}")),
    }
}

/// Prints what happens until the chat rests.
fn follow(
    desk: &Desk,
    id: &str,
    events: &Receiver<Event>,
    json: bool,
    out: &mut dyn Write,
) -> ExitCode {
    // Before that, the chat may only tell how it was left.
    let mut began = false;
    // The reply as far as it was printed, and whether its end was told.
    let (mut shown, mut gone) = (String::new(), false);
    let mut refused = false;
    let mut print = |text: &str| {
        let done = out.write_all(text.as_bytes());
        done.expect("the output takes text");
        let _ = out.flush();
    };
    for event in events {
        if json {
            let line = serde_json::to_string(&event).expect("an event is always valid JSON");
            print(&(line + "\n"));
        }
        if let Event::Notice { text } = &event {
            eprintln!("{}", plain(text));
        }
        let Event::Chat(event) = event else { continue };
        if let chat::Event::Item { chat, item } = &event
            && chat == id
            && let What::Failed { pictures, .. } = &item.what
        {
            refused = *pictures;
        }
        match event {
            chat::Event::Card(card) if card.id == id => match card.state {
                State::Reading => began = true,
                // An earlier chat still says how it ended before, for example when it gets another model.
                _ if !began => {}
                State::Idle => {
                    eprintln!("[done, chat {id}]");
                    return ExitCode::SUCCESS;
                }
                // Nobody here can take them out, and with them every try would fail.
                State::Failed
                    if refused && open(desk, id).is_ok_and(|v| has_pictures(&v.items)) =>
                {
                    eprintln!("[going on without the pictures of this chat]");
                    began = false;
                    let chat = id.to_string();
                    let on = chat::Command::Continue { chat, hide: true };
                    if let Err(why) = desk.order(Command::Chat(on)) {
                        eprintln!("{}", plain(&why));
                        return ExitCode::FAILURE;
                    }
                }
                State::Stopped | State::Failed => {
                    eprintln!(
                        "[{}, go on with: novifex run --chat {id} \"continue\"]",
                        if card.state == State::Failed {
                            "failed"
                        } else {
                            "stopped"
                        }
                    );
                    return ExitCode::FAILURE;
                }
                State::Retrying => gone = true,
                _ => {}
            },
            chat::Event::Draft { chat, kind, text } if !json && chat == id && kind == "text" => {
                // The model begins again.
                if std::mem::take(&mut gone) && !std::mem::take(&mut shown).is_empty() {
                    print("\n");
                }
                print(&plain(&text));
                shown.push_str(&text);
            }
            chat::Event::DraftGone { chat } if chat == id => gone = true,
            chat::Event::Trouble { chat, why } if chat == id && !why.is_empty() => {
                eprintln!("\n{}", plain(&why));
            }
            chat::Event::Item { chat, item } if !json && chat == id => {
                if let What::Replied { text, .. } | What::Cut { text, .. } = &item.what {
                    // The last words come only with the whole reply, and a short one does not come in pieces at all.
                    let rest = rest(&shown, text);
                    if !std::mem::take(&mut shown).is_empty() || !rest.is_empty() {
                        print(&(plain(&rest) + "\n"));
                    }
                }
                match item.what {
                    What::Replied { calls, .. } => {
                        calls
                            .iter()
                            .for_each(|c| eprintln!("  > {}", plain(&c.title)));
                    }
                    What::Answered {
                        ok: false, text, ..
                    } => eprintln!("    {}", plain(text.lines().last().unwrap_or(""))),
                    What::Failed { reason, .. } => eprintln!("{}", plain(&reason)),
                    _ => {}
                }
            }
            chat::Event::Ask(ask) => {
                let verdict = if json { Verdict::No } else { ask_person(&ask) };
                let note = String::new();
                let _ = desk.order(Command::Chat(chat::Command::Decide {
                    ask: ask.id,
                    verdict,
                    note,
                }));
            }
            // Otherwise the chat would wait without an end.
            chat::Event::AppTool { ask, .. } => {
                let _ = desk.order(Command::Chat(chat::Command::ToolDone {
                    ask,
                    ok: false,
                    text: "[This tool works only in the window of the app.]".into(),
                    pictures: Vec::new(),
                }));
            }
            _ => {}
        }
    }
    ExitCode::FAILURE
}

/// Whether the model still gets pictures of this chat.
fn has_pictures(items: &[Item]) -> bool {
    let newest = items.iter().rev();
    let mut sent = newest.take_while(|item| !matches!(item.what, What::Hidden));
    sent.any(|item| matches!(&item.what, What::Said { pictures, .. } if !pictures.is_empty()))
}

/// What is still missing of a reply. The record can have less than the pieces, because calls that a model writes as text are taken out.
fn rest(shown: &str, text: &str) -> String {
    let (shown, text) = (shown.trim_start(), text.trim());
    let mut words = shown.split_whitespace();
    if shown.starts_with(text) || text.split_whitespace().all(|word| words.any(|w| w == word)) {
        return String::new();
    }
    let rest = text.strip_prefix(shown);
    rest.map_or_else(|| format!("\n{text}"), String::from)
}

/// Without control characters. A model could use them to hide a part of the command it asks for.
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

fn ask_person(ask: &chat::Ask) -> Verdict {
    if !std::io::stdin().is_terminal() {
        eprintln!(
            "  Not allowed without a person to ask: {}. Use --yes to allow everything.",
            plain(&ask.title)
        );
        return Verdict::No;
    }
    eprintln!(
        "\n{}\n{}\n{}",
        plain(&ask.title),
        plain(&ask.detail),
        ask.why
    );
    if ask.always.is_empty() {
        eprint!("Allow? [y]es, [n]o: ");
    } else {
        eprintln!("Always would cover: {}", ask.always.join(", "));
        eprint!("Allow? [y]es, [a]lways until this run ends, [n]o: ");
    }
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    match line.trim().to_lowercase().as_str() {
        "y" | "yes" => Verdict::Once,
        "a" | "always" => Verdict::Always,
        _ => Verdict::No,
    }
}

pub fn list() -> ExitCode {
    let desk = Desk::open(novifex_engine::default_home(), |_| {});
    match desk.order(Command::Chat(chat::Command::List)) {
        Ok(Answer::Chat(chat::Answer::List(cards))) => {
            cards.iter().take(30).for_each(|c| {
                println!(
                    "{}  {:<9}  {}  ({})",
                    c.id,
                    format!("{:?}", c.state),
                    plain(&c.title),
                    c.folder
                )
            });
            ExitCode::SUCCESS
        }
        _ => ExitCode::FAILURE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_cannot_hide_a_part_of_itself() {
        assert_eq!(
            plain("rm -rf x\u{1b}[8m\r\u{9b}2Kecho hi\n"),
            "rm -rf x[8m2Kecho hi\n"
        );
    }

    #[test]
    fn prints_every_word_once() {
        assert_eq!(rest("", " In one piece. "), "In one piece.");
        assert_eq!(rest("In two ", "In two pieces."), "pieces.");
        assert_eq!(rest("\nAll of it. ", "All of it."), "");
        assert_eq!(rest("Look. {\"name\": \"read\"}", "Look."), "");
        assert_eq!(
            rest("Look. {\"name\": \"read\"} Then on.", "Look.  Then on."),
            ""
        );
        assert_eq!(rest("Another", "Something else."), "\nSomething else.");
    }

    #[test]
    fn hides_pictures_only_if_there_are_some() {
        let item = |what| serde_json::json!({ "line": 1, "at": 0, "what": what });
        let has = |all: &[serde_json::Value]| {
            let items = all.iter().cloned().map(item).map(serde_json::from_value);
            has_pictures(&items.collect::<Result<Vec<_>, _>>().unwrap())
        };
        let said = serde_json::json!({ "said": { "text": "a" } });
        let shown = serde_json::json!({ "said": { "text": "a", "pictures": [{ "name": "b", "width": 1, "height": 1 }] } });
        let hidden = serde_json::json!("hidden");
        assert!(!has(std::slice::from_ref(&said)));
        assert!(has(&[shown.clone(), said.clone()]));
        assert!(!has(&[shown.clone(), hidden.clone(), said]));
        assert!(has(&[shown.clone(), hidden, shown]));
    }

    #[test]
    fn how_a_chat_stood_before_is_not_its_end() {
        let (good, bad) = (ExitCode::SUCCESS, ExitCode::FAILURE);
        let new_model = ["failed", "reading", "writing", "idle", "idle"].map(state);
        assert_eq!(told(&new_model), (format!("{good:?}"), 1, String::new()));
        let failed = ["idle", "reading", "failed"].map(state);
        assert_eq!(told(&failed), (format!("{bad:?}"), 0, String::new()));
    }

    #[test]
    fn a_reply_is_printed_to_its_end() {
        let draft = |text: &str| chat::Event::Draft {
            chat: "a1".into(),
            kind: "text".into(),
            text: text.into(),
        };
        let item = |what: What| chat::Event::Item {
            chat: "a1".into(),
            item: chat::Item {
                line: 1,
                at: 0,
                what,
            },
        };
        let replied = |text: &str| {
            item(What::Replied {
                text: text.into(),
                thinking: String::new(),
                calls: vec![],
                spent: None,
            })
        };
        let printed = |mut events: Vec<chat::Event>| {
            events.insert(0, state("reading"));
            events.push(state("idle"));
            told(&events).2
        };
        // The newest piece is held back for a moment and then only comes with the whole reply.
        assert_eq!(
            printed(vec![
                draft("첫 "),
                draft("번째 "),
                replied("첫 번째 답입니다.")
            ]),
            "첫 번째 답입니다.\n"
        );
        assert_eq!(printed(vec![replied("Yes.")]), "Yes.\n");
        assert_eq!(printed(vec![draft("Yes."), replied("Yes.")]), "Yes.\n");
        // The server failed in the middle, and the reply starts again.
        assert_eq!(
            printed(vec![
                draft("One "),
                state("retrying"),
                draft("One "),
                replied("One two.")
            ]),
            "One \nOne two.\n"
        );
        // A call that was written as text is no text any more.
        assert_eq!(
            printed(vec![draft("Look. <tool_call>"), replied("Look.")]),
            "Look. <tool_call>\n"
        );
        let cut = item(What::Cut {
            text: "One two".into(),
            why: "length".into(),
        });
        assert_eq!(printed(vec![draft("One "), cut]), "One two\n");
    }

    fn state(state: &str) -> chat::Event {
        let card = serde_json::json!({
            "id": "a1", "title": "", "folder": "", "kind": "main", "state": state,
            "server": "", "model": "", "changed": 0
        });
        chat::Event::Card(serde_json::from_value(card).unwrap())
    }

    /// How it ended, what was not read any more, and what was printed.
    fn told(all: &[chat::Event]) -> (String, usize, String) {
        // Nothing is ever written there.
        let desk = Desk::open(std::env::temp_dir().join("novifex-nobody"), |_| {});
        let (send, events) = channel();
        for event in all {
            send.send(Event::Chat(event.clone())).unwrap();
        }
        let mut out = Vec::new();
        let code = follow(&desk, "a1", &events, false, &mut out);
        let printed = String::from_utf8(out).unwrap();
        (format!("{code:?}"), events.try_iter().count(), printed)
    }

    #[test]
    fn reads_the_options() {
        let parse = |words: &str| parse(words.split(' ').map(String::from));
        let options = parse("--yes --folder /w fix it -- --not-an-option").unwrap();
        assert_eq!(
            (options.start.text.as_str(), options.start.folder.as_str()),
            ("fix it --not-an-option", "/w")
        );
        assert_eq!(options.start.mode, Some(Mode::All));
        assert!(parse("--nonsense x").is_err());
        assert!(parse("--model").is_err());
        // As from a script whose variable is empty.
        assert!(parse("--chat a1 --model  go on").is_err());
        // What cannot work together with an earlier chat is not left out in silence.
        assert!(parse("--chat a1 --folder /w go on").is_err());
        assert!(parse("--chat a1 --server http://a/v1 go on").is_err());
        let options = parse("--chat a1 --server http://a/v1 --model m go on").unwrap();
        assert_eq!(options.start.model.as_deref(), Some("m"));
    }
}
