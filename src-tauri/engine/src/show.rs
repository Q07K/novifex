//! Turns the record of a chat into what the screen shows. The screen never sees the record itself.

use crate::pictures::to_wire;
use crate::tools::{self, Does};
use novifex_rules::context::{Limits, from_hook, own_words};
use novifex_rules::policy;
use novifex_rules::record::{self, Chat, Line, Nudge, Usage, Why};
use novifex_rules::share::{self, Share};
use novifex_rules::todo;
use novifex_wire::chat::{
    Call, Context, Effort, Freed, Item, Kind, Meter, Mode, Part, Piece, Purpose, Spent, Todo, What,
};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

/// Lines that only matter to the engine have no item.
pub fn item(line: usize, at: u64, what: &Line) -> Option<Item> {
    let what = match what {
        Line::Opened {
            first, pictures, ..
        } => What::Said {
            text: first.as_str().into(),
            pictures: to_wire(pictures),
        },
        Line::Said { text, pictures } => What::Said {
            text: text.clone(),
            pictures: to_wire(pictures),
        },
        Line::Nudged { text, .. } => What::Reminded { text: text.clone() },
        Line::Hooked { event, from, text } => What::Reminded {
            text: from_hook(event, from, text),
        },
        Line::Barred { line, reason } => What::Barred {
            line: *line,
            reason: reason.clone(),
        },
        Line::Replied {
            text,
            thinking,
            calls,
            usage,
        } => What::Replied {
            text: text.clone(),
            thinking: thinking.clone(),
            calls: calls.iter().map(call).collect(),
            spent: usage.map(|u| Spent {
                prompt: u.prompt,
                cached: u.cached,
                reply: u.reply,
            }),
        },
        Line::Cut { text, why } => {
            let why = match why {
                Why::Person => "person",
                Why::Length => "length",
                Why::Server => "server",
            };
            What::Cut {
                text: text.clone(),
                why: why.into(),
            }
        }
        Line::Answered {
            call,
            ok,
            text,
            pictures,
        } => What::Answered {
            call: *call,
            ok: *ok,
            // This part was only for the model.
            text: match text.strip_suffix(novifex_rules::context::SOON) {
                Some(result) => result.trim_end().into(),
                None => text.clone(),
            },
            pictures: to_wire(pictures),
        },
        Line::Cleared { calls } => What::Cleared { count: calls.len() },
        Line::Summed { text, .. } => What::Summed { text: text.clone() },
        Line::Failed { reason } => What::Failed {
            reason: reason.clone(),
            pictures: refuses_pictures(reason),
        },
        Line::Hidden => What::Hidden,
        Line::Continued => What::Continued,
        Line::Head { system, .. } => {
            let (sent, all) = crate::opening::cut(system)?;
            What::RulesCut { sent, all }
        }
        Line::Format { .. }
        | Line::Titled { .. }
        | Line::Mode { .. }
        | Line::Session { .. }
        | Line::Spent { .. }
        | Line::Checked { .. }
        | Line::Moved { .. }
        | Line::Rewound { .. }
        | Line::Passed { .. }
        | Line::Started { .. } => {
            return None;
        }
    };
    Some(Item { line, at, what })
}

/// Whether a server has something against the pictures in a request, in the words of different servers. What nobody knows
/// is about something else: without pictures, a full memory or a cut connection is no better.
fn refuses_pictures(reason: &str) -> bool {
    let reason = reason.to_lowercase();
    // A model or an address can have such a word in its name, so only whole words count.
    let of_a_name = |c: char| c.is_alphanumeric() || "-_./".contains(c);
    let word = |word: &str| {
        let word = word.trim_end_matches('.');
        [
            "image",
            "images",
            "image_url",
            "input_image",
            "multimodal",
            "multi-modal",
        ]
        .contains(&word)
    };
    let says = |parts: &[&str]| parts.iter().any(|part| reason.contains(part));
    let names_them = reason.split(|c| !of_a_name(c)).any(word)
        || says(&["support vision", "content[].type", "only 'text' content"]);
    names_them && !says(&["memory", "alloc"])
}

fn call(call: &record::Call) -> Call {
    let arguments = serde_json::from_str(&call.arguments).unwrap_or(Value::Null);
    Call {
        id: call.id,
        tool: call.tool.clone(),
        title: title(&call.tool, &arguments),
        arguments: call.arguments.clone(),
    }
}

fn known() -> &'static [Box<dyn Does>] {
    static KNOWN: LazyLock<Vec<Box<dyn Does>>> = LazyLock::new(tools::all);
    &KNOWN
}

pub fn title(tool: &str, arguments: &Value) -> String {
    known().iter().find(|t| t.tool().name == tool).map_or_else(
        || crate::guest::title(tool, arguments),
        |t| t.title(arguments),
    )
}

