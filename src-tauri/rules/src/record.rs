//! A chat is a list of lines that only grows. This is the shape of one line and the rules for adding the next.

use crate::policy::Mode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

/// The version of the shape below. A file from a newer version is shown but never written to.
pub const FORMAT: u32 = 1;

/// The person's first message. It cannot be empty, and every request carries it word for word.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Instruction(String);

impl Instruction {
    pub fn new(text: impl Into<String>) -> Option<Self> {
        let text = text.into();
        (!text.trim().is_empty()).then_some(Self(text))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Instruction {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(text).ok_or("the first instruction is empty")
    }
}

impl From<Instruction> for String {
    fn from(first: Instruction) -> Self {
        first.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Main,
    /// A copy of another chat up to some line.
    Fork,
    /// A quick question next to the main work. It cannot change files.
    Side,
    /// Work handed over by another chat. Only its last reply goes back.
    Agent,
    /// A task that measures a model. Nobody can talk to it.
    Test,
}

/// The chat and the line this one grew from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parent {
    pub chat: String,
    pub line: usize,
}

/// The groups of tools that a person can add to a chat, each with a tool that only a chat with this group has.
pub const GROUPS: [(&str, &str); 5] = [
    ("helper", "helper"),
    ("browser", "browser_look"),
    ("panes", "terminal_look"),
    ("canvas", "canvas_look"),
    ("design", "artifact"),
];

/// How much the model thinks before it answers. The names are those that servers take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    Medium,
    High,
    Xhigh,
}

impl Effort {
    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct About {
    /// The folder the work happens in.
    pub folder: String,
    /// The folder of the person, if the work happens in a copy of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<String>,
    pub server: String,
    pub model: String,
    /// Without it, the server decides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<Effort>,
    #[serde(default)]
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Parent>,
    /// Groups of tools the person added, such as "browser".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<String>,
    /// Another agent program works on this chat, such as "codex". Without it, our own engine does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guest: Option<String>,
    /// Why it has this model, if it is not simply the one of the chat it belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<String>,
}

impl About {
    /// The groups that a chat got after its start are only in its heads.
    pub fn add_groups(&mut self, tools: &[Tool]) {
        for (group, tool) in GROUPS {
            if tools.iter().any(|t| t.name == tool) && !self.with.iter().any(|w| w == group) {
                self.with.push(group.into());
            }
        }
    }
}

/// A picture that the person added to a message, or that a tool took. The engine has the file, and the record only names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    pub name: String,
    pub width: u32,
    pub height: u32,
}

/// A tool the model asked for. The arguments stay exactly as the model wrote them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Call {
    /// Unique within the chat, also after a rewind.
    pub id: u32,
    pub tool: String,
    pub arguments: String,
}

/// What the server counted for one request, next to our own guess for the same request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub prompt: u32,
    #[serde(default)]
    pub cached: u32,
    pub reply: u32,
    pub guess: u32,
    /// Milliseconds until the first word came, and from there to the last one. The time in line is in neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took: Option<(u32, u32)>,
    /// How much the model could take in then.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub window: u32,
    /// See `Limits::compact`. Only there if it was less than the window.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub compact: u32,
    /// See `About::effort`. Most servers read the whole chat again when it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<Effort>,
}

impl Usage {
    /// Some servers hold a reply back until it is complete. One that arrives at once says nothing about speed.
    pub fn timed(&self) -> Option<(u32, u32)> {
        self.took.filter(|(_, writing)| *writing >= 200)
    }
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// A tool as the model sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tool {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// The person pressed stop.
    Person,
    /// The reply reached the length limit.
    Length,
    /// The connection broke.
    Server,
}

