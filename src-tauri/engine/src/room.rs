//! One open chat. Whatever changes it goes through here, so that the file, the memory and the screen never disagree:
//! a line counts once it is in the file, and everything is told while the chat is locked. So the screens hear it in the
//! order in which it happened, and a view holds exactly what was told before it.

use crate::coming::Reading;
use crate::hooks::MOST_WAKES;
use crate::pictures::{from_wire, to_wire};
use crate::store::{Lock, Saved, Store, at_rest};
use crate::{clock, locked, show};
use novifex_model::{Delta, Stop};
use novifex_rules::policy::{Mode, Trust};
use novifex_rules::record::{About, Chat, GROUPS, Line, Picture, Why};
use novifex_rules::todo;
use novifex_wire as wire;
use novifex_wire::chat::{
    Ask, Card, Coming, Draft, Event, Meter, Queued, State, Verdict, View, When,
};
use std::collections::HashSet;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long nothing may come from the model server before the person hears of it, and again after as long.
const SILENCE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 60 });

/// How often the reply that is being written is kept for the case that the app dies.
const KEEP: Duration = Duration::from_secs(1);

/// How often the person hears how long a file is that the model writes. Each time the screen draws the end of the chat.
const COUNT: Duration = Duration::from_millis(200);

/// Carries events to whoever watches. It is called while a chat is locked, so it must not wait or ask for a chat.
pub type Tell = Arc<dyn Fn(wire::Event) + Send + Sync>;

pub struct Room {
    pub id: String,
    store: Arc<Store>,
    tell: Tell,
    now: Mutex<Now>,
    /// Rings when the person decides something.
    bell: Condvar,
    /// On its own, so that nobody who presses it waits for the disk.
    stop: Mutex<Stop>,
}

/// How the work on a chat begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Begins {
    New,
    /// It has what was said in another chat.
    Copy,
    /// This program has opened it from its file.
    Again,
}

/// What became of the words of a hook that nobody waited for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Post {
    /// They wait for the next request.
    Kept,
    /// The chat rests and has to begin for them.
    Wake,
    /// They would have to, but hooks have done that too often.
    TooOften,
}

struct Now {
    /// What hooks that nobody waited for have said since the last request.
    mail: Vec<Line>,
    /// The same, but the model has to answer it.
    wakes: Vec<Line>,
    /// How many of these came since the last message of the person.
    woken: usize,
    /// Until its first work here.
    begins: Option<Begins>,
    /// What the person was told next to the chat and does not need to hear again.
    heard_of: HashSet<String>,
    saved: Saved,
    /// How large the file was when `follow` last looked.
    size: u64,
    mode: Mode,
    state: State,
    /// While somebody works on this chat. It keeps other programs away.
    lock: Option<Lock>,
    queue: Vec<Queued>,
    /// Messages that left the queue but are not in the record yet. The file of the queue still has them.
    taken: Vec<Queued>,
    /// The place of the next message that waits.
    place: usize,
    /// The reply being written, as far as it was told.
    draft: Draft,
    /// The server broke off this draft. It stays until the next one begins, and for good if none comes.
    broken: bool,
    /// What comes after it. Small pieces are told together, or the screen would redraw for every word.
    untold: (&'static str, String),
    told: Instant,
    /// The last call of the draft.
    call: Reading,
    /// When it was looked at last whether to keep the draft next to the chat, and how much of its text there was.
    kept: (Instant, usize),
    /// When something came from the model server last.
    heard: Instant,
    /// Why nothing comes from it, in words for the person.
    trouble: String,
    asks: Vec<Open>,
    /// What the person allowed for the rest of this chat.
    allowed: HashSet<String>,
    trust: Trust,
    /// Groups of tools that the person gave to the chat. Its record has them as soon as the model knows them.
    given: Vec<String>,
    meter: Meter,
}

/// Something that waits for an answer from outside.
struct Open {
    ask: Ask,
    /// Only the app can answer this one, not the person.
    app: bool,
    answer: Option<Word>,
}

/// What the person or the app says to a question.
struct Word {
    verdict: Verdict,
    note: String,
    pictures: Vec<Picture>,
}

/// The line for a message that waited.
pub fn said(message: Queued) -> Line {
    Line::Said {
        text: message.text,
        pictures: from_wire(message.pictures),
    }
}

/// Whether the record has more for the person to see than when it had `seen` lines.
fn grew(now: &Now, seen: usize) -> bool {
    let mut lines = now.saved.chat.lines().iter().skip(seen);
    lines.any(|line| show::item(0, 0, line).is_some())
}

impl Room {
    pub fn new(
        id: String,
        saved: Saved,
        mode: Mode,
        state: State,
        store: Arc<Store>,
        tell: Tell,
    ) -> Self {
        let now = Now {
            mail: Vec::new(),
            wakes: Vec::new(),
            woken: 0,
            begins: Some(Begins::Again),
            heard_of: HashSet::new(),
            meter: show::meter(&saved.chat),
            saved,
            size: 0,
            mode,
            state,
            lock: None,
            queue: store.queue(&id),
            taken: Vec::new(),
            place: 0,
            draft: Draft::default(),
            broken: false,
            untold: Default::default(),
            told: Instant::now(),
            call: Reading::default(),
            kept: (Instant::now(), 0),
            heard: Instant::now(),
            trouble: String::new(),
            asks: Vec::new(),
            allowed: HashSet::new(),
            trust: Trust::default(),
            given: Vec::new(),
        };
        Self {
            id,
            store,
            tell,
            now: Mutex::new(now),
            bell: Condvar::new(),
            stop: Mutex::default(),
        }
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        locked(&self.now)
    }

