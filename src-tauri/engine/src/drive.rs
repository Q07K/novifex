//! Works on one chat until the rules say that it is finished. Every step is written down before the next one starts.

use crate::changes::{By, TOO_LARGE, is_too_large};
use crate::exec::{Folder, Shell, Writes};
use crate::hooks::{self, Answer, Called, Checked, Hooks, On};
use crate::room::{Room, said};
use crate::show;
use crate::tools::{At, Does, Host, Outcome};
use novifex_model::{Error, Reply, Server, Stop, ask, calls_in_text};
use novifex_rules::context::{self, Limits, Next, Request};
use novifex_rules::policy::{self, Mode, Touch, Trust, Verdict as Judged};
use novifex_rules::record::{Call, Chat, Effort, Line, Picture, Usage, Why};
use novifex_rules::{guard, repeat};
use novifex_wire::chat::{Meter, Queued, State, Verdict};
use serde_json::Value;
use std::cell::RefCell;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// Requests in a row that the server may refuse as too long.
const REFUSALS: u32 = 6;

/// How often the person's screen may learn that a server is silent.
const TICK: Duration = Duration::from_secs(1);

/// The answer of a call that did not run because of a stop.
const STOPPED: &str = "[Not run: the user stopped the work.]";

/// The same if something else has ended it.
const ENDED: &str = "[Not run: the work ended before this.]";

/// All tools of the chat, if it got more of them since the last call.
pub type MoreTools<'a> = dyn Fn() -> Result<Option<Vec<Box<dyn Does>>>, String> + 'a;

/// Everything one run needs besides the chat.
pub struct Work<'a> {
    pub room: &'a Room,
    pub folder: Folder,
    pub shell: Shell,
    pub tools: Vec<Box<dyn Does>>,
    pub server: Server,
    pub limits: Limits,
    pub stop: Stop,
    /// The server and the limits to go on with, if the person has switched to another model since the last call.
    pub moved: &'a dyn Fn() -> Option<Result<(Server, Limits), String>>,
    /// All tools of the chat, if it has got more since the last call.
    pub more: &'a MoreTools<'a>,
    /// Runs before every change, with the line of the last message and the files that a tool is about to write.
    pub before_change: &'a dyn Fn(usize, &[String]),
    /// Runs after each call that may have changed files.
    pub after_change: &'a dyn Fn(By),
    /// The line that follows a message which starts with the name of a skill.
    pub skill: &'a dyn Fn(&str) -> Option<Line>,
    /// Lets another chat do a piece of work.
    pub hand_over: &'a dyn Fn(&str, &str) -> Outcome,
    /// The programs of plugins that want to know what happens, if there are any.
    pub hooks: Option<Hooks<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    Done,
    Stopped,
    Failed(String),
}

/// What has ended the work too early.
enum Ending {
    /// A hook, so there is nothing that the hooks would have to hear.
    Hook,
    /// Something else, in the words of hooks.
    Kind(&'static str),
}

const UNKNOWN: Ending = Ending::Kind("unknown");

/// The chat as this model gets it. Pictures that it cannot see must not count as if they took room.
pub fn seen_by(server: &Server, mut chat: Chat) -> Chat {
    if server.sees == Some(false) {
        let _ = chat.push(Line::Hidden);
    }
    chat
}

impl Work<'_> {
    fn chat(&self) -> Chat {
        seen_by(&self.server, self.room.chat())
    }

