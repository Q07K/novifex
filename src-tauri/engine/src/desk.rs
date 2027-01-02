//! The door of the engine: takes orders, keeps the open chats and starts a thread for each one that works.

use crate::drive::{End, Work};
use crate::exec::{Folder, Shell, Writes};
use crate::hooks::{self, Hooks};
use crate::room::{Begins, Room, Tell, said};
use crate::settings::{Pick, ServerSettings, Settings};
use crate::store::{Store, resting};
use crate::titles::Titles;
use crate::tools::{self, Does, Outcome};
use crate::{
    browse, changes, check, clock, design, drafts, evaluate, extend, guest, locked, memory,
    opening, pictures, settings, show,
};
use novifex_model::{Kind as ServerKind, Probe, Server, Stop, probe};
use novifex_rules::context::{self, Limits};
use novifex_rules::policy::Mode;
use novifex_rules::record::{About, Chat, GROUPS, Instruction, Kind, Line, Nudge, Parent, Picture};
use novifex_wire::chat::{self, Card, Start, State, Verdict};
use novifex_wire::{Answer, Command, ENDING, Event, VERSION};
use orders::caught;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long the size of a window is trusted before the server is asked again.
const FRESH: Duration = Duration::from_secs(600);

/// No work goes on for longer than this without a line in the record, in milliseconds.
const DAY: u64 = 24 * 60 * 60 * 1000;

/// The engine as outsiders see it.
#[derive(Clone)]
pub struct Desk(pub(crate) Arc<Inner>);

/// When a server was asked about a model (address, name), the size of its context, whether it reads pictures and what kind
/// of server it is.
type Windows = HashMap<(String, String), (Instant, Option<u32>, Option<bool>, ServerKind)>;

pub struct Inner {
    pub home: PathBuf,
    pub store: Arc<Store>,
    pub tell: Tell,
    pub shell: Shell,
    pub tests: evaluate::Tests,
    pub servers: Arc<extend::Live>,
    rooms: Mutex<HashMap<String, Arc<Room>>>,
    /// Every chat that the screens have heard of, once one of them has asked for the list.
    listed: Mutex<Option<HashSet<String>>>,
    /// Orders that wait for an earlier one of the same row.
    rows: Mutex<HashMap<String, VecDeque<(u64, Command)>>>,
    /// How many orders that change files of the person are not done yet.
    unfinished: AtomicUsize,
    /// How many files of the person were put back since the start.
    pub put_back: AtomicUsize,
    windows: Mutex<Windows>,
    pub titles: Titles,
    pub checks: check::Running,
    pub behind: hooks::Behind,
}

/// The version from package.json, the only place where it is written down.
pub fn version() -> &'static str {
    static VERSION: LazyLock<String> = LazyLock::new(|| {
        let package: serde_json::Value =
            serde_json::from_str(include_str!("../../../package.json")).unwrap_or_default();
        package["version"].as_str().unwrap_or("unknown").to_string()
    });
    &VERSION
}

/// Where chats and settings live: `NOVIFEX_HOME`, or the usual place of the system.
pub fn default_home() -> PathBuf {
    let from = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    from("NOVIFEX_HOME")
        .or_else(|| from("APPDATA").map(|p| p.join("Novifex")))
        .or_else(|| from("XDG_CONFIG_HOME").map(|p| p.join("novifex")))
        .or_else(|| from("HOME").map(|p| p.join(".config/novifex")))
        .unwrap_or_else(|| ".novifex-home".into())
}

impl Desk {
    /// `tell` gets every event, from any thread.
    pub fn open(home: PathBuf, tell: impl Fn(Event) + Send + Sync + 'static) -> Self {
        // Chats can hold anything. On Windows the folder of the person is closed to others already.
        #[cfg(unix)]
        if !home.exists() {
            use std::os::unix::fs::DirBuilderExt;
            let mut make = std::fs::DirBuilder::new();
            // Whatever is wrong with the folder shows when something is written.
            let _ = make.recursive(true).mode(0o700).create(&home);
        }
        Self(Arc::new(Inner {
            store: Arc::new(Store::new(&home)),
            tests: evaluate::Tests::new(&home),
            home,
            tell: Arc::new(tell),
            shell: Shell::find(),
            servers: Arc::default(),
            rooms: Mutex::default(),
            listed: Mutex::default(),
            rows: Mutex::default(),
            unfinished: AtomicUsize::new(0),
            put_back: AtomicUsize::new(0),
            windows: Mutex::default(),
            titles: Titles::default(),
            checks: check::Running::default(),
            behind: hooks::Behind::default(),
        }))
    }

    #[cfg(test)]
    pub fn inner(&self) -> &Arc<Inner> {
        &self.0
    }