/// Why the app, not the person, spoke to the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nudge {
    Empty,
    Length,
    Todo,
    Check,
    /// Comes before a side question.
    Side,
    /// Comes before work for a helper that starts with a copy of the chat.
    Handed,
    /// A helper has used up its steps.
    Report,
    /// The person's message starts with the name of a skill. These are its instructions.
    Skill,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Line {
    /// Always the first line of a file.
    Format {
        version: u32,
    },
    /// Always the second line.
    Opened {
        first: Instruction,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pictures: Vec<Picture>,
        about: About,
    },
    /// The system prompt and the tools, sent unchanged from here on so that the server can reuse its cache.
    Head {
        system: String,
        tools: Vec<Tool>,
    },
    Titled {
        title: String,
    },
    /// What the chat may do from here on.
    Mode {
        mode: Mode,
    },
    /// The person switched to another model or server, or to another effort.
    Moved {
        server: String,
        model: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        effort: Option<Effort>,
    },
    /// The chat goes on as it was right after line `to`. Nothing is deleted.
    Rewound {
        to: usize,
    },
    Said {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pictures: Vec<Picture>,
    },
    Nudged {
        why: Nudge,
        text: String,
    },
    Replied {
        text: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        thinking: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        calls: Vec<Call>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        usage: Option<Usage>,
    },
    /// A reply that broke off. Its tool calls are dropped, because half a call must never run.
    Cut {
        text: String,
        why: Why,
    },
    /// Written before a tool runs. If the app dies in between, the call is not run a second time.
    Started {
        call: u32,
    },
    Answered {
        call: u32,
        ok: bool,
        text: String,
        /// What the tool saw, such as the page in the browser.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pictures: Vec<Picture>,
    },
    /// These results are no longer sent. The model can call the tool again.
    Cleared {
        calls: Vec<u32>,
    },
    /// Everything before line `upto` is sent as these notes instead.
    Summed {
        upto: usize,
        text: String,
    },
    Failed {
        reason: String,
    },
    /// The pictures before this line are no longer sent, because the person wants to go on without them.
    Hidden,
    /// The person pressed "continue" after a stop or a failure.
    Continued,
    /// The name another agent program gave this chat, to go on with it later.
    Session {
        id: String,
    },
    /// What a request cost that has no reply of its own here: one for notes or a title, or one whose reply was cut.
    Spent {
        usage: Usage,
    },
    /// The person ran the command that shows whether the project still works.
    Checked {
        command: String,
        ok: bool,
    },
    /// What a hook said to the model: the time it ran at, and the plugin it is from.
    Hooked {
        event: String,
        from: String,
        text: String,
    },
    /// The hooks let the message in this line through.
    Passed {
        line: usize,
    },
    /// A hook blocked the message in this line. The model never gets to see it.
    Barred {
        line: usize,
        reason: String,
    },
}

impl Line {
    /// A message without pictures.
    pub fn said(text: impl Into<String>) -> Self {
        Self::Said {
            text: text.into(),
            pictures: Vec::new(),
        }
    }

    /// Whether it says nothing about how the work stands.
    pub fn is_aside(&self) -> bool {
        matches!(
            self,
            Self::Head { .. }
                | Self::Titled { .. }
                | Self::Mode { .. }
                | Self::Moved { .. }
                | Self::Session { .. }
                | Self::Cleared { .. }
                | Self::Summed { .. }
                | Self::Hidden
                | Self::Spent { .. }
                | Self::Checked { .. }
                | Self::Passed { .. }
                | Self::Barred { .. }
        )
    }
}

/// Why a line cannot come next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Written by a newer version of the app.
    Newer(u32),
    BadStart,
    Misplaced(&'static str),
    CallsWaiting,
    UnknownCall(u32),
    AnsweredTwice(u32),
    ReusedId(u32),
    BadRewind(usize),
    BadSummary(usize),
    NoMessage(usize),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Newer(v) => write!(f, "this chat was written by a newer version (format {v})"),
            Self::BadStart => write!(
                f,
                "the chat does not start with a format line and an opening line"
            ),
            Self::Misplaced(what) => write!(f, "a second {what} line"),
            Self::CallsWaiting => write!(f, "a tool call has no answer yet"),
            Self::UnknownCall(id) => write!(f, "no tool call {id} is waiting"),
            Self::AnsweredTwice(id) => write!(f, "tool call {id} was already started"),
            Self::ReusedId(id) => write!(f, "tool call id {id} was used before"),
            Self::BadRewind(to) => write!(f, "cannot go back to line {to}"),
            Self::BadSummary(upto) => write!(f, "cannot summarise up to line {upto}"),
            Self::NoMessage(line) => write!(f, "line {line} is no message"),
        }
    }
}

impl std::error::Error for Refused {}

/// One chat. The only way to change it is to add a line.
#[derive(Clone, Debug)]
pub struct Chat {
    first: Instruction,
    lines: Vec<Line>,
    /// Numbers of the lines that still count, after rewinds.
    live: Vec<usize>,
    next_id: u32,
}

