//! Chats on disk: one file for each, one JSON line for each step, only ever added to.

use crate::desk::version;
use crate::files::replace;
use crate::{clock, show};
use novifex_rules::record::{About, Chat, Line};
use novifex_wire::chat::{Queued, State};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{BufRead, BufReader, ErrorKind, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Stamped {
    at: u64,
    line: Line,
}

pub struct Store {
    dir: PathBuf,
}

/// A chat and when each of its lines was written.
#[derive(Clone, Debug)]
pub struct Saved {
    pub chat: Chat,
    pub at: Vec<u64>,
}

/// What the list of chats needs to know about one.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    pub id: String,
    pub about: About,
    pub title: String,
    pub changed: u64,
    pub state: State,
    /// How many bytes of the file are known. It only grows, so the rest is all that has to be read the next time.
    read: u64,
}

/// How a chat stands while nobody works on it.
pub fn resting(last: &Line) -> State {
    match last {
        Line::Replied { text, calls, .. } if calls.is_empty() && !text.trim().is_empty() => {
            State::Idle
        }
        Line::Failed { .. } => State::Failed,
        // Everything else was going to be followed by something.
        _ => State::Stopped,
    }
}

/// How a whole chat stands while nobody works on it.
pub fn at_rest(chat: &Chat) -> State {
    resting(chat.last())
}

/// Held while a chat works. Another program that wants the same chat can only read it.
pub struct Lock(File);

impl Drop for Lock {
    fn drop(&mut self) {
        // Closing the file is not enough. A program that starts at this moment can still have a copy of it.
        let _ = self.0.unlock();
    }
}

impl Store {
    pub fn new(home: &Path) -> Self {
        Self {
            dir: home.join("chats"),
        }
    }