    /// An error means that the record cannot be written, so nothing that happens from here on could be trusted.
    pub fn drive(mut self) -> Result<End, String> {
        let room = self.room;
        let mut refused = 0;
        // Where the hooks have let the work end. A message can come just then.
        let mut ended_at = None;
        loop {
            if self.stop.pressed() {
                self.close_calls(STOPPED)?;
                let text = room.forget_draft();
                room.add(Line::Cut {
                    text,
                    why: Why::Person,
                })?;
                return Ok(End::Stopped);
            }
            if let Some(hooks) = &self.hooks {
                if let Some(why) = hooks.start(&self.limits, &self.stop)? {
                    return self.fail(why, Ending::Hook);
                }
                if self.stop.pressed() {
                    continue;
                }
            }
            for message in room.take_now() {
                self.say(message)?;
            }
            for line in room.take_wakes() {
                room.add(line)?;
            }
            match (self.moved)() {
                Some(Ok(to)) => (self.server, self.limits) = to,
                Some(Err(why)) => return self.fail(why, UNKNOWN),
                None => {}
            }
            if let Some(tools) = (self.more)()? {
                self.tools = tools;
            }
            let next = context::next(&self.chat(), &self.limits, refused > 0);
            if let (Some(hooks), Next::Ask { .. } | Next::Sum { .. }) = (&self.hooks, &next) {
                match hooks.check(&self.limits, &self.stop)? {
                    Checked::Nothing => {}
                    Checked::More => continue,
                    Checked::End(why) => return self.fail(why, Ending::Hook),
                }
            }
            if let Next::Ask { .. } = next {
                let mail = room.take_mail();
                if !mail.is_empty() {
                    for line in mail {
                        room.add(line)?;
                    }
                    continue;
                }
            }
            match next {
                Next::Ask {
                    request,
                    guess,
                    at_most,
                } => match self.send(&request, at_most, true)? {
                    Sent::Reply(reply) => {
                        refused = 0;
                        self.take(reply, guess)?;
                    }
                    Sent::TooLong => refused += 1,
                    Sent::Stopped => {}
                    Sent::Failed(why, kind) => return self.fail(why, Ending::Kind(kind)),
                },
                Next::Sum {
                    request,
                    guess,
                    at_most,
                    upto,
                } => {
                    let sent = self.send(&request, at_most, false)?;
                    // Notes are no reply, not even if they broke off.
                    room.forget_draft();
                    match sent {
                        Sent::Reply(reply) => {
                            refused = 0;
                            self.spent(&reply, guess)?;
                            let notes = if reply.text.trim().is_empty() {
                                &reply.thinking
                            } else {
                                &reply.text
                            };
                            let text = context::summary(&room.chat(), upto, notes, &self.limits);
                            room.add(Line::Summed { upto, text })?;
                            if let Some(hooks) = &self.hooks
                                && let Some(why) = hooks.start_anew(&self.limits, &self.stop)?
                            {
                                return self.fail(why, Ending::Hook);
                            }
                        }
                        Sent::TooLong => refused += 1,
                        Sent::Stopped => {}
                        Sent::Failed(why, kind) => return self.fail(why, Ending::Kind(kind)),
                    }
                }
                Next::Clear(calls) => {
                    room.add(Line::Cleared { calls })?;
                    refused = 0;
                }
                Next::Run(calls) => {
                    if let Some((why, ending)) = self.run(&calls)? {
                        return self.fail(why, ending);
                    }
                }
                Next::Lost(calls) => {
                    for call in calls {
                        let text = "[The app closed while this was running. Nobody knows whether it finished. Look at how things are before you try again.]";
                        room.add(Line::Answered {
                            call: call.id,
                            ok: false,
                            text: text.into(),
                            pictures: Vec::new(),
                        })?;
                    }
                }
                Next::Nudge(why, text) => drop(room.add(Line::Nudged { why, text })?),
                Next::Done => {
                    let here = Some(room.chat().lines().len());
                    if let Some(hooks) = self.hooks.as_ref().filter(|_| ended_at != here) {
                        ended_at = here;
                        if hooks.finished(&self.limits, &self.stop)? || self.stop.pressed() {
                            continue;
                        }
                    }
                    if let Some(message) = room.take_after() {
                        self.say(message)?;
                    } else if room.finish() {
                        return Ok(End::Done);
                    }
                }
                Next::Stopped => return Ok(End::Stopped),
                Next::Failed(why) => {
                    let kind = match &*why {
                        context::KEEPS_RUNNING_OUT => "max_output_tokens",
                        why if why.starts_with("The chat no longer fits") => "invalid_request",
                        _ => "unknown",
                    };
                    return self.fail(why, Ending::Kind(kind));
                }
                Next::Barred(why) => return self.fail(why, Ending::Hook),
            }
            if refused > REFUSALS {
                let why = "The server keeps refusing the request as too long. Check the size of its context window.";
                return self.fail(why.into(), Ending::Kind("invalid_request"));
            }
        }
    }

