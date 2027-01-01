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
use crate::room::{Begins, Post, Room};
use crate::{extend, locked};
pub use answer::Answer;
use input::Who;
use novifex_model::{Error, Stop};
use novifex_rules::context::{self, Limits};
use novifex_rules::guard;
use novifex_rules::record::{Call, Chat, Kind, Line};
use novifex_wire::Event;
use program::{Around, Running, Waited};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use transcript::Transcript;

/// Hooks at these times hear what the person says before the model does.
const OF_MESSAGES: [On; 2] = [On::UserPromptExpansion, On::UserPromptSubmit];

/// How often in a row they may keep the work from ending.
const MOST_STOPS: usize = 8;

/// How often in a row they may wake a chat without a word of the person.
pub const MOST_WAKES: usize = 8;

/// Where the hooks of a plugin keep what they want to find again.
pub fn data(home: &Path, plugin: &str) -> PathBuf {
    home.join("hooks/data").join(plugin)
}

/// Forgets what was written down for hooks about a chat that is gone.
pub fn forget(home: &Path, chat: &str) {
    transcript::remove(home, chat);
}

/// The chat as others than its own work may know it: a helper, or a request for a title. What the person has just said is missing if a hook may still block it.
pub fn checked(home: &Path, mut chat: Chat) -> Chat {
    let hears = |hook: &Hook| OF_MESSAGES.contains(&hook.on);
    let waits = chat.unchecked();
    if chat.about().guest.is_none() && !waits.is_empty() && extend::hooks_on(home).iter().any(hears)
    {
        for line in waits {
            let why = "No hook had seen this message yet, so nobody else got it.";
            let reason = why.into();
            // It is a message, so it fits.
            let _ = chat.push(Line::Barred { line, reason });
        }
    }
    chat
}

/// What the model may hear of hooks that were not waited for, where nobody knows how much room it has.
const SHORT: u32 = 2000;

/// The hooks that nobody waits for, by chat. They go on when the work of the chat is over.
#[derive(Default)]
pub struct Behind(Mutex<Left>);

#[derive(Default)]
struct Left {
    hooks: Vec<(String, Stop)>,
    /// The program ends, so a new one has no time any more.
    is_over: bool,
}

impl Behind {
    fn add(&self, chat: &str, stop: &Stop) {
        let mut left = locked(&self.0);
        if left.is_over {
            stop.press();
        }
        left.hooks.push((chat.into(), stop.clone()));
    }

    fn remove(&self, stop: &Stop) {
        locked(&self.0).hooks.retain(|(_, other)| !other.is(stop));
    }

    /// The chat is gone.
    pub fn end_chat(&self, chat: &str) {
        let left = locked(&self.0);
        let of_chat = left.hooks.iter().filter(|(of, _)| of == chat);
        of_chat.for_each(|(_, stop)| stop.press());
    }

    pub fn end_all(&self) {
        let mut left = locked(&self.0);
        left.is_over = true;
        left.hooks.iter().for_each(|(_, stop)| stop.press());
    }

    pub fn is_empty(&self) -> bool {
        locked(&self.0).hooks.is_empty()
    }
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

/// A call in the words of hooks.
pub struct Called {
    name: String,
    input: Value,
    id: String,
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
        let most = limits.usable() / 4;
        let mut answer = self.ask(on, what, more, call, most, stop);
        answer.shorten(on, most);
        self.tell(&answer);
        answer
    }