impl Chat {
    pub fn new(first: Instruction, about: About) -> Self {
        let lines = vec![
            Line::Format { version: FORMAT },
            Line::Opened {
                first: first.clone(),
                pictures: Vec::new(),
                about,
            },
        ];
        Self {
            first,
            lines,
            live: vec![0, 1],
            next_id: 1,
        }
    }

    /// The same chat with pictures in its first message.
    pub fn with_pictures(mut self, shown: Vec<Picture>) -> Self {
        if let Line::Opened { pictures, .. } = &mut self.lines[1] {
            *pictures = shown;
        }
        self
    }

    /// Rebuilds a chat with the same checks as when it was written.
    pub fn read(lines: Vec<Line>) -> Result<Self, Refused> {
        let mut lines = lines.into_iter();
        match lines.next() {
            Some(Line::Format { version }) if version == FORMAT => {}
            Some(Line::Format { version }) => return Err(Refused::Newer(version)),
            _ => return Err(Refused::BadStart),
        }
        let Some(Line::Opened {
            first,
            pictures,
            about,
        }) = lines.next()
        else {
            return Err(Refused::BadStart);
        };
        let mut chat = Self::new(first, about).with_pictures(pictures);
        lines.try_for_each(|line| chat.push(line))?;
        Ok(chat)
    }

    pub fn push(&mut self, line: Line) -> Result<(), Refused> {
        self.check(&line)?;
        let number = self.lines.len();
        match &line {
            Line::Rewound { to } => self.live = self.live_after(*to),
            Line::Replied { calls, .. } => {
                self.next_id = calls.iter().map(|c| c.id + 1).fold(self.next_id, u32::max);
                self.live.push(number);
            }
            _ => self.live.push(number),
        }
        self.lines.push(line);
        Ok(())
    }

    /// Whether this line can come next.
    pub fn check(&self, line: &Line) -> Result<(), Refused> {
        let waiting = self.waiting();
        match line {
            Line::Format { .. } => Err(Refused::Misplaced("format")),
            Line::Opened { .. } => Err(Refused::Misplaced("opening")),
            Line::Replied { calls, .. } => {
                if !waiting.is_empty() {
                    return Err(Refused::CallsWaiting);
                }
                let mut seen = HashSet::new();
                match calls
                    .iter()
                    .find(|c| c.id < self.next_id || !seen.insert(c.id))
                {
                    Some(c) => Err(Refused::ReusedId(c.id)),
                    None => Ok(()),
                }
            }
            Line::Cut { .. } | Line::Failed { .. } | Line::Continued if !waiting.is_empty() => {
                Err(Refused::CallsWaiting)
            }
            Line::Started { call } => match waiting.iter().find(|(c, _)| c.id == *call) {
                Some((_, false)) => Ok(()),
                Some((_, true)) => Err(Refused::AnsweredTwice(*call)),
                None => Err(Refused::UnknownCall(*call)),
            },
            Line::Answered { call, .. } if !waiting.iter().any(|(c, _)| c.id == *call) => {
                Err(Refused::UnknownCall(*call))
            }
            Line::Rewound { to } if *to < 1 || *to >= self.lines.len() => {
                Err(Refused::BadRewind(*to))
            }
            Line::Summed { upto, .. } if *upto < 2 || *upto > self.lines.len() => {
                Err(Refused::BadSummary(*upto))
            }
            Line::Passed { line } | Line::Barred { line, .. }
                if !matches!(
                    self.lines.get(*line),
                    Some(Line::Opened { .. } | Line::Said { .. })
                ) =>
            {
                Err(Refused::NoMessage(*line))
            }
            _ => Ok(()),
        }
    }

    /// The live lines as they were right after line `to` was written.
    fn live_after(&self, to: usize) -> Vec<usize> {
        let mut live = Vec::new();
        let mut at = Some(to);
        while let Some(n) = at {
            match self.lines[n] {
                Line::Rewound { to } => at = Some(to),
                _ => {
                    live.push(n);
                    at = n.checked_sub(1);
                }
            }
        }
        live.reverse();
        live
    }

