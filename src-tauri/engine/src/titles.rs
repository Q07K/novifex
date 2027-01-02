//! What the model is asked for while it has nothing else to do: a title for a new chat, and what the person may want to say
//! next.

use crate::desk::Inner;
use crate::drive::{seen_by, usage};
use crate::locked;
use crate::room::Room;
use crate::settings::Settings;
use novifex_model::{Server, Stop, ask};
use novifex_rules::context::{self, Request};
use novifex_rules::record::{Chat, Line};
use novifex_rules::{suggest, title};
use novifex_wire::chat::{Kind, State};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Room for a model that thinks before it answers.
const AT_MOST: u32 = 1000;

/// New work waits this long for an answer that is being written, unless the server is known to remember. Any other server
/// whose request was stopped may have to read the whole chat again for the next one, and that can take minutes.
const PATIENCE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });

/// The chats that wait for a title or a suggestion.
#[derive(Default)]
pub struct Titles {
    /// Only for a program that stays open. One that does a single piece of work ends right after it.
    on: AtomicBool,
    waiting: Mutex<HashMap<String, Stop>>,
    /// How many of them the model is asked for right now.
    asking: AtomicU32,
    /// How many of these are with a server that may forget the chat when it is stopped.
    spared: AtomicU32,
}

/// Counts one request until it is over, however it ends.
struct Asking<'a>(&'a AtomicU32);

