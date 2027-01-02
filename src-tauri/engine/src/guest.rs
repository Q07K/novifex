//! Chats that another agent program works on. The person installed it and signed in to it. It is started as it is, and its
//! messages are translated into our record. Nothing here reads its login files, and nothing starts without a message.

mod claude;
mod codex;
mod run;
mod scribe;
#[cfg(test)]
mod tests;

use crate::changes::{self, By};
use crate::desk::Inner;
use crate::drive::End;
use crate::exec::{Folder, Program, Writes};
use crate::pictures::from_wire;
use crate::room::{Room, said};
use novifex_model::Stop;
use novifex_rules::context::UNSEEN;
use novifex_rules::policy::{self, Mode, Touch, Trust};
use novifex_rules::record::{Chat, Line, Picture, Why};
use novifex_wire::Event;
use novifex_wire::chat::{Guest, Queued};
use run::{Run, Went};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a program may take to say who it is.
const PROBE: Duration = Duration::from_secs(10);
/// What a new session gets of the earlier conversation, in characters.
const STORY: usize = 60_000;
/// What it gets of one tool result.
const STORY_RESULT: usize = 600;

/// Both programs let commands go on in the background and tell the model so. Here all of it ends with the answer.
const BACKGROUND: &str = "Commands and servers that you start in the background are stopped when your answer ends. If one \
    has to go on running, tell the user how to start it in a terminal, and do not say that it is running.";
/// Added to what such a command printed.
const BEHIND: &str = "[It runs in the background and is stopped when this answer ends.]";

/// A program we can talk to.
struct Known {
    /// Written into the chats, and also the name of the program file.
    id: &'static str,
    title: &'static str,
    login: &'static str,
}

const KNOWN: [Known; 2] = [
    Known {
        id: "codex",
        title: "Codex CLI",
        login: "codex login",
    },
    Known {
        id: "claude",
        title: "Claude Code",
        login: "claude auth login",
    },
];

/// The name of a program as people know it.
pub fn title_of(id: &str) -> &str {
    KNOWN.iter().find(|k| k.id == id).map_or(id, |k| k.title)
}

/// One thing that a program told us, in our words.
#[derive(Clone, Debug, PartialEq)]
enum Heard {
    /// Its name for the conversation, to go on with it later.
    Session(String),
    /// More of a text or a thought that it writes just now, or the tool it writes a call for.
    Text(String),
    Thinking(String),
    Tool(String),
    /// A finished text or thought.
    Wrote(String),
    Thought(String),
    Call {
        key: String,
        tool: String,
        arguments: Value,
    },
    Output {
        key: String,
        text: String,
    },
    Answer {
        key: String,
        ok: bool,
        text: String,
    },
    /// It no longer waits for calls that are still open.
    NextStep,
    Ask {
        id: String,
        calls: Vec<(String, Value)>,
        why: String,
        /// It wants more than its calls show, for example another folder. A yes is for this time only.
        once: bool,
    },
    AskGone(String),
    Meter {
        used: u32,
        window: u32,
    },
    /// Its service failed, and the program itself tries again.
    Again(String),
    /// Every message was dealt with.
    Over,
    /// It no longer knows the session we wanted to go on with.
    Lost,
    NotSignedIn,
    Failed(String),
    /// Something that makes no sense here.
    Strange(String),
}

/// What a program gets to hear: a text and the pictures that belong to it, as `data:` addresses.
struct Words {
    text: String,
    pictures: Vec<String>,
}

impl From<String> for Words {
    fn from(text: String) -> Self {
        let pictures = Vec::new();
        Self { text, pictures }
    }
}

impl From<&str> for Words {
    fn from(text: &str) -> Self {
        text.to_string().into()
    }
}

impl Words {
    fn join(all: Vec<Self>) -> Self {
        let texts: Vec<&str> = all.iter().map(|w| w.text.as_str()).collect();
        Self {
            text: texts.join("\n\n"),
            pictures: all.into_iter().flat_map(|w| w.pictures).collect(),
        }
    }
}