/// What the person sees in full before allowing it.
pub fn detail(tool: &str, arguments: &Value) -> String {
    known().iter().find(|t| t.tool().name == tool).map_or_else(
        || serde_json::to_string_pretty(arguments).unwrap_or_default(),
        |t| t.detail(arguments),
    )
}

/// What "always" would cover, in words. `same` is what `policy::same` or `same` of guest.rs made of the call.
pub fn always(same: &str) -> Option<String> {
    let (kind, what) = same.split_once(' ')?;
    let words = match kind {
        "run" => match what.strip_suffix(" …") {
            Some(start) => format!("every command that starts with \"{start}\""),
            None => "only this same command".into(),
        },
        "read" => format!("reading {what}"),
        "write" => format!("changing {what}"),
        "reach" => match what.strip_prefix("mcp ") {
            Some(what) if what.contains('/') => format!("every use of {what}"),
            // Each of its tools is asked about on its own.
            Some(server) => format!("listing the tools of {server}"),
            None => format!("every page of {what}"),
        },
        "see" => match what.strip_prefix("terminal ") {
            Some(number) => format!("reading terminal {number}"),
            None => format!("reading what {what} shows"),
        },
        "act" => format!("everything the model does on {what}"),
        // It is asked about each time.
        "note" | "type" => return None,
        // The tool of another program. Only for the tools of a server its arguments do not count.
        "tool" if !what.starts_with("mcp__") => "only this same thing".into(),
        // Rather too much than too little
        _ => format!("every use of {what}"),
    };
    Some(visible(&words))
}

/// Shows signs that nobody could see, or that turn the text after them around, so that a text cannot look like something
/// else than what will happen.
pub fn visible(text: &str) -> String {
    let mut before = ' ';
    let mut shown = String::with_capacity(text.len());
    for sign in text.replace("\r\n", "\n").chars() {
        // Many pictures are made of several signs.
        let is_picture = matches!(before, '\u{2190}'..='\u{2bff}' | '\u{1f000}'..='\u{1faff}');
        let in_picture = match sign {
            '\u{fe0f}' => is_picture,
            '\u{200d}' => is_picture || before == '\u{fe0f}',
            _ => false,
        };
        before = sign;
        if is_unseen(sign) && !in_picture {
            shown += &format!("[U+{:04X}]", u32::from(sign));
            before = ' ';
        } else {
            shown.push(sign);
        }
    }
    shown
}

fn is_unseen(sign: char) -> bool {
    match sign {
        '\n' | '\t' => false,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' => {
            true
        }
        '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' => true,
        '\u{2060}'..='\u{206f}' | '\u{2800}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' => true,
        '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{1bca0}'..='\u{1bca3}' => true,
        '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}' => true,
        _ => sign.is_control(),
    }
}

pub fn todo(chat: &Chat) -> Vec<Todo> {
    let state = |s| match s {
        todo::State::Open => "open",
        todo::State::Done => "done",
        todo::State::Dropped => "dropped",
    };
    todo::list(chat)
        .into_iter()
        .map(|i| Todo {
            text: i.text,
            state: state(i.state).into(),
        })
        .collect()
}

/// Other agent programs have rules of their own.
fn limits(
    chat: &Chat,
    Usage {
        window, compact, ..
    }: Usage,
) -> Option<Limits> {
    let compact = if compact > 0 { compact } else { window };
    (window > 0 && chat.about().guest.is_none()).then(|| Limits::within(window, compact))
}

/// How full the window was after the last reply.
pub fn meter(chat: &Chat) -> Meter {
    let Some(usage) = share::counted(chat).map(|found| found.usage) else {
        return Meter::default();
    };
    let Usage {
        prompt,
        reply,
        window,
        effort: read_with,
        ..
    } = usage;
    let limits = limits(chat, usage);
    Meter {
        used: prompt + reply,
        window,
        clears_at: limits.as_ref().map_or(0, Limits::clears_at),
        sums_at: limits.as_ref().map_or(0, Limits::sums_at),
        effort: read_with.map(effort),
        earlier: earlier(chat, read_with),
        speed: speed(chat),
    }
}

/// The lines since the chat came to its present model, the newest first.
fn with_this_model(chat: &Chat) -> impl Iterator<Item = &Line> {
    let about = chat.about();
    chat.lines().iter().rev().take_while(
        move |line| !matches!(line, Line::Moved { server, model, .. } if (server, model) != (&about.server, &about.model)),
    )
}