    /// Asks for `Now` only to make sure that the chat is locked.
    fn tell(&self, _: &Now, event: Event) {
        (self.tell)(wire::Event::Chat(event));
    }

    pub fn chat(&self) -> Chat {
        self.now().saved.chat.clone()
    }

    /// What this chat is about, with all the tools that the person gave to it.
    pub fn about(&self) -> About {
        self.now().about()
    }

    /// Gives it more groups of tools. The model hears of them with its next request.
    pub fn give(&self, with: Vec<String>) -> Result<(), String> {
        let mut now = self.now();
        let about = now.about();
        if about.guest.is_some() {
            return Err("This chat belongs to another program, which has tools of its own.".into());
        }
        if let Some(name) = with
            .iter()
            .find(|w| !GROUPS.iter().any(|(group, _)| group == w))
        {
            return Err(format!("There are no tools called \"{name}\"."));
        }
        let new = with.into_iter().filter(|w| !about.with.contains(w));
        now.given.extend(new);
        self.tell_card(&now);
        Ok(())
    }

    /// When each line was written.
    pub fn times(&self) -> Vec<u64> {
        self.now().saved.at.clone()
    }

    /// How its work begins. Only for the first one who asks.
    pub fn begins(&self) -> Option<Begins> {
        self.now().begins.take()
    }

    pub fn set_begins(&self, begins: Begins) {
        self.now().begins = Some(begins);
    }

    /// Whether the person has not been told this yet. They are then.
    pub fn is_news(&self, text: &str) -> bool {
        self.now().heard_of.insert(text.into())
    }

    pub fn mode(&self) -> Mode {
        self.now().mode
    }

    pub fn trust(&self) -> Trust {
        self.now().trust
    }

    pub fn set_trust(&self, trust: Trust) {
        self.now().trust = trust;
    }

    pub fn busy(&self) -> bool {
        self.now().lock.is_some()
    }

    /// Whether the person has missed something since the record had `seen` lines. A new name or model does not count.
    pub fn grew_since(&self, seen: usize) -> bool {
        grew(&self.now(), seen)
    }

