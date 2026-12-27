//! Writes down what another program does. Our record knows one step at a time: a reply, then the answers to its calls.
//! These programs do several things at once, so whatever comes too early waits here.

use crate::room::Room;
use novifex_model::Delta;
use novifex_rules::guard;
use novifex_rules::record::{Call, Line};
use serde_json::Value;

/// What fits in the answer of one call.
const LONGEST: usize = 16_000;

pub struct Scribe<'a> {
    room: &'a Room,
    /// Calls in the record that have no answer yet.
    open: Vec<Open>,
    held: Vec<Held>,
    /// Finished, but not in the record.
    text: String,
    thinking: String,
}

struct Open {
    /// The name the program gave it.
    key: String,
    call: u32,
    /// What it has printed so far.
    output: String,
}

struct Held {
    text: String,
    thinking: String,
    key: String,
    tool: String,
    arguments: Value,
    answer: Option<(bool, String)>,
}

impl<'a> Scribe<'a> {
    pub fn new(room: &'a Room) -> Self {
        Self {
            room,
            open: Vec::new(),
            held: Vec::new(),
            text: String::new(),
            thinking: String::new(),
        }
    }

    /// More of what the program is writing just now.
    pub fn delta(&mut self, delta: Delta) -> Result<(), String> {
        // A call belongs to the text before it.
        if !matches!(delta, Delta::Tool(_)) {
            self.tell_text()?;
        }
        self.room.delta(delta);
        Ok(())
    }

    /// A finished piece of text.
    pub fn wrote(&mut self, text: &str) -> Result<(), String> {
        self.tell_text()?;
        join(&mut self.text, text);
        Ok(())
    }

    pub fn thought(&mut self, text: &str) -> Result<(), String> {
        self.tell_text()?;
        join(&mut self.thinking, text);
        Ok(())
    }

    pub fn call(&mut self, key: String, tool: String, arguments: Value) {
        self.held.push(Held {
            text: std::mem::take(&mut self.text),
            thinking: std::mem::take(&mut self.thinking),
            key,
            tool,
            arguments,
            answer: None,
        });
    }

    pub fn output(&mut self, key: &str, text: &str) {
        if let Some(open) = self.open.iter_mut().find(|o| o.key == key) {
            self.room.output(open.call, text);
            open.output.push_str(text);
        }
    }

    pub fn answer(&mut self, key: &str, ok: bool, text: &str) -> Result<(), String> {
        self.settle()?;
        if let Some(place) = self.open.iter().position(|o| o.key == key) {
            let open = self.open.remove(place);
            self.answered(open.call, ok, text)?;
        } else if let Some(held) = self.held.iter_mut().find(|h| h.key == key) {
            held.answer = Some((ok, text.to_string()));
        }
        self.settle()
    }

    /// Writes down the calls that waited for their turn.
    pub fn settle(&mut self) -> Result<(), String> {
        while self.open.is_empty() && !self.held.is_empty() {
            let (mut text, mut thinking) = (String::new(), String::new());
            let mut calls = Vec::new();
            let mut answers = Vec::new();
            let first = self.room.chat().next_id();
            for (id, held) in (first..).zip(std::mem::take(&mut self.held)) {
                join(&mut text, &held.text);
                join(&mut thinking, &held.thinking);
                calls.push(Call {
                    id,
                    tool: held.tool,
                    arguments: held.arguments.to_string(),
                });
                self.open.push(Open {
                    key: held.key,
                    call: id,
                    output: String::new(),
                });
                answers.extend(held.answer.map(|(ok, text)| (id, ok, text)));
            }
            self.reply(text, thinking, calls)?;
            for open in &self.open {
                self.room.add(Line::Started { call: open.call })?;
            }
            for (call, ok, text) in answers {
                self.open.retain(|o| o.call != call);
                self.answered(call, ok, &text)?;
            }
        }
        Ok(())
    }

    /// The program goes on without waiting for these calls any longer.
    pub fn leave_open(&mut self, ok: bool, text: &str) -> Result<(), String> {
        self.settle()?;
        while !self.open.is_empty() {
            for open in std::mem::take(&mut self.open) {
                let all = format!("{}\n{text}", open.output.trim_end());
                self.answered(open.call, ok, all.trim_start())?;
            }
            self.settle()?;
        }
        Ok(())
    }

    /// Everything that was finished goes into the record.
    pub fn finish(&mut self) -> Result<(), String> {
        self.leave_open(true, super::BEHIND)?;
        self.tell_text()
    }

    /// Closes the record after a stop or a failure. Returns the text that never became a reply.
    pub fn break_off(&mut self, why: &str) -> Result<String, String> {
        let text = std::mem::take(&mut self.text);
        self.leave_open(false, why)?;
        let draft = self.room.forget_draft();
        Ok(if draft.trim().is_empty() { text } else { draft })
    }

    pub fn is_busy(&self) -> bool {
        !self.open.is_empty() || !self.held.is_empty()
    }

    /// Text that no call belongs to is a reply of its own.
    fn tell_text(&mut self) -> Result<(), String> {
        if self.is_busy() || self.text.is_empty() {
            return Ok(());
        }
        let (text, thinking) = (
            std::mem::take(&mut self.text),
            std::mem::take(&mut self.thinking),
        );
        self.reply(text, thinking, Vec::new())
    }

    fn reply(&self, text: String, thinking: String, calls: Vec<Call>) -> Result<(), String> {
        self.room.forget_draft();
        self.room.add(Line::Replied {
            text,
            thinking,
            calls,
            usage: None,
        })?;
        Ok(())
    }

    fn answered(&self, call: u32, ok: bool, text: &str) -> Result<(), String> {
        let text = text.replace("\r\n", "\n");
        let (text, _) = guard::mask(&crate::tools::shorten(text.trim_end(), LONGEST));
        self.room.add(Line::Answered {
            call,
            ok,
            text,
            pictures: Vec::new(),
        })?;
        Ok(())
    }
}

fn join(all: &mut String, more: &str) {
    if !all.is_empty() && !more.is_empty() {
        all.push_str("\n\n");
    }
    all.push_str(more);
}
