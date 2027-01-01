//! Tries models on small real tasks: one at a time, in the background, with the same engine that works on chats.
//! Every result is added to a file and stays there.

mod tasks;
mod used;

use crate::clock;
use crate::desk::{Inner, version};
use crate::drive::{End, Work};
use crate::exec::{Folder, Text, with_slashes};
use crate::locked;
use crate::opening;
use crate::room::{Room, Tell};
use crate::settings::{ServerSettings, Settings};
use crate::store::{Saved, Store};
use crate::tools::{self, At, Does, Outcome};
use novifex_model::{Server, Stop, probe};
use novifex_rules::policy::{self, Mode, Touch, Trust, Verdict};
use novifex_rules::record::{About, Chat, Instruction, Kind, Line, Tool, Usage};
use novifex_wire::chat::{self, State, What};
use novifex_wire::evaluate::{self, Asked, Command, Now, Record, ServerFacts};
use novifex_wire::{Answer, Event};
use serde_json::Value;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tasks::{Case, Files, Task};
use used::Times;
pub use used::forget;

/// Where a task ends at the latest, so that a model that gets lost does not hold up the others.
#[derive(Clone, Copy)]
struct Most {
    time: Duration,
    requests: u32,
}

const MOST: Most = Most {
    time: Duration::from_secs(15 * 60),
    requests: 60,
};

/// More than this would take a whole night with most models.
const TIMES: u32 = 20;

/// What a desk keeps for the tests: `tests` in the home folder holds the results, the chats and the folders they work in.
pub struct Tests {
    dir: PathBuf,
    pub store: Arc<Store>,
    running: Mutex<Option<Running>>,
    /// Held while the numbers of real work are read and written.
    used: Mutex<()>,
}

struct Running {
    now: Now,
    stop: Stop,
}

impl Tests {
    pub fn new(home: &Path) -> Self {
        let dir = home.join("tests");
        Self {
            store: Arc::new(Store::new(&dir)),
            dir,
            running: Mutex::default(),
            used: Mutex::default(),
        }
    }

    fn running(&self) -> MutexGuard<'_, Option<Running>> {
        locked(&self.running)
    }

    fn records(&self) -> PathBuf {
        self.dir.join("records.jsonl")
    }
}

pub fn order(desk: &Arc<Inner>, command: Command) -> Result<Answer, String> {
    let answer = match command {
        Command::Tasks => evaluate::Answer::Tasks(
            tasks::TASKS
                .iter()
                .map(|t| evaluate::Task {
                    id: t.id.into(),
                    title: t.title.into(),
                    about: t.about.into(),
                    minutes: t.minutes,
                })
                .collect(),
        ),
        Command::Records => evaluate::Answer::Records(read(&desk.tests.records())),
        Command::Used { days } => evaluate::Answer::Used(used::used(desk, days)),
        Command::Now => evaluate::Answer::Now(desk.tests.running().as_ref().map(|r| r.now.clone())),
        Command::Stop => {
            let chat = desk.tests.running().as_ref().map(|r| {
                r.stop.press();
                r.now.chat.clone()
            });
            // Between two tasks there is no chat to stop.
            if let Some(room) = chat.and_then(|chat| desk.room(&chat).ok()) {
                room.stop();
            }
            return Ok(Answer::Nothing);
        }
        Command::Run {
            server,
            model,
            tasks,
            times,
        } => {
            start(desk, &server, model, &tasks, times)?;
            return Ok(Answer::Nothing);
        }
    };
    Ok(Answer::Evaluate(answer))
}

/// Everything that stays the same from the first task to the last.
struct Plan {
    settings: ServerSettings,
    tasks: Vec<&'static Task>,
    times: u32,
    stop: Stop,
    most: Most,
}

