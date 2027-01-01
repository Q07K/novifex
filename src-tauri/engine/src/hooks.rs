//! Runs the hooks of plugins: programs that Claude Code would start at set times. They follow its rules, so that a
//! plugin made for it works here as it is.

mod answer;
mod config;
mod input;
mod program;
#[cfg(test)]
mod tests;
mod transcript;

pub use config::{Found, Hook, Later, On, Run, Unused, Why, read};

use crate::desk::Inner;
use crate::exec::Folder;
use crate::room::{Begins, Room};
use crate::{extend, locked};
use answer::Answer;
use input::Who;
use novifex_model::Stop;
use novifex_rules::context::{self, Limits};
use novifex_rules::record::{Chat, Kind, Line};
use novifex_wire::Event;
use program::{Around, Waited};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use transcript::Transcript;

/// Hooks at these times hear what the person says before the model does.
const OF_MESSAGES: [On; 2] = [On::UserPromptExpansion, On::UserPromptSubmit];

/// Where the hooks of a plugin keep what they want to find again.
pub fn data(home: &Path, plugin: &str) -> PathBuf {
    home.join("hooks/data").join(plugin)
}

/// Forgets what was written down for hooks about a chat that is gone.
pub fn forget(home: &Path, chat: &str) {
    transcript::remove(home, chat);
}

/// The chat as a helper may know it. What the person has just said is missing if a hook may still block it.
pub fn checked(home: &Path, mut chat: Chat) -> Chat {
    let hears = |hook: &Hook| OF_MESSAGES.contains(&hook.on);
    let waits = chat.unchecked();
    if chat.about().guest.is_none() && !waits.is_empty() && extend::hooks_on(home).iter().any(hears)
    {
        for line in waits {
            let why = "No hook had seen this message yet, so the helper did not get it.";
            let reason = why.into();
            // It is a message, so it fits.
            let _ = chat.push(Line::Barred { line, reason });
        }
    }
    chat
}

/// The hooks that are on while a chat works.
pub struct Hooks<'a> {
    desk: Arc<Inner>,
    room: Arc<Room>,
    folder: &'a Folder,
    all: Vec<Hook>,
    who: Who,
    transcript: Mutex<Transcript>,
}

/// What came of the messages that no hook had seen.
pub enum Checked {
    /// There was none.
    Nothing,
    /// The record says more now, or the person has stopped the work.
    More,
    /// A hook wants the work to end.
    End(String),
}

impl<'a> Hooks<'a> {
    /// None if nothing is on.
    pub fn of(desk: &Arc<Inner>, room: &Arc<Room>, folder: &'a Folder) -> Option<Self> {
        let all = extend::hooks_on(&desk.home);
        if all.is_empty() {
            return None;
        }
        let who = who(desk, room);
        Some(Self {
            desk: Arc::clone(desk),
            room: Arc::clone(room),
            folder,
            all,
            transcript: Mutex::new(Transcript::open(&desk.home, &who)),
            who,
        })
    }

    pub fn has(&self, on: On) -> bool {
        self.all.iter().any(|hook| hook.on == on)
    }

    /// Runs the hooks for what happens now and waits for them. `what` is what a matcher looks at, and `more` is what they
    /// hear besides the usual.
    pub fn fire(
        &self,
        on: On,
        what: &str,
        more: Value,
        call: Option<(&str, &Value)>,
        limits: &Limits,
        stop: &Stop,
    ) -> Answer {
        let root = self.folder.root();
        let fits = |hook: &&Hook| {
            hook.on == on
                && hook.later == Later::No
                // The person may have removed the plugin in the meantime. A missing script could look like a no.
                && hook.root.is_dir()
                && hook.fits(what, call, root)
        };
        let hooks: Vec<&Hook> = self.all.iter().filter(fits).collect();
        if hooks.is_empty() {
            return Answer::default();
        }
        let input = self.input(on, more);
        let around = Around {
            home: &self.desk.home,
            project: root,
            shell: &self.desk.shell,
        };
        let run = |hook: &Hook| {
            let ended = program::start(hook, &input, &around).map(|mut running| {
                match running.wait(hook.limit, stop, false) {
                    Waited::Ended(ended) => ended,
                    Waited::Later => unreachable!("nobody has allowed it"),
                }
            });
            answer::read(hook, ended)
        };
        let all = std::thread::scope(|threads| {
            let run = &run;
            let running: Vec<_> = hooks
                .iter()
                .map(|h| threads.spawn(move || run(h)))
                .collect();
            let ended = running.into_iter().map(|t| t.join().unwrap_or_default());
            ended.collect()
        });
        let mut answer = answer::together(all);
        answer.shorten(on, limits.usable() / 4);
        self.tell(&answer);
        answer
    }

    /// What they hear. Writes down for them what has happened so far.
    fn input(&self, on: On, more: Value) -> Value {
        let chat = self.room.chat();
        let waits = if self.hears_messages() {
            chat.unchecked()
        } else {
            Vec::new()
        };
        let (at, shell) = (self.room.times(), &self.desk.shell);
        let mut transcript = locked(&self.transcript);
        if let Err(why) = transcript.catch_up(&chat, &at, &waits, shell, self.folder) {
            self.tell_once(&why);
        }
        let mut input = input::base(
            on,
            &self.who,
            last_message(&chat, usize::MAX),
            self.folder.root(),
            self.room.mode(),
            &chat.about().model,
            transcript.path(),
        );
        if let Value::Object(more) = more {
            input.extend(more);
        }
        Value::Object(input)
    }

