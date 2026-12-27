//! One run of a program: starts it, listens to it, and passes the person's words and decisions on.

use super::claude::{self, Claude};
use super::codex::{self, Codex};
use super::scribe::Scribe;
use super::{BEHIND, Heard, Known, Talk, Words, last_reply, note_said, reason, same, take_queue};
use crate::desk::Inner;
use crate::exec::{Folder, Program, Writes};
use crate::room::Room;
use novifex_model::{Delta, Stop};
use novifex_rules::guard;
use novifex_rules::policy::Mode;
use novifex_rules::record::{Line, Why};
use novifex_wire::chat::{Meter, State, Verdict, When};
use serde_json::Value;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::Scope;
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(50);
/// A pause after which the calls we know of are all there are for now.
const QUIET: Duration = Duration::from_millis(250);
/// It must have begun by then.
const START: Duration = Duration::from_secs(if cfg!(test) { 8 } else { 90 });
/// If all it says is rubbish, there is no point in waiting that long.
const RUBBISH: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });
/// Longer than any model thinks without a word.
const SILENCE: Duration = Duration::from_secs(if cfg!(test) { 8 } else { 20 * 60 });
/// To write down its own record of the conversation when we are done.
const CLOSE: Duration = Duration::from_secs(5);

pub struct Run<'a> {
    pub desk: &'a Inner,
    pub room: &'a Room,
    pub stop: &'a Stop,
    pub known: &'a Known,
    pub file: &'a Path,
    pub folder: &'a Folder,
    pub model: &'a str,
}

pub enum Went {
    Done,
    /// The person pressed stop. With the text that was being written.
    Stopped(String),
    Lost,
}

enum Happened {
    Line(String),
    /// It prints nothing more.
    End,
    Decided {
        id: String,
        verdict: Verdict,
        note: String,
    },
}

/// A question that the person sees now.
struct Open {
    id: String,
    /// Takes the card away.
    gone: Stop,
    same: Vec<String>,
}

struct Going<'a> {
    run: &'a Run<'a>,
    talk: Box<dyn Talk>,
    program: Program,
    scribe: Scribe<'a>,
    tell: Sender<Happened>,
    asks: Vec<Open>,
    /// Where the record was before the first message and after each one that it got.
    said: Vec<usize>,
    /// How it was started, and what the person chose last.
    begun: Mode,
    mode: Mode,
    /// It has named its session.
    ready: bool,
    rubbish: Option<String>,
}