fn start(
    desk: &Arc<Inner>,
    server: &str,
    model: String,
    tasks: &[String],
    times: u32,
) -> Result<(), String> {
    let tasks: Vec<_> = tasks.iter().filter_map(|id| Task::find(id)).collect();
    if tasks.is_empty() {
        return Err("Choose at least one task.".into());
    }
    if !(1..=TIMES).contains(&times) {
        return Err(format!("A task can run 1 to {TIMES} times."));
    }
    let settings = Settings::load(&desk.home, &desk.tests.dir)
        .server(Some(server))
        .ok_or("Connect a model first.")?;
    let found = probe(&settings.connect(&model, &desk.home), &Stop::default())
        .map_err(|e| e.to_string())?;
    if model.is_empty() || !(found.models.is_empty() || found.models.contains(&model)) {
        return Err(format!(
            "{} does not have the model \"{model}\" now.",
            settings.address
        ));
    }
    let plan = Plan {
        times,
        stop: Stop::default(),
        most: MOST,
        tasks,
        settings,
    };
    let now = plan.first(model);
    {
        let mut running = desk.tests.running();
        if running.is_some() {
            return Err("Other model tests are still running.".into());
        }
        *running = Some(Running {
            now: now.clone(),
            stop: plan.stop.clone(),
        });
    }
    let desk = Arc::clone(desk);
    std::thread::spawn(move || {
        let problem = plan.run(&desk, now).err();
        *desk.tests.running() = None;
        (desk.tell)(Event::Evaluate(evaluate::Event::Finished { problem }));
    });
    Ok(())
}

impl Plan {
    fn first(&self, model: String) -> Now {
        Now {
            server: self.settings.address.clone(),
            model,
            tasks: self.tasks.iter().map(|t| t.id.into()).collect(),
            since: clock::now(),
            task: self.tasks[0].id.into(),
            chat: clock::new_id(),
            turn: 1,
            of: self.tasks.len() as u32 * self.times,
            at: clock::now(),
        }
    }

    /// Goes through all tasks and then starts again, so that a run that is stopped early has tried every task about as often.
    fn run(&self, desk: &Arc<Inner>, mut now: Now) -> Result<(), String> {
        loop {
            if let Some(running) = desk.tests.running().as_mut() {
                running.now = now.clone();
            }
            (desk.tell)(Event::Evaluate(evaluate::Event::Started(now.clone())));
            let Some(record) = self.one(desk, &now)? else {
                return Ok(());
            };
            append(&desk.tests.records(), &record)?;
            (desk.tell)(Event::Evaluate(evaluate::Event::Record(Box::new(record))));
            if now.turn == now.of {
                return Ok(());
            }
            let next = now.turn as usize % self.tasks.len();
            now = Now {
                task: self.tasks[next].id.into(),
                chat: clock::new_id(),
                turn: now.turn + 1,
                at: clock::now(),
                ..now
            };
        }
    }

    /// Runs one task. `None` if the person stopped it, an error if nothing could be measured.
    fn one(&self, desk: &Arc<Inner>, now: &Now) -> Result<Option<Record>, String> {
        let place = now.turn as usize - 1;
        // The first run of every model gets variant 1, and so on.
        let case = self.tasks[place % self.tasks.len()].case((place / self.tasks.len()) as u64 + 1);
        let folder = lay_out(&desk.tests.dir.join("work").join(&now.chat), &case.files)?;
        let mut server = self.settings.connect(&now.model, &desk.home);
        let stop = Stop::default();
        let window = desk.window(&self.settings, &mut server, &self.stop);

        let watch = Arc::new(Mutex::new(Watch::new(stop.clone(), self.most)));
        let room = self.open(desk, now, &case, &folder, &watch)?;
        room.begin(stop.clone())?;
        // The person may have pressed stop before there was anything to stop.
        if self.stop.pressed() {
            stop.press();
        }
        let tools: Vec<Box<dyn Does>> = tools::basic()
            .into_iter()
            .filter(|t| t.tool().name != "run")
            .map(|t| Box::new(Fenced(t)) as _)
            .collect();
        room.add(opening::head(
            &folder,
            &desk.shell,
            tools.iter().map(|t| t.tool()).collect(),
            "",
            &self.settings.limits(window),
        ))?;

        let (over, wait) = channel::<()>();
        let late = Arc::clone(&watch);
        let time = self.most.time;
        std::thread::spawn(move || {
            if wait.recv_timeout(time) == Err(RecvTimeoutError::Timeout) {
                let minutes = time.as_secs() / 60;
                look(&late).end(format!("Stopped after {minutes} minutes."));
            }
        });
        let since = Instant::now();
        let end = Work {
            room: &room,
            folder: folder.clone(),
            shell: desk.shell.clone(),
            tools,
            server: server.clone(),
            limits: self.settings.limits(window),
            stop,
            moved: &|| None,
            more: &|| Ok(None),
            before_change: &|_, _| {},
            after_change: &|_| {},
            skill: &|_| None,
            hand_over: &|_, _| Err("Nobody else is here.".into()),
            // They would make the model look better or worse than it is.
            hooks: None,
        }
        .drive()
        .unwrap_or_else(End::Failed);
        let seconds = since.elapsed().as_secs_f64();
        drop(over);
        match &end {
            End::Done => {}
            End::Stopped => room.end(State::Stopped),
            End::Failed(_) => room.end(State::Failed),
        }
        desk.dismiss(&room);

        // Not while the watch is held: whoever tells something of this chat holds the chat and wants the watch.
        let chat = room.chat();
        let watch = look(&watch);
        let problem = match end {
            End::Done => None,
            End::Stopped if watch.ended.is_none() => return Ok(None),
            End::Stopped => watch.ended.clone(),
            // A server that is gone, or that refuses everything, says nothing about the model.
            End::Failed(why) if watch.requests == 0 || probe(&server, &self.stop).is_err() => {
                return if self.stop.pressed() {
                    Ok(None)
                } else {
                    Err(why)
                };
            }
            End::Failed(why) => Some(why),
        };
        let score = case.score(&left(&folder, &case.files), last_reply(&chat));
        let mut record = Record {
            at: clock::now(),
            engine: version().into(),
            server: now.server.clone(),
            model: now.model.clone(),
            window,
            about: self.facts(&server, window),
            asked: Asked {
                temperature: self.settings.temperature,
                send_thinking: self.settings.send_thinking.unwrap_or_default(),
                extra: self.settings.extra.clone(),
            },
            task: now.task.clone(),
            passed: score.passed(),
            checks: score.checks,
            finished: problem.is_none(),
            seconds,
            requests: watch.requests,
            prompt: 0,
            cached: 0,
            written: 0,
            calls: 0,
            failed_calls: 0,
            first_word: None,
            speed: None,
            problem,
            missed: score.missed,
            chat: now.chat.clone(),
        };
        count(&chat, &mut record);
        Ok(Some(record))
    }