    /// A chat of its own with everything that counted right after line `to`. Tool calls that were still open get an answer.
    /// With the numbers that its lines had here. Lines without one stand at the end and are new.
    pub fn copy(&self, to: usize, about: About) -> Result<(Self, Vec<usize>), Refused> {
        if to < 1 || to >= self.lines.len() {
            return Err(Refused::BadRewind(to));
        }
        let mut copy = Self::new(self.first.clone(), about).with_pictures(self.pictures().to_vec());
        // Line numbers change, and some lines point at another one.
        let mut from = vec![0, 1];
        for n in self.live_after(to).into_iter().filter(|n| *n > 1) {
            let mut line = self.lines[n].clone();
            match &mut line {
                // The other program's session, the cost and the checks stay with the chat they were made for.
                Line::Moved { .. }
                | Line::Titled { .. }
                | Line::Mode { .. }
                | Line::Spent { .. }
                | Line::Checked { .. }
                | Line::Session { .. } => continue,
                Line::Summed { upto, .. } => {
                    *upto = from.iter().position(|n| n == upto).unwrap_or(from.len())
                }
                Line::Passed { line } | Line::Barred { line, .. } => {
                    match from.iter().position(|n| n == line) {
                        Some(new) => *line = new,
                        None => continue,
                    }
                }
                _ => {}
            }
            from.push(n);
            copy.push(line)?;
        }
        let open: Vec<u32> = copy.waiting().iter().map(|(c, _)| c.id).collect();
        for call in open {
            copy.push(Line::Answered {
                call,
                ok: false,
                text: "[Not run: the chat was copied before this.]".into(),
                pictures: Vec::new(),
            })?;
        }
        Ok((copy, from))
    }

    pub fn first(&self) -> &Instruction {
        &self.first
    }

    /// The first message as the model may see it.
    pub fn opening(&self) -> &str {
        if self.barred().contains(&1) {
            crate::context::BARRED
        } else {
            self.first.as_str()
        }
    }

    /// The messages that a hook has blocked, each with the instructions of the skill that it names.
    pub fn barred(&self) -> HashSet<usize> {
        let barred = self
            .live()
            .filter_map(|(_, line)| match line {
                Line::Barred { line, .. } => Some(*line),
                _ => None,
            })
            .collect();
        self.with_skills(barred)
    }

    /// These messages, each with the instructions of the skill that it names.
    pub fn with_skills(&self, mut all: HashSet<usize>) -> HashSet<usize> {
        if !all.is_empty() {
            let mut lines = self.live().filter(|(_, line)| !line.is_aside()).peekable();
            while let Some((n, _)) = lines.next() {
                if let Some((next, line)) = lines.peek()
                    && all.contains(&n)
                    && matches!(
                        line,
                        Line::Nudged {
                            why: Nudge::Skill,
                            ..
                        }
                    )
                {
                    all.insert(*next);
                }
            }
        }
        all
    }

    /// The messages that the model has not answered yet and that no hook has judged.
    pub fn unchecked(&self) -> Vec<usize> {
        let mut judged = HashSet::new();
        let mut found = Vec::new();
        for (n, line) in self.live().rev() {
            match line {
                Line::Replied { .. } => break,
                Line::Passed { line } | Line::Barred { line, .. } => drop(judged.insert(*line)),
                Line::Opened { .. } | Line::Said { .. } if !judged.contains(&n) => found.push(n),
                _ => {}
            }
        }
        found.reverse();
        found
    }

    /// Those of the first message.
    pub fn pictures(&self) -> &[Picture] {
        match &self.lines[1] {
            Line::Opened { pictures, .. } => pictures,
            _ => &[],
        }
    }

    /// Every line ever written, also the ones a rewind took back.
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// The lines that count, with their numbers.
    pub fn live(&self) -> impl DoubleEndedIterator<Item = (usize, &Line)> {
        self.live.iter().map(|&n| (n, &self.lines[n]))
    }

    /// How the work stands. What the person or the app only noted since then does not hide it.
    pub fn last(&self) -> &Line {
        let mut lines = self.live().rev().map(|(_, line)| line);
        lines
            .find(|line| !line.is_aside())
            .expect("the opening line is always there")
    }

    /// With the model that the person chose last and all tools that the chat ever got, also if it went back to before
    /// that. The same holds for the title and the mode.
    pub fn about(&self) -> About {
        let Line::Opened { about, .. } = &self.lines[1] else {
            unreachable!("a chat always starts with its opening line")
        };
        let mut about = about.clone();
        for line in &self.lines {
            match line {
                Line::Moved {
                    server,
                    model,
                    effort,
                } => {
                    about.server.clone_from(server);
                    about.model.clone_from(model);
                    about.effort = *effort;
                }
                Line::Head { tools, .. } => about.add_groups(tools),
                _ => {}
            }
        }
        about
    }