/// With which efforts other than `now` the server has read the chat as it is. A summary or cleared results change what it reads.
pub fn earlier(chat: &Chat, now: Option<record::Effort>) -> Vec<Option<Effort>> {
    let mut found = Vec::new();
    for line in with_this_model(chat) {
        match line {
            Line::Cleared { .. } | Line::Summed { .. } => break,
            Line::Replied {
                usage: Some(usage), ..
            } => {
                let read_with = usage.effort.map(effort);
                if usage.effort != now && !found.contains(&read_with) {
                    found.push(read_with);
                }
            }
            _ => {}
        }
    }
    found
}

/// So many tokens say how fast a server reads. With fewer, most of the wait is for something else.
const MANY: u32 = 2000;

/// How many tokens the server read in a second when it last read many for this chat with its present model.
pub fn speed(chat: &Chat) -> u32 {
    let mut usages = with_this_model(chat).filter_map(|line| match line {
        Line::Replied { usage, .. } => *usage,
        Line::Spent { usage } => Some(*usage),
        _ => None,
    });
    usages.find_map(speed_of).unwrap_or(0)
}

/// The same for one request, if it says anything about it.
pub fn speed_of(usage: Usage) -> Option<u32> {
    let new = usage.prompt.saturating_sub(usage.cached);
    let (wait, _) = usage.took.filter(|(wait, _)| new >= MANY && *wait > 0)?;
    u32::try_from(u64::from(new) * 1000 / u64::from(wait)).ok()
}

/// So many pieces of one part have a row of their own.
const PIECES: usize = 50;

/// What fills the context, by what it is for: the request that the server counted last, and the reply to it.
pub fn context(chat: &Chat) -> Context {
    // Another program does not say what it sends.
    if chat.about().guest.is_some() {
        return Context::default();
    }
    let Some(counted) = share::counted(chat) else {
        return expected(chat);
    };
    let Usage {
        prompt,
        reply,
        cached,
        ..
    } = counted.usage;
    let meter = meter(chat);
    let (then, now) = counted.then_and_now(chat);
    let tokens = |guess| share::scaled(chat, guess);
    let coming = share::shares(&now);
    let coming = coming.iter().filter(|s| s.line > Some(counted.line));
    let freed = |(count, guess)| Freed {
        count,
        tokens: tokens(guess),
    };
    let mut pieces = Pieces::default();
    pieces.add(&share::shares(&then), prompt);
    pieces.add(&counted.reply(), reply);
    Context {
        used: meter.used,
        window: meter.window,
        reserve: limits(chat, counted.usage).map_or(0, |l| l.reserve),
        clears_at: meter.clears_at,
        sums_at: meter.sums_at,
        prompt,
        reply,
        cached,
        counted: true,
        coming: tokens(coming.map(|s| s.guess).sum()),
        cleared: freed(share::left_out(&now)),
        summed: freed(share::summed_up(&now)),
        parts: pieces.parts(),
    }
}

/// No server has counted yet, so all of it is a guess.
fn expected(chat: &Chat) -> Context {
    if chat.head().is_none() {
        return Context::default();
    }
    let shares = share::shares(chat);
    let used = share::scaled(chat, share::sum(&shares));
    let mut pieces = Pieces::default();
    pieces.add(&shares, used);
    Context {
        used,
        prompt: used,
        parts: pieces.parts(),
        ..Context::default()
    }
}

#[derive(Default)]
struct Pieces {
    all: Vec<(Purpose, Piece)>,
    /// Where the piece of a call is, for its result.
    calls: HashMap<u32, usize>,
}

impl Pieces {
    fn add(&mut self, shares: &[Share], counted: u32) {
        let weights: Vec<u32> = shares.iter().map(Share::weight).collect();
        let (fitted, rest) = share::fit(&weights, counted);
        for (share, tokens) in shares.iter().zip(fitted) {
            if let share::What::Call(call) = share.what {
                if let Some(at) = self.calls.get(&call.id) {
                    self.all[*at].1.tokens += tokens;
                    continue;
                }
                self.calls.insert(call.id, self.all.len());
            }
            let (kind, piece) = piece(share, tokens);
            self.all.push((kind, piece));
        }
        self.all.push((Purpose::Rest, named("rest", "", rest)));
    }

    fn parts(self) -> Vec<Part> {
        let mut kinds: BTreeMap<Purpose, Vec<Piece>> = BTreeMap::new();
        for (kind, piece) in self.all.into_iter().filter(|(_, p)| p.tokens > 0) {
            kinds.entry(kind).or_default().push(piece);
        }
        let mut parts: Vec<Part> = kinds
            .into_iter()
            .map(|(kind, mut items)| {
                let tokens = items.iter().map(|p| p.tokens).sum();
                items.sort_by_key(|p| std::cmp::Reverse(p.tokens));
                if items.len() > PIECES + 1 {
                    let small = items.split_off(PIECES);
                    items.push(Piece {
                        tokens: small.iter().map(|p| p.tokens).sum(),
                        count: small.iter().map(|p| p.count).sum(),
                        ..Piece::default()
                    });
                }
                Part {
                    kind,
                    tokens,
                    items,
                }
            })
            .collect();
        // What nobody can explain comes last, whatever its size.
        parts.sort_by_key(|p| (p.kind == Purpose::Rest, std::cmp::Reverse(p.tokens)));
        parts
    }
}