impl Run<'_> {
    pub fn go(
        &self,
        old: Option<String>,
        words: Words,
        writes: &mut Writes,
    ) -> Result<Went, String> {
        let mode = self.room.mode();
        let folder = Folder::open(self.folder.root())?;
        let (talk, arguments, more): (Box<dyn Talk>, _, &[_]) = if self.known.id == "codex" {
            let talk = Codex::new(mode, self.model, folder, old);
            (Box::new(talk), codex::arguments(), &[])
        } else {
            let own = self.may_use_folder_settings(mode)?;
            let arguments = claude::arguments(mode, self.model, old.as_deref(), own);
            (
                Box::new(Claude::new(mode, folder, old.is_some())),
                arguments,
                &[claude::TELL_REST],
            )
        };
        if self.stop.pressed() {
            return Ok(Went::Stopped(String::new()));
        }
        let (tell, happened) = channel();
        let on = {
            let tell = tell.clone();
            move |line: Option<String>| {
                tell.send(line.map_or(Happened::End, Happened::Line))
                    .is_ok()
            }
        };
        writes.begin();
        let program = Program::start(self.file, &arguments, more, self.folder.root(), on)
            .map_err(|why| format!("{} could not be started: {why}", self.known.title))?;
        std::thread::scope(|threads| {
            let mut going = Going {
                run: self,
                talk,
                program,
                scribe: Scribe::new(self.room),
                tell,
                asks: Vec::new(),
                said: vec![last_reply(&self.room.chat()).map_or(0, |n| n + 1)],
                begun: mode,
                mode,
                ready: false,
                rubbish: None,
            };
            going.say(words);
            let went = going.follow(threads, &happened, writes);
            // Nobody would see what it does from now on, so it must not begin anything.
            if matches!(went, Ok(Went::Done)) && !going.talk.would_wake() {
                going.program.close(CLOSE);
            }
            going.program.watch(writes);
            going.asks.iter().for_each(|a| a.gone.press());
            let Going {
                program,
                mut scribe,
                talk,
                said,
                ..
            } = going;
            // First nothing runs any more, then it is written down.
            drop(program);
            let went = match went {
                Ok(Went::Stopped(_)) => Ok(Went::Stopped(
                    scribe.break_off("[The user stopped the work. This may be half done.]")?,
                )),
                Err(why) => {
                    let text = scribe.break_off(
                        "[The program ended before this was done. It may be half done.]",
                    )?;
                    if !text.trim().is_empty() {
                        let why = Why::Server;
                        self.room.add(Line::Cut { text, why })?;
                    }
                    Err(why)
                }
                went => return went,
            };
            self.wait_again(said[said.len() - 1 - talk.left()])?;
            went
        })
    }

    /// What was said from this line on never reached it. The next start tells it only what comes after the last reply, so
    /// the rest goes back to the messages that wait, where the person sees it.
    fn wait_again(&self, from: usize) -> Result<(), String> {
        let chat = self.room.chat();
        let until = last_reply(&chat).unwrap_or(0);
        for (n, line) in chat.live() {
            if let Line::Said { text, pictures } = line
                && (from..until).contains(&n)
            {
                self.room
                    .enqueue(text.clone(), pictures.clone(), When::After)?;
            }
        }
        Ok(())
    }

    /// Hooks and servers in a folder start without a question, and folders come from strangers too. The person decides once
    /// for each chat. Whoever allows everything is not asked, but a "no" from before still counts.
    fn may_use_folder_settings(&self, mode: Mode) -> Result<bool, String> {
        let found = claude::folder_settings(self.folder.root());
        if found.is_empty() {
            return Ok(true);
        }
        let (yes, no) = ("settings of this folder", "no settings of this folder");
        if mode == Mode::Look || self.room.is_allowed(no) {
            return Ok(false);
        }
        if mode == Mode::All || self.room.is_allowed(yes) {
            return Ok(true);
        }
        let title = format!("Use what this folder brings for {}", self.known.title);
        let detail = format!(
            "{}\n\nThese can start commands and servers without asking you. If you say no, it works without them, and also \
             without the notes in CLAUDE.md. The answer counts for this chat until the app closes.",
            found.join("\n")
        );
        self.room.set_state(State::Asking);
        let answer = self
            .room
            .ask("settings", title, detail, String::new(), &[], self.stop);
        let Some((verdict, _)) = answer else {
            return Ok(false);
        };
        self.room.set_state(State::Reading);
        let use_them = verdict != Verdict::No;
        self.room
            .allow(vec![if use_them { yes } else { no }.to_string()]);
        Ok(use_them)
    }
}