    /// What the server tells after a task, also if the person pressed stop by then. Before it, some have not loaded the
    /// model yet.
    fn facts(&self, server: &Server, window: u32) -> ServerFacts {
        let Ok(found) = probe(server, &Stop::default()) else {
            return ServerFacts::default();
        };
        let from = if found.window == Some(window) {
            "server"
        } else if self.settings.window == Some(window) {
            "settings"
        } else {
            "app"
        };
        let kind = Some(found.kind).filter(|kind| *kind != novifex_model::Kind::Unknown);
        ServerFacts {
            kind: kind.map_or("", |kind| kind.name()).into(),
            version: found.version.unwrap_or_default(),
            quant: found.quant.unwrap_or_default(),
            window_from: from.into(),
        }
    }

    /// The chat of this run. It lives next to the results and is not in the list of chats.
    fn open(
        &self,
        desk: &Inner,
        now: &Now,
        case: &Case,
        folder: &Folder,
        watch: &Arc<Mutex<Watch>>,
    ) -> Result<Arc<Room>, String> {
        let about = About {
            folder: folder.root().to_string_lossy().into(),
            server: now.server.clone(),
            model: now.model.clone(),
            kind: Kind::Test,
            ..About::default()
        };
        let first = Instruction::new(case.prompt.clone()).ok_or("The task is empty.")?;
        let chat = Chat::new(first, about);
        let store = &desk.tests.store;
        let at = store.create(&now.chat, &chat, Vec::new())?;
        let (watch, on) = (Arc::clone(watch), Arc::clone(&desk.tell));
        let tell: Tell = Arc::new(move |event| {
            look(&watch).see(&event);
            on(event);
        });
        let room = Arc::new(Room::new(
            now.chat.clone(),
            Saved { chat, at },
            Mode::Ask,
            State::Idle,
            Arc::clone(store),
            tell,
        ));
        desk.admit(&room);
        Ok(room)
    }
}

/// Nobody is there to answer questions, so what would need one is refused. No task needs it.
struct Fenced(Box<dyn Does>);

impl Does for Fenced {
    fn tool(&self) -> Tool {
        self.0.tool()
    }

    fn title(&self, arguments: &Value) -> String {
        self.0.title(arguments)
    }

    fn touches(&self, arguments: &Value, folder: &Folder) -> Result<Vec<Touch>, String> {
        let touches = self.0.touches(arguments, folder)?;
        let free = |t| policy::judge(Mode::Ask, Trust::default(), t) == Verdict::Allow;
        if touches.iter().all(free) {
            Ok(touches)
        } else {
            Err("[Not allowed: this task needs only the files in its folder.]".into())
        }
    }

    fn run(&self, arguments: &Value, at: &mut At) -> Outcome {
        self.0.run(arguments, at)
    }
}

