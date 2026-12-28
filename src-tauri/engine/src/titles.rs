//! Gives new chats a title while the model has nothing else to do.

use crate::desk::Inner;
use crate::drive::{seen_by, usage};
use crate::locked;
use crate::room::Room;
use crate::settings::Settings;
use novifex_model::{Stop, ask};
use novifex_rules::context;
use novifex_rules::record::{Chat, Line};
use novifex_rules::title;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Room for a model that thinks before it answers.
const AT_MOST: u32 = 1000;

/// New work waits this long for a title that is being written, which mostly takes a few seconds. A server whose request
/// was stopped may have to read the whole chat again for the next one, and that can take minutes.
const PATIENCE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });

/// The chats that wait for a title.
#[derive(Default)]
pub struct Titles {
    /// Only for a program that stays open. One that does a single piece of work ends right after it.
    on: AtomicBool,
    waiting: Mutex<HashMap<String, Stop>>,
    /// How many of them the model is asked for right now.
    asking: AtomicU32,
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

    /// Somebody needs the model and is already at work, so no other title begins. One that takes too long is stopped and
    /// tried again later.
    pub fn make_way(&self, stop: &Stop) {
        let start = Instant::now();
        while self.asking.load(Ordering::SeqCst) > 0 && !stop.pressed() {
            if start.elapsed() > PATIENCE {
                return self.step_back();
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
    pub fn title_later(self: &Arc<Self>, room: &Arc<Room>) {
        let titles = &self.titles;
        if !titles.on.load(Ordering::Relaxed) || !title::is_missing(&room.chat()) {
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
            let chat = room.chat();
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
        let (address, model) = pick.unwrap_or(own);
        let server_settings = settings.server_of(address).ok()?;
        let mut server = server_settings.connect(model, &self.home);
        // With another one, the server would read the whole chat again.
        server.effort = about.effort.filter(|_| pick.is_none());
        let window = self.window(&server_settings, &mut server, stop);
        let request = if pick.is_some() {
            title::apart(chat)
        } else {
            title::inside(&seen_by(&server, chat.clone()))
        };
        if context::size(chat, &request) + AT_MOST > window {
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
        title::read(&reply.text).filter(|_| !reply.cut && reply.calls.is_empty())
    }
}