    pub fn order(&self, command: Command) -> Result<Answer, String> {
        let inner = &self.0;
        match command {
            Command::Hello {
                version: theirs, ..
            } if theirs != VERSION => Err(format!(
                "The app and the engine do not fit together (versions {theirs} and {VERSION}). Install Novifex again."
            )),
            Command::Hello { .. } => {
                inner.titles.turn(true);
                settings::catch_up(&inner.home, || {
                    let own = inner.list().into_iter().filter(|card| card.guest.is_none());
                    own.map(|card| card.server.trim_end_matches('/').into())
                        .collect()
                });
                Ok(Answer::Hello {
                    engine: version().into(),
                    version: VERSION,
                    home: inner.home.to_string_lossy().into(),
                })
            }
            Command::Ping => Ok(Answer::Nothing),
            Command::Finished => {
                while inner.is_changing_files() {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Ok(Answer::Nothing)
            }
            Command::Quit => {
                self.close();
                Ok(Answer::Nothing)
            }
            Command::Chat(command) => inner.chat(command),
            Command::Model(command) => check::order(inner, command),
            Command::Evaluate(command) => evaluate::order(inner, command),
            Command::Work(command) => changes::order(inner, command),
            Command::Extend(command) => extend::order(inner, command),
            Command::Design(command) => design::order(inner, command),
            Command::Files(command) => browse::order(inner, command),
            Command::Settings(command) => settings::order(inner, command),
        }
    }

    /// Stops everything and waits until it is written down.
    pub fn close(&self) {
        self.0.titles.turn(false);
        self.0.behind.end_all();
        let mut start = Instant::now();
        let mut since = start;
        let mut put_back = 0;
        while since.elapsed() < Duration::from_secs(4) && start.elapsed() < ENDING {
            // However many files there are, nobody cuts it off as long as it gets on.
            let now = self.0.put_back.load(Ordering::Relaxed);
            if std::mem::replace(&mut put_back, now) != now {
                start = Instant::now();
            }
            if self.0.is_changing_files() {
                since = Instant::now();
            }
            // What the person said last still counts. Asked first, because an order that ends now may have begun work.
            let is_ordered = !locked(&self.0.rows).is_empty();
            let mut rooms = self.0.open();
            rooms.retain(|room| room.busy());
            if !is_ordered && rooms.is_empty() && self.0.behind.is_empty() {
                return;
            }
            rooms.iter().for_each(|room| room.stop());
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Inner {
    fn is_changing_files(&self) -> bool {
        self.unfinished.load(Ordering::SeqCst) > 0
    }

    /// Whether any chat works.
    pub fn is_busy(&self) -> bool {
        self.open().iter().any(|room| room.busy())
    }

    /// Only for a moment. Nobody may wait for a chat or the disk while holding this, or all chats wait with them.
    fn rooms(&self) -> MutexGuard<'_, HashMap<String, Arc<Room>>> {
        locked(&self.rooms)
    }

    pub fn open(&self) -> Vec<Arc<Room>> {
        self.rooms().values().cloned().collect()
    }

    fn known(&self, id: &str) -> Option<Arc<Room>> {
        self.rooms().get(id).cloned()
    }

    /// The open chat as it is in its file now.
    fn fresh(&self, id: &str) -> Result<Arc<Room>, String> {
        let Some(room) = self.known(id) else {
            return self.room(id);
        };
        room.look_again()?;
        Ok(room)
    }

    /// The open chat, or opens it.
    pub fn room(&self, id: &str) -> Result<Arc<Room>, String> {
        if let Some(room) = self.known(id) {
            return Ok(room);
        }
        let store = if self.tests.store.exists(id) {
            &self.tests.store
        } else {
            &self.store
        };
        let saved = store.look(id)?;
        let about = saved.chat.about();
        let mode = match about.kind {
            Kind::Side | Kind::Agent | Kind::Test => Mode::Look,
            // "Allow all" ends with the app, so that nobody finds it still on weeks later.
            _ => match saved.chat.mode() {
                Some(mode) if mode != Mode::All => mode,
                _ => self.usual_mode(&about),
            },
        };
        let state = store.state(id, &saved.chat);
        let room = Arc::new(Room::new(
            id.into(),
            saved,
            mode,
            state,
            Arc::clone(store),
            Arc::clone(&self.tell),
        ));
        // Two orders may have opened it at the same time. The first one wins.
        Ok(Arc::clone(self.rooms().entry(id.into()).or_insert(room)))
    }

    /// How a chat in this folder starts if the person says nothing.
    fn usual_mode(&self, about: &About) -> Mode {
        Settings::load(&self.home, about.folder.as_ref()).mode
    }

    /// Keeps a chat that is not in the list open while a test works on it.
    pub fn admit(&self, room: &Arc<Room>) {
        self.rooms().insert(room.id.clone(), Arc::clone(room));
    }

    pub fn dismiss(&self, room: &Room) {
        self.rooms().remove(&room.id);
    }

    fn chat(self: &Arc<Self>, command: chat::Command) -> Result<Answer, String> {
        use chat::Command as C;
        if let C::Send { chat, .. }
        | C::Unsend { chat, .. }
        | C::Continue { chat, .. }
        | C::Resend { chat, .. }
        | C::Fork { chat, .. }
        | C::Side { chat, .. }
        | C::Help { chat, .. }
        | C::Rename { chat, .. }
        | C::Remove { chat }
        | C::SetMode { chat, .. }
        | C::SetModel { chat, .. }
        | C::SetEffort { chat, .. }
        | C::Give { chat, .. } = &command
            && self.tests.store.exists(chat)
        {
            return Err("This is the record of a model test. It can only be read.".into());
        }
        let started = |chat: String| Ok(Answer::Chat(chat::Answer::Started { chat }));
        // Before anything is copied or put back for work that cannot begin.
        if let C::Side { chat, .. }
        | C::Help {
            chat, carry: true, ..
        }
        | C::Resend { chat, .. } = &command
        {
            self.has_server(&self.room(chat)?.chat().about())?;
        }
        match command {
            C::List => return Ok(Answer::Chat(chat::Answer::List(self.list()))),
            C::Guests => return Ok(Answer::Chat(chat::Answer::Guests(guest::list(&self.home)))),
            C::Drafts => return Ok(Answer::Chat(chat::Answer::Drafts(drafts::all(&self.home)))),
            C::Keep { name, draft } => drafts::keep(&self.home, &name, draft.as_ref())?,
            C::Open { chat } => {
                return Ok(Answer::Chat(chat::Answer::Chat(Box::new(
                    self.fresh(&chat)?.view(),
                ))));
            }
            C::Follow { chats } => {
                for room in chats.iter().filter_map(|chat| self.known(chat)) {
                    // What cannot be read now may be read the next time.
                    let _ = room.follow();
                }
                self.tell_new();
            }
            C::Start(start) => return started(self.start(start)?),
            C::AddPicture { base64 } => {
                let picture = pictures::keep(&self.home, &base64)?;
                return Ok(Answer::Chat(chat::Answer::Added(picture)));
            }
            C::Context { chat } => {
                let context = show::context(&self.fresh(&chat)?.chat());
                return Ok(Answer::Chat(chat::Answer::Context(Box::new(context))));
            }
            C::Picture { name } => {
                let url = pictures::show(&self.home, &name)?;
                return Ok(Answer::Chat(chat::Answer::Picture(url)));
            }
            C::Send {
                chat,
                text,
                when,
                seen,
                pictures,
            } => {
                let pictures = pictures::find(&self.home, &pictures)?;
                let text = Instruction::new(text).map(|text| text.as_str().to_string());
                let room = self.room(&chat)?;
                let is_queued = match &text {
                    Some(text) => room.enqueue(text.clone(), pictures.clone(), when)?,
                    None if room.waits() => false,
                    None => return Err("The message is empty.".into()),
                };
                if !is_queued {
                    self.go_on(&room, |chat| {
                        if seen.is_some_and(|seen| room.grew_since(seen)) {
                            return Err("The chat has gone on since you started to write. Read the newest answer first.".into());
                        }
                        // Older messages can wait since a stop or the end of the app. They were written first.
                        let older = room.take_all().into_iter().map(said);
                        let newest = text.map(|text| Line::Said { text, pictures });
                        let mut lines = Vec::new();
                        for line in older.chain(newest) {
                            let skill = match &line {
                                Line::Said { text, .. } => self.skill(&chat.about(), text),
                                _ => None,
                            };
                            lines.extend([line].into_iter().chain(skill));
                        }
                        Ok(lines)
                    })?;
                }
            }
            C::Unsend { chat, place } => drop(self.room(&chat)?.unqueue(place)?),
            C::Stop { chat } => {
                // A chat that is not open does not work here.
                if let Some(room) = self.known(&chat) {
                    room.stop();
                }
                // Also the helpers that the person started. They do not work for a call of the chat.
                let rooms: Vec<Arc<Room>> = self.rooms().values().cloned().collect();
                for room in rooms {
                    let card = room.card();
                    if card.kind == chat::Kind::Agent && card.parent.as_ref() == Some(&chat) {
                        room.stop();
                    }
                }
            }
            C::Continue { chat, hide } => {
                let hidden = hide.then_some(Line::Hidden);
                self.go_on(&self.room(&chat)?, |chat| {
                    Ok(hidden.into_iter().chain(continued(chat)).collect())
                })?;
            }
            C::Resend {
                chat,
                line,
                text,
                files,
                pictures,
            } => {
                let pictures = pictures::find(&self.home, &pictures)?;
                return self.resend(&chat, line, text, pictures, files);
            }
            C::Fork { chat, line } => {
                let room = self.branch(&chat, Some(line), Kind::Fork, None)?;
                (self.tell)(Event::Chat(chat::Event::Card(room.card())));
                return started(room.id.clone());
            }
            C::GoOn { chat, copy } => {
                let room = self.fresh(&chat)?;
                let about = room.chat().about();
                if copy {
                    changes::renew_worktree(self, &about)?;
                    // Other chats may have worked in it too.
                    self.open().iter().for_each(|room| room.repeat_card());
                    return started(chat);
                }
                let room = self.branch(&chat, None, Kind::Fork, about.copy_of)?;
                (self.tell)(Event::Chat(chat::Event::Card(room.card())));
                return started(room.id.clone());
            }
            C::Side {
                chat,
                text,
                pictures,
            } => {
                let pictures = pictures::find(&self.home, &pictures)?;
                let text = Instruction::new(text)
                    .ok_or("The question is empty.")?
                    .as_str()
                    .to_string();
                let room = self.branch(&chat, None, Kind::Side, None)?;
                let skill = self.skill(&room.chat().about(), &text);
                self.go_on(&room, |_| {
                    let side = Line::Nudged {
                        why: Nudge::Side,
                        text: context::SIDE.into(),
                    };
                    let lines = [side, Line::Said { text, pictures }];
                    Ok(lines.into_iter().chain(skill).collect())
                })?;
                return started(room.id.clone());
            }
            C::Help {
                chat,
                role,
                text,
                carry,
                server,
                model,
                pictures,
            } => {
                let pictures = pictures::find(&self.home, &pictures)?;
                let mut lines = vec![helper_title(&role, &text)];
                let room = if carry {
                    let text = Instruction::new(text).ok_or("The task is empty.")?;
                    let mut handed = context::HANDED.to_string();
                    if role == "review" {
                        let about = self.fresh(&chat)?.chat().about();
                        handed += &self.changes_of(&chat, &about, &Stop::default());
                    }
                    lines.extend([
                        Line::Nudged {
                            why: Nudge::Handed,
                            text: handed,
                        },
                        Line::Said {
                            text: text.as_str().into(),
                            pictures,
                        },
                    ]);
                    self.branch(&chat, None, Kind::Agent, None)?
                } else {
                    let pick = model.map(|model| Pick {
                        server: server.unwrap_or_default(),
                        model,
                    });
                    let from = self.room(&chat)?;
                    self.helper(&from, &role, &text, pictures, pick, &Stop::default())?
                };
                self.go_on(&room, |_| Ok(lines))?;
                return started(room.id.clone());
            }
            C::Rename { chat, title } => {
                let title: String = title.trim().chars().take(120).collect();
                if title.is_empty() {
                    return Err("The name is empty.".into());
                }
                self.note(&chat, Line::Titled { title })?;
            }
            C::SetModel {
                chat,
                server,
                model,
            } => {
                let about = self.room(&chat)?.chat().about();
                // It was chosen for the former model.
                let same = (&server, &model) == (&about.server, &about.model);
                let effort = about.effort.filter(|_| same);
                let line = Line::Moved {
                    server,
                    model,
                    effort,
                };
                self.note(&chat, line)?
            }
            C::SetEffort { chat, effort } => {
                let about = self.room(&chat)?.chat().about();
                if about.guest.is_some() {
                    return Err("Another program works on this chat.".into());
                }
                let effort = effort.map(show::effort_from_wire);
                if effort != about.effort {
                    let line = Line::Moved {
                        server: about.server,
                        model: about.model,
                        effort,
                    };
                    self.note(&chat, line)?;
                }
            }
            C::Give { chat, with } => self.room(&chat)?.give(with)?,
            C::SetMode { chat, mode } => {
                let room = self.room(&chat)?;
                if matches!(room.chat().about().kind, Kind::Side | Kind::Agent) {
                    return Err("This chat can only look.".into());
                }
                let mode = show::from_wire(mode);
                self.note(&chat, Line::Mode { mode })?;
                room.set_mode(mode);
            }
            C::Remove { chat } => {
                if let Some(room) = self.known(&chat) {
                    self.quiet(&room)?;
                }
                // From here on nobody can work on it, neither here nor in another program.
                let _lock = self.store.must_lock(&chat)?;
                self.store.bin(&chat)?;
                evaluate::forget(self, &chat);
                self.behind.end_chat(&chat);
                hooks::forget(&self.home, &chat);
                self.servers.end_chat(&chat);
                self.rooms().remove(&chat);
                drafts::bin(&self.home, &chat);
                (self.tell)(Event::Chat(chat::Event::Removed { chat }));
            }
            C::Unremove { chat } => {
                self.store.unbin(&chat)?;
                drafts::unbin(&self.home, &chat);
                self.room(&chat)?.repeat_card();
            }
            C::Decide { ask, verdict, note } => {
                self.asked(&ask)?
                    .decide(&ask, false, verdict, note, Vec::new())?
            }
            C::ToolDone {
                ask,
                ok,
                text,
                pictures,
            } => {
                let verdict = if ok { Verdict::Once } else { Verdict::No };
                // The words count without them, too, and somebody waits for these.
                let pictures = pictures::find(&self.home, &pictures).unwrap_or_default();
                self.asked(&ask)?
                    .decide(&ask, true, verdict, text, pictures)?;
            }
        }
        Ok(Answer::Nothing)
    }

    fn asked(&self, ask: &str) -> Result<Arc<Room>, String> {
        let chat = ask.split_once('-').map_or("", |(chat, _)| chat);
        self.known(chat)
            .ok_or_else(|| "This question is no longer open.".into())
    }

    /// Tells of the chats that another program has started since the last time.
    fn tell_new(&self) {
        let new: Vec<String> = match &mut *locked(&self.listed) {
            Some(listed) => {
                let ids = self.store.ids().into_iter();
                ids.filter(|id| listed.insert(id.clone())).collect()
            }
            None => return,
        };
        for id in new {
            match self.room(&id) {
                Ok(room) => room.repeat_card(),
                // What cannot be read now may be read the next time.
                Err(_) => {
                    if let Some(listed) = &mut *locked(&self.listed) {
                        listed.remove(&id);
                    }
                }
            }
        }
    }

    fn list(&self) -> Vec<Card> {
        // Only the first time: what is new later is told to every window, and only one of them has asked for this list.
        locked(&self.listed).get_or_insert_with(|| self.store.ids().into_iter().collect());
        let rows = self.store.list();
        // Another program may be in the middle of it. Then it is opened, so that it can be followed. A thousand stopped chats
        // would take a second, so the old ones are left out.
        let since = clock::now().saturating_sub(DAY);
        let may_work = |row: &crate::store::Row| row.state == State::Stopped && row.changed > since;
        let open = |row: &crate::store::Row| match self.known(&row.id) {
            None if may_work(row) && self.store.is_held(&row.id) => self.room(&row.id).ok(),
            known => known,
        };
        let card = |row: crate::store::Row| match open(&row) {
            Some(room) => {
                let card = room.card();
                if row.changed > card.changed || card.state == State::Elsewhere {
                    // Another program went on with it. If it cannot be read now, the old card has to do.
                    let _ = room.look_again();
                }
                room.card()
            }
            None => Card {
                title: row.title,
                gone: show::is_gone(&row.about),
                folder: row.about.folder,
                copy_of: row.about.copy_of,
                kind: show::kind(row.about.kind),
                parent: row.about.parent.map(|p| p.chat),
                state: row.state,
                server: row.about.server,
                model: row.about.model,
                effort: row.about.effort.map(show::effort),
                with: row.about.with,
                guest: row.about.guest,
                chosen: row.about.chosen,
                changed: row.changed,
                id: row.id,
            },
        };
        rows.into_iter().map(card).collect()
    }

    fn start(self: &Arc<Self>, mut start: Start) -> Result<String, String> {
        let first =
            Instruction::new(std::mem::take(&mut start.text)).ok_or("The message is empty.")?;
        let pictures = pictures::find(&self.home, &start.pictures)?;
        let mut folder = Folder::open(start.folder.as_ref())?;
        let settings = Settings::load(&self.home, folder.root());
        let mut chosen = None;
        if start.guest.is_none()
            && start.server.is_none()
            && start.model.is_none()
            && let Some((pick, from)) = settings.role(folder.root(), "chat")
        {
            (start.server, start.model) = (Some(pick.server.clone()), Some(pick.model.clone()));
            chosen = Some(from.to_string());
        }
        if start.guest.is_none()
            && let Some(address) = &start.server
        {
            settings.server_of(address)?;
        }
        let server = match settings.server(start.server.as_deref()) {
            Some(server) if start.guest.is_none() => server,
            None if start.guest.is_none() => return Err("Connect a model first.".into()),
            _ => ServerSettings::default(),
        };
        let model = match start
            .model
            .or_else(|| server.model.clone())
            .filter(|m| !m.is_empty())
        {
            model if start.guest.is_some() => model.unwrap_or_default(),
            Some(model) => model,
            None => {
                let found = probe(&server.connect("", &self.home), &Stop::default())
                    .map_err(|e| e.to_string())?;
                found
                    .models
                    .first()
                    .cloned()
                    .ok_or("The server has no model.")?
            }
        };
        let id = clock::new_id();
        let mut copy_of = None;
        if start.worktree {
            copy_of = Some(folder.root().to_string_lossy().into());
            folder = Folder::open(&changes::new_worktree(self, folder.root(), &id)?)?;
        }
        let about = About {
            folder: folder.root().to_string_lossy().into(),
            copy_of,
            server: server.address,
            model,
            effort: start.effort.map(show::effort_from_wire),
            kind: Kind::Main,
            parent: None,
            with: start.with,
            guest: start.guest,
            chosen,
        };
        let mode = start.mode.map_or(settings.mode, show::from_wire);
        let skill = self.skill(&about, first.as_str());
        let chat = Chat::new(first, about).with_pictures(pictures);
        let room = self.create(id, chat, mode, Vec::new())?;
        self.go_on(&room, |_| Ok(skill.into_iter().collect()))?;
        Ok(room.id.clone())
    }

    /// Writes a new chat to disk and opens it. The screen hears of it when its state changes. `at` are the times of the
    /// lines that it has from another chat.
    pub fn create(
        &self,
        id: String,
        mut chat: Chat,
        mode: Mode,
        at: Vec<u64>,
    ) -> Result<Arc<Room>, String> {
        // In a copy this is the only line that says when it was made.
        let is_copy = chat.about().kind == Kind::Fork;
        let begins = match chat.about().kind {
            Kind::Fork | Kind::Side => Begins::Copy,
            _ => Begins::New,
        };
        if is_copy || chat.about().kind == Kind::Main && mode != self.usual_mode(&chat.about()) {
            chat.push(Line::Mode { mode })
                .map_err(|e| format!("Internal error: {e}."))?;
        }
        // Before its file is there, so that nobody takes it for a chat of another program.
        if let Some(listed) = &mut *locked(&self.listed) {
            listed.insert(id.clone());
        }
        let at = self.store.create(&id, &chat, at)?;
        let state = resting(chat.last());
        let saved = crate::store::Saved { chat, at };
        let room = Arc::new(Room::new(
            id.clone(),
            saved,
            mode,
            state,
            Arc::clone(&self.store),
            Arc::clone(&self.tell),
        ));
        room.set_begins(begins);
        self.rooms().insert(id, Arc::clone(&room));
        Ok(room)
    }

    /// A new chat that starts with a copy of this one. It works in the same folder, or in another one of the person.
    fn branch(
        &self,
        from: &str,
        line: Option<usize>,
        kind: Kind,
        folder: Option<String>,
    ) -> Result<Arc<Room>, String> {
        let source = self.fresh(from)?;
        let chat = source.chat();
        let whole = chat.lines().len();
        let old = source.about();
        let line = line.unwrap_or(whole - 1);
        let about = About {
            kind,
            parent: Some(Parent {
                chat: from.into(),
                line,
            }),
            copy_of: old.copy_of.filter(|_| folder.is_none()),
            folder: folder.unwrap_or(old.folder),
            ..old
        };
        let (mut copy, lines) = chat
            .copy(line, about)
            .map_err(|e| format!("Internal error: {e}."))?;
        if kind == Kind::Agent {
            copy = hooks::checked(&self.home, copy);
        }
        let mode = if matches!(kind, Kind::Side | Kind::Agent) {
            Mode::Look
        } else {
            source.mode()
        };
        let times = source.times();
        let at = lines.iter().map(|n| times[*n]).collect();
        let room = self.create(clock::new_id(), copy, mode, at)?;
        design::copy(&self.home, from, &room.id, times[line]);
        Ok(room)
    }

    fn resend(
        self: &Arc<Self>,
        id: &str,
        line: usize,
        text: String,
        pictures: Vec<Picture>,
        files: bool,
    ) -> Result<Answer, String> {
        let text = Instruction::new(text).ok_or("The message is empty.")?;
        let room = self.fresh(id)?;
        self.quiet(&room)?;
        let chat = room.chat();
        if files {
            changes::restore_before(self, id, line)?;
        }
        if line <= 1 {
            // The first message of a chat never changes, so another one means another chat.
            let mut lines = Vec::from_iter(self.skill(&chat.about(), text.as_str()));
            let mut first = text.clone();
            // A helper stays one.
            if chat.about().kind == Kind::Agent
                && let Some(whole) = tools::helper::with_task(chat.first().as_str(), text.as_str())
            {
                first = whole;
                // Earlier versions wrote "@" for "/".
                let role = |title: &str| {
                    let (role, _) = title.strip_prefix(['/', '@'])?.split_once(' ')?;
                    // Another name is one that the person gave it.
                    matches!(role, "explore" | "review").then(|| role.to_string())
                };
                lines.extend(chat.title().map(|old| match role(old) {
                    Some(role) => helper_title(&role, text.as_str()),
                    None => Line::Titled { title: old.into() },
                }));
            }
            let new = self.create(
                clock::new_id(),
                Chat::new(first, room.about()).with_pictures(pictures),
                room.mode(),
                Vec::new(),
            )?;
            self.go_on(&new, |_| Ok(lines))?;
            return Ok(Answer::Chat(chat::Answer::Started {
                chat: new.id.clone(),
            }));
        }
        self.go_on(&room, |chat| {
            let is_message = chat
                .live()
                .any(|(n, l)| n == line && matches!(l, Line::Said { .. }));
            let to = chat
                .live()
                .map(|(n, _)| n)
                .take_while(|n| *n < line)
                .last()
                .filter(|_| is_message)
                .ok_or("Only a message of yours can be sent again.")?;
            let mut lines = vec![
                Line::Rewound { to },
                Line::Said {
                    text: text.as_str().into(),
                    pictures,
                },
            ];
            lines.extend(self.skill(&chat.about(), text.as_str()));
            Ok(lines)
        })?;
        Ok(Answer::Nothing)
    }

    /// The line that follows a message which starts with the name of a skill.
    fn skill(&self, about: &About, text: &str) -> Option<Line> {
        let text = extend::chosen(self, about.folder.as_ref(), about.guest.as_deref(), text)?;
        Some(Line::Nudged {
            why: Nudge::Skill,
            text,
        })
    }

    /// Adds a line that does not start any work.
    pub fn note(&self, id: &str, line: Line) -> Result<(), String> {
        self.room(id)?.note(line)
    }

    /// Stops the work on a chat and waits for it.
    pub fn quiet(&self, room: &Room) -> Result<(), String> {
        room.stop();
        let since = Instant::now();
        while room.busy() {
            if since.elapsed() > Duration::from_secs(8) {
                return Err("The chat does not stop. Try again in a moment.".into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }

    /// Works on the chat in a thread of its own. `lines` returns what is added first. It gets the chat as it is by then,
    /// because another program may have gone on with it.
    fn go_on(
        self: &Arc<Self>,
        room: &Arc<Room>,
        lines: impl FnOnce(&Chat) -> Result<Vec<Line>, String>,
    ) -> Result<(), String> {
        let stop = Stop::default();
        self.begin(room, lines, &stop)?;
        let (desk, room) = (Arc::clone(self), Arc::clone(room));
        std::thread::spawn(move || desk.work(&room, stop));
        Ok(())
    }

    /// Lets a chat that rests answer what a hook has said. If it cannot begin, or somebody else has just done that, the
    /// words wait for the next request.
    pub fn wake(self: &Arc<Self>, room: &Arc<Room>) {
        let _ = self.go_on(room, |_| Ok(Vec::new()));
    }

    fn begin(
        &self,
        room: &Room,
        lines: impl FnOnce(&Chat) -> Result<Vec<Line>, String>,
        stop: &Stop,
    ) -> Result<(), String> {
        room.begin(stop.clone())?;
        // Whatever happens, the chat must not stay at work.
        let added = caught(|| {
            let chat = room.chat();
            self.has_server(&chat.about())?;
            let mut lines = lines(&chat)?.into_iter();
            lines.try_for_each(|line| room.add(line).map(drop))
        });
        if added.is_err() {
            room.leave();
            return added;
        }
        Ok(())
    }

    /// Works on a chat that was begun until it ends.
    fn work(self: &Arc<Self>, room: &Arc<Room>, stop: Stop) -> End {
        self.titles.make_way(&stop);
        let ending = stop.clone();
        let end = caught(|| self.prepare_and_drive(room, stop)).unwrap_or_else(|why| {
            let reason = why.clone();
            // The person reads it in the chat or, if it cannot be written there, next to it.
            if room.add(Line::Failed { reason }).is_err() {
                let name = show::name(&room.chat());
                let text = format!("The work on \"{name}\" has ended: {why}");
                (self.tell)(Event::Notice { text });
            } else {
                self.tell_hooks(room, &why, &ending);
            }
            End::Failed(why)
        });
        match &end {
            End::Done => self.think_ahead(room),
            End::Stopped => room.end(State::Stopped),
            End::Failed(_) => room.end(State::Failed),
        }
        end
    }

    /// Of a failure that came before the chat had its model, or that is a mistake of ours.
    fn tell_hooks(self: &Arc<Self>, room: &Arc<Room>, why: &str, stop: &Stop) {
        let about = room.about();
        if about.guest.is_none()
            && let Ok(folder) = Folder::open(about.folder.as_ref())
            && let Some(hooks) = Hooks::of(self, room, &folder)
        {
            hooks.failed("unknown", why, stop);
        }
    }

    fn prepare_and_drive(self: &Arc<Self>, room: &Arc<Room>, stop: Stop) -> Result<End, String> {
        let chat = room.chat();
        let about = room.about();
        let folder = Folder::open(about.folder.as_ref())?.keep_off(&self.home);
        let told = std::cell::Cell::new(false);
        let before_change = |line: usize, files: &[String]| {
            if let Err(why) = changes::point(self, &room.id, line, files)
                // Every change would fail the same way. Once is enough.
                && !told.replace(true)
            {
                (self.tell)(Event::Notice {
                    text: format!("No checkpoint was made: {why}"),
                });
            }
        };
        let after_change = |by| {
            // Without a checkpoint there is nothing to compare with, and the person knows already.
            let _ = changes::settle(self, &room.id, &by);
        };
        if about.guest.is_some() {
            // It may change files without telling us first.
            let mut message = chat
                .live()
                .filter(|(_, l)| matches!(l, Line::Said { .. } | Line::Opened { .. }));
            before_change(message.next_back().map_or(1, |(n, _)| n), &[]);
            let mut writes = Writes::default();
            let end = guest::work(self, room, &stop, &mut writes);
            after_change(changes::By::Command(writes));
            return end;
        }
        let settings = Settings::load(&self.home, folder.root());
        let (server, limits) = self.connect(&about, &stop)?;
        room.set_trust(settings.trust);
        let tools = self.ready(room, &about, &folder, &limits)?;
        let with = std::cell::RefCell::new(about.with.clone());
        let more = || {
            let about = room.about();
            (with.replace(about.with.clone()) != about.with)
                .then(|| self.ready(room, &about, &folder, &limits))
                .transpose()
        };
        let using =
            std::cell::RefCell::new((about.server.clone(), about.model.clone(), about.effort));
        let moved = || {
            let about = room.about();
            let now = (about.server.clone(), about.model.clone(), about.effort);
            (using.replace(now.clone()) != now).then(|| self.connect(&about, &stop))
        };
        let skill = |text: &str| self.skill(&about, text);
        let hand_over = |role: &str, task: &str| self.hand_over(room, role, task, &stop);
        let work = Work {
            room,
            folder: folder.clone(),
            shell: self.shell.clone(),
            tools,
            server,
            limits,
            stop: stop.clone(),
            moved: &moved,
            more: &more,
            before_change: &before_change,
            after_change: &after_change,
            skill: &skill,
            hand_over: &hand_over,
            hooks: Hooks::of(self, room, &folder),
        };
        work.drive()
    }

    /// The tools of a chat. If the start of its requests does not fit them, it gets a new one, so that the model knows them.
    fn ready(
        &self,
        room: &Room,
        about: &About,
        folder: &Folder,
        limits: &Limits,
    ) -> Result<Vec<Box<dyn Does>>, String> {
        let tools = self.tools(about, folder);
        let looks = room.mode() == Mode::Look;
        let usable = |name: &str| !looks || !tools::ACT.contains(&name);
        let chat = room.chat();
        let head = chat.head();
        let has = |name: &str| head.is_some_and(|(_, known)| known.iter().any(|t| t.name == name));
        // A chat that could only look at first gets the other tools as soon as it may do more.
        let basic = has(if looks { "read" } else { "write" });
        let groups = tools.iter().map(|t| t.tool().name).all(|name| {
            has(&name) || !usable(&name) || !GROUPS.iter().any(|(_, tool)| *tool == name)
        });
        // One that goes on in another folder has to know it.
        let here = head.is_some_and(|(system, _)| opening::is_for(system, folder));
        if !(here && basic && groups) {
            let notes = if Settings::load(&self.home, folder.root()).memory {
                memory::for_model(&self.home, folder.root())
            } else {
                String::new()
            };
            let known = tools.iter().map(|t| t.tool());
            let known = known.filter(|t| usable(&t.name)).collect();
            room.add(opening::head(folder, &self.shell, known, &notes, limits))?;
            extend::tell_changed(self, folder.root());
            if about.kind != Kind::Agent {
                extend::tell_waiting(self);
            }
        }
        Ok(tools)
    }

    /// Whether the person still has the server of this chat.
    pub fn has_server(&self, about: &About) -> Result<(), String> {
        if about.guest.is_some() {
            return Ok(());
        }
        let settings = Settings::of_person(&self.home);
        settings.server_of(&about.server).map(drop)
    }

    /// The model of a chat, and how much it can take in.
    fn connect(&self, about: &About, stop: &Stop) -> Result<(Server, Limits), String> {
        let settings = Settings::load(&self.home, about.folder.as_ref());
        let settings = settings.server_of(&about.server)?;
        let mut server = settings.connect(&about.model, &self.home);
        server.effort = about.effort;
        let limits = settings.limits(self.window(&settings, &mut server, stop));
        Ok((server, limits))
    }

    fn tools(&self, about: &About, folder: &Folder) -> Vec<Box<dyn Does>> {
        let mut tools = tools::basic();
        for name in &about.with {
            tools.extend(match name.as_str() {
                "helper" if about.kind != Kind::Agent => tools::helper::tools(),
                "browser" => tools::browser::tools(),
                "panes" if about.kind != Kind::Agent => tools::panes::tools(),
                "canvas" => tools::canvas::tools(),
                "design" if about.kind != Kind::Agent => design::tools(&self.home),
                _ => Vec::new(),
            });
        }
        if about.kind != Kind::Agent && Settings::load(&self.home, folder.root()).memory {
            tools.push(memory::tool(&self.home));
        }
        tools.extend(extend::tools(self, about, folder));
        tools
    }

    /// The window to use with this model. Notes in `server` whether the model sees pictures. Asks the server now and then,
    /// because it may have been started anew.
    pub fn window(&self, settings: &ServerSettings, server: &mut Server, stop: &Stop) -> u32 {
        let key = (server.address.clone(), server.model.clone());
        let known = locked(&self.windows).get(&key).copied();
        let (window, pictures) = match known {
            Some((at, window, pictures, _)) if at.elapsed() < FRESH => (window, pictures),
            _ => {
                let found = probe(server, stop).unwrap_or_default();
                if found.window.is_some() {
                    self.learn(server, &found);
                }
                // Ollama tells only while the model is loaded. What it said before is better than a guess.
                let (window, pictures) = known.map_or((None, None), |(_, w, p, _)| (w, p));
                (found.window.or(window), found.pictures.or(pictures))
            }
        };
        server.sees = pictures;
        settings.window(window)
    }

    pub fn learn(&self, server: &Server, found: &Probe) {
        let key = (server.address.clone(), server.model.clone());
        let known = (Instant::now(), found.window, found.pictures, found.kind);
        locked(&self.windows).insert(key, known);
    }

    /// Whether the server still knows what it has read of a chat after a request was stopped. Seen with vLLM. llama.cpp
    /// goes on in another slot and reads the chat again. The others were not tried.
    pub fn remembers(&self, server: &Server) -> bool {
        let key = (server.address.clone(), server.model.clone());
        let known = locked(&self.windows).get(&key).copied();
        known.is_some_and(|(.., kind)| kind == ServerKind::Vllm)
    }

    /// A chat with an empty memory that does a piece of work for another chat. It can look but not change anything.
    /// Its model is the one picked for it, else the one from the settings, else the one of the chat.
    fn helper(
        &self,
        from: &Room,
        role: &str,
        task: &str,
        pictures: Vec<Picture>,
        pick: Option<Pick>,
        stop: &Stop,
    ) -> Result<Arc<Room>, String> {
        let chat = hooks::checked(&self.home, from.chat());
        let mut task = tools::helper::instruction(role, task, &context::asked(&chat))?;
        let own = chat.about();
        let settings = Settings::load(&self.home, own.folder.as_ref());
        let by_hand = pick.is_some();
        let pick = pick.map(|pick| (pick, "hand")).or_else(|| {
            let (pick, from) = settings.role(own.folder.as_ref(), role)?;
            Some((pick.clone(), from))
        });
        let (mut server, mut model, mut chosen) = (own.server.clone(), own.model.clone(), None);
        let (mut guest, mut effort) = (own.guest.clone(), own.effort);
        if let Some((pick, from)) = pick {
            let other = settings.server_of(&pick.server)?;
            let there = probe(&other.connect(&pick.model, &self.home), stop)
                .is_ok_and(|p| p.models.is_empty() || p.models.contains(&pick.model));
            if there {
                (server, model, chosen) = (other.address, pick.model, Some(from.to_string()));
                // That was chosen for another model.
                effort = None;
                // A model of ours means that our own engine does the work.
                guest = None;
            } else if by_hand {
                return Err(format!(
                    "{} does not have the model {} now.",
                    other.address, pick.model
                ));
            } else {
                chosen = Some("missing".into());
            }
        }
        if guest.is_none() {
            settings.server_of(&server)?;
        }
        let about = About {
            server,
            model,
            effort,
            chosen,
            guest,
            kind: Kind::Agent,
            parent: Some(Parent {
                chat: from.id.clone(),
                line: from.chat().lines().len() - 1,
            }),
            ..own
        };
        if role == "review" {
            let changes = self.changes_of(&from.id, &about, stop);
            task = Instruction::new(format!("{}{changes}", task.as_str())).unwrap_or(task);
        }
        self.create(
            clock::new_id(),
            Chat::new(task, about).with_pictures(pictures),
            Mode::Look,
            Vec::new(),
        )
    }

    /// What goes to a reviewer besides the task. `about` names its model, which needs room for the work itself.
    fn changes_of(&self, chat: &str, about: &About, stop: &Stop) -> String {
        let limits = match about.guest {
            // The model of another program is not known here.
            Some(_) => None,
            None => self.connect(about, stop).ok(),
        };
        let most = limits.map_or(8000, |(_, limits)| limits.usable() / 4);
        let changes = changes::for_review(self, chat, most.min(30_000));
        format!("\n\n{changes}")
    }

    /// Waits for a helper. Only its last reply comes back.
    fn hand_over(self: &Arc<Self>, from: &Room, role: &str, task: &str, stop: &Stop) -> Outcome {
        let room = self.helper(from, role, task, Vec::new(), None, stop)?;
        // The person can stop the helper alone. Then the chat goes on without it.
        let stop = stop.part();
        self.begin(&room, |_| Ok(vec![helper_title(role, task)]), &stop)?;
        let end = self.work(&room, stop);
        let chat = room.chat();
        let wrote = chat.live().rev().find_map(|(_, l)| match l {
            Line::Replied { text, .. } | Line::Cut { text, .. } if !text.trim().is_empty() => {
                Some(text.clone())
            }
            _ => None,
        });
        match (end, wrote) {
            (End::Done, Some(report)) => Ok(report),
            (End::Failed(why), None) => Err(format!("The helper could not finish: {why}")),
            (End::Failed(why), Some(last)) => Err(format!(
                "The helper could not finish: {why}\nThe last thing it wrote:\n{last}"
            )),
            _ => Err("The helper was stopped.".into()),
        }
    }
}

/// What tells the model to go on after it was interrupted.
fn continued(chat: &Chat) -> Vec<Line> {
    let ended = matches!(chat.last(), Line::Cut { .. } | Line::Failed { .. });
    Vec::from_iter(ended.then_some(Line::Continued))
}

fn helper_title(role: &str, task: &str) -> Line {
    Line::Titled {
        title: format!("/{role} {}", show::short(task)),
    }
}

mod orders;
#[cfg(test)]
pub(crate) mod tests;