    /// Adds a message that waited in the queue.
    fn say(&self, message: Queued) -> Result<(), String> {
        let skill = (self.skill)(&message.text);
        self.room.add(said(message))?;
        skill.map_or(Ok(()), |line| self.room.add(line).map(drop))
    }

    fn fail(&self, reason: String, ending: Ending) -> Result<End, String> {
        let text = self.room.forget_draft();
        if !matches!(self.room.chat().last(), Line::Failed { .. }) {
            self.close_calls(ENDED)?;
            // What the person has read stays, as after a stop.
            if !text.trim().is_empty() {
                let why = Why::Server;
                self.room.add(Line::Cut { text, why })?;
            }
            self.room.add(Line::Failed {
                reason: reason.clone(),
            })?;
            if let (Some(hooks), Ending::Kind(kind)) = (&self.hooks, ending) {
                hooks.failed(kind, &reason, &self.stop);
            }
        }
        Ok(End::Failed(reason))
    }

    fn close_calls(&self, text: &str) -> Result<(), String> {
        let open: Vec<u32> = self
            .room
            .chat()
            .waiting()
            .iter()
            .map(|(c, _)| c.id)
            .collect();
        for call in open {
            self.room.add(Line::Answered {
                call,
                ok: false,
                text: text.into(),
                pictures: Vec::new(),
            })?;
        }
        Ok(())
    }

    /// `is_reply` says that the words belong to the chat, so that they stay if the app dies.
    fn send(&mut self, request: &Request, at_most: u32, is_reply: bool) -> Result<Sent, String> {
        let room = self.room;
        let mut at_most = at_most;
        loop {
            room.listen();
            let result = std::thread::scope(|threads| {
                // It is dropped when the request is over, however it ends.
                let (_out, over) = channel::<()>();
                threads.spawn(move || {
                    while over.recv_timeout(TICK) == Err(RecvTimeoutError::Timeout) {
                        room.check_silence();
                        if is_reply {
                            room.keep_draft();
                        }
                    }
                });
                ask(&self.server, request, at_most, &self.stop, &mut |delta| {
                    room.delta(delta)
                })
            });
            return Ok(match result {
                Ok(reply) => Sent::Reply(reply),
                Err(Error::Stopped) => Sent::Stopped,
                Err(Error::TooLong { prompt, window }) => {
                    room.forget_draft();
                    let window = window.unwrap_or(self.limits.window);
                    match prompt.map(|p| window.saturating_sub(p + 64)) {
                        // The prompt fits, only the room for the reply was too large.
                        Some(room) if room >= 1024 && room < at_most => {
                            at_most = room;
                            continue;
                        }
                        _ => {}
                    }
                    if window < self.limits.window {
                        self.limits = Limits::within(window, self.limits.compact);
                    }
                    Sent::TooLong
                }
                Err(error) => {
                    let (why, kind) = (error.to_string(), hooks::kind_of(&error));
                    // The server names the field that it does not take.
                    let is_effort =
                        self.server.effort.is_some() && why.contains("reasoning_effort");
                    let why = if is_effort {
                        format!(
                            "The model does not take this thinking level. Choose another one. {why}"
                        )
                    } else {
                        why
                    };
                    Sent::Failed(why, kind)
                }
            });
        }
    }