/// The language of one program. Only translates; `Run` does the rest.
trait Talk {
    fn say(&mut self, words: Words);
    fn hear(&mut self, line: &Value) -> Vec<Heard>;
    /// Answers a question. An error is the text for the model.
    fn decide(&mut self, id: &str, answer: Result<(), String>);
    /// Passes on why the person said no, if the answer itself has no place for it.
    fn explain(&mut self, _note: &str) {}
    /// The person wants to be asked from now on, or allows nothing more. Questions are the way to both.
    fn ask_from_now_on(&mut self);
    /// How many of the last messages it has not begun with.
    fn left(&self) -> usize {
        0
    }
    /// It would wait for what still runs, and the end of that would wake it up again.
    fn would_wake(&self) -> bool {
        false
    }
    /// Lines that must be sent.
    fn out(&mut self) -> Vec<Value>;
}

/// The programs we can talk to, and whether they can be used now.
pub fn list(home: &Path) -> Vec<Guest> {
    std::thread::scope(|threads| {
        KNOWN
            .each_ref()
            .map(|known| threads.spawn(|| known.look(home)))
            .into_iter()
            .filter_map(|look| look.join().ok())
            .collect()
    })
}

impl Known {
    fn look(&self, home: &Path) -> Guest {
        let mut guest = Guest {
            id: self.id.into(),
            title: self.title.into(),
            version: None,
            problem: None,
        };
        let Some(file) = self.find(home) else {
            guest.problem = Some(self.not_found());
            return guest;
        };
        let ask = |arguments: &[&str]| Program::ask(&file, arguments, home, PROBE);
        match ask(&["--version"]) {
            Ok((0, text)) => {
                let number = |w: &&str| w.starts_with(|c: char| c.is_ascii_digit());
                guest.version = text.split_whitespace().find(number).map(str::to_string);
            }
            Ok((code, _)) => {
                guest.problem = Some(format!(
                    "{} is installed but does not start (exit code {code}). Install it again.",
                    self.title
                ));
                return guest;
            }
            Err(why) => {
                guest.problem = Some(format!(
                    "{} is installed but does not start: {why}",
                    self.title
                ));
                return guest;
            }
        }
        let signed_in = match self.id {
            "codex" => {
                matches!(ask(&["login", "status"]), Ok((0, _))) || !codex_wants_login(&file, home)
            }
            _ => ask(&["auth", "status"])
                .ok()
                .and_then(|(_, text)| serde_json::from_str::<Value>(&text).ok())
                // An answer we cannot read is no reason to lock anyone out.
                .is_none_or(|v| v["loggedIn"] != false),
        };
        if !signed_in {
            guest.problem = Some(self.not_signed_in());
        }
        guest
    }

    /// Only whole paths count, so that a program in the open folder is never started by accident.
    fn find(&self, home: &Path) -> Option<PathBuf> {
        // Tests must never reach the programs of the person who runs them.
        let path = if cfg!(test) {
            home.join("bin").into_os_string()
        } else {
            std::env::var_os("PATH")?
        };
        let ends: &[&str] = if cfg!(windows) {
            &[".exe", ".cmd"]
        } else {
            &[""]
        };
        std::env::split_paths(&path)
            .filter(|folder| folder.is_absolute())
            .flat_map(|folder| ends.iter().map(move |end| (folder.clone(), end)))
            .map(|(folder, end)| folder.join(format!("{}{end}", self.id)))
            .find(|file| file.is_file())
    }

    fn not_found(&self) -> String {
        format!(
            "{} was not found on this computer. Install it, then start Novifex again.",
            self.title
        )
    }

    fn not_signed_in(&self) -> String {
        format!(
            "{} is not signed in. Open a terminal, run \"{}\", then try again.",
            self.title, self.login
        )
    }
}

/// Its status command only knows the usual login. Someone with a server of their own needs none.
fn codex_wants_login(file: &Path, home: &Path) -> bool {
    let lines = [
        json!({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "novifex", "version": crate::desk::version()}}}),
        json!({"method": "initialized"}),
        json!({"id": 2, "method": "account/read", "params": {}}),
    ];
    let lines = lines.map(|l| l.to_string());
    let answer = Program::ask_lines(file, &codex::arguments(), &lines, home, PROBE, |line| {
        let line: Value = serde_json::from_str(line).ok()?;
        (line["id"] == 2 && line["method"].is_null()).then(|| codex::needs_login(&line["result"]))
    });
    answer.unwrap_or(true)
}