    /// Tells what the person may want to say next, unless the chat has gone on since the record had `seen` lines.
    pub fn suggest(&self, seen: usize, text: String) {
        let now = self.now();
        if now.lock.is_none() && !grew(&now, seen) {
            let chat = self.id.clone();
            self.tell(&now, Event::Suggestion { chat, text });
        }
    }

    pub fn set_mode(&self, mode: Mode) {
        let mut now = self.now();
        now.mode = mode;
        self.tell(&now, Event::View(Box::new(self.view_of(&now))));
    }

    /// Adds a line to the record, on disk first.
    pub fn add(&self, line: Line) -> Result<usize, String> {
        self.add_to(&mut self.now(), line)
    }

    /// Adds a line that does not start any work.
    pub fn note(&self, line: Line) -> Result<(), String> {
        let mut now = self.now();
        let _lock = self.claim_if_free(&mut now)?;
        self.add_to(&mut now, line).map(drop)
    }

    fn add_to(&self, now: &mut Now, line: Line) -> Result<usize, String> {
        let number = now.saved.chat.lines().len();
        // The rules refuse a line that cannot come next. Such a line must not reach the file.
        let refused = |e| format!("Internal error: {e}.");
        now.saved.chat.check(&line).map_err(refused)?;
        let at = self.store.append(&self.id, &line)?;
        // Only now, so that there is no moment in which the reply would be lost.
        if std::mem::take(&mut now.kept.1) > 0 {
            self.store.drop_half(&self.id);
        }
        now.saved.chat.push(line.clone()).map_err(refused)?;
        now.saved.at.push(at);
        match &line {
            Line::Rewound { .. } => {
                now.meter = show::meter(&now.saved.chat);
                self.tell(now, Event::View(Box::new(self.view_of(now))));
            }
            Line::Titled { .. } | Line::Moved { .. } => self.tell_card(now),
            _ => self.tell_item(now, number, &line),
        }
        if matches!(&line, Line::Answered { call, .. } if todo_call(&now.saved.chat, *call)) {
            self.tell_todo(now);
        }
        if matches!(line, Line::Said { .. }) {
            now.woken = 0;
        }
        if let Line::Said { .. } = &line
            && let Some(n) = now.taken.iter().position(|q| said(q.clone()) == line)
        {
            now.taken.remove(n);
            // If this fails, the message waits once more after a restart. That is better than losing one.
            let _ = self.keep_queue(now, &now.queue);
        }
        Ok(number)
    }

    fn tell_item(&self, now: &Now, number: usize, line: &Line) {
        if let Some(item) = show::item(number, now.saved.at[number], line) {
            let chat = self.id.clone();
            self.tell(now, Event::Item { chat, item });
        }
    }

    fn tell_todo(&self, now: &Now) {
        let (chat, todo) = (self.id.clone(), show::todo(&now.saved.chat));
        self.tell(now, Event::Todo { chat, todo });
    }

    pub fn card(&self) -> Card {
        self.now().card(&self.id)
    }

    fn tell_card(&self, now: &Now) {
        self.tell(now, Event::Card(now.card(&self.id)));
    }

    /// Tells the state once more, for somebody who may have heard an older one last.
    pub fn repeat_card(&self) {
        self.tell_card(&self.now());
    }

    pub fn view(&self) -> View {
        self.view_of(&self.now())
    }

    /// Tells what `event` makes of the chat as it is now. Whatever happens next to the chat is told after it.
    pub fn show(&self, event: impl FnOnce(View) -> wire::Event) {
        let now = self.now();
        (self.tell)(event(self.view_of(&now)));
    }

    fn view_of(&self, now: &Now) -> View {
        let chat = &now.saved.chat;
        View {
            card: now.card(&self.id),
            mode: show::mode(now.mode),
            items: chat
                .live()
                .filter_map(|(n, line)| show::item(n, now.saved.at[n], line))
                .collect(),
            lines: chat.lines().len(),
            draft: now.draft.clone(),
            queue: now.queue.clone(),
            asks: now
                .asks
                .iter()
                .filter(|o| !o.app)
                .map(|o| o.ask.clone())
                .collect(),
            meter: now.meter.clone(),
            todo: show::todo(chat),
            trouble: now.trouble.clone(),
        }
    }