    fn take(&self, mut reply: Reply, guess: u32) -> Result<(), String> {
        let room = self.room;
        room.forget_draft();
        if reply.prompt > 0 {
            let now = usage(&reply, guess, &self.limits, self.server.effort);
            let speed = now.and_then(show::speed_of);
            let chat = room.chat();
            room.set_meter(Meter {
                used: reply.prompt + reply.written,
                window: self.limits.window,
                clears_at: self.limits.clears_at(),
                sums_at: self.limits.sums_at(),
                effort: self.server.effort.map(show::effort),
                earlier: show::earlier(&chat, self.server.effort),
                speed: speed.unwrap_or_else(|| show::speed(&chat)),
            });
        }
        if reply.cut {
            self.spent(&reply, guess)?;
            room.add(Line::Cut {
                text: reply.text,
                why: Why::Length,
            })?;
            return Ok(());
        }
        // A helper at its limit gets no tools. If it calls one all the same, the server may leave that in the text.
        if reply.calls.is_empty() {
            let names: Vec<String> = self.tools.iter().map(|t| t.tool().name).collect();
            (reply.text, reply.calls) = calls_in_text(&reply.text, &names);
        }
        let usage = usage(&reply, guess, &self.limits, self.server.effort);
        let first = room.chat().next_id();
        let calls = reply
            .calls
            .into_iter()
            .zip(first..)
            .map(|((tool, arguments), id)| Call {
                id,
                tool,
                arguments,
            });
        room.add(Line::Replied {
            text: reply.text,
            thinking: reply.thinking,
            calls: calls.collect(),
            usage,
        })?;
        Ok(())
    }

    /// Counts a request whose reply does not stand in the record as one.
    fn spent(&self, reply: &Reply, guess: u32) -> Result<(), String> {
        usage(reply, guess, &self.limits, self.server.effort).map_or(Ok(()), |usage| {
            self.room.add(Line::Spent { usage }).map(drop)
        })
    }

    /// Runs the calls of one reply in order. Returns a reason to end the work.
    fn run(&self, calls: &[Call]) -> Result<Option<(String, Ending)>, String> {
        let room = self.room;
        let whole = context::reading_room(&self.chat(), &self.limits);
        let mut left = whole;
        for (n, call) in calls.iter().enumerate() {
            if self.stop.pressed() {
                return Ok(None);
            }
            let mut beside = Beside::default();
            let (ok, text) = match self.one(call, left.max(1200), whole, &mut beside)? {
                Ok(text) => (true, text),
                Err(text) => (false, text),
            };
            let (mut text, _) = guard::mask(&text);
            let Beside {
                pictures,
                told,
                end,
            } = beside;
            let words: usize = told.iter().map(length).sum();
            left = left.saturating_sub(text.len() + words + context::room_of(&pictures));
            let count = repeat::in_a_row(&room.chat(), call, &text);
            if count >= repeat::WARN {
                text.push_str(&format!("\n[You made this exact call {count} times in a row and the result is the same. Try something else.]"));
            }
            if n + 1 == calls.len()
                && context::soon_full(&self.chat(), &self.limits, call.id, &text, &pictures)
            {
                text.push('\n');
                text.push_str(context::SOON);
            }
            room.add(Line::Answered {
                call: call.id,
                ok,
                text,
                pictures,
            })?;
            for line in told {
                room.add(line)?;
            }
            if let Some(why) = end {
                return Ok(Some((why, Ending::Hook)));
            }
            if count >= repeat::STOP {
                let why = "The model repeats the same step and does not get further.";
                return Ok(Some((why.into(), UNKNOWN)));
            }
        }
        Ok(None)
    }