    pub fn title(&self) -> Option<&str> {
        self.lines.iter().rev().find_map(|line| match line {
            Line::Titled { title } => Some(title.as_str()),
            _ => None,
        })
    }

    /// What the chat may do, if the person ever said so in this chat.
    pub fn mode(&self) -> Option<Mode> {
        self.lines.iter().rev().find_map(|line| match line {
            Line::Mode { mode } => Some(*mode),
            _ => None,
        })
    }

    pub fn head(&self) -> Option<(&str, &[Tool])> {
        self.live().rev().find_map(|(_, line)| match line {
            Line::Head { system, tools } => Some((system.as_str(), tools.as_slice())),
            _ => None,
        })
    }

    /// The id for the next tool call.
    pub fn next_id(&self) -> u32 {
        self.next_id
    }

    /// Calls without an answer, oldest first, and whether each was started.
    pub fn waiting(&self) -> Vec<(&Call, bool)> {
        let mut answered = HashSet::new();
        let mut started = HashSet::new();
        for (_, line) in self.live().rev() {
            match line {
                Line::Answered { call, .. } => {
                    answered.insert(*call);
                }
                Line::Started { call } => {
                    started.insert(*call);
                }
                Line::Replied { calls, .. } => {
                    let open = calls.iter().filter(|c| !answered.contains(&c.id));
                    return open.map(|c| (c, started.contains(&c.id))).collect();
                }
                _ => {}
            }
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat() -> Chat {
        Chat::new(
            Instruction::new("Fix it").unwrap(),
            About {
                folder: "/w".into(),
                ..About::default()
            },
        )
    }

    fn replied(ids: &[u32]) -> Line {
        let calls = ids
            .iter()
            .map(|&id| Call {
                id,
                tool: "read".into(),
                arguments: "{}".into(),
            })
            .collect();
        Line::Replied {
            text: String::new(),
            thinking: String::new(),
            calls,
            usage: None,
        }
    }

    fn answered(call: u32) -> Line {
        Line::Answered {
            call,
            ok: true,
            text: "ok".into(),
            pictures: Vec::new(),
        }
    }

    fn said(text: &str) -> Line {
        Line::said(text)
    }

    fn picture(name: &str) -> Picture {
        Picture {
            name: name.into(),
            width: 8,
            height: 4,
        }
    }

    #[test]
    fn an_empty_instruction_does_not_exist() {
        assert!(Instruction::new(" \n").is_none());
        assert!(serde_json::from_str::<Instruction>("\"\"").is_err());
    }

    #[test]
    fn a_reply_waits_for_every_answer() {
        let mut c = chat();
        c.push(replied(&[1, 2])).unwrap();
        c.push(Line::Started { call: 1 }).unwrap();
        assert_eq!(
            c.waiting()
                .iter()
                .map(|(c, s)| (c.id, *s))
                .collect::<Vec<_>>(),
            [(1, true), (2, false)]
        );
        assert_eq!(c.push(replied(&[3])), Err(Refused::CallsWaiting));
        assert_eq!(
            c.push(Line::Started { call: 1 }),
            Err(Refused::AnsweredTwice(1))
        );
        c.push(answered(1)).unwrap();
        assert_eq!(c.push(answered(1)), Err(Refused::UnknownCall(1)));
        c.push(said("wait")).unwrap();
        c.push(answered(2)).unwrap();
        assert!(c.waiting().is_empty());
        assert_eq!(c.push(replied(&[2])), Err(Refused::ReusedId(2)));
        c.push(replied(&[3])).unwrap();
    }

    #[test]
    fn a_rewind_keeps_the_lines_but_not_their_effect() {
        let mut c = chat();
        c.push(said("a")).unwrap(); // 2
        c.push(replied(&[1])).unwrap(); // 3
        c.push(Line::Rewound { to: 2 }).unwrap(); // 4
        assert!(c.waiting().is_empty());
        c.push(said("b")).unwrap(); // 5
        c.push(Line::Rewound { to: 5 }).unwrap(); // 6
        assert_eq!(c.live().map(|(n, _)| n).collect::<Vec<_>>(), [0, 1, 2, 5]);
        assert_eq!(c.push(replied(&[1])), Err(Refused::ReusedId(1)));
        assert_eq!(c.push(Line::Rewound { to: 7 }), Err(Refused::BadRewind(7)));
        let again = Chat::read(c.lines().to_vec()).unwrap();
        assert_eq!(
            again.live().map(|(n, _)| n).collect::<Vec<_>>(),
            [0, 1, 2, 5]
        );
    }

    #[test]
    fn what_is_noted_later_does_not_hide_how_the_work_stands() {
        let mut c = chat();
        assert!(matches!(c.last(), Line::Opened { .. }));
        c.push(Line::Failed { reason: "r".into() }).unwrap();
        for line in [
            Line::Mode { mode: Mode::Ask },
            Line::Titled { title: "t".into() },
            Line::Moved {
                server: "s".into(),
                model: "m".into(),
                effort: None,
            },
        ] {
            c.push(line).unwrap();
        }
        assert!(matches!(c.last(), Line::Failed { .. }));
    }

    #[test]
    fn a_copy_stands_on_its_own() {
        let mut c = chat();
        c.push(said("a")).unwrap(); // 2
        c.push(Line::Rewound { to: 1 }).unwrap(); // 3
        c.push(said("b")).unwrap(); // 4
        c.push(replied(&[1])).unwrap(); // 5
        c.push(answered(1)).unwrap(); // 6
        c.push(replied(&[2])).unwrap(); // 7
        c.push(answered(2)).unwrap(); // 8
        c.push(Line::Summed {
            upto: 7,
            text: "n".into(),
        })
        .unwrap(); // 9
        c.push(replied(&[3])).unwrap(); // 10
        c.push(said("later")).unwrap(); // 11
        let (copy, from) = c
            .copy(
                10,
                About {
                    kind: Kind::Fork,
                    ..c.about()
                },
            )
            .unwrap();
        assert!(copy.waiting().is_empty());
        assert_eq!(copy.about().kind, Kind::Fork);
        // The last one is the answer of the call that was not finished.
        assert_eq!(from, [0, 1, 4, 5, 6, 7, 8, 9, 10]);
        assert_eq!(copy.lines().len(), 10);
        // The notes still point at the second reply.
        assert!(matches!(copy.lines()[7], Line::Summed { upto: 5, .. }));
        assert!(matches!(&copy.lines()[5], Line::Replied { calls, .. } if calls[0].id == 2));
        assert!(
            copy.live()
                .all(|(_, l)| !matches!(l, Line::Said { text, .. } if text != "b"))
        );
        assert!(c.copy(12, About::default()).is_err());
    }

    #[test]
    fn pictures_stay_with_their_message() {
        let mut c = chat().with_pictures(vec![picture("a.png")]);
        let line = Line::Said {
            text: "b".into(),
            pictures: vec![picture("b.png")],
        };
        c.push(line.clone()).unwrap();
        let again = Chat::read(c.lines().to_vec()).unwrap();
        let (copy, _) = c.copy(2, About::default()).unwrap();
        for chat in [again, copy] {
            assert_eq!(chat.pictures(), [picture("a.png")]);
            assert_eq!(chat.lines()[2], line);
        }
    }

    #[test]
    fn a_newer_file_is_refused() {
        assert_eq!(
            Chat::read(vec![Line::Format { version: 9 }]).unwrap_err(),
            Refused::Newer(9)
        );
        assert_eq!(Chat::read(vec![]).unwrap_err(), Refused::BadStart);
    }

    /// People keep these files. A change here needs a new format number.
    #[test]
    fn the_written_shape_does_not_change() {
        let call = Call {
            id: 1,
            tool: "read".into(),
            arguments: "{}".into(),
        };
        let usage = Usage {
            prompt: 9,
            cached: 4,
            reply: 2,
            guess: 8,
            took: Some((900, 1500)),
            window: 0,
            compact: 0,
            effort: None,
        };
        for (line, json) in [
            (
                Line::Format { version: 1 },
                r#"{"type":"format","version":1}"#,
            ),
            (
                Line::Opened {
                    first: Instruction::new("a").unwrap(),
                    pictures: Vec::new(),
                    about: About::default(),
                },
                r#"{"type":"opened","first":"a","about":{"folder":"","server":"","model":"","kind":"main"}}"#,
            ),
            (
                Line::Moved {
                    server: "s".into(),
                    model: "m".into(),
                    effort: None,
                },
                r#"{"type":"moved","server":"s","model":"m"}"#,
            ),
            (
                Line::Moved {
                    server: "s".into(),
                    model: "m".into(),
                    effort: Some(Effort::Xhigh),
                },
                r#"{"type":"moved","server":"s","model":"m","effort":"xhigh"}"#,
            ),
            (Line::Rewound { to: 3 }, r#"{"type":"rewound","to":3}"#),
            (said("hi"), r#"{"type":"said","text":"hi"}"#),
            (
                Line::Said {
                    text: "hi".into(),
                    pictures: vec![picture("a.png")],
                },
                r#"{"type":"said","text":"hi","pictures":[{"name":"a.png","width":8,"height":4}]}"#,
            ),
            (Line::Hidden, r#"{"type":"hidden"}"#),
            (
                Line::Nudged {
                    why: Nudge::Todo,
                    text: "t".into(),
                },
                r#"{"type":"nudged","why":"todo","text":"t"}"#,
            ),
            (
                Line::Replied {
                    text: "t".into(),
                    thinking: String::new(),
                    calls: vec![call],
                    usage: Some(usage),
                },
                r#"{"type":"replied","text":"t","calls":[{"id":1,"tool":"read","arguments":"{}"}],"usage":{"prompt":9,"cached":4,"reply":2,"guess":8,"took":[900,1500]}}"#,
            ),
            (
                Line::Cut {
                    text: "t".into(),
                    why: Why::Length,
                },
                r#"{"type":"cut","text":"t","why":"length"}"#,
            ),
            (Line::Started { call: 1 }, r#"{"type":"started","call":1}"#),
            (
                answered(1),
                r#"{"type":"answered","call":1,"ok":true,"text":"ok"}"#,
            ),
            (
                Line::Cleared { calls: vec![1] },
                r#"{"type":"cleared","calls":[1]}"#,
            ),
            (
                Line::Summed {
                    upto: 4,
                    text: "n".into(),
                },
                r#"{"type":"summed","upto":4,"text":"n"}"#,
            ),
            (
                Line::Failed { reason: "r".into() },
                r#"{"type":"failed","reason":"r"}"#,
            ),
            (Line::Continued, r#"{"type":"continued"}"#),
            (
                Line::Spent { usage },
                r#"{"type":"spent","usage":{"prompt":9,"cached":4,"reply":2,"guess":8,"took":[900,1500]}}"#,
            ),
            (
                Line::Checked {
                    command: "c".into(),
                    ok: true,
                },
                r#"{"type":"checked","command":"c","ok":true}"#,
            ),
        ] {
            assert_eq!(serde_json::to_string(&line).unwrap(), json);
            assert_eq!(serde_json::from_str::<Line>(json).unwrap(), line);
        }
        // Files from before the time was measured.
        let old = r#"{"type":"spent","usage":{"prompt":9,"cached":4,"reply":2,"guess":8}}"#;
        let usage = Usage {
            took: None,
            ..usage
        };
        assert_eq!(
            serde_json::from_str::<Line>(old).unwrap(),
            Line::Spent { usage }
        );
        assert!(serde_json::from_str::<Line>(r#"{"type":"said","text":"a","new":1}"#).is_err());
        assert!(serde_json::from_str::<Line>(r#"{"type":"tomorrow"}"#).is_err());
    }

    #[test]
    fn tools_stay_when_the_chat_goes_back() {
        let head = |names: &[&str]| Line::Head {
            system: "s".into(),
            tools: names
                .iter()
                .map(|name| Tool {
                    name: (*name).into(),
                    description: String::new(),
                    parameters: Value::Null,
                })
                .collect(),
        };
        let mut c = chat();
        c.push(head(&["read"])).unwrap(); // 2
        assert!(c.about().with.is_empty());
        c.push(Line::Rewound { to: 1 }).unwrap(); // 3
        c.push(head(&["read", "canvas_look"])).unwrap(); // 4
        assert_eq!(c.about().with, ["canvas"]);
        c.push(Line::Rewound { to: 1 }).unwrap(); // 5
        assert_eq!((c.about().with, c.head()), (vec!["canvas".into()], None));
    }
}