fn named(name: &str, note: impl Into<String>, tokens: u32) -> Piece {
    Piece {
        name: name.into(),
        note: note.into(),
        tokens,
        count: 1,
        line: None,
    }
}

/// What a share is for. The names are for the screen, which has the words for them.
fn piece(share: &Share, tokens: u32) -> (Purpose, Piece) {
    use share::What as W;
    let (kind, name, note) = match share.what {
        W::Guide => (Purpose::Guide, "guide", String::new()),
        W::Canvas => (Purpose::Canvas, "canvas", String::new()),
        W::Rules => (Purpose::Rules, "AGENTS.md", String::new()),
        W::Notes => (Purpose::Notes, "notes", String::new()),
        W::Tool(tool) => {
            let kind = match purpose(&tool.name) {
                kind @ (Purpose::Skills | Purpose::Mcp) => kind,
                _ => Purpose::Tools,
            };
            (kind, tool.name.as_str(), String::new())
        }
        W::Said(text) => (Purpose::Said, "said", short_words(text)),
        W::Picture(one) => (
            Purpose::Pictures,
            "picture",
            format!("{} × {}", one.width, one.height),
        ),
        W::Reply(text) => (Purpose::Replies, "reply", short(text)),
        W::Thinking(text) => (Purpose::Thinking, "thinking", short(text)),
        W::Call(call) => (purpose(&call.tool), call.tool.as_str(), subject(call)),
        W::Nudge(Nudge::Skill, text) => (Purpose::Skills, "skill", skill_in(text)),
        W::Nudge(why, _) => (Purpose::Reminders, nudge(why), String::new()),
        W::Hook(_) => (Purpose::Reminders, "hook", String::new()),
        W::Unseen => (Purpose::Reminders, "unseen", String::new()),
        W::GoOn => (Purpose::Reminders, "go_on", String::new()),
        W::Summary(_) => (Purpose::Summary, "summary", String::new()),
    };
    let mut piece = named(name, note, tokens);
    piece.line = share.line;
    if let W::Tool(tool) = share.what {
        // The definition of this tool is the list of all skills.
        piece.count = tool.description.matches("\n- ").count().max(1);
    }
    (kind, piece)
}

fn purpose(tool: &str) -> Purpose {
    match tool {
        "read" | "list" | "search" | "write" | "edit" => Purpose::Files,
        "run" => Purpose::Commands,
        "todo" => Purpose::Tasks,
        "helper" => Purpose::Helpers,
        "skill" => Purpose::Skills,
        "artifact" | "check_design" => Purpose::Design,
        _ if tool.starts_with("canvas_") => Purpose::Design,
        _ if tool.starts_with("browser_") => Purpose::Browser,
        _ if tool.starts_with("terminal_") => Purpose::Commands,
        _ if tool.starts_with("mcp_") => Purpose::Mcp,
        _ => Purpose::Other,
    }
}

fn nudge(why: Nudge) -> &'static str {
    match why {
        Nudge::Empty => "empty",
        Nudge::Length => "length",
        Nudge::Todo => "todo",
        Nudge::Check => "check",
        Nudge::Side => "side",
        Nudge::Handed => "handed",
        Nudge::Report => "report",
        Nudge::Skill => "skill",
    }
}

/// What a call works on: a path, a command, an address, a task …
fn subject(call: &record::Call) -> String {
    let arguments: Value = serde_json::from_str(&call.arguments).unwrap_or(Value::Null);
    let of = |key: &str| arguments[key].as_str().filter(|text| !text.is_empty());
    let first = |keys: &[&str]| keys.iter().find_map(|key| of(key)).unwrap_or_default();
    match (of("server"), of("tool")) {
        (Some(server), Some(tool)) => format!("{server} · {tool}"),
        (Some(server), None) => server.into(),
        _ => short(first(&[
            "command", "url", "task", "name", "text", "path", "title", "action",
        ])),
    }
}

/// The name of the skill, from the words that `extend.rs` puts before its instructions.
fn skill_in(text: &str) -> String {
    let name = text.split_once('/').map_or("", |(_, rest)| rest);
    let name = name.split_whitespace().next().unwrap_or_default();
    name.trim_end_matches('.').into()
}