    fn one(
        &self,
        call: &Call,
        share: usize,
        whole: usize,
        beside: &mut Beside,
    ) -> Result<Outcome, String> {
        let Some(tool) = self.tools.iter().find(|t| t.tool().name == call.tool) else {
            let names: Vec<String> = self.tools.iter().map(|t| t.tool().name).collect();
            return Ok(Err(format!(
                "There is no tool \"{}\". The tools are: {}.",
                call.tool,
                names.join(", ")
            )));
        };
        let arguments: Value = match serde_json::from_str(&call.arguments) {
            Ok(value @ Value::Object(_)) => value,
            _ => return Ok(Err(
                "The arguments are not a valid JSON object. Send the call again with correct JSON."
                    .into(),
            )),
        };
        let host = Inside {
            work: self,
            call: call.id,
            writes: RefCell::default(),
            seen: RefCell::default(),
        };
        let touches = match tool.touches_in_app(&arguments, &self.folder, &host) {
            Ok(touches) => touches,
            Err(why) => return Ok(Err(why)),
        };
        let mut heard = self.hooks.as_ref().map(|hooks| Heard {
            hooks,
            called: hooks.called(call, &arguments),
            ask: None,
        });
        if let Some(heard) = &mut heard {
            let answer = heard.hooks.before(&heard.called, &self.limits, &self.stop);
            if self.stop.pressed() {
                return Ok(Err(STOPPED.into()));
            }
            beside
                .told
                .extend(hooks::lines(On::PreToolUse, answer.told));
            if let Some(why) = answer.end {
                beside.end = Some(why);
                return Ok(Err(ENDED.into()));
            }
            if let Some(no) = answer.block {
                return Ok(Err(blocked(&no)));
            }
            heard.ask = answer.ask;
        }
        let may = self
            .may(
                tool.as_ref(),
                &arguments,
                &touches,
                &host,
                heard.as_ref(),
                beside,
            )
            .and_then(|()| self.is_what_it_seemed(&touches));
        if let Err(why) = may {
            return Ok(Err(why));
        }
        let files = touches.iter().filter_map(|t| match t {
            Touch::Write { path, .. } => Some(path.clone()),
            _ => None,
        });
        let files: Vec<String> = files.collect();
        // Nobody can say what these change.
        let runs = |t: &Touch| matches!(t, Touch::Run { .. } | Touch::Type { .. });
        let changes = touches
            .iter()
            .any(|t| matches!(t, Touch::Write { .. }) || runs(t));
        if changes {
            let said = self
                .room
                .chat()
                .live()
                .rev()
                .find(|(_, l)| matches!(l, Line::Said { .. } | Line::Opened { .. }))
                .map_or(1, |(n, _)| n);
            (self.before_change)(said, &files);
        }
        self.room.set_state(State::Running);
        self.room.add(Line::Started { call: call.id })?;
        let chat = self.room.chat();
        let mut at = At {
            folder: &self.folder,
            shell: &self.shell,
            stop: &self.stop,
            chat: &chat,
            chat_id: &self.room.id,
            room: share,
            whole,
            sees: self.server.sees == Some(true)
                && !chat.live().any(|(_, line)| matches!(line, Line::Hidden)),
            host: &host,
            touches: &touches,
        };
        let since = Instant::now();
        let outcome = tool.run(&arguments, &mut at);
        let took = since.elapsed();
        beside.pictures = host.seen.take();
        // Before we look at what has changed, so that what a hook tidies still counts as the work of the chat.
        if let Some(Heard { hooks, called, .. }) = &heard
            && !self.stop.pressed()
        {
            let on = match outcome {
                Ok(_) => On::PostToolUse,
                Err(_) => On::PostToolUseFailure,
            };
            let call = (call, &arguments);
            let answer = hooks.after(called, call, &outcome, took, &self.limits, &self.stop);
            beside.told.extend(hooks::lines(on, answer.told));
            beside.end = answer.end;
        }
        if changes {
            (self.after_change)(if touches.iter().any(runs) {
                By::Command(host.writes.take())
            } else {
                By::Tool(files)
            });
        }
        Ok(outcome)
    }