impl<'a> Going<'a> {
    fn follow<'s>(
        &mut self,
        threads: &'s Scope<'s, 'a>,
        happened: &Receiver<Happened>,
        writes: &mut Writes,
    ) -> Result<Went, String> {
        let begun = Instant::now();
        let mut last = begun;
        let mut settled = true;
        let title = self.run.known.title;
        loop {
            for line in self.talk.out() {
                self.program.say(line.to_string());
            }
            if self.run.stop.pressed() {
                return Ok(Went::Stopped(String::new()));
            }
            match happened.recv_timeout(TICK) {
                Ok(Happened::Line(line)) => {
                    (last, settled) = (Instant::now(), false);
                    match serde_json::from_str::<Value>(&line) {
                        Ok(value @ Value::Object(_)) => {
                            for heard in self.talk.hear(&value) {
                                if let Some(went) = self.take(threads, heard, writes)? {
                                    return Ok(went);
                                }
                            }
                        }
                        _ => self.rubbish = Some(line),
                    }
                }
                Ok(Happened::Decided { id, verdict, note }) => {
                    last = Instant::now();
                    self.decided(&id, verdict, note.trim());
                }
                Ok(Happened::End) => return Err(self.died()),
                Err(RecvTimeoutError::Timeout) if !settled && last.elapsed() > QUIET => {
                    settled = true;
                    self.scribe.settle()?;
                }
                Err(_) => {}
            }
            self.run.room.keep_draft();
            self.program.watch(writes);
            self.pass_on(writes)?;
            if !self.ready && self.rubbish.is_some() && begun.elapsed() > RUBBISH {
                return Err(self.not_understood());
            }
            if !self.ready && begun.elapsed() > START {
                return Err(format!(
                    "{title} did not begin within {} seconds.{}",
                    START.as_secs(),
                    self.complaint()
                ));
            }
            if self.asks.is_empty() && !self.scribe.is_busy() && last.elapsed() > SILENCE {
                return Err(format!(
                    "{title} has said nothing for {} minutes, so it was stopped.",
                    SILENCE.as_secs() / 60
                ));
            }
        }
    }

    fn say(&mut self, words: Words) {
        self.said.push(self.run.room.chat().lines().len());
        self.talk.say(words);
    }

    /// Takes over what the person did in the meantime.
    fn pass_on(&mut self, writes: &Writes) -> Result<(), String> {
        let run = self.run;
        if self.ready {
            for message in run.room.take_now() {
                for words in note_said(run.desk, run.room, run.folder, vec![message], writes)? {
                    self.say(words);
                }
            }
        }
        let mode = run.room.mode();
        if mode < self.mode {
            self.talk.ask_from_now_on();
        }
        self.mode = mode;
        Ok(())
    }

    fn take<'s>(
        &mut self,
        threads: &'s Scope<'s, 'a>,
        heard: Heard,
        writes: &Writes,
    ) -> Result<Option<Went>, String> {
        let run = self.run;
        let (room, title) = (run.room, run.known.title);
        match heard {
            Heard::Session(id) => {
                self.ready = true;
                if super::session(&room.chat()).as_ref() != Some(&id) {
                    room.add(Line::Session { id })?;
                }
            }
            Heard::Text(text) => self.scribe.delta(Delta::Text(&text))?,
            Heard::Thinking(text) => self.scribe.delta(Delta::Thinking(&text))?,
            Heard::Tool(tool) => self.scribe.delta(Delta::Tool(&tool))?,
            Heard::Wrote(text) => self.scribe.wrote(&text)?,
            Heard::Thought(text) => self.scribe.thought(&text)?,
            Heard::Call {
                key,
                tool,
                arguments,
            } => self.scribe.call(key, tool, arguments),
            Heard::Output { key, text } => {
                self.scribe.settle()?;
                self.scribe.output(&key, &text);
            }
            Heard::Answer { key, ok, text } => self.scribe.answer(&key, ok, &text)?,
            Heard::NextStep => self.scribe.leave_open(true, BEHIND)?,
            Heard::Ask {
                id,
                calls,
                why,
                once,
            } => self.ask(threads, id, &calls, why, once)?,
            Heard::AskGone(id) => {
                for ask in self.asks.extract_if(.., |a| a.id == id) {
                    ask.gone.press();
                }
            }
            Heard::Meter { used, window } if window > 0 => room.set_meter(Meter {
                used,
                window,
                ..Meter::default()
            }),
            Heard::Meter { .. } => {}
            Heard::Again(why) => room.delta(Delta::Again(&why)),
            Heard::Over => {
                self.scribe.finish()?;
                // Another mode needs another start.
                if room.mode() == self.begun {
                    let words = take_queue(run.desk, room, run.folder, writes)?;
                    if !words.is_empty() {
                        self.say(Words::join(words));
                        return Ok(None);
                    }
                }
                return Ok(Some(Went::Done));
            }
            Heard::Lost => return Ok(Some(Went::Lost)),
            Heard::NotSignedIn => return Err(run.known.not_signed_in()),
            Heard::Failed(why) => return Err(format!("{title}: {}", clean(&why))),
            Heard::Strange(line) if !self.ready => {
                self.rubbish = Some(line);
                return Err(self.not_understood());
            }
            Heard::Strange(_) => {}
        }
        Ok(None)
    }

    fn ask<'s>(
        &mut self,
        threads: &'s Scope<'s, 'a>,
        id: String,
        calls: &[(String, Value)],
        why: String,
        once: bool,
    ) -> Result<(), String> {
        self.scribe.settle()?;
        let room = self.run.room;
        // What was allowed for good is remembered by its calls alone, so it may not cover what they do not show.
        let same: Vec<String> = match once {
            true => Vec::new(),
            false => calls.iter().map(|(t, a)| same(t, a)).collect(),
        };
        let known = !same.is_empty() && same.iter().all(|s| room.is_allowed(s));
        let at_once = match room.mode() {
            Mode::All => Some(Ok(())),
            Mode::Look => Some(Err(
                "[Not allowed: This chat may only look, not change anything.]".to_string(),
            )),
            Mode::Ask => known.then_some(Ok(())),
        };
        if let Some(answer) = at_once {
            self.talk.decide(&id, answer);
            return Ok(());
        }
        // Several changes of one file have the same title.
        let mut titles: Vec<String> = Vec::new();
        let mut reasons: Vec<&str> = Vec::new();
        for (tool, arguments) in calls {
            let title = crate::show::title(tool, arguments);
            if !titles.contains(&title) {
                titles.push(title);
            }
            reasons.extend(reason(tool, arguments).filter(|r| !reasons.contains(r)));
        }
        let title = match &titles[..] {
            [] => format!(
                "{} asks for something it does not name",
                self.run.known.title
            ),
            [one] => one.clone(),
            [one, rest @ ..] => format!("{one} and {} more", rest.len()),
        };
        let why = format!("{} {why}", reasons.join(" ")).trim().to_string();
        // In a patch of Codex, "write" is a new file, and what is new has marks there.
        let is_new = |tool: &str| self.run.known.id == "codex" && tool == "write";
        let details = calls.iter().map(|(tool, arguments)| {
            let detail = crate::show::detail(tool, arguments);
            match detail.split_once("\n\n") {
                Some((path, new)) if is_new(tool) => {
                    let new: String = new.lines().map(|l| format!("\n+ {l}")).collect();
                    format!("{path}{new}")
                }
                _ => detail,
            }
        });
        let detail = details.collect::<Vec<_>>().join("\n\n");
        let tool = match calls.first() {
            Some((tool, _)) if is_new(tool) => "edit".to_string(),
            first => first.map_or_else(String::new, |(t, _)| t.clone()),
        };
        let gone = Stop::default();
        self.asks.push(Open {
            id: id.clone(),
            gone: gone.clone(),
            same: same.clone(),
        });
        room.set_state(State::Asking);
        let tell = self.tell.clone();
        threads.spawn(move || {
            if let Some((verdict, note)) = room.ask(&tool, title, detail, why, &same, &gone) {
                let _ = tell.send(Happened::Decided { id, verdict, note });
            }
        });
        Ok(())
    }

    fn decided(&mut self, id: &str, verdict: Verdict, note: &str) {
        let Some(place) = self.asks.iter().position(|a| a.id == id) else {
            return;
        };
        let ask = self.asks.remove(place);
        let answer = match verdict {
            Verdict::Once => Ok(()),
            Verdict::Always => {
                self.run.room.allow(ask.same);
                Ok(())
            }
            Verdict::No if note.is_empty() => {
                Err("[The user did not allow this. Find another way or ask them.]".to_string())
            }
            Verdict::No => Err(format!("[The user did not allow this and says: {note}]")),
        };
        let refused = answer.is_err();
        self.talk.decide(id, answer);
        if refused && !note.is_empty() {
            self.talk.explain(note);
        }
        if self.asks.is_empty() {
            self.run.room.set_state(State::Running);
        }
    }

    fn died(&mut self) -> String {
        if !self.ready && self.rubbish.is_some() {
            return self.not_understood();
        }
        let code = self.program.wait(Duration::from_secs(2));
        let code = code.map_or(String::new(), |c| format!(" (exit code {c})"));
        format!(
            "{} ended before it was done{code}.{}",
            self.run.known.title,
            self.complaint()
        )
    }

    fn not_understood(&self) -> String {
        format!(
            "{} answered in a way that this version of Novifex does not understand. One of the two may need an update. It said: {}",
            self.run.known.title,
            clean(self.rubbish.as_deref().unwrap_or_default())
        )
    }

    /// The last thing it printed as an error.
    fn complaint(&self) -> String {
        let all = self.program.complaints();
        match all.lines().map(clean).rfind(|l| !l.is_empty()) {
            Some(line) => format!(" It said: {line}"),
            None => String::new(),
        }
    }
}

/// One readable line without colours and keys.
fn clean(text: &str) -> String {
    let mut plain = String::new();
    let mut letters = text.chars();
    while let Some(c) = letters.next() {
        if c == '\u{1b}' {
            letters.find(char::is_ascii_alphabetic);
        } else {
            plain.push(if c.is_control() { ' ' } else { c });
        }
    }
    let (plain, _) = guard::mask(plain.trim());
    crate::tools::fit(&plain, 600).trim().to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_complaint_is_one_plain_line() {
        assert_eq!(
            super::clean("\u{1b}[31mERROR\u{1b}[0m no\nway"),
            "ERROR no way"
        );
        assert_eq!(super::clean(&"가".repeat(900)).chars().count(), 200);
    }
}