/// Whether the chat worked in a copy of the folder that is not there any more.
pub fn is_gone(about: &record::About) -> bool {
    about.copy_of.is_some() && !std::path::Path::new(&about.folder).is_dir()
}

pub fn kind(kind: record::Kind) -> Kind {
    match kind {
        record::Kind::Main => Kind::Main,
        record::Kind::Fork => Kind::Fork,
        record::Kind::Side => Kind::Side,
        record::Kind::Agent => Kind::Agent,
        record::Kind::Test => Kind::Test,
    }
}

pub fn mode(mode: policy::Mode) -> Mode {
    match mode {
        policy::Mode::Look => Mode::Look,
        policy::Mode::Ask => Mode::Ask,
        policy::Mode::All => Mode::All,
    }
}

pub fn from_wire(mode: Mode) -> policy::Mode {
    match mode {
        Mode::Look => policy::Mode::Look,
        Mode::Ask => policy::Mode::Ask,
        Mode::All => policy::Mode::All,
    }
}

pub fn effort(effort: record::Effort) -> Effort {
    match effort {
        record::Effort::Low => Effort::Low,
        record::Effort::Medium => Effort::Medium,
        record::Effort::High => Effort::High,
        record::Effort::Xhigh => Effort::Xhigh,
    }
}

pub fn effort_from_wire(effort: Effort) -> record::Effort {
    match effort {
        Effort::Low => record::Effort::Low,
        Effort::Medium => record::Effort::Medium,
        Effort::High => record::Effort::High,
        Effort::Xhigh => record::Effort::Xhigh,
    }
}

/// The first line of the first message, unless the person gave the chat a name.
pub fn name(chat: &Chat) -> String {
    chat.title()
        .map_or_else(|| short_words(chat.first().as_str()), str::to_string)
}

/// A name for a message of the person. What they brought along says less than their own words.
pub fn short_words(text: &str) -> String {
    short(&own_words(text))
}