    pub fn set_state(&self, state: State) {
        self.set(&mut self.now(), state);
    }

    fn set(&self, now: &mut Now, state: State) {
        if now.state != state {
            now.state = state;
            self.tell_card(now);
        }
    }

    pub fn set_meter(&self, meter: Meter) {
        let mut now = self.now();
        now.meter = meter;
        self.tell_meter(&now);
    }

    fn tell_meter(&self, now: &Now) {
        let (chat, meter) = (self.id.clone(), now.meter.clone());
        self.tell(now, Event::Meter { chat, meter });
    }

    /// Keeps other programs away and takes over what they did with the chat. `state` is how it stands then.
    fn claim(&self, now: &mut Now, state: fn(&Chat) -> State) -> Result<Lock, String> {
        let lock = self.store.must_lock(&self.id)?;
        let saved = self.store.load(&self.id, true)?;
        let state = state(&saved.chat);
        self.take_over(now, saved, state);
        Ok(lock)
    }

    /// For a change that takes only a moment, also while somebody works on the chat.
    fn claim_if_free(&self, now: &mut Now) -> Result<Option<Lock>, String> {
        let free = now.lock.is_none();
        free.then(|| self.claim(now, at_rest)).transpose()
    }

    /// Claims the chat for one thread. What another program added is in the record afterwards.
    pub fn begin(&self, stop: Stop) -> Result<(), String> {
        let mut now = self.now();
        if now.lock.is_some() {
            return Err("This chat is still at work.".into());
        }
        // Before anybody hears of the work and may want to stop it.
        *locked(&self.stop) = stop;
        // Whoever waits for the end of the work must not hear that the chat rests now.
        now.lock = Some(self.claim(&mut now, |_| State::Reading)?);
        self.set(&mut now, State::Reading);
        Ok(())
    }

    /// Reads the file again, because another program may have gone on with the chat.
    pub fn look_again(&self) -> Result<(), String> {
        let mut now = self.now();
        if now.lock.is_none() {
            let saved = self.store.look(&self.id)?;
            let state = self.store.state(&self.id, &saved.chat);
            self.take_over(&mut now, saved, state);
        }
        Ok(())
    }

    /// The same for looking often: it reads only if the file has another size or the other program has stopped.
    pub fn follow(&self) -> Result<(), String> {
        let size = self.store.size(&self.id);
        let now = self.now();
        let is_elsewhere = || self.store.state(&self.id, &now.saved.chat) == State::Elsewhere;
        if size == now.size && (now.state != State::Elsewhere || is_elsewhere()) {
            return Ok(());
        }
        drop(now);
        self.look_again()?;
        self.now().size = size;
        Ok(())
    }

    /// `state` is how the chat stands in the file. Here it may have failed without a word about it in there.
    fn take_over(&self, now: &mut Now, saved: Saved, state: State) {
        let queue = self.store.queue(&self.id);
        let known = now.saved.chat.lines().len();
        let grew = saved.chat.lines().len() != known;
        let elsewhere = [now.state, state].contains(&State::Elsewhere);
        if !grew && !elsewhere && queue == now.queue {
            return;
        }
        // "Allow all" ends with the program in which the person said it.
        let mode = saved.chat.mode().filter(|mode| *mode != Mode::All);
        let mode = mode.filter(|mode| Some(*mode) != now.saved.chat.mode());
        now.mode = mode.unwrap_or(now.mode);
        (now.saved, now.queue) = (saved, queue);
        if grew || elsewhere {
            now.state = state;
            now.meter = show::meter(&now.saved.chat);
            self.tell_card(now);
        }
        let went_back = |line: &Line| matches!(line, Line::Rewound { .. });
        let news = now.saved.chat.lines().get(known..);
        if mode.is_some() || news.is_none_or(|news| news.iter().any(went_back)) {
            return self.tell(now, Event::View(Box::new(self.view_of(now))));
        }
        // Only what is new. Whoever follows a long chat would have to draw all of it again and again.
        for (n, line) in now.saved.chat.lines().iter().enumerate().skip(known) {
            self.tell_item(now, n, line);
        }
        if grew {
            self.tell_todo(now);
            self.tell_meter(now);
        }
        self.tell_queue(now);
    }

