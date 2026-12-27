//! What real work says about the models: every job in the chats, how it ended, how the tools went and how fast it was.
//! The chats are the only source, so old ones count too. A file next to the results of the tests keeps what was read.

use crate::desk::{Inner, version};
use crate::files::replace;
use crate::settings::Settings;
use crate::store::{Saved, resting};
use crate::{clock, guest, locked};
use novifex_rules::guard;
use novifex_rules::record::{Call, Kind, Line, Nudge, Usage, Why};
use novifex_wire::chat::State;
use novifex_wire::evaluate::{Guest, Trouble, Used, Worked};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

const DAY: u64 = 86_400_000;
/// With fewer new tokens, the time to the first word says more about the way to the server than about how fast it reads.
const WORTH_TIMING: u32 = 500;
/// How many messages of one tool are shown.
const MESSAGES: usize = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum End {
    #[default]
    Open,
    Finished,
    Stopped,
    Failed,
}

/// A message and the work until the model was finished, somebody stopped it or it broke off.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Job {
    server: String,
    model: String,
    /// When it last went on.
    at: u64,
    end: End,
    /// Its last command, if it changed nothing afterwards, and whether it went well. It may be the check of the project.
    ran: Option<(String, bool)>,
    /// How the check ended that the person ran afterwards.
    checked: Option<bool>,
    calls: u32,
    failed_calls: u32,
    /// Commands that ended with an error.
    commands: u32,
    edits: u32,
    misfits: u32,
    /// Tool, message and how often.
    troubles: Vec<(String, String, u32)>,
    times: Times,
    prompt: u64,
    cached: u64,
    written: u64,
    space: u32,
}

/// How fast the requests were that can be timed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Times {
    /// Milliseconds to the first word, for each request.
    waits: Vec<u32>,
    /// Tokens and milliseconds.
    reading: (u64, u64),
    writing: (u64, u64),
}

impl Times {
    pub fn add(&mut self, usage: &Usage) {
        let Some((wait, writing)) = usage.timed() else {
            return;
        };
        self.waits.push(wait);
        self.writing.0 += u64::from(usage.reply);
        self.writing.1 += u64::from(writing);
        let new = usage.prompt.saturating_sub(usage.cached);
        if new >= WORTH_TIMING {
            self.reading.0 += u64::from(new);
            self.reading.1 += u64::from(wait);
        }
    }

    fn join(&mut self, other: &Self) {
        self.waits.extend(&other.waits);
        self.reading.0 += other.reading.0;
        self.reading.1 += other.reading.1;
        self.writing.0 += other.writing.0;
        self.writing.1 += other.writing.1;
    }

    /// The median, in seconds.
    pub fn first_word(&self) -> Option<f64> {
        let mut waits = self.waits.clone();
        waits.sort_unstable();
        let middle = waits.get(waits.len() / 2);
        middle.map(|wait| f64::from(*wait) / 1000.0)
    }

    fn reads(&self) -> Option<f64> {
        speed(self.reading)
    }

    pub fn writes(&self) -> Option<f64> {
        speed(self.writing)
    }
}

/// Tokens in a second.
fn speed((tokens, millis): (u64, u64)) -> Option<f64> {
    (tokens > 0 && millis > 0).then(|| tokens as f64 * 1000.0 / millis as f64)
}

/// What is known of one chat.
#[derive(Serialize, Deserialize)]
struct Known {
    id: String,
    /// The size of its file when it was read.
    size: u64,
    folder: String,
    guest: Option<String>,
    jobs: Vec<Job>,
}

fn file(desk: &Inner) -> PathBuf {
    desk.tests.dir.join("used.json")
}

fn known(desk: &Inner) -> Vec<Known> {
    std::fs::read(file(desk))
        .ok()
        .and_then(|text| serde_json::from_slice::<(String, Vec<Known>)>(&text).ok())
        // Another version may count in another way.
        .filter(|(by, _)| by == version())
        .map_or_else(Vec::new, |(_, chats)| chats)
}

fn keep(desk: &Inner, chats: &[Known]) {
    let text = serde_json::to_vec(&(version(), chats)).expect("numbers are always valid JSON");
    // Without it, everything is only read once more.
    let _ = std::fs::create_dir_all(&desk.tests.dir).and_then(|()| replace(&file(desk), &text));
}