/// Works on a chat until the program is done with the newest message. `room` was begun and gets everything as lines.
/// `writes` hears when the program and what it starts write something.
pub fn work(desk: &Inner, room: &Room, stop: &Stop, writes: &mut Writes) -> Result<End, String> {
    let open: Vec<u32> = room.chat().waiting().iter().map(|(c, _)| c.id).collect();
    for call in open {
        room.add(Line::Answered {
            call,
            ok: false,
            text: "[The app closed while this was running. Nobody knows whether it finished.]"
                .into(),
            pictures: Vec::new(),
        })?;
    }
    let about = room.chat().about();
    let id = about.guest.unwrap_or_default();
    let known = KNOWN.iter().find(|k| k.id == id).ok_or_else(|| {
        format!("This version of Novifex does not know the program \"{id}\". Update Novifex.")
    })?;
    let file = known.find(&desk.home).ok_or_else(|| known.not_found())?;
    let folder = Folder::open(about.folder.as_ref())?;
    let mut lost = false;
    loop {
        let chat = room.chat();
        let old = if lost { None } else { session(&chat) };
        let text = match &old {
            Some(_) => news(&chat),
            None => story(&chat),
        };
        let words = Words {
            text,
            pictures: load(desk, &shown(&chat, old.is_none())),
        };
        let went = Run {
            desk,
            room,
            stop,
            known,
            file: &file,
            folder: &folder,
            model: &chat.about().model,
        }
        .go(old, words, writes)?;
        match went {
            Went::Stopped(text) => {
                room.add(Line::Cut {
                    text,
                    why: Why::Person,
                })?;
                return Ok(End::Stopped);
            }
            Went::Lost => {
                lost = true;
                let text = format!(
                    "\"{}\": {} no longer has this conversation. It starts a new one and gets the earlier messages as text.",
                    crate::show::name(&chat),
                    known.title
                );
                (desk.tell)(Event::Notice { text });
                continue;
            }
            Went::Done => {}
        }
        if room.finish() {
            return Ok(End::Done);
        }
        lost = false;
        take_queue(desk, room, &folder, writes)?;
    }
}

/// Moves messages from the queue into the record: all that should go now, else the next one.
fn take_queue(
    desk: &Inner,
    room: &Room,
    folder: &Folder,
    writes: &Writes,
) -> Result<Vec<Words>, String> {
    let mut messages = room.take_now();
    if messages.is_empty() {
        messages.extend(room.take_after());
    }
    note_said(desk, room, folder, messages, writes)
}

/// Writes down new messages. Returns what the program has to hear.
fn note_said(
    desk: &Inner,
    room: &Room,
    folder: &Folder,
    messages: Vec<Queued>,
    writes: &Writes,
) -> Result<Vec<Words>, String> {
    let guest = room.chat().about().guest.unwrap_or_default();
    let mut all = Vec::new();
    for message in messages {
        let text = message.text.clone();
        let pictures = load(desk, &from_wire(message.pictures.clone()));
        let line = room.add(said(message))?;
        // It may change files without telling us first. What it did until now belongs to the message before.
        let _ = changes::settle(desk, &room.id, &By::Command(writes.clone()));
        if let Err(why) = changes::point(desk, &room.id, line, &[]) {
            (desk.tell)(Event::Notice {
                text: format!("No checkpoint was made: {why}"),
            });
        }
        let skill = crate::extend::chosen(desk, folder.root(), Some(&guest), &text);
        let text = meant(&guest, &text).unwrap_or(text);
        all.push(Words { text, pictures });
        if let Some(text) = skill {
            room.add(Line::Nudged {
                why: novifex_rules::record::Nudge::Skill,
                text: text.clone(),
            })?;
            all.push(text.into());
        }
    }
    Ok(all)
}