    /// Ends the work, unless a message arrived in the meantime.
    pub fn finish(&self) -> bool {
        let mut now = self.now();
        let done = now.queue.is_empty() && now.wakes.is_empty();
        if done {
            self.rest(&mut now, State::Idle);
        }
        done
    }

    /// Takes what a hook has said that nobody waited for.
    pub fn post(&self, line: Line, wakes: bool) -> Post {
        let mut now = self.now();
        let works = now.lock.is_some();
        // The person has stopped a chat for a reason, and one that failed would fail again.
        let can = wakes && (works || now.state == State::Idle);
        if !can || now.woken >= MOST_WAKES {
            now.mail.push(line);
            return if can { Post::TooOften } else { Post::Kept };
        }
        now.woken += 1;
        now.wakes.push(line);
        if works { Post::Kept } else { Post::Wake }
    }

    pub fn take_wakes(&self) -> Vec<Line> {
        std::mem::take(&mut self.now().wakes)
    }

    pub fn take_mail(&self) -> Vec<Line> {
        std::mem::take(&mut self.now().mail)
    }

    /// Ends the work whatever is in the queue.
    pub fn end(&self, state: State) {
        self.rest(&mut self.now(), state);
    }

    /// Lets go of the chat before any work was done.
    pub fn leave(&self) {
        let mut now = self.now();
        let state = at_rest(&now.saved.chat);
        self.rest(&mut now, state);
    }

    fn rest(&self, now: &mut Now, state: State) {
        now.lock = None;
        // After a mistake of ours there may still be a draft or a question.
        self.end_draft(now);
        for open in std::mem::take(&mut now.asks) {
            let (chat, ask) = (self.id.clone(), open.ask.id);
            self.tell(now, Event::AskGone { chat, ask });
        }
        if !now.taken.is_empty() {
            // They never got into the record, so they wait again.
            let mut queue = std::mem::take(&mut now.taken);
            queue.append(&mut now.queue);
            now.queue = queue;
            self.tell_queue(now);
        }
        self.set(now, state);
    }

    pub fn stop(&self) {
        locked(&self.stop).press();
        self.bell.notify_all();
    }

    /// Lets a message wait for the work that goes on. `false` if there is none.
    pub fn enqueue(
        &self,
        text: String,
        pictures: Vec<Picture>,
        when: When,
    ) -> Result<bool, String> {
        let mut now = self.now();
        if now.lock.is_none() {
            return Ok(false);
        }
        // Never the place of an earlier message: the person may take that one back at this moment.
        let place = now.queue.iter().fold(now.place, |n, q| n.max(q.place + 1));
        now.place = place + 1;
        let mut queue = now.queue.clone();
        queue.push(Queued {
            place,
            text,
            when,
            pictures: to_wire(&pictures),
        });
        self.set_queue(&mut now, queue)?;
        Ok(true)
    }

    /// Whether messages wait to be sent.
    pub fn waits(&self) -> bool {
        !self.now().queue.is_empty()
    }

    pub fn unqueue(&self, place: usize) -> Result<String, String> {
        let mut now = self.now();
        let _lock = self.claim_if_free(&mut now)?;
        let mut queue = now.queue.clone();
        let n = queue.iter().position(|q| q.place == place);
        let message = queue.remove(n.ok_or("This message was already sent.")?);
        self.set_queue(&mut now, queue)?;
        Ok(message.text)
    }