/// The numbers go with the chat, also if nobody ever looks at them again.
pub fn forget(desk: &Inner, chat: &str) {
    let _alone = locked(&desk.tests.used);
    if file(desk).exists() {
        let mut chats = known(desk);
        chats.retain(|known| known.id != chat);
        // What another version kept goes as a whole.
        keep(desk, &chats);
    }
}

/// Every chat that is there. Only the files that have grown are read.
fn chats(desk: &Inner) -> Vec<Known> {
    let _alone = locked(&desk.tests.used);
    let mut old: HashMap<String, Known> =
        known(desk).into_iter().map(|k| (k.id.clone(), k)).collect();
    let mut news = false;
    let mut chats = Vec::new();
    for (id, size) in desk.store.sizes() {
        let old = old.remove(&id);
        if old.as_ref().is_some_and(|known| known.size == size) {
            chats.extend(old);
            continue;
        }
        let Ok(saved) = desk.store.load(&id, false) else {
            // A virus scanner may hold the file for a moment.
            chats.extend(old);
            continue;
        };
        news = true;
        let about = saved.chat.about();
        chats.push(Known {
            id,
            size,
            folder: about.folder,
            guest: about.guest,
            jobs: jobs(&saved),
        });
    }
    if news || !old.is_empty() {
        keep(desk, &chats);
    }
    chats
}

/// The jobs of a chat, the oldest first.
fn jobs(saved: &Saved) -> Vec<Job> {
    let lines = saved.chat.lines();
    let Some(Line::Opened { about, .. }) = lines.get(1) else {
        return Vec::new();
    };
    let is_child = about.parent.is_some();
    let mut now = (about.server.clone(), about.model.clone());
    let mut calls: HashMap<u32, &Call> = HashMap::new();
    let mut jobs: Vec<Job> = Vec::new();
    let mut went_back = false;
    // When the person chose another model that was not asked for anything yet.
    let mut switched: Option<u64> = None;
    for (line, &at) in lines.iter().zip(&saved.at) {
        // A copy is written in one go. What it brings along was counted in the chat it comes from.
        if is_child && at == saved.at[0] && !matches!(line, Line::Opened { .. }) {
            continue;
        }
        match line {
            Line::Moved { server, model, .. } if (server, model) != (&now.0, &now.1) => {
                now = (server.clone(), model.clone());
                switched.get_or_insert(at);
            }
            Line::Rewound { .. } => went_back = true,
            // A helper that starts with a copy. Its first message is not the one of that chat.
            Line::Nudged {
                why: Nudge::Handed, ..
            } => jobs.clear(),
            _ => {}
        }
        let is_work =
            !line.is_aside() && !matches!(line, Line::Format { .. } | Line::Rewound { .. });
        let is_other = |job: &Job| job.server != now.0 || job.model != now.1;
        // The former model was still at it.
        let is_late = switched.is_some_and(|then| match line {
            Line::Replied {
                usage: Some(usage), ..
            }
            | Line::Spent { usage } => usage
                .took
                .is_some_and(|(wait, writing)| at < then + u64::from(wait) + u64::from(writing)),
            Line::Cut { .. } | Line::Failed { .. } => true,
            _ => false,
        });
        // The reason follows a reply that the server broke off. Without one, the app was gone in the middle of it.
        let is_broken = matches!(
            line,
            Line::Cut {
                why: Why::Server,
                ..
            }
        );
        if is_work && !is_broken {
            switched = None;
        }
        let begins = match line {
            Line::Opened { .. } => !is_child || about.kind == Kind::Agent,
            Line::Said { .. } => {
                went_back
                    || jobs
                        .last()
                        .is_none_or(|job| job.end != End::Open || is_other(job))
            }
            // The tools belong to whoever called them.
            Line::Started { .. } | Line::Answered { .. } => false,
            Line::Spent { .. } => {
                let last = jobs.last();
                !is_late && last.is_some_and(|job| job.end == End::Open && is_other(job))
            }
            _ => is_work && !is_late && jobs.last().is_none_or(is_other),
        };
        if begins {
            // The person gave the work to another model in the middle of it.
            if let Some(job) = jobs
                .last_mut()
                .filter(|job| job.end == End::Open && is_other(job))
            {
                job.end = End::Stopped;
            }
            went_back = false;
            jobs.push(Job {
                server: now.0.clone(),
                model: now.1.clone(),
                at,
                ..Job::default()
            });
        }
        let Some(job) = jobs.last_mut() else { continue };
        if is_work {
            job.at = at;
            job.end = match line {
                Line::Cut {
                    why: Why::Person, ..
                } => End::Stopped,
                Line::Failed { .. } => End::Failed,
                line if resting(line) == State::Idle => End::Finished,
                _ => End::Open,
            };
        }
        match line {
            Line::Replied {
                calls: new, usage, ..
            } => {
                job.calls += new.len() as u32;
                job.edits += new.iter().filter(|c| c.tool == "edit").count() as u32;
                calls.extend(new.iter().map(|call| (call.id, call)));
                usage.iter().for_each(|usage| job.spend(usage));
            }
            Line::Spent { usage } => job.spend(usage),
            Line::Answered { call, ok, text, .. } => {
                if let Some(call) = calls.get(call) {
                    job.answer(call, *ok, text);
                }
            }
            Line::Cleared { .. } | Line::Summed { .. } => job.space += 1,
            Line::Checked { ok, .. } => job.checked = Some(*ok),
            _ => {}
        }
    }
    jobs
}