/// The session to go on with, unless the program still remembers something that the chat went back to before, or
/// pictures that it should no longer get.
fn session(chat: &Chat) -> Option<String> {
    chat.lines()
        .iter()
        .rev()
        .take_while(|l| !matches!(l, Line::Rewound { .. } | Line::Hidden))
        .find_map(|l| match l {
            Line::Session { id } => Some(id.clone()),
            _ => None,
        })
}

/// The command of the program itself that a message is, such as `/review` for `/claude:review` in a chat of Claude Code.
/// Without its name before it, a command can be one of the app or the name of a skill.
pub fn meant(guest: &str, text: &str) -> Option<String> {
    let (place, rest) = text.trim_start().strip_prefix('/')?.split_once(':')?;
    let is_name = rest.starts_with(|c: char| c.is_alphanumeric());
    (is_name && place.eq_ignore_ascii_case(guest)).then(|| format!("/{rest}"))
}

/// What the program gets to hear of a line. Without `seen`, its pictures do not come along, and it hears that.
fn spoken(guest: &str, line: &Line, seen: bool) -> Option<String> {
    let (text, pictures) = match line {
        Line::Opened {
            first, pictures, ..
        } => (first.as_str(), pictures.len()),
        Line::Said { text, pictures } => (text.as_str(), pictures.len()),
        Line::Nudged { text, .. } => return Some(text.clone()),
        _ => return None,
    };
    let text = meant(guest, text).unwrap_or_else(|| text.into());
    Some(if seen || pictures == 0 {
        text
    } else {
        format!("{UNSEEN}\n\n{text}")
    })
}

/// The number of the newest line of this kind, or 0.
fn last(chat: &Chat, is: fn(&Line) -> bool) -> usize {
    let mut lines = chat.live().rev();
    lines.find(|(_, l)| is(l)).map_or(0, |(n, _)| n)
}

fn hidden(chat: &Chat) -> usize {
    last(chat, |l| matches!(l, Line::Hidden))
}

/// The pictures that came since the last reply. A program that knows nothing of the chat also gets the first ones.
fn shown(chat: &Chat, new: bool) -> Vec<Picture> {
    let replied = last(chat, |l| matches!(l, Line::Replied { .. }));
    let hidden = hidden(chat);
    let barred = chat.barred();
    let lines = chat
        .live()
        .filter(|(n, _)| *n > hidden && !barred.contains(n));
    lines
        .filter_map(|(n, l)| match l {
            Line::Opened { pictures, .. } if new || replied == 0 => Some(pictures),
            Line::Said { pictures, .. } if n > replied => Some(pictures),
            _ => None,
        })
        .flatten()
        .cloned()
        .collect()
}

fn load(desk: &Inner, pictures: &[Picture]) -> Vec<String> {
    let load = |p: &Picture| crate::pictures::show(&desk.home, &p.name).ok();
    pictures.iter().filter_map(load).collect()
}

/// What was said since the last reply.
fn news(chat: &Chat) -> String {
    let hidden = hidden(chat);
    let guest = chat.about().guest.unwrap_or_default();
    let barred = chat.barred();
    let mut parts: Vec<String> = chat
        .live()
        .rev()
        .take_while(|(_, l)| !matches!(l, Line::Replied { .. }))
        .filter(|(n, _)| !barred.contains(n))
        .filter_map(|(n, l)| spoken(&guest, l, n > hidden))
        .collect();
    parts.reverse();
    if parts.is_empty() {
        return "Continue.".into();
    }
    parts.join("\n\n")
}

fn last_reply(chat: &Chat) -> Option<usize> {
    let mut lines = chat.live().rev();
    lines.find_map(|(n, l)| matches!(l, Line::Replied { .. }).then_some(n))
}