    fn set_queue(&self, now: &mut Now, queue: Vec<Queued>) -> Result<(), String> {
        self.keep_queue(now, &queue)?;
        now.queue = queue;
        self.tell_queue(now);
        Ok(())
    }

    fn keep_queue(&self, now: &Now, queue: &[Queued]) -> Result<(), String> {
        self.store
            .keep_queue(&self.id, &[&now.taken[..], queue].concat())
    }

    /// Messages that should reach the model before its next step. Each one has to become a line of the record now.
    pub fn take_now(&self) -> Vec<Queued> {
        self.take(|_, q| q.when == When::Now)
    }

    /// The next message that waited for the work to finish.
    pub fn take_after(&self) -> Option<Queued> {
        self.take(|n, _| n == 0).pop()
    }

    /// Everything that waits, oldest first.
    pub fn take_all(&self) -> Vec<Queued> {
        self.take(|_, _| true)
    }

    fn take(&self, fits: impl Fn(usize, &Queued) -> bool) -> Vec<Queued> {
        let mut now = self.now();
        let (mut messages, mut left) = (Vec::new(), Vec::new());
        for (n, message) in std::mem::take(&mut now.queue).into_iter().enumerate() {
            if fits(n, &message) {
                messages.push(message.clone());
                now.taken.push(message);
            } else {
                left.push(message);
            }
        }
        now.queue = left;
        if !messages.is_empty() {
            self.tell_queue(&now);
        }
        messages
    }

    fn tell_queue(&self, now: &Now) {
        let (chat, queue) = (self.id.clone(), now.queue.clone());
        self.tell(now, Event::Queue { chat, queue });
    }

    /// A request goes to the model server.
    pub fn listen(&self) {
        let mut now = self.now();
        now.heard = Instant::now();
        self.set(&mut now, State::Reading);
    }

    /// Keeps what the model has written so far, for the case that the app dies. For a look now and then.
    pub fn keep_draft(&self) {
        let mut now = self.now();
        if now.kept.0.elapsed() < KEEP {
            return;
        }
        now.kept.0 = Instant::now();
        self.tell_draft(&mut now);
        let text = &now.draft.text;
        if text.len() == now.kept.1 || text.trim().is_empty() {
            return;
        }
        // The same line as if the server had broken off.
        let (text, why) = (text.clone(), Why::Server);
        now.kept.1 = text.len();
        let lines = now.saved.chat.lines().len();
        // Without it, the reply is only lost if the app dies.
        let _ = self
            .store
            .keep_half(&self.id, lines, Line::Cut { text, why });
    }

    /// Tells the person if nothing comes. For a look now and then while a request is out.
    pub fn check_silence(&self) {
        let mut now = self.now();
        let n = now.heard.elapsed().as_secs() / SILENCE.as_secs();
        if n > 0 && now.state != State::InLine {
            let why = if now.state == State::Writing {
                format!("Nothing new has come from the model server for {n} min.")
            } else {
                format!("No answer yet after {n} min. The model server may still be reading.")
            };
            self.set_trouble(&mut now, &why);
        }
    }

    fn set_trouble(&self, now: &mut Now, why: &str) {
        if now.trouble != why {
            now.trouble = why.into();
            let (chat, why) = (self.id.clone(), why.into());
            self.tell(now, Event::Trouble { chat, why });
        }
    }

    /// Follows the model while it writes.
    pub fn delta(&self, delta: Delta) {
        let mut now = self.now();
        now.heard = Instant::now();
        let (kind, text) = match delta {
            Delta::Waiting => return self.set(&mut now, State::InLine),
            Delta::Begins => return self.set(&mut now, State::Reading),
            Delta::Again(why) => {
                self.tell_draft(&mut now);
                now.broken = true;
                self.set_trouble(&mut now, why);
                return self.set(&mut now, State::Retrying);
            }
            Delta::Text(text) => ("text", text),
            Delta::Thinking(text) => ("thinking", text),
            Delta::Tool(name) => ("tool", name),
            Delta::Arguments(more) => {
                self.set_trouble(&mut now, "");
                now.call.read(more);
                return self.tell_call(&mut now);
            }
        };
        if now.broken {
            self.end_draft(&mut now);
        }
        self.set_trouble(&mut now, "");
        if now.untold.0 != kind {
            self.tell_draft(&mut now);
        }
        now.untold.0 = kind;
        now.untold.1.push_str(text);
        if kind == "tool" || now.told.elapsed() > Duration::from_millis(40) {
            self.tell_draft(&mut now);
        }
        self.set(&mut now, State::Writing);
    }