    /// `most` is how much of a hook that is not waited for the model may hear.
    fn ask(
        &self,
        on: On,
        what: &str,
        more: Value,
        call: Option<(&str, &Value)>,
        most: u32,
        stop: &Stop,
    ) -> Answer {
        let root = self.folder.root();
        let fits = |hook: &&Hook| {
            hook.on == on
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
            let mut running = match program::start(hook, &input, &around) {
                Ok(running) => running,
                Err(why) => return answer::read(hook, Err(why)),
            };
            if hook.later == Later::No {
                match running.wait(hook.limit, stop, true) {
                    Waited::Ended(ended) => return answer::read(hook, Ok(ended)),
                    Waited::Later => {}
                }
            }
            self.leave(hook.clone(), running, most);
            Answer::default()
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
        answer::together(all)
    }

    /// Goes on without waiting. What the hook says comes later, see `Room::post`.
    fn leave(&self, hook: Hook, mut running: Running, most: u32) {
        let (desk, room, stop) = (
            Arc::clone(&self.desk),
            Arc::clone(&self.room),
            Stop::default(),
        );
        // The one who waits for a helper has its report by then.
        let is_helper = self.who.agent.is_some();
        desk.behind.add(&room.id, &stop);
        std::thread::spawn(move || {
            // Claude Code limits only the others.
            let limit = match hook.later {
                Later::Wake => hook.limit,
                Later::Async | Later::No => Duration::MAX,
            };
            let ended = match running.wait(limit, &stop, false) {
                Waited::Ended(ended) => Ok(ended),
                Waited::Later => unreachable!("nobody has allowed it"),
            };
            drop(running);
            let (mut answer, wakes) = answer::later(&hook, ended);
            answer.shorten(hook.on, most);
            if !stop.pressed() {
                tell(&desk, &room, &answer);
                let all: Vec<String> = answer.told.into_iter().map(|(_, text)| text).collect();
                let told = (!all.is_empty()).then(|| (hook.plugin, all.join("\n\n")));
                let line = lines(hook.on, told.into_iter().collect()).next();
                if let Some(line) = line {
                    let wakes = wakes && !is_helper && desk.titles.stays_open();
                    match room.post(line, wakes) {
                        Post::Kept => {}
                        Post::TooOften => {
                            let text = format!(
                                "Hooks have woken this chat {MOST_WAKES} times in a row. It rests now until you write something."
                            );
                            (desk.tell)(Event::Notice { text });
                        }
                        Post::Wake => desk.wake(&room),
                    }
                }
            }
            desk.behind.remove(&stop);
        });
    }

    pub fn called(&self, call: &Call, arguments: &Value) -> Called {
        let (name, input) = input::tool(&call.tool, arguments, self.folder, &self.desk.shell);
        let id = input::call_id(self.who.own(), call.id);
        Called { name, input, id }
    }

    /// Before a call runs.
    pub fn before(&self, called: &Called, limits: &Limits, stop: &Stop) -> Answer {
        self.of_tool(On::PreToolUse, called, json!({}), limits, stop)
    }

    /// While the person is asked about a call.
    pub fn while_asking(&self, called: &Called, limits: &Limits, stop: &Stop) -> Answer {
        self.of_tool(On::PermissionRequest, called, json!({}), limits, stop)
    }

    /// After a call has run.
    pub fn after(
        &self,
        called: &Called,
        (call, arguments): (&Call, &Value),
        outcome: &Result<String, String>,
        took: Duration,
        limits: &Limits,
        stop: &Stop,
    ) -> Answer {
        let took = took.as_millis() as u64;
        let (on, more) = match outcome {
            Ok(text) => {
                let text = guard::mask(text).0;
                let response = input::response(&call.tool, arguments, &text, self.folder);
                let more = json!({"tool_response": response, "duration_ms": took});
                (On::PostToolUse, more)
            }
            Err(text) => {
                let error = input::error(&call.tool, &guard::mask(text).0);
                // Nothing is asked after a stop.
                let more = json!({"error": error, "is_interrupt": false, "duration_ms": took});
                (On::PostToolUseFailure, more)
            }
        };
        self.of_tool(on, called, more, limits, stop)
    }

    fn of_tool(
        &self,
        on: On,
        called: &Called,
        mut more: Value,
        limits: &Limits,
        stop: &Stop,
    ) -> Answer {
        more["tool_name"] = called.name.clone().into();
        more["tool_input"] = called.input.clone();
        if on != On::PermissionRequest {
            more["tool_use_id"] = called.id.clone().into();
        }
        let call = Some((&*called.name, &called.input));
        self.fire(on, &called.name, more, call, limits, stop)
    }

    /// When the model has finished. Says whether the work goes on all the same.
    pub fn finished(&self, limits: &Limits, stop: &Stop) -> Result<bool, String> {
        if self.who.agent.is_some() || !self.has(On::Stop) {
            return Ok(false);
        }
        let chat = self.room.chat();
        let count = context::stops(&chat);
        let last = chat.live().rev().find_map(|(_, line)| match line {
            Line::Replied { text, .. } => Some(text.as_str()),
            _ => None,
        });
        let more = json!({
            "stop_hook_active": count > 0, "last_assistant_message": last.unwrap_or_default(),
            "background_tasks": [], "session_crons": []
        });
        let answer = self.fire(On::Stop, "", more, None, limits, stop);
        if let Some(why) = answer.end {
            // There is nothing left to end.
            (self.desk.tell)(Event::Notice { text: why });
            return Ok(false);
        }
        let told: Vec<_> = answer.told.into_iter().chain(answer.block).collect();
        if told.is_empty() || stop.pressed() {
            return Ok(false);
        }
        if count >= MOST_STOPS {
            let text = format!(
                "Hooks have kept this work from ending {MOST_STOPS} times in a row. It ends now all the same."
            );
            (self.desk.tell)(Event::Notice { text });
            return Ok(false);
        }
        for line in lines(On::Stop, told) {
            self.room.add(line)?;
        }
        Ok(true)
    }

    /// When the work has failed. Nobody reads the answers.
    pub fn failed(&self, kind: &str, reason: &str, stop: &Stop) {
        if self.who.agent.is_none() {
            let more = json!({
                "error": kind, "error_details": reason, "last_assistant_message": reason
            });
            let answer = self.ask(On::StopFailure, kind, more, None, SHORT, stop);
            self.tell(&answer);
        }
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
            tell_once(&self.desk, &self.room, &why);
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
        tell(&self.desk, &self.room, answer);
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

/// Tells the person what is for the person.
fn tell(desk: &Inner, room: &Room, answer: &Answer) {
    for text in &answer.notices {
        (desk.tell)(Event::Notice { text: text.clone() });
    }
    answer
        .once
        .iter()
        .for_each(|text| tell_once(desk, room, text));
}

/// The same words come only once in a chat. A hook that fails would fail again at every step.
fn tell_once(desk: &Inner, room: &Room, text: &str) {
    if room.is_news(text) {
        (desk.tell)(Event::Notice { text: text.into() });
    }
}

/// What hooks call this failure.
pub fn kind_of(error: &Error) -> &'static str {
    match error {
        Error::Status { code: 429, .. } => "rate_limit",
        Error::Status {
            code: 401 | 403, ..
        } => "authentication_failed",
        Error::Status { code: 404, .. } => "model_not_found",
        Error::Status { code: 400, .. } | Error::TooLong { .. } => "invalid_request",
        Error::Status { code: 500.., .. } => "server_error",
        _ => "unknown",
    }
}

/// The lines for what hooks say to the model.
pub fn lines(on: On, told: Vec<(String, String)>) -> impl Iterator<Item = Line> {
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