    /// Asks the person where the rules say so. An error is the answer for the model.
    fn may(
        &self,
        tool: &dyn Does,
        arguments: &Value,
        touches: &[Touch],
        app: &dyn Host,
        heard: Option<&Heard>,
        beside: &mut Beside,
    ) -> Result<(), String> {
        let mode = self.room.mode();
        let mut why = Vec::new();
        for touch in touches {
            let judged = match policy::judge(mode, self.room.trust(), touch) {
                Judged::Allow if mode == Mode::Ask && is_too_large(&self.folder, touch) => {
                    Judged::Ask(TOO_LARGE)
                }
                judged => judged,
            };
            match judged {
                Judged::Allow => {}
                Judged::Deny(reason) => return Err(format!("[Not allowed: {reason}]")),
                Judged::Ask(_) if self.room.is_allowed(&policy::same(touch)) => {}
                Judged::Ask(reason) => why.push(reason),
            }
        }
        let wish = heard.and_then(|heard| heard.ask.as_ref());
        if let Some((plugin, reason)) = wish {
            if mode == Mode::Look {
                return Err(format!(
                    "[Not run: the hook of {plugin} wants the user to decide, but this chat can only look and does not ask. {reason}]"
                ));
            }
        } else if why.is_empty() || mode == Mode::All {
            return Ok(());
        }
        let question = tool.question(arguments, &self.folder, app)?;
        let (title, detail) = question.clone();
        self.room.set_state(State::Asking);
        let is_note = |t: &Touch| matches!(t, Touch::Note { .. });
        let mut same: Vec<String> = touches.iter().map(policy::same).collect();
        let mut why = why.join(" ");
        if let Some((plugin, reason)) = wish {
            // A yes for always would not be heard the next time.
            same.clear();
            let hook = format!("Asked for by the hook of {plugin}: {reason}");
            // The person still has to know what we ask for ourselves.
            why = [why, hook].join("\n").trim_start().into();
        }
        let ask = |stop: &Stop| {
            let name = tool.tool().name;
            self.room.ask(&name, title, detail, why, &same, stop)
        };
        let (answer, judged) = match heard.filter(|heard| heard.hooks.has(On::PermissionRequest)) {
            Some(heard) => self.ask_both(heard, ask),
            None => (ask(&self.stop), Answer::default()),
        };
        beside
            .told
            .extend(hooks::lines(On::PermissionRequest, judged.told));
        let Some((verdict, note)) = answer else {
            if self.stop.pressed() {
                return Err(STOPPED.into());
            }
            beside.end = judged.end;
            if judged.interrupt {
                self.stop.press();
            }
            return Err(judged.block.as_ref().map_or(ENDED.into(), blocked));
        };
        // The checkpoint before a change can take seconds. Nobody has to wait for the person any more.
        self.room.set_state(State::Running);
        match verdict {
            // Another chat or the person changed the note while the question stood there. A page looks after this itself.
            Verdict::Once | Verdict::Always
                if touches.iter().any(is_note)
                    && tool.question(arguments, &self.folder, app)? != question =>
            {
                Err("[Not run: what this would replace is not the same any more. Send the call again, so that the user sees it.]".into())
            }
            Verdict::Once => Ok(()),
            Verdict::Always if wish.is_some() => Ok(()),
            Verdict::Always => {
                // Every note is looked at on its own.
                let lasting = touches.iter().filter(|t| !is_note(t));
                self.room.allow(lasting.map(policy::same).collect());
                Ok(())
            }
            Verdict::No if note.trim().is_empty() => {
                Err("[The user did not allow this. Find another way or ask them.]".into())
            }
            Verdict::No => Err(format!(
                "[The user did not allow this and says: {}]",
                note.trim()
            )),
        }
    }
}