pub fn short(text: &str) -> String {
    text.lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim()
        .chars()
        .take(80)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exec::{Folder, Shell};
    use crate::testing::Temp;
    use novifex_rules::policy::{Touch, same};

    #[test]
    fn shows_what_nobody_would_see() {
        for (text, shown) in [
            ("echo \u{202e}txt\u{2066}", "echo [U+202E]txt[U+2066]"),
            ("a\rb\u{8}\u{1b}[2K", "a[U+000D]b[U+0008][U+001B][2K"),
            ("rm\u{3164}\u{200b}\u{e0061}", "rm[U+3164][U+200B][U+E0061]"),
            ("\u{3002}\u{200d}", "\u{3002}[U+200D]"),
            (
                "\u{2764}\u{fe0f}\u{fe0f}\u{200d}",
                "\u{2764}\u{fe0f}[U+FE0F][U+200D]",
            ),
        ] {
            assert_eq!(visible(text), shown);
            assert_eq!(visible(shown), shown);
        }
        let plain = "a\tb\r\n가나 e\u{301} ❤\u{fe0f} 👩\u{200d}💻\u{a0}…";
        assert_eq!(visible(plain), plain.replace('\r', ""));
    }

    /// The words of llama.cpp, vLLM, Ollama, LM Studio, MLX and others, as far as they are known.
    #[test]
    fn knows_when_a_server_refuses_pictures() {
        for reason in [
            "The model server answered 500: image input is not supported - hint: if this is unexpected, you may need to provide the mmproj",
            "The model server answered 500: Failed to load image or audio file",
            "The model server answered 500: unsupported content[].type",
            "The model server answered 400: org/small is not a multimodal model",
            "The model server answered 400: This model does not support multi-modal inputs.",
            "The model server answered 400: At most 4 image(s) may be provided in one prompt.",
            "The model server answered 500: this model is missing data required for image input",
            "The model server answered 400: \"small:latest\" does not support vision",
            "The model server answered 400: Model does not support images. Please use a model that does.",
            "The model server answered 404: Only 'text' content type is supported.",
            "The model server answered 400: Failed to parse messages: unknown variant `image_url`, expected `text`",
        ] {
            assert!(refuses_pictures(reason), "{reason}");
        }
        for reason in [
            "The model server answered 500: CUDA out of memory. Tried to allocate 2.00 GiB",
            "The model server answered 500: failed to allocate compute buffers for the image encoder",
            "The model server answered 500: ggml_gallocr_reserve_n: not enough memory for image processing",
            "The model server answered 404: The model `org/Qwen-Image` does not exist.",
            "The model server answered 404: model 'llama3.2-vision' not found",
            "The model server answered 401: Invalid API key",
            "The model server answered 500: no reason given",
            "The connection to the model server broke: the reply ended without a reason",
            "No answer from the model server: http://image.example/v1",
        ] {
            assert!(!refuses_pictures(reason), "{reason}");
        }
    }

    #[test]
    fn says_what_always_covers() {
        let run = |command: &str| {
            always(&same(&Touch::Run {
                command: command.into(),
            }))
            .unwrap()
        };
        assert_eq!(
            run("npm test -- a"),
            "every command that starts with \"npm test\""
        );
        assert_eq!(run("git push"), "only this same command");
        let said = |same: &str| always(same).unwrap_or_default();
        assert_eq!(said(&same(&Touch::Nothing)), "");
        // The next "y" answers another question.
        let text = "y".into();
        assert_eq!(said(&same(&Touch::Type { terminal: 1, text })), "");
        assert_eq!(said("write a b.txt"), "changing a b.txt");
        assert_eq!(said("reach mcp files/read"), "every use of files/read");
        assert_eq!(said("see example.com"), "reading what example.com shows");
        assert_eq!(said("see terminal 2"), "reading terminal 2");
        assert_eq!(said("reach mcp files"), "listing the tools of files");
        assert_eq!(said("reach example.com"), "every page of example.com");
        assert_eq!(said("tool mcp__a__b c"), "every use of mcp__a__b c");
        assert_eq!(said("tool delete {\"path\":\"a\"}"), "only this same thing");
    }

    /// A start as real chats have it, with every tool there is.
    fn opened(notes: &str) -> (Temp, Chat) {
        let temp = Temp::new();
        temp.write("AGENTS.md", "Use tabs.\n");
        let folder = Folder::open(temp.path()).unwrap();
        let first = record::Instruction::new("Move all files.").unwrap();
        let mut chat = Chat::new(first, record::About::default());
        let tools = tools::all().iter().map(|t| t.tool()).collect();
        let limits = Limits::new(32768);
        let head = crate::opening::head(&folder, &Shell::PowerShell, tools, notes, &limits);
        chat.push(head).unwrap();
        (temp, chat)
    }

    #[test]
    fn shows_what_hooks_have_left() {
        let show = |line| item(5, 0, &line).map(|item| item.what);
        let hooked = Line::Hooked {
            event: "Stop".into(),
            from: "p".into(),
            text: "Not yet.".into(),
        };
        let text = "[Hook of the plugin p, Stop]\nNot yet.\n[end of the hook]".into();
        assert_eq!(show(hooked.clone()), Some(What::Reminded { text }));
        let (line, reason) = (1, "no".to_string());
        let barred = What::Barred {
            line,
            reason: reason.clone(),
        };
        assert_eq!(show(Line::Barred { line, reason }), Some(barred));
        assert_eq!(show(Line::Passed { line }), None);

        let (_temp, mut chat) = opened("");
        chat.push(hooked).unwrap();
        let context = context(&chat);
        let hooks = &part(&context, Purpose::Reminders).items[0];
        assert_eq!(hooks.name, "hook");
    }

    fn replied(chat: &mut Chat, text: &str, calls: &[(&str, &str)], usage: Option<Usage>) {
        let id = chat.next_id();
        let calls = (id..)
            .zip(calls)
            .map(|(id, (tool, arguments))| record::Call {
                id,
                tool: tool.to_string(),
                arguments: arguments.to_string(),
            });
        chat.push(Line::Replied {
            text: text.into(),
            thinking: String::new(),
            calls: calls.collect(),
            usage,
        })
        .unwrap();
        for (call, _) in chat
            .waiting()
            .into_iter()
            .map(|(c, s)| (c.id, s))
            .collect::<Vec<_>>()
        {
            let text = "x".repeat(400);
            chat.push(Line::Answered {
                call,
                ok: true,
                text,
                pictures: Vec::new(),
            })
            .unwrap();
        }
    }

    /// As a server that counts `times` as much as we guess.
    fn counts(chat: &Chat, times: f64, reply: u32) -> Option<Usage> {
        let guess = novifex_rules::context::guess(&novifex_rules::context::request(chat));
        Some(Usage {
            prompt: (f64::from(guess) * times) as u32,
            reply,
            guess,
            window: 32768,
            compact: 0,
            ..Usage::default()
        })
    }

    fn part(context: &Context, kind: Purpose) -> &Part {
        let found = context.parts.iter().find(|p| p.kind == kind);
        found.unwrap_or_else(|| panic!("no {kind:?}"))
    }

    fn adds_up(context: &Context) {
        let sum: u32 = context.parts.iter().map(|p| p.tokens).sum();
        assert_eq!(sum, context.used);
        for part in &context.parts {
            assert_eq!(
                part.items.iter().map(|p| p.tokens).sum::<u32>(),
                part.tokens
            );
            assert!(part.items.iter().all(|p| p.tokens > 0 && p.count > 0));
        }
    }

    /// If a text of `opening.rs` changes, its place must still be found.
    #[test]
    fn knows_the_parts_of_a_real_opening() {
        let (_temp, chat) = opened("- build: npm run build");
        let context = context(&chat);
        adds_up(&context);
        assert!(!context.counted && context.used > 0 && context.window == 0);
        for kind in [
            Purpose::Guide,
            Purpose::Canvas,
            Purpose::Rules,
            Purpose::Notes,
        ] {
            assert!(part(&context, kind).tokens > 5, "{kind:?}");
        }
        assert!(part(&context, Purpose::Rules).tokens < 30);
        assert!(part(&context, Purpose::Notes).tokens < 40);
        assert!(part(&context, Purpose::Guide).tokens > 300);
        let named = |kind| -> Vec<String> {
            let items = part(&context, kind).items.iter();
            items.map(|p| p.name.clone()).collect()
        };
        assert!(named(Purpose::Tools).contains(&"read".into()));
        assert_eq!(named(Purpose::Skills), ["skill"]);
        assert_eq!(named(Purpose::Mcp).len(), 2);
        assert!(
            !context
                .parts
                .iter()
                .any(|p| [Purpose::Other, Purpose::Rest].contains(&p.kind))
        );

        let (_temp, bare) = opened("");
        let bare = super::context(&bare);
        assert!(!bare.parts.iter().any(|p| p.kind == Purpose::Notes));
    }

    #[test]
    fn every_tool_has_a_purpose() {
        let names = known().iter().map(|t| t.tool().name);
        let names: Vec<String> = names.filter(|n| purpose(n) == Purpose::Other).collect();
        assert_eq!(names, ["remember", "app_show"]);
        assert_eq!(purpose("made_up"), Purpose::Other);
    }

    #[test]
    fn a_call_and_its_result_are_one_thing() {
        let (_temp, mut chat) = opened("");
        let calls = [
            ("read", r#"{"path":"src/a.js"}"#),
            ("run", r#"{"command":"npm test\nnpm start"}"#),
        ];
        replied(&mut chat, "Let me look.", &calls, None);
        let used = r#"{"server":"files","tool":"find","arguments":{}}"#;
        replied(&mut chat, "", &[("mcp_call", used), ("wat", "{")], None);
        let text =
            "[The user started this message with /tidy. That is the name of a skill (yours).]"
                .into();
        let why = Nudge::Skill;
        chat.push(Line::Nudged { why, text }).unwrap();
        let usage = counts(&chat, 1.2, 40);
        replied(&mut chat, "All done.", &[], usage);
        let context = context(&chat);
        adds_up(&context);
        assert!(context.counted);
        assert_eq!(context.used, meter(&chat).used);
        let first = |kind| {
            let piece = part(&context, kind)
                .items
                .iter()
                .find(|p| p.line.is_some())
                .unwrap();
            (
                piece.name.as_str(),
                piece.note.as_str(),
                piece.line,
                piece.count,
            )
        };
        assert_eq!(first(Purpose::Files), ("read", "src/a.js", Some(3), 1));
        assert_eq!(first(Purpose::Commands), ("run", "npm test", Some(3), 1));
        assert_eq!(
            first(Purpose::Mcp),
            ("mcp_call", "files · find", Some(6), 1)
        );
        assert_eq!(first(Purpose::Other), ("wat", "", Some(6), 1));
        assert_eq!(first(Purpose::Skills), ("skill", "tidy", Some(9), 1));
        assert_eq!(part(&context, Purpose::Files).items.len(), 1);
        // 100 tokens of the result, and those of the call
        assert!(part(&context, Purpose::Files).tokens > 130);
    }

    #[test]
    fn says_openly_what_the_guess_does_not_explain() {
        for (times, rest) in [
            (0.3, true),
            (0.6, false),
            (1.0, false),
            (2.9, false),
            (4.0, true),
        ] {
            let (_temp, mut chat) = opened("");
            let usage = counts(&chat, times, 3);
            replied(&mut chat, "Fine, that is done.", &[], usage);
            let context = context(&chat);
            adds_up(&context);
            assert_eq!(
                context.parts.iter().any(|p| p.kind == Purpose::Rest),
                rest,
                "{times}"
            );
            assert_eq!(context.parts.last().unwrap().kind == Purpose::Rest, rest);
        }
        // A server that hides what the model thought still counts it.
        let (_temp, mut chat) = opened("");
        let usage = counts(&chat, 1.0, 900);
        replied(&mut chat, "Fine, that is done.", &[], usage);
        let context = context(&chat);
        assert!(part(&context, Purpose::Rest).tokens > 850);
        assert!(part(&context, Purpose::Replies).tokens <= 15);
    }

    /// As if a server counts about half a token for a letter of Korean, half of what we guess.
    #[test]
    fn korean_is_not_taken_for_more_than_it_is() {
        let (_temp, mut chat) = opened("");
        let asked = "가".repeat(3000);
        chat.push(Line::said(asked)).unwrap();
        let english = share::sum(&share::shares(&chat)) - 3000;
        let usage = Usage {
            prompt: english + 1650,
            reply: 100,
            window: 32768,
            compact: 0,
            ..Usage::default()
        };
        replied(&mut chat, &"나".repeat(210), &[], Some(usage));
        let context = context(&chat);
        adds_up(&context);
        assert_eq!(part(&context, Purpose::Replies).tokens, 100);
        assert!(part(&context, Purpose::Said).tokens.abs_diff(1650) < 150);
        assert!(!context.parts.iter().any(|p| p.kind == Purpose::Rest));
    }

    #[test]
    fn what_came_later_belongs_to_the_next_request() {
        let (_temp, mut chat) = opened("");
        replied(&mut chat, "", &[("read", "{}"), ("read", "{}")], None);
        let usage = counts(&chat, 1.0, 50);
        let usage = usage.map(|usage| Usage {
            cached: 70,
            ..usage
        });
        replied(&mut chat, "Now the third.", &[("read", "{}")], usage);
        let before = context(&chat);
        assert_eq!((before.cached, before.reserve), (70, 8000));
        assert!((100..120).contains(&before.coming), "{}", before.coming);
        assert_eq!(part(&before, Purpose::Files).items.len(), 3);
        assert_eq!(before.cleared, Freed::default());

        chat.push(Line::Cleared { calls: vec![1, 2] }).unwrap();
        let text = "Three files.".into();
        chat.push(Line::Summed { upto: 6, text }).unwrap();
        let after = context(&chat);
        adds_up(&after);
        // The request that was counted still had all of it.
        assert_eq!((after.used, &after.parts), (before.used, &before.parts));
        assert_eq!((after.cleared.count, after.summed.count), (2, 1));
        assert!(after.cleared.tokens > 100 && after.coming > before.coming);
    }

    #[test]
    fn small_things_share_a_row() {
        let (_temp, mut chat) = opened("");
        for n in 0..70 {
            let text = format!("Message {n} {}", "x".repeat(10 * n));
            chat.push(Line::said(text)).unwrap();
        }
        let usage = counts(&chat, 1.0, 5);
        replied(&mut chat, "Yes.", &[], usage);
        let context = context(&chat);
        adds_up(&context);
        let said = &part(&context, Purpose::Said).items;
        assert_eq!(said.len(), 51);
        let small = said.last().unwrap();
        assert_eq!(
            (small.name.as_str(), small.count, small.line),
            ("", 21, None)
        );
        assert!(said[..50].is_sorted_by_key(|p| std::cmp::Reverse(p.tokens)));
        assert!(said[0].note.starts_with("Message 69 x"));
    }

    #[test]
    fn a_reply_that_became_too_long_still_counts() {
        let (_temp, mut chat) = opened("");
        let usage = counts(&chat, 1.0, 600).unwrap();
        chat.push(Line::Spent { usage }).unwrap();
        let text = "and so on ".repeat(200);
        let why = Why::Length;
        chat.push(Line::Cut { text, why }).unwrap();
        let context = context(&chat);
        adds_up(&context);
        assert_eq!(meter(&chat).used, usage.prompt + 600);
        assert_eq!((context.used, context.coming), (usage.prompt + 600, 0));
        assert_eq!(part(&context, Purpose::Replies).tokens, 600);
    }

    #[test]
    fn says_only_what_is_known() {
        let first = record::Instruction::new("Hello").unwrap();
        let mut about = record::About::default();
        let chat = Chat::new(first.clone(), about.clone());
        assert_eq!(context(&chat), Context::default());

        // An old record without the size
        let (_temp, mut chat) = opened("");
        let usage = counts(&chat, 1.0, 5).map(|usage| Usage { window: 0, ..usage });
        replied(&mut chat, "Yes.", &[], usage);
        let context = super::context(&chat);
        adds_up(&context);
        assert_eq!(
            (context.window, context.reserve, context.sums_at),
            (0, 0, 0)
        );
        assert!(context.counted && context.used > 0);
        assert_eq!(meter(&chat).used, context.used);

        about.guest = Some("codex".into());
        let mut guest = Chat::new(first, about);
        replied(&mut guest, "Yes.", &[], None);
        assert!(super::context(&guest).parts.is_empty());
    }
}