/// Calls that did not run, because the person or the rules did not want it or because the work ended.
const HELD_BACK: [&str; 3] = ["[Not run:", "[Not allowed", "[The user did not allow"];
/// Calls that ended before they were done.
const BROKEN_OFF: [&str; 2] = ["[The app closed", "[stopped]"];

impl Job {
    fn spend(&mut self, usage: &Usage) {
        self.prompt += u64::from(usage.prompt);
        self.cached += u64::from(usage.cached);
        self.written += u64::from(usage.reply);
        self.times.add(usage);
    }

    fn answer(&mut self, call: &Call, ok: bool, text: &str) {
        let starts = |with: &[&str]| !ok && with.iter().any(|start| text.starts_with(start));
        if starts(&HELD_BACK) {
            return;
        }
        let command = (call.tool == "run").then(|| {
            let arguments: Value = serde_json::from_str(&call.arguments).unwrap_or_default();
            let command = arguments["command"].as_str().unwrap_or_default();
            command.trim().to_string()
        });
        // What the command printed can look the same, but it stands before.
        let mut lines = text.lines().rev().filter(|_| command.is_some() && !ok);
        let end =
            lines.find(|line| line.starts_with("[exit code ") || line.starts_with("[stopped"));
        let broke_off = starts(&BROKEN_OFF) || end == Some("[stopped]");
        let writes =
            ["write", "edit", "canvas_open", "canvas_change"].contains(&call.tool.as_str());
        // Nobody knows what a command or an MCP server changes. What was checked before says nothing any more.
        if matches!(call.tool.as_str(), "run" | "mcp_call") || (writes && (ok || broke_off)) {
            (self.ran, self.checked) = (None, None);
        }
        if broke_off {
            return;
        }
        // The command that checks a project is short.
        if let Some(command) = command.as_ref().filter(|command| command.len() < 200) {
            self.ran = Some((command.clone(), ok));
        }
        if ok {
            return;
        }
        if end.is_some_and(|end| end.starts_with("[exit code ")) {
            self.commands += 1;
        } else {
            self.failed_calls += 1;
        }
        let fits = !(text.starts_with("old is not in") || text.starts_with("old appears"));
        self.misfits += u32::from(call.tool == "edit" && !fits);
        let message = match command {
            // An output says little without the command.
            Some(command) => format!("{}: {}", start_of(&command), start_of(end.unwrap_or(text))),
            None => start_of(text),
        };
        self.trouble(&call.tool, message);
    }

    fn trouble(&mut self, tool: &str, message: String) {
        let same = |(t, m, _): &&mut (String, String, u32)| t == tool && *m == message;
        match self.troubles.iter_mut().find(same) {
            Some((.., times)) => *times += 1,
            None => self.troubles.push((tool.into(), message, 1)),
        }
    }
}

/// The first sentence, so that the same mistake in two files is one message.
fn start_of(text: &str) -> String {
    // What stands in front of a text from outside is ours.
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let line = lines.clone().find(|line| !line.starts_with('['));
    let line = line.or_else(|| lines.next()).unwrap_or_default();
    let line = line.split_once(". ").map_or(line, |(first, _)| first);
    // The rest of a key that was cut would not be known as one.
    let line = guard::mask(line).0;
    let short = &line[..line.floor_char_boundary(160)];
    short.trim_end_matches('.').into()
}