impl Work<'_> {
    /// Asks the person and the hooks at the same time. The first no or the answer of the person counts. What the hooks say
    /// matters only if the person has not answered.
    fn ask_both<T>(
        &self,
        heard: &Heard,
        ask: impl FnOnce(&Stop) -> Option<T>,
    ) -> (Option<T>, Answer) {
        let (asking, judging) = (self.stop.part(), self.stop.part());
        let (gone, limits, stop) = (asking.clone(), &self.limits, judging.clone());
        let (hooks, called) = (heard.hooks, &heard.called);
        std::thread::scope(|threads| {
            let judged = threads.spawn(move || {
                let answer = hooks.while_asking(called, limits, &stop);
                if answer.block.is_some() || answer.end.is_some() {
                    gone.press();
                }
                answer
            });
            let answer = ask(&asking);
            judging.press();
            (answer, judged.join().unwrap_or_default())
        })
    }

    /// Where a path outside really leads can only be found out after the yes. If the person would be asked something else
    /// about that place, the model has to name it.
    fn is_what_it_seemed(&self, touches: &[Touch]) -> Result<(), String> {
        let trust = Trust {
            outside: true,
            ..self.room.trust()
        };
        let judge = |touch: &Touch| match policy::judge(self.room.mode(), trust, touch) {
            Judged::Ask(_) if self.room.is_allowed(&policy::same(touch)) => Judged::Allow,
            judged => judged,
        };
        for touch in touches {
            let Some(real) = self.folder.behind(touch) else {
                continue;
            };
            match judge(&real) {
                Judged::Deny(reason) => return Err(format!("[Not allowed: {reason}]")),
                Judged::Ask(reason) if judge(touch) != Judged::Ask(reason) => {
                    return Err(format!(
                        "[Not run: this path leads to {}. Send the call again with that path, so that the user sees it.]",
                        real.path()
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// What a request cost, if the server tells. Some leave out the prompt if they still knew all of it.
pub fn usage(reply: &Reply, guess: u32, limits: &Limits, effort: Option<Effort>) -> Option<Usage> {
    (reply.prompt > 0 || reply.written > 0).then_some(Usage {
        prompt: reply.prompt,
        cached: reply.cached,
        reply: reply.written,
        guess,
        took: reply.took,
        window: limits.window,
        effort,
        compact: if limits.compact < limits.window {
            limits.compact
        } else {
            0
        },
    })
}

enum Sent {
    Reply(Reply),
    TooLong,
    Stopped,
    /// Why, and what hooks call it.
    Failed(String, &'static str),
}

/// What a call leaves besides its answer.
#[derive(Default)]
struct Beside {
    /// What the tool saw.
    pictures: Vec<Picture>,
    /// What hooks say to the model about it.
    told: Vec<Line>,
    /// Why a hook wants the work to end.
    end: Option<String>,
}

/// A call that hooks hear of.
struct Heard<'a> {
    hooks: &'a Hooks<'a>,
    called: Called,
    /// The plugin that wants the person to decide, and why.
    ask: Option<(String, String)>,
}

/// The answer for the model if a hook has said no.
fn blocked((plugin, why): &(String, String)) -> String {
    format!("[Blocked by the hook of {plugin}: {why}]")
}

fn length(line: &Line) -> usize {
    match line {
        Line::Hooked { text, .. } => text.len(),
        _ => 0,
    }
}

/// What a running tool can reach.
struct Inside<'a> {
    work: &'a Work<'a>,
    call: u32,
    writes: RefCell<Writes>,
    seen: RefCell<Vec<Picture>>,
}

impl Host for Inside<'_> {
    fn output(&self, text: &str) {
        self.work.room.output(self.call, text);
    }

    fn wrote(&self, writes: Writes) {
        self.writes.replace(writes);
    }

    fn app(&self, tool: &str, arguments: &Value) -> Outcome {
        let room = self.work.room;
        let (said, seen) = room.ask_app(tool, &arguments.to_string(), &self.work.stop);
        self.seen.borrow_mut().extend(seen);
        said
    }

    fn app_within(&self, tool: &str, arguments: &Value, most: Duration) -> Option<Outcome> {
        let until = Instant::now() + most;
        let room = self.work.room;
        let (said, seen) =
            room.ask_app_until(tool, &arguments.to_string(), &self.work.stop, Some(until))?;
        self.seen.borrow_mut().extend(seen);
        Some(said)
    }

    fn hand_over(&self, role: &str, task: &str) -> Outcome {
        (self.work.hand_over)(role, task)
    }
}