    fn path(&self, id: &str) -> Result<PathBuf, String> {
        // The id comes from outside. It must not name another folder.
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err("There is no such chat.".into());
        }
        Ok(self.dir.join(format!("{id}.jsonl")))
    }

    /// Writes a chat that so far lives only in memory. `at` are the times of its first lines, if they are old.
    pub fn create(&self, id: &str, chat: &Chat, mut at: Vec<u64>) -> Result<Vec<u64>, String> {
        at.resize(chat.lines().len(), clock::now());
        let lines = at.iter().zip(chat.lines());
        let text: String = lines.map(|(at, line)| print(*at, line)).collect();
        std::fs::create_dir_all(&self.dir)
            .and_then(|()| replace(&self.path(id).unwrap_or_default(), text.as_bytes()))
            .map_err(cannot)?;
        Ok(at)
    }

    pub fn append(&self, id: &str, line: &Line) -> Result<u64, String> {
        let at = clock::now();
        self.append_at(at, id, line)?;
        Ok(at)
    }

    /// Afterwards either the whole line is in the file or nothing of it.
    fn append_at(&self, at: u64, id: &str, line: &Line) -> Result<(), String> {
        let mut file = OpenOptions::new()
            .write(true)
            .open(self.path(id)?)
            .map_err(cannot)?;
        let end = file.seek(SeekFrom::End(0)).map_err(cannot)?;
        file.write_all(print(at, line).as_bytes()).map_err(|e| {
            // The disk may be full. The next line must not stick to half of this one.
            let _ = file.set_len(end);
            cannot(e)
        })
    }

    /// The messages that wait in this chat.
    pub fn queue(&self, id: &str) -> Vec<Queued> {
        let path = self.path(id).map(|p| p.with_extension("queue"));
        let text = path.ok().and_then(|path| std::fs::read(path).ok());
        text.and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default()
    }

    /// Keeps them next to the chat, so that they are still there after a crash. Only for whoever holds the lock.
    pub fn keep_queue(&self, id: &str, queue: &[Queued]) -> Result<(), String> {
        let path = self.path(id)?.with_extension("queue");
        let kept = if queue.is_empty() {
            std::fs::remove_file(path)
        } else {
            replace(&path, json!(queue).to_string().as_bytes())
        };
        match kept {
            Err(e) if e.kind() != ErrorKind::NotFound || !queue.is_empty() => Err(cannot(e)),
            _ => Ok(()),
        }
    }

    /// Keeps the line for a reply that is still being written next to the chat, which has `lines` lines now. Only for
    /// whoever holds the lock.
    pub fn keep_half(&self, id: &str, lines: usize, line: Line) -> Result<(), String> {
        let path = self.path(id)?.with_extension("half");
        let at = clock::now();
        let half = json!((lines, Stamped { at, line }));
        replace(&path, half.to_string().as_bytes()).map_err(cannot)
    }

    pub fn drop_half(&self, id: &str) {
        if let Ok(path) = self.path(id) {
            let _ = std::fs::remove_file(path.with_extension("half"));
        }
    }

    /// If the last program died while the model wrote, what had arrived by then is a line of the chat from now on.
    fn take_half(&self, id: &str, saved: &mut Saved) {
        let path = self.path(id).map(|p| p.with_extension("half"));
        let Some(text) = path.ok().and_then(|path| std::fs::read(path).ok()) else {
            return;
        };
        if let Ok((lines, Stamped { at, line })) = serde_json::from_slice::<(usize, Stamped)>(&text)
            // Otherwise the chat has gone on after it.
            && lines == saved.chat.lines().len()
            && saved.chat.check(&line).is_ok()
        {
            if self.append_at(at, id, &line).is_err() {
                return;
            }
            let _ = saved.chat.push(line);
            saved.at.push(at);
        }
        self.drop_half(id);
    }

    /// Reads a chat to show it.
    pub fn look(&self, id: &str) -> Result<Saved, String> {
        let has_half = self.path(id)?.with_extension("half").exists();
        // Whoever still writes that reply holds the lock.
        let lock = has_half.then(|| self.lock(id).ok().flatten()).flatten();
        self.load(id, lock.is_some())
    }

    /// Reads a chat. `mine` means that the caller holds the lock and may clean up after a program that died: remove a
    /// half-written last line, and add a half-written reply.
    pub fn load(&self, id: &str, mine: bool) -> Result<Saved, String> {
        let path = self.path(id)?;
        let bytes = std::fs::read(&path).map_err(|_| "There is no such chat.")?;
        let whole = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |n| n + 1);
        if mine && whole < bytes.len() {
            OpenOptions::new()
                .write(true)
                .open(&path)
                .and_then(|f| f.set_len(whole as u64))
                .map_err(cannot)?;
        }
        let mut lines = Vec::new();
        let mut at = Vec::new();
        for (n, text) in bytes[..whole]
            .split(|b| *b == b'\n')
            .filter(|l| !l.is_empty())
            .enumerate()
        {
            let stamped: Stamped = serde_json::from_slice(text).map_err(|_| {
                format!(
                    "Line {} of this chat was written by a newer version or is damaged.",
                    n + 1
                )
            })?;
            lines.push(stamped.line);
            at.push(stamped.at);
        }
        let chat = Chat::read(lines).map_err(|e| format!("This chat cannot be opened: {e}."))?;
        let mut saved = Saved { chat, at };
        if mine {
            self.take_half(id, &mut saved);
        }
        Ok(saved)
    }

    /// How large the file of a chat is, to see whether somebody has written to it.
    pub fn size(&self, id: &str) -> u64 {
        let path = self.path(id).ok();
        path.and_then(|path| path.metadata().ok())
            .map_or(0, |about| about.len())
    }

    /// How a chat stands that nobody works on in this program.
    pub fn state(&self, id: &str, chat: &Chat) -> State {
        if self.is_held(id) {
            State::Elsewhere
        } else {
            at_rest(chat)
        }
    }

    /// Whether another program is working on the chat.
    pub fn is_held(&self, id: &str) -> bool {
        // Many may look at the same time.
        matches!(self.hold(id, File::try_lock_shared), Ok(None))
    }

    /// Keeps other programs away, or says that one is working on the chat.
    pub fn must_lock(&self, id: &str) -> Result<Lock, String> {
        if !self.exists(id) {
            return Err("There is no such chat.".into());
        }
        for _ in 0..10 {
            if let Some(lock) = self.lock(id)? {
                return Ok(lock);
            }
            // Whoever only looks or writes one line lets go at once.
            std::thread::sleep(Duration::from_millis(10));
        }
        Err("Another program is working on this chat.".into())
    }

    /// `None` if another program is working on the chat.
    pub fn lock(&self, id: &str) -> Result<Option<Lock>, String> {
        self.hold(id, File::try_lock)
    }

    fn hold(
        &self,
        id: &str,
        by: fn(&File) -> Result<(), TryLockError>,
    ) -> Result<Option<Lock>, String> {
        // A file of its own: on Windows a locked file cannot even be read by others.
        let path = self.path(id)?.with_extension("lock");
        std::fs::create_dir_all(&self.dir).map_err(cannot)?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
            .map_err(cannot)?;
        match by(&file) {
            Ok(()) => Ok(Some(Lock(file))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(cannot(e)),
        }
    }

    /// Newest first. Files that cannot be read are left out. What was read is kept next to the chats for the next time.
    pub fn list(&self) -> Vec<Row> {
        let index = self.dir.join("index.json");
        let known = std::fs::read(&index)
            .ok()
            .and_then(|text| serde_json::from_slice::<(String, Vec<Row>)>(&text).ok())
            // Another version may know other kinds of lines.
            .filter(|(by, _)| by == version())
            .map_or_else(Vec::new, |(_, rows)| rows);
        let mut known: HashMap<String, Row> =
            known.into_iter().map(|r| (r.id.clone(), r)).collect();
        let mut news = false;
        let mut rows = Vec::new();
        for (id, size) in self.sizes() {
            let old = known.remove(&id).filter(|row| row.read <= size);
            let read = old.as_ref().map_or(0, |row| row.read);
            let row = if old.is_some() && read == size {
                old
            } else {
                // A virus scanner may hold the file for a moment.
                let path = self.dir.join(format!("{id}.jsonl"));
                read_on(&path, &id, old.clone()).or(old)
            };
            news |= row.as_ref().is_some_and(|row| row.read != read);
            rows.extend(row);
        }
        rows.sort_by(|a, b| b.changed.cmp(&a.changed).then_with(|| b.id.cmp(&a.id)));
        if news || !known.is_empty() {
            let text =
                serde_json::to_vec(&(version(), &rows)).expect("a list is always valid JSON");
            // Without it, the next list only takes longer.
            let _ = replace(&index, &text);
        }
        rows
    }

    /// Every chat. No file is touched, so this can be asked often.
    pub fn ids(&self) -> Vec<String> {
        let files = std::fs::read_dir(&self.dir).into_iter().flatten().flatten();
        let id = |file: std::fs::DirEntry| {
            Some(file.file_name().to_str()?.strip_suffix(".jsonl")?.into())
        };
        files.filter_map(id).collect()
    }

    /// Every chat and the size of its file.
    pub fn sizes(&self) -> Vec<(String, u64)> {
        let size = |id: &str| {
            std::fs::metadata(self.dir.join(format!("{id}.jsonl"))).map_or(0, |m| m.len())
        };
        self.ids()
            .into_iter()
            .map(|id| {
                let size = size(&id);
                (id, size)
            })
            .collect()
    }

    pub fn exists(&self, id: &str) -> bool {
        self.path(id).is_ok_and(|p| p.is_file())
    }

    /// Moves the chat to a bin folder, from where the person can bring it back.
    pub fn bin(&self, id: &str) -> Result<(), String> {
        let (from, bin) = (self.path(id)?, self.dir.join("bin"));
        std::fs::create_dir_all(&bin)
            .and_then(|()| std::fs::rename(&from, bin.join(format!("{id}.jsonl"))))
            .map_err(cannot)?;
        for kind in ["queue", "half"] {
            let _ = std::fs::rename(from.with_extension(kind), bin.join(format!("{id}.{kind}")));
        }
        let _ = std::fs::remove_file(from.with_extension("lock"));
        Ok(())
    }

    pub fn unbin(&self, id: &str) -> Result<(), String> {
        let (to, bin) = (self.path(id)?, self.dir.join("bin"));
        let from = bin.join(format!("{id}.jsonl"));
        if to.exists() || !from.is_file() {
            return Err("This chat is not in the bin.".into());
        }
        std::fs::rename(from, &to).map_err(cannot)?;
        for kind in ["queue", "half"] {
            let _ = std::fs::rename(bin.join(format!("{id}.{kind}")), to.with_extension(kind));
        }
        Ok(())
    }
}