/// The whole conversation as text, for a session that knows nothing of it.
fn story(chat: &Chat) -> String {
    let news = news(chat);
    let Some(last) = last_reply(chat) else {
        return news;
    };
    let hidden = hidden(chat);
    let guest = chat.about().guest.unwrap_or_default();
    let barred = chat.barred();
    let mut parts = Vec::new();
    for (n, line) in chat.live() {
        let part = match line {
            Line::Opened { .. } if barred.contains(&n) => format!("User: {}", chat.opening()),
            _ if barred.contains(&n) => continue,
            Line::Replied { text, calls, .. } => {
                let mut part = text.trim().to_string();
                for call in calls {
                    let arguments = serde_json::from_str(&call.arguments).unwrap_or(Value::Null);
                    part.push_str(&format!(
                        "\n[{}]",
                        crate::show::title(&call.tool, &arguments)
                    ));
                }
                format!("You: {}", part.trim())
            }
            Line::Answered { text, .. } => {
                format!("Result: {}", crate::tools::shorten(text, STORY_RESULT))
            }
            Line::Cut { text, .. } if !text.trim().is_empty() => format!("You: {}", text.trim()),
            // What came after the last reply is said again at the end.
            // Of the earlier pictures, only those of the first message come along, see `shown`.
            _ if n < last => match spoken(&guest, line, n == 1 && n > hidden) {
                Some(text) => format!("User: {text}"),
                None => continue,
            },
            _ => continue,
        };
        parts.push(part);
    }
    // The first request says what all of this is about.
    let first = parts.remove(0);
    let rest = crate::tools::shorten(&parts.join("\n\n"), STORY);
    format!(
        "[This conversation began in another session. This is what was said and done so far.]\n\n{first}\n\n{rest}\n\n\
         [End of the earlier conversation. Look at the files before you rely on it. The user now says:]\n\n{news}"
    )
}

/// A few words for the calls that only these programs make.
pub fn title(tool: &str, arguments: &Value) -> String {
    let text = |key: &str| arguments[key].as_str().unwrap_or("?");
    match tool {
        "delete" => format!("Delete {}", text("path")),
        "move" => format!("Move {} to {}", text("path"), text("to")),
        "fetch" => format!("Open {}", text("url")),
        "web_search" => format!("Search the web for \"{}\"", text("query")),
        "agent" => format!("Hand over: {}", crate::show::short(text("task"))),
        "rights" => "Get more rights".into(),
        _ => match tool.strip_prefix("mcp__").and_then(|t| t.split_once("__")) {
            Some((server, tool)) => format!("{tool} ({server})"),
            None => tool.into(),
        },
    }
}

/// What a call would touch, if we know its tool.
fn touch(tool: &str, arguments: &Value) -> Option<Touch> {
    let text = |key: &str| arguments[key].as_str().unwrap_or_default().to_string();
    // Only a path inside the folder is shown without the rest.
    let inside = !Path::new(&text("path")).is_absolute();
    Some(match tool {
        "run" => Touch::Run {
            command: text("command"),
        },
        "read" => Touch::Read {
            path: text("path"),
            inside,
        },
        "write" | "edit" | "delete" | "move" => Touch::Write {
            path: text("path"),
            inside,
        },
        "fetch" => {
            let url = text("url");
            let rest = url.split_once("://").map_or(url.as_str(), |(_, rest)| rest);
            let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
            Touch::Reach { what: host.into() }
        }
        _ => return None,
    })
}

/// The same reasons that our own questions give.
fn reason(tool: &str, arguments: &Value) -> Option<&'static str> {
    match policy::judge(Mode::Ask, Trust::default(), &touch(tool, arguments)?) {
        policy::Verdict::Ask(reason) => Some(reason),
        _ => None,
    }
}

/// What "always" covers.
fn same(tool: &str, arguments: &Value) -> String {
    match touch(tool, arguments) {
        Some(touch) if ["run", "write", "edit", "fetch"].contains(&tool) => policy::same(&touch),
        _ if tool.starts_with("mcp__") => format!("tool {tool}"),
        _ => format!("tool {tool} {arguments}"),
    }
}

/// The text in the parts of a tool result.
fn text_of(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => {
            let parts = parts.iter().map(|part| match part["text"].as_str() {
                Some(text) => text.to_string(),
                None => format!("[{}]", part["type"].as_str().unwrap_or("something else")),
            });
            parts.collect::<Vec<_>>().join("\n")
        }
        _ => String::new(),
    }
}