/// Follows the events of one run and ends it when it takes too much.
struct Watch {
    stop: Stop,
    most: Most,
    /// Why it was ended before the model was finished.
    ended: Option<String>,
    requests: u32,
}

fn look(watch: &Mutex<Watch>) -> MutexGuard<'_, Watch> {
    locked(watch)
}

impl Watch {
    fn new(stop: Stop, most: Most) -> Self {
        Self {
            stop,
            most,
            ended: None,
            requests: 0,
        }
    }

    fn end(&mut self, why: String) {
        self.ended.get_or_insert(why);
        self.stop.press();
    }

    fn see(&mut self, event: &Event) {
        let Event::Chat(chat::Event::Item { item, .. }) = event else {
            return;
        };
        let is_last = match &item.what {
            What::Replied { calls, .. } => calls.is_empty(),
            What::Cut { .. } | What::Summed { .. } => false,
            _ => return,
        };
        self.requests += 1;
        self.check(is_last);
    }

    fn check(&mut self, last: bool) {
        if !last && self.requests >= self.most.requests {
            self.end(format!("Stopped after {} requests.", self.requests));
        }
    }
}

/// Puts the files of a task into a new folder.
fn lay_out(dir: &Path, files: &Files) -> Result<Folder, String> {
    let cannot = |e| format!("The files for the test could not be written: {e}");
    std::fs::create_dir_all(dir).map_err(cannot)?;
    for (path, text) in files {
        let path = dir.join(path);
        path.parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, text))
            .map_err(cannot)?;
    }
    Folder::open(dir)
}

/// The files of the task as they are now, and the new ones next to them. Files that are not text are left out.
fn left(folder: &Folder, before: &Files) -> Files {
    let mut found = Files::new();
    let mut folders = vec![folder.root().to_path_buf()];
    // A model that went wild must not keep the checks busy.
    while let Some(dir) = folders.pop().filter(|_| found.len() < before.len() + 200) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if let (Ok(name), Ok(file)) =
                (path.strip_prefix(folder.root()), Text::read(&path))
            {
                found.insert(with_slashes(name), file.text);
            }
        }
    }
    found
}

/// The model's final answer: the last thing it said without asking for a tool.
fn last_reply(chat: &Chat) -> &str {
    let said = chat.lines().iter().rev().find_map(|line| match line {
        Line::Replied { text, calls, .. } if calls.is_empty() && !text.trim().is_empty() => {
            Some(text.as_str())
        }
        _ => None,
    });
    said.unwrap_or("")
}

fn count(chat: &Chat, record: &mut Record) {
    let mut times = Times::default();
    let mut spend = |usage: &Usage| {
        times.add(usage);
        record.prompt += u64::from(usage.prompt);
        record.cached += u64::from(usage.cached);
        record.written += u64::from(usage.reply);
    };
    for line in chat.lines() {
        match line {
            Line::Replied { calls, usage, .. } => {
                record.calls += calls.len() as u32;
                usage.iter().for_each(&mut spend);
            }
            Line::Spent { usage } => spend(usage),
            // What the engine held back is not the model's mistake.
            Line::Answered {
                ok: false, text, ..
            } if !text.starts_with("[Not run:") => record.failed_calls += 1,
            _ => {}
        }
    }
    (record.first_word, record.speed) = (times.first_word(), times.writes());
}

/// Adds one line. If the last one was only half written, it stays behind on its own.
fn append(path: &Path, record: &Record) -> Result<(), String> {
    let mut text = serde_json::to_string(record).expect("a record is always valid JSON") + "\n";
    let mut add = || {
        std::fs::create_dir_all(path.parent().unwrap_or(path))?;
        if ends_open(path) {
            text.insert(0, '\n');
        }
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        file.write_all(text.as_bytes())
    };
    add().map_err(|e: std::io::Error| format!("The result could not be saved: {e}"))
}

fn ends_open(path: &Path) -> bool {
    let last = || -> std::io::Result<u8> {
        let mut file = File::open(path)?;
        file.seek(SeekFrom::End(-1))?;
        let mut last = [0];
        file.read_exact(&mut last)?;
        Ok(last[0])
    };
    last().is_ok_and(|last| last != b'\n')
}

/// Every record that can be read, the oldest first.
fn read(path: &Path) -> Vec<Record> {
    let bytes = std::fs::read(path).unwrap_or_default();
    bytes
        .split(|b| *b == b'\n')
        .filter_map(|line| serde_json::from_slice(line).ok())
        .collect()
}

#[cfg(test)]
mod tests;