    fn tell(&self, answer: &Answer) {
        for text in &answer.notices {
            (self.desk.tell)(Event::Notice { text: text.clone() });
        }
        answer.once.iter().for_each(|text| self.tell_once(text));
    }

    /// The same words come only once in a chat. A hook that fails would fail again at every step.
    fn tell_once(&self, text: &str) {
        if self.room.is_news(text) {
            (self.desk.tell)(Event::Notice { text: text.into() });
        }
    }

    fn hears_messages(&self) -> bool {
        OF_MESSAGES.iter().any(|on| self.has(*on))
    }

    /// At the first work of a chat since it was made or opened. Returns why the work has to end.
    pub fn start(&self, limits: &Limits, stop: &Stop) -> Result<Option<String>, String> {
        let Some(begins) = self.room.begins() else {
            return Ok(None);
        };
        let source = match begins {
            Begins::New => "startup",
            Begins::Copy => "fork",
            // It is still the same piece of work.
            Begins::Again if self.who.agent.is_some() => return Ok(None),
            Begins::Again => "resume",
        };
        let end = self.start_from(source, limits, stop)?;
        if stop.pressed() {
            self.room.set_begins(begins);
        }
        Ok(end)
    }

    /// After a summary has taken the place of what the hooks had said.
    pub fn start_anew(&self, limits: &Limits, stop: &Stop) -> Result<Option<String>, String> {
        self.start_from("compact", limits, stop)
    }

    fn start_from(
        &self,
        source: &str,
        limits: &Limits,
        stop: &Stop,
    ) -> Result<Option<String>, String> {
        let (on, what, more) = match &self.who.agent {
            Some((_, kind)) => (On::SubagentStart, *kind, Value::Null),
            None => (On::SessionStart, source, json!({"source": source})),
        };
        let answer = self.fire(on, what, more, None, limits, stop);
        if stop.pressed() {
            return Ok(None);
        }
        let chat = self.room.chat();
        for line in lines(on, answer.told) {
            // Otherwise the same rules would pile up each time the app starts.
            if !context::still_has(&chat, &line) {
                self.room.add(line)?;
            }
        }
        Ok(answer.end)
    }

    /// Shows the hooks what the person has said before the model gets it.
    pub fn check(&self, limits: &Limits, stop: &Stop) -> Result<Checked, String> {
        if self.who.agent.is_some() || !self.hears_messages() {
            return Ok(Checked::Nothing);
        }
        let chat = self.room.chat();
        let waits = chat.unchecked();
        if waits.is_empty() {
            return Ok(Checked::Nothing);
        }
        for line in waits {
            let text = match &chat.lines()[line] {
                Line::Opened { first, .. } => first.as_str(),
                Line::Said { text, .. } => text,
                _ => continue,
            };
            let id = self.who.prompt_id(line);
            let named = extend::meant(&self.desk, self.folder.root(), text).map(|skill| {
                let more = json!({
                    "prompt_id": id, "expansion_type": "slash_command", "command_name": skill.name,
                    "command_args": skill.task, "command_source": skill.source, "prompt": text
                });
                (On::UserPromptExpansion, skill.name, more)
            });
            let more = json!({"prompt_id": id, "prompt": text});
            let said = (On::UserPromptSubmit, String::new(), more);
            let (mut told, mut barred) = (Vec::new(), None);
            for (on, what, more) in named.into_iter().chain([said]) {
                let answer = self.fire(on, &what, more, None, limits, stop);
                if stop.pressed() {
                    return Ok(Checked::More);
                }
                if let Some(why) = answer.end {
                    return Ok(Checked::End(why));
                }
                if let Some((plugin, why)) = answer.block {
                    barred = Some(format!("Blocked by the hook of {plugin}: {why}"));
                    break;
                }
                told.extend(lines(on, answer.told));
            }
            if let Some(reason) = barred {
                self.room.add(Line::Barred { line, reason })?;
                continue;
            }
            self.room.add(Line::Passed { line })?;
            for line in told {
                self.room.add(line)?;
            }
        }
        Ok(Checked::More)
    }
}

/// The lines for what hooks say to the model.
fn lines(on: On, told: Vec<(String, String)>) -> impl Iterator<Item = Line> {
    told.into_iter().map(move |(from, text)| Line::Hooked {
        event: on.name().into(),
        from,
        text,
    })
}

/// The last message up to this line.
fn last_message(chat: &Chat, upto: usize) -> usize {
    let is_message = |line: &Line| matches!(line, Line::Said { .. } | Line::Opened { .. });
    let mut lines = chat.live().rev();
    lines
        .find(|(n, line)| *n <= upto && is_message(line))
        .map_or(1, |(n, _)| n)
}

/// A helper belongs to the chat that it works for.
fn who(desk: &Arc<Inner>, room: &Room) -> Who {
    let (chat, about) = (room.chat(), room.about());
    let (Kind::Agent, Some(parent)) = (about.kind, about.parent) else {
        return Who::main(&room.id);
    };
    // The name of a helper begins with its role, unless the person has given it another one.
    let is_review = chat.lines().iter().rev().find_map(|line| match line {
        Line::Titled { title } if title.starts_with("/review ") => Some(true),
        Line::Titled { title } if title.starts_with("/explore ") => Some(false),
        _ => None,
    });
    let role = if is_review == Some(true) {
        "review"
    } else {
        "explore"
    };
    let of_parent = desk.room(&parent.chat);
    Who {
        agent: Some((room.id.clone(), input::agent_type(role))),
        prompt: Some(of_parent.map_or(1, |room| last_message(&room.chat(), parent.line))),
        session: parent.chat,
    }
}