/// What the jobs of the last `days` say, or all of them.
pub fn used(desk: &Inner, days: Option<u32>) -> Used {
    let since = days.map_or(0, |days| clock::now().saturating_sub(u64::from(days) * DAY));
    let mut checks: HashMap<String, Option<String>> = HashMap::new();
    let mut models: BTreeMap<(String, String), Sum> = BTreeMap::new();
    let mut guests: BTreeMap<(String, String), Guest> = BTreeMap::new();
    for chat in chats(desk) {
        let mut seen = HashSet::new();
        for job in chat.jobs.iter().filter(|job| job.at >= since) {
            let key = (job.server.clone(), job.model.clone());
            let is_new = u32::from(seen.insert(key.clone()));
            if let Some(program) = &chat.guest {
                let guest = guests.entry((program.clone(), job.model.clone()));
                let guest = guest.or_insert_with(|| Guest {
                    program: guest::title_of(program).into(),
                    model: job.model.clone(),
                    ..Guest::default()
                });
                guest.chats += is_new;
                guest.jobs += 1;
                continue;
            }
            let check = checks.entry(chat.folder.clone()).or_insert_with(|| {
                let check = Settings::load(&desk.home, chat.folder.as_ref()).check;
                let check = check.map(|check| check.trim().to_string());
                check.filter(|check| !check.is_empty())
            });
            let sum = models.entry(key).or_default();
            sum.told.chats += is_new;
            sum.add(job, check.as_deref());
        }
    }
    let mut models: Vec<Worked> = models
        .into_iter()
        .map(|((server, model), sum)| sum.tell(server, model))
        .collect();
    models.sort_by_key(|m| std::cmp::Reverse(m.finished + m.stopped + m.failed + m.open));
    Used {
        models,
        guests: guests.into_values().collect(),
    }
}

#[derive(Default)]
struct Sum {
    told: Worked,
    times: Times,
    troubles: HashMap<String, HashMap<String, u32>>,
}

impl Sum {
    /// `check` is the command that shows whether the project still works.
    fn add(&mut self, job: &Job, check: Option<&str>) {
        let to = &mut self.told;
        match job.end {
            End::Open => to.open += 1,
            End::Stopped => to.stopped += 1,
            End::Failed => to.failed += 1,
            End::Finished => {
                to.finished += 1;
                let ran = job.ran.as_ref();
                let by_model = ran.filter(|(ran, _)| Some(ran.as_str()) == check);
                match job.checked.or(by_model.map(|(_, ok)| *ok)) {
                    Some(true) => to.passed += 1,
                    Some(false) => to.refuted += 1,
                    None => {}
                }
            }
        }
        to.calls += job.calls;
        to.failed_calls += job.failed_calls;
        to.commands += job.commands;
        to.edits += job.edits;
        to.misfits += job.misfits;
        to.prompt += job.prompt;
        to.cached += job.cached;
        to.written += job.written;
        to.space += job.space;
        self.times.join(&job.times);
        for (tool, message, times) in &job.troubles {
            let tool = self.troubles.entry(tool.clone()).or_default();
            *tool.entry(message.clone()).or_default() += times;
        }
    }

    fn tell(self, server: String, model: String) -> Worked {
        let troubles = self.troubles.into_iter().map(|(tool, messages)| {
            let mut messages: Vec<(String, u32)> = messages.into_iter().collect();
            messages.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let times = messages.iter().map(|(_, times)| times).sum();
            messages.truncate(MESSAGES);
            Trouble {
                tool,
                times,
                messages,
            }
        });
        let mut troubles: Vec<Trouble> = troubles.collect();
        troubles.sort_by(|a, b| b.times.cmp(&a.times).then_with(|| a.tool.cmp(&b.tool)));
        Worked {
            server,
            model,
            first_word: self.times.first_word(),
            // If the server never says how much it still knew, nobody can tell how much it read.
            reads: self.times.reads().filter(|_| self.told.cached > 0),
            writes: self.times.writes(),
            troubles,
            ..self.told
        }
    }
}

#[cfg(test)]
#[path = "used_tests.rs"]
mod tests;