impl<'a> Asking<'a> {
    fn new(count: &'a AtomicU32) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Self(count)
    }
}

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Titles {
    pub fn turn(&self, on: bool) {
        self.on.store(on, Ordering::Relaxed);
        self.step_back();
    }

    /// Whether somebody is there who sees what the chats do later.
    pub fn stays_open(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    /// Somebody needs the model and is already at work, so nothing else begins here. What costs nothing to stop is stopped
    /// at once, the rest when it takes too long. A title is tried again later.
    pub fn make_way(&self, stop: &Stop) {
        let start = Instant::now();
        while self.asking.load(Ordering::SeqCst) > 0 && !stop.pressed() {
            let is_late = start.elapsed() > PATIENCE;
            if is_late || self.spared.load(Ordering::SeqCst) == 0 {
                self.step_back();
            }
            if is_late {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn step_back(&self) {
        self.waiting().values().for_each(Stop::press);
    }

    fn waiting(&self) -> MutexGuard<'_, HashMap<String, Stop>> {
        locked(&self.waiting)
    }
}

impl Inner {
    /// Call it when a reply is complete.
    pub fn think_ahead(self: &Arc<Self>, room: &Arc<Room>) {
        let titles = &self.titles;
        if !titles.on.load(Ordering::Relaxed)
            || !(title::is_missing(&room.chat()) || self.wants_suggestion(room))
        {
            return;
        }
        // A thread that already waits for this chat keeps its stop, or nobody could press it any more.
        if titles.waiting().contains_key(&room.id) {
            return;
        }
        titles.waiting().insert(room.id.clone(), Stop::default());
        let (desk, room) = (Arc::clone(self), Arc::clone(room));
        std::thread::spawn(move || {
            desk.title_now(&room);
            desk.suggest_now(&room);
            desk.titles.waiting().remove(&room.id);
        });
    }

    fn title_now(self: &Arc<Self>, room: &Arc<Room>) {
        loop {
            while self.is_busy() {
                std::thread::sleep(Duration::from_millis(200));
            }
            let stop = Stop::default();
            self.titles.waiting().insert(room.id.clone(), stop.clone());
            let chat = crate::hooks::checked(&self.home, room.chat());
            if !self.titles.on.load(Ordering::Relaxed) || !title::is_missing(&chat) {
                return;
            }
            let _asking = Asking::new(&self.titles.asking);
            // Work that began before this was counted does not wait for it.
            if self.is_busy() {
                continue;
            }
            let found = self.ask_title(&room.id, &chat, &stop);
            if stop.pressed() {
                continue;
            }
            // The person may have named the chat in the meantime.
            if let Some(title) = found.filter(|_| title::is_missing(&room.chat())) {
                let _ = self.note(&room.id, Line::Titled { title });
            }
            return;
        }
    }

    fn wants_suggestion(&self, room: &Room) -> bool {
        let card = room.card();
        let project = card.copy_of.as_ref().unwrap_or(&card.folder);
        card.state == State::Idle
            && card.guest.is_none()
            && matches!(card.kind, Kind::Main | Kind::Fork)
            && Settings::of_person(&self.home).suggests(project.as_ref())
    }

    /// Unlike a title, it does not wait for its turn: later, the server has forgotten the chat and the person has gone on.
    fn suggest_now(self: &Arc<Self>, room: &Arc<Room>) {
        if !self.wants_suggestion(room) {
            return;
        }
        let stop = Stop::default();
        self.titles.waiting().insert(room.id.clone(), stop.clone());
        if !self.titles.on.load(Ordering::Relaxed) {
            return;
        }
        let _asking = Asking::new(&self.titles.asking);
        // Work that began before this was counted does not wait for it.
        if self.is_busy() {
            return;
        }
        let chat = room.chat();
        let lines = chat.lines().len();
        let chat = crate::hooks::checked(&self.home, chat);
        let found = self.ask_aside(&room.id, &chat, None, &stop, |server| {
            suggest::inside(&seen_by(server, chat.clone()))
        });
        if let Some(text) = found.and_then(|answer| suggest::read(&answer)) {
            room.suggest(lines, text);
        }
    }

    fn ask_title(self: &Arc<Self>, id: &str, chat: &Chat, stop: &Stop) -> Option<String> {
        let about = chat.about();
        let settings = Settings::load(&self.home, about.folder.as_ref());
        let own = (about.server.as_str(), about.model.as_str());
        let pick = settings
            .role(about.folder.as_ref(), "title")
            .map(|(pick, _)| (pick.server.as_str(), pick.model.as_str()))
            .filter(|pick| about.guest.is_some() || *pick != own);
        // Another agent program is never started for a title.
        if pick.is_none() && about.guest.is_some() {
            return None;
        }
        let answer = self.ask_aside(id, chat, pick, stop, |server| {
            if pick.is_some() {
                title::apart(chat)
            } else {
                title::inside(&seen_by(server, chat.clone()))
            }
        });
        title::read(&answer?)
    }

    /// The whole answer to a request that is not part of the chat. `pick` is the server and the model if they are not those
    /// of the chat.
    fn ask_aside(
        self: &Arc<Self>,
        id: &str,
        chat: &Chat,
        pick: Option<(&str, &str)>,
        stop: &Stop,
        request: impl FnOnce(&Server) -> Request,
    ) -> Option<String> {
        let about = chat.about();
        let settings = Settings::load(&self.home, about.folder.as_ref());
        let (address, model) = pick.unwrap_or((about.server.as_str(), about.model.as_str()));
        let server_settings = settings.server_of(address).ok()?;
        let mut server = server_settings.connect(model, &self.home);
        // With another one, the server would read the whole chat again.
        server.effort = about.effort.filter(|_| pick.is_none());
        let window = self.window(&server_settings, &mut server, stop);
        let _spared = (!self.remembers(&server)).then(|| Asking::new(&self.titles.spared));
        let request = request(&server);
        if context::size(chat, &request) + AT_MOST > window {
            return None;
        }
        // Before it was counted above, new work did not wait for it.
        if stop.pressed() {
            return None;
        }
        let reply = ask(&server, &request, AT_MOST, stop, &mut |_| {}).ok()?;
        if let Some(mut usage) = usage(
            &reply,
            context::guess(&request),
            &server_settings.limits(window),
            server.effort,
        ) {
            // The times in a chat say how fast its own model is.
            usage.took = usage.took.filter(|_| pick.is_none());
            let _ = self.note(id, Line::Spent { usage });
        }
        (!reply.cut && reply.calls.is_empty()).then_some(reply.text)
    }
}