    /// The only place where the draft grows, so a view never has more or less of it than was told.
    fn tell_draft(&self, now: &mut Now) {
        let (kind, text) = std::mem::take(&mut now.untold);
        if text.is_empty() {
            return;
        }
        match kind {
            "tool" => {
                now.call = Reading::default();
                now.draft.tools.push(Coming {
                    tool: text.clone(),
                    ..Coming::default()
                });
            }
            "thinking" => now.draft.thinking.push_str(&text),
            _ => now.draft.text.push_str(&text),
        }
        now.told = Instant::now();
        let (chat, kind) = (self.id.clone(), kind.into());
        self.tell(now, Event::Draft { chat, kind, text });
    }

    /// What is known of the call that the model writes: the file at once, and now and then the number of lines.
    fn tell_call(&self, now: &mut Now) {
        let Some(last) = now.draft.tools.last_mut() else {
            return;
        };
        let (path, lines) = (&now.call.path, now.call.lines);
        let is_time = now.told.elapsed() > COUNT && lines != last.lines;
        if *path == last.path && !is_time {
            return;
        }
        (last.path, last.lines) = (path.clone(), lines);
        now.told = Instant::now();
        let (chat, path) = (self.id.clone(), path.clone());
        self.tell(now, Event::Coming { chat, path, lines });
    }

    /// Returns the text that had arrived.
    pub fn forget_draft(&self) -> String {
        self.end_draft(&mut self.now())
    }

    fn end_draft(&self, now: &mut Now) -> String {
        self.set_trouble(now, "");
        now.broken = false;
        self.tell_draft(now);
        let draft = std::mem::take(&mut now.draft);
        if draft != Draft::default() {
            let chat = self.id.clone();
            self.tell(now, Event::DraftGone { chat });
        }
        draft.text
    }

    pub fn output(&self, call: u32, text: &str) {
        let (chat, text) = (self.id.clone(), text.to_string());
        self.tell(&self.now(), Event::Output { chat, call, text });
    }

    pub fn is_allowed(&self, what: &str) -> bool {
        self.now().allowed.contains(what)
    }

    pub fn allow(&self, what: Vec<String>) {
        self.now().allowed.extend(what);
    }

    /// Waits until the person decides. `None` if `stop` is pressed first. `same` is what "always" would allow.
    pub fn ask(
        &self,
        tool: &str,
        title: String,
        detail: String,
        why: String,
        same: &[String],
        stop: &Stop,
    ) -> Option<(Verdict, String)> {
        let shown = |text: String| show::visible(&text);
        let mut ask = self.new_ask(tool, shown(title), shown(detail), shown(why));
        ask.folder = shown(ask.folder);
        ask.always = same.iter().filter_map(|s| show::always(s)).collect();
        let event = Event::Ask(ask.clone());
        let word = self.wait_for(ask, false, stop, None, event)?;
        Some((word.verdict, word.note))
    }

    /// Lets the app run a tool that only it has. The pictures are what the tool saw.
    pub fn ask_app(
        &self,
        tool: &str,
        arguments: &str,
        stop: &Stop,
    ) -> (Result<String, String>, Vec<Picture>) {
        self.ask_app_until(tool, arguments, stop, None)
            .unwrap_or_else(|| (Err("[stopped]".into()), Vec::new()))
    }