fn cannot(e: impl std::fmt::Display) -> String {
    format!("The chat could not be saved: {e}")
}

fn print(at: u64, line: &Line) -> String {
    serde_json::to_string(&Stamped {
        at,
        line: line.clone(),
    })
    .expect("a line is always valid JSON")
        + "\n"
}

/// Reads what the file has beyond what `row` knows, or all of it.
fn read_on(path: &Path, id: &str, mut row: Option<Row>) -> Option<Row> {
    let mut file = BufReader::new(File::open(path).ok()?);
    let mut read = row.as_ref().map_or(0, |row| row.read);
    file.seek(SeekFrom::Start(read)).ok()?;
    let mut text = Vec::new();
    // A last line without its end is still being written, or never will be.
    while file.read_until(b'\n', &mut text).ok()? > 0 && text.ends_with(b"\n") {
        read += text.len() as u64;
        let stamped = serde_json::from_slice::<Stamped>(&text).map(|s| (s.at, s.line));
        text.clear();
        match (&mut row, stamped) {
            (None, Ok((_, Line::Format { .. }))) => {}
            (None, Ok((at, Line::Opened { first, about, .. }))) => {
                row = Some(Row {
                    id: id.into(),
                    about,
                    title: show::short_words(first.as_str()),
                    changed: at,
                    state: State::Stopped,
                    read,
                });
            }
            (None, _) => return None,
            (Some(row), Ok((at, line))) => {
                row.changed = at;
                match line {
                    Line::Titled { title } => row.title = title,
                    Line::Moved {
                        server,
                        model,
                        effort,
                    } => {
                        (row.about.server, row.about.model) = (server, model);
                        row.about.effort = effort;
                    }
                    Line::Head { tools, .. } => row.about.add_groups(&tools),
                    line if line.is_aside() => {}
                    line => row.state = resting(&line),
                }
            }
            // From a newer version.
            (Some(_), Err(_)) => {}
        }
    }
    row.map(|row| Row { read, ..row })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Temp;
    use novifex_rules::record::{Instruction, Why};

    fn chat() -> Chat {
        Chat::new(
            Instruction::new("Fix\nit").unwrap(),
            About {
                folder: "/w".into(),
                ..About::default()
            },
        )
    }

    #[test]
    fn a_chat_survives_a_crash_in_the_middle_of_a_line() {
        let temp = Temp::new();
        let store = Store::new(temp.path());
        store.create("a1", &chat(), Vec::new()).unwrap();
        store.append("a1", &Line::said("안녕")).unwrap();
        let path = temp.path().join("chats/a1.jsonl");
        let mut whole = std::fs::read(&path).unwrap();
        whole.extend(b"{\"at\":1,\"line\":{\"ty");
        std::fs::write(&path, &whole).unwrap();
        assert_eq!(store.load("a1", false).unwrap().chat.lines().len(), 3);
        assert_eq!(
            std::fs::read(&path).unwrap(),
            whole,
            "a reader must not change the file"
        );
        assert_eq!(store.load("a1", true).unwrap().chat.lines().len(), 3);
        store.append("a1", &Line::Continued).unwrap();
        assert_eq!(store.load("a1", true).unwrap().chat.lines().len(), 4);
    }

    #[test]
    fn only_one_program_works_on_a_chat() {
        let temp = Temp::new();
        let store = Store::new(temp.path());
        store.create("a1", &chat(), Vec::new()).unwrap();
        let lock = store.lock("a1").unwrap();
        assert!(lock.is_some());
        assert!(store.lock("a1").unwrap().is_none());
        assert!(store.load("a1", false).is_ok());
        drop(lock);
        assert!(store.lock("a1").unwrap().is_some());
    }

    #[test]
    fn the_list_reads_only_what_is_new() {
        let temp = Temp::new();
        let store = Store::new(temp.path());
        store.create("a1", &chat(), Vec::new()).unwrap();
        let title = |title: &str| {
            let title = title.into();
            store.append("a1", &Line::Titled { title }).unwrap()
        };
        let look = |store: &Store| {
            let rows = store.list().into_iter();
            rows.map(|r| (r.title, r.changed)).collect::<Vec<_>>()
        };
        let at = title("One");
        assert_eq!(look(&store), [("One".into(), at)]);
        // What was read before is not looked at again, whatever stands there now.
        let path = temp.path().join("chats/a1.jsonl");
        let whole = std::fs::read(&path).unwrap();
        std::fs::write(&path, vec![b'x'; whole.len()]).unwrap();
        let at = title("Two");
        assert_eq!(look(&Store::new(temp.path())), [("Two".into(), at)]);
        // Without the index, or with a damaged one, everything is read again.
        let index = temp.path().join("chats/index.json");
        std::fs::remove_file(&index).unwrap();
        assert_eq!(look(&store), []);
        std::fs::write(&path, &whole).unwrap();
        let at = title("Three");
        look(&store);
        let good = std::fs::read_to_string(&index).unwrap();
        let other = good.replace(version(), "another version");
        assert_ne!(other, good);
        let other = other.replace("Three", "Wrong");
        let part = format!(r#"["{}", [{{"id": "a1"}}]]"#, version());
        for damage in ["", "[1, [{", &part, &other] {
            std::fs::write(&index, damage).unwrap();
            assert_eq!(look(&store), [("Three".into(), at)], "{damage}");
        }
        // A file that got shorter is another file.
        std::fs::write(&path, &whole).unwrap();
        assert_eq!(look(&store)[0].0, "One");
        store.bin("a1").unwrap();
        assert_eq!(look(&store), []);
        assert!(!std::fs::read_to_string(&index).unwrap().contains("a1"));
    }

    /// While a program starts, it can hold a copy of everything that is open here.
    #[test]
    fn a_lock_is_free_again_at_once() {
        let temp = Temp::new();
        let store = Store::new(temp.path());
        let git = || std::process::Command::new("git").arg("--version").output();
        std::thread::scope(|threads| {
            let others: Vec<_> = (0..4)
                .map(|_| threads.spawn(|| (0..40).for_each(|_| drop(git().unwrap()))))
                .collect();
            let mut held = 0;
            while others.iter().any(|t| !t.is_finished()) {
                held += u32::from(store.lock("a1").unwrap().is_none());
            }
            assert_eq!(held, 0, "times that it was not free");
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_file_that_cannot_be_read_now_stays_in_the_list() {
        use std::os::windows::fs::OpenOptionsExt;
        let temp = Temp::new();
        let store = Store::new(temp.path());
        store.create("a1", &chat(), Vec::new()).unwrap();
        assert_eq!(store.list().len(), 1);
        let title = "New".into();
        store.append("a1", &Line::Titled { title }).unwrap();
        let path = temp.path().join("chats/a1.jsonl");
        let held = OpenOptions::new().read(true).share_mode(0).open(path);
        assert_eq!(store.list().len(), 1);
        drop(held);
        assert_eq!(store.list()[0].title, "New");
    }

    #[test]
    fn lists_titles_and_bins() {
        let temp = Temp::new();
        let store = Store::new(temp.path());
        store.create("a1", &chat(), Vec::new()).unwrap();
        store.create("a2", &chat(), Vec::new()).unwrap();
        for n in 0..400 {
            store
                .append("a1", &Line::said(format!("{n} {}", "x".repeat(300))))
                .unwrap();
        }
        store
            .append(
                "a1",
                &Line::Titled {
                    title: "New".into(),
                },
            )
            .unwrap();
        let titles: Vec<_> = store.list().into_iter().map(|r| (r.id, r.title)).collect();
        assert!(
            titles.contains(&("a1".into(), "New".into()))
                && titles.contains(&("a2".into(), "Fix".into()))
        );
        let lines = store.load("a1", true).unwrap().chat.lines().len();
        let (text, why) = ("Half a".to_string(), Why::Server);
        let half = Line::Cut { text, why };
        store.keep_half("a1", lines, half.clone()).unwrap();
        store.bin("a1").unwrap();
        assert_eq!(store.list().len(), 1);
        assert!(store.load("../a2", false).is_err() && store.load("a1", false).is_err());
        assert!(temp.path().join("chats/bin/a1.jsonl").is_file());
        store.unbin("a1").unwrap();
        assert_eq!(store.list().len(), 2);
        assert!(store.unbin("a1").is_err() && store.unbin("../a2").is_err());
        // A reply that was being written when the app died comes back with its chat.
        assert_eq!(store.look("a1").unwrap().chat.last(), &half);
    }
}