    /// The same with an end. None means that the work was stopped or the time was over.
    pub fn ask_app_until(
        &self,
        tool: &str,
        arguments: &str,
        stop: &Stop,
        until: Option<Instant>,
    ) -> Option<(Result<String, String>, Vec<Picture>)> {
        let ask = self.new_ask(tool, String::new(), arguments.to_string(), String::new());
        let event = Event::AppTool {
            ask: ask.id.clone(),
            chat: self.id.clone(),
            tool: tool.to_string(),
            arguments: arguments.to_string(),
        };
        let word = self.wait_for(ask, true, stop, until, event)?;
        Some(match word.verdict {
            Verdict::No => (Err(word.note), Vec::new()),
            _ => (Ok(word.note), word.pictures),
        })
    }

    fn new_ask(&self, tool: &str, title: String, detail: String, why: String) -> Ask {
        let folder = self.now().saved.chat.about().folder;
        // The chat is part of the id, so that an answer finds its way back.
        let id = format!("{}-{}", self.id, clock::new_id());
        Ask {
            id,
            chat: self.id.clone(),
            tool: tool.to_string(),
            title,
            detail,
            why,
            folder,
            always: Vec::new(),
        }
    }

    fn wait_for(
        &self,
        ask: Ask,
        app: bool,
        stop: &Stop,
        until: Option<Instant>,
        event: Event,
    ) -> Option<Word> {
        let id = ask.id.clone();
        let mut now = self.now();
        now.asks.push(Open {
            ask,
            app,
            answer: None,
        });
        self.tell(&now, event);
        let answer = loop {
            let Some(place) = now.asks.iter().position(|o| o.ask.id == id) else {
                break None;
            };
            let is_late = until.is_some_and(|u| Instant::now() >= u);
            if now.asks[place].answer.is_some() || stop.pressed() || is_late {
                break now.asks.remove(place).answer;
            }
            now = self
                .bell
                .wait_timeout(now, Duration::from_millis(200))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        };
        let (chat, ask) = (self.id.clone(), id);
        self.tell(&now, Event::AskGone { chat, ask });
        answer
    }

    /// `app` says who answers. The model's own page in the browser must never be able to answer for the person.
    pub fn decide(
        &self,
        id: &str,
        app: bool,
        verdict: Verdict,
        note: String,
        pictures: Vec<Picture>,
    ) -> Result<(), String> {
        let mut now = self.now();
        let open = now
            .asks
            .iter_mut()
            .find(|o| o.ask.id == id && o.app == app && o.answer.is_none());
        let open = open.ok_or("This question is no longer open.")?;
        open.answer = Some(Word {
            verdict,
            note,
            pictures,
        });
        drop(now);
        self.bell.notify_all();
        Ok(())
    }
}

impl Now {
    fn about(&self) -> About {
        let mut about = self.saved.chat.about();
        for group in &self.given {
            if !about.with.contains(group) {
                about.with.push(group.clone());
            }
        }
        about
    }

    fn card(&self, id: &str) -> Card {
        let chat = &self.saved.chat;
        let about = self.about();
        Card {
            id: id.to_string(),
            title: show::name(chat),
            gone: show::is_gone(&about),
            folder: about.folder,
            copy_of: about.copy_of,
            kind: show::kind(about.kind),
            parent: about.parent.map(|p| p.chat),
            state: self.state,
            server: about.server,
            model: about.model,
            effort: about.effort.map(show::effort),
            with: about.with,
            guest: about.guest,
            chosen: about.chosen,
            changed: self.saved.at.last().copied().unwrap_or(0),
        }
    }
}

fn todo_call(chat: &Chat, id: u32) -> bool {
    let calls = chat.live().rev().find_map(|(_, l)| {
        if let Line::Replied { calls, .. } = l {
            Some(calls)
        } else {
            None
        }
    });
    calls.is_some_and(|calls| calls.iter().any(|c| c.id == id && c.tool == todo::TOOL))
}
