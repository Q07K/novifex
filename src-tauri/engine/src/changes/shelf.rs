//! Where checkpoints are kept: the folder `points` in the home folder, never the person's own repository.
//!
//! `files` has the content of text files, named by what is in them, so the same content is kept once. `data` has that of
//! all other files, and only as much as there is room for. Each chat has a folder with its book and one list of files for
//! every point.

use super::hash;
use crate::clock;
use crate::exec::{Folder, one_name, with_slashes};
use ignore::{DirEntry, WalkState};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{File, Metadata};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The name of the list of the files before a tool that has not ended yet.
pub const OPEN: &str = "open";
/// Follows the time in the first line of a list that is only a part.
const PART: &str = " part";
/// Follows it in one that also has files that git ignores.
const ALL: &str = " all";
/// Larger files are not kept.
pub const LARGEST: u64 = 32 << 20;
/// Larger files are data, whatever is in them. Nobody reads them line by line.
pub const LONGEST: u64 = 8 << 20;
/// How much room all data may take. Above it, the oldest copies go. One look at a folder takes a quarter at most, or a
/// folder full of films would be copied before the first command.
const MOST_DATA: u64 = 2 << 30;
const TEXTS: &str = "files";
const DATA: &str = "data";
/// In a folder with more files, only those are looked at that a tool names. It is hardly a project, and looking through it
/// would take too long.
pub const MOST: usize = if cfg!(test) { 400 } else { 50_000 };
/// Folders that programs fill and can fill again.
const SKIPPED: [&str; 9] = [
    // The first ones hold versions, which are not files of the person.
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "target",
    "__pycache__",
    ".venv",
    "venv",
    ".gradle",
];
/// Files that git ignores, such as `.env`, are often settings that nobody has a second copy of. But logs and databases are
/// ignored as well. So only small ones are kept, and this much of all of them together.
const SMALL: u64 = 1 << 20;
const MOST_IGNORED: u64 = 64 << 20;
/// A chat that changes nothing for this long loses its checkpoints, or they would fill the disk over the years.
const KEPT: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// A file that was just written can change again without a new time, so its time says nothing yet.
const SETTLED: u64 = 2_000_000_000;

/// One file at one moment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Entry {
    /// The name of its content. `None` if the content is not kept, because it or all of them together are too large.
    pub hash: Option<u128>,
    pub size: u64,
    /// When it was changed, in nanoseconds since 1970.
    pub time: u64,
    pub mode: u32,
}

/// Whether nothing has changed from one moment to the other. `None` means that there is no such file.
pub fn same(a: Option<&Entry>, b: Option<&Entry>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => {
            a.mode == b.mode
                && match (a.hash, b.hash) {
                    (Some(a), Some(b)) => a == b,
                    _ => (a.size, a.time) == (b.size, b.time),
                }
        }
        (a, b) => a.is_none() && b.is_none(),
    }
}

impl From<Entry> for String {
    fn from(e: Entry) -> Self {
        let hash = e.hash.map_or("-".into(), |h| format!("{h:032x}"));
        format!("{hash} {} {} {:o}", e.size, e.time, e.mode)
    }
}

impl TryFrom<String> for Entry {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::read(&text).ok_or("not a file of a checkpoint")
    }
}

impl Entry {
    /// Without its content.
    fn of(about: &Metadata) -> Self {
        Self {
            hash: None,
            size: about.len(),
            time: about.modified().map_or(0, nanos),
            mode: mode(about),
        }
    }

    fn read(text: &str) -> Option<Self> {
        let mut parts = text.split(' ');
        let hash = match parts.next()? {
            "-" => None,
            hash => Some(u128::from_str_radix(hash, 16).ok()?),
        };
        Some(Self {
            hash,
            size: parts.next()?.parse().ok()?,
            time: parts.next()?.parse().ok()?,
            mode: u32::from_str_radix(parts.next()?, 8).ok()?,
        })
    }
}

/// All files of a folder at one moment, by their path with `/`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    /// When looking at the folder began, in nanoseconds since 1970.
    pub at: u64,
    /// There are too many files, so these are only the ones that a tool named or the chat had changed.
    pub part: bool,
    /// Files that git ignores are in it, too, unless a whole folder of them is ignored.
    pub all: bool,
    /// The folders that nobody looked into. They are not written down.
    pub aside: Vec<String>,
    pub files: BTreeMap<String, Entry>,
}

impl List {
    fn print(&self) -> String {
        let more = match (self.part, self.all) {
            (true, _) => PART,
            (_, true) => ALL,
            _ => "",
        };
        let mut text = format!("{}{more}\n", self.at);
        for (path, entry) in &self.files {
            text.push_str(&String::from(entry.clone()));
            text.push(' ');
            text.push_str(path);
            text.push('\n');
        }
        text
    }

    fn read(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let first = lines.next()?;
        let part = first.strip_suffix(PART);
        let all = first.strip_suffix(ALL);
        let files = lines.map(|line| {
            let (path_at, _) = line.match_indices(' ').nth(3)?;
            Some((line[path_at + 1..].to_string(), Entry::read(line)?))
        });
        Some(Self {
            at: part.or(all).unwrap_or(first).parse().ok()?,
            part: part.is_some(),
            all: all.is_some(),
            aside: Vec::new(),
            files: files.collect::<Option<_>>()?,
        })
    }
}

/// What is remembered about one chat.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Book {
    /// The folder that all paths are in.
    #[serde(default)]
    pub folder: PathBuf,
    pub points: Vec<novifex_wire::work::Point>,
    /// Every file that the chat has changed.
    pub files: BTreeMap<String, Track>,
    /// `was` and `command` of the files that the person kept last, so that this can be taken back.
    #[serde(default)]
    pub kept: BTreeMap<String, (Option<Entry>, bool)>,
    /// Files that are not back yet. It is written down before the first one is put back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<Rest>,
    /// The folders that nobody looked into when a command of this chat last ran.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aside: Vec<String>,
}

/// A path, how the file should be, and when it was like that.
pub type Back = Vec<(String, Option<Entry>, u64)>;

#[derive(Debug, Serialize, Deserialize)]
pub struct Rest {
    /// The number of the program that puts them back. 0 as soon as another one has seen that it did not come to its end.
    pub by: u32,
    pub files: Back,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Track {
    /// How it was right before the chat changed it for the first time, or when the person kept it.
    pub was: Option<Entry>,
    /// How the chat left it.
    pub left: Option<Entry>,
    /// Commands had a part in it, so nobody can be sure who wrote what.
    #[serde(default)]
    pub command: bool,
    /// How it was right before the chat changed it for the first time, and when that was, in milliseconds since 1970.
    #[serde(default)]
    first: Option<Entry>,
    #[serde(default)]
    first_at: u64,
    /// Every state that was seen, and when somebody else last had a part in it. 0 if nobody did.
    #[serde(default)]
    others: BTreeMap<String, u64>,
}

impl Track {
    pub fn new(was: Option<&Entry>) -> Self {
        Self {
            was: was.cloned(),
            left: was.cloned(),
            command: false,
            first: was.cloned(),
            first_at: clock::now(),
            others: BTreeMap::from([(name(was), 0)]),
        }
    }

    fn others(&self, state: Option<&Entry>) -> u64 {
        self.others.get(&name(state)).copied().unwrap_or(0)
    }

    /// The chat changed it. What others did to the state before is still in there.
    pub fn changed(&mut self, now: Option<Entry>) {
        let others = self.others(self.left.as_ref());
        self.others.entry(name(now.as_ref())).or_insert(others);
        self.left = now;
    }

    /// It is not surely the work of the chat.
    pub fn found(&mut self, now: Option<Entry>) {
        let time = clock::now();
        self.others.entry(name(now.as_ref())).or_insert(time);
        self.left = now;
    }

    /// How it was before the chat changed it, if that was after `at`.
    pub fn first_after(&self, at: u64) -> Option<Entry> {
        self.first.clone().filter(|_| at < self.first_at)
    }

    /// Whether work of somebody else would be lost if `wanted` came in the place of `now`. `at` is when it was like that.
    pub fn loses(&self, now: Option<&Entry>, wanted: Option<&Entry>, at: u64) -> bool {
        // Before the first change of the chat, every change was somebody else's.
        let older = at < self.first_at && !same(wanted, self.first.as_ref());
        !same(now, wanted)
            && (older || !same(now, self.left.as_ref()) || self.others(now) > self.others(wanted))
    }
}

/// The same for all states that are the `same`.
fn name(state: Option<&Entry>) -> String {
    state.map_or(String::new(), |e| match e.hash {
        Some(hash) => format!("{hash:032x} {:o}", e.mode),
        None => format!("{} {} {:o}", e.size, e.time, e.mode),
    })
}

/// Only one thread of one program uses it at a time.
pub struct Shelf {
    home: PathBuf,
    dir: PathBuf,
    /// How many files had to be read.
    pub read: AtomicUsize,
    /// How much data was new.
    pub fresh: AtomicU64,
    pub most: u64,
    _lock: File,
}

fn cannot(e: impl std::fmt::Display) -> String {
    format!("Checkpoints cannot be kept: {e}")
}

impl Shelf {
    /// Waits until nobody else uses it.
    pub fn open(home: &Path) -> Result<Self, String> {
        let dir = home.join("points");
        std::fs::create_dir_all(dir.join("seen")).map_err(cannot)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // It has copies of files that others may not be allowed to read.
            let _ = std::fs::set_permissions(&dir, PermissionsExt::from_mode(0o700));
        }
        let lock = File::create(dir.join("lock")).map_err(cannot)?;
        lock.lock().map_err(cannot)?;
        Ok(Self {
            home: Folder::open(home)?.root().into(),
            dir,
            read: AtomicUsize::new(0),
            fresh: AtomicU64::new(0),
            most: MOST_DATA,
            _lock: lock,
        })
    }

    fn chat(&self, chat: &str) -> Result<PathBuf, String> {
        // The id comes from outside. It must not name another folder.
        if chat.is_empty() || !chat.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err("There is no such chat.".into());
        }
        Ok(self.dir.join("chats").join(chat))
    }

    pub fn book(&self, chat: &str) -> Result<Book, String> {
        match std::fs::read(self.chat(chat)?.join("book.json")) {
            Ok(text) => serde_json::from_slice(&text)
                .map_err(|e| format!("The checkpoints of this chat are damaged: {e}")),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Book::default()),
            Err(e) => Err(cannot(e)),
        }
    }

    /// The other chats that changed something since then in this folder, in one above it or in one inside it: whether they
    /// have not come to an end with it, and what is remembered about them.
    pub fn others(&self, chat: &str, folder: &Path, since: u64) -> Vec<(String, bool, Book)> {
        let mut found = Vec::new();
        for dir in inside(&self.dir.join("chats")) {
            let id = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let open = dir.join(OPEN).with_extension("list").exists();
            let time = std::fs::metadata(dir.join("book.json")).and_then(|m| m.modified());
            if id == chat || !(open || time.is_ok_and(|t| nanos(t) >= since)) {
                continue;
            }
            if let Ok(book) = self.book(id)
                && (book.folder.starts_with(folder) || folder.starts_with(&book.folder))
            {
                found.push((id.into(), open, book));
            }
        }
        found
    }

    pub fn save(&self, chat: &str, book: &Book) -> Result<(), String> {
        let text = serde_json::to_vec(book).expect("a book is always valid JSON");
        write(&self.chat(chat)?.join("book.json"), &text)
    }

    /// `name` is the id of a point, or `OPEN`.
    pub fn list(&self, chat: &str, name: &str) -> Option<List> {
        let path = self.chat(chat).ok()?.join(name).with_extension("list");
        List::read(&std::fs::read_to_string(path).ok()?)
    }

    pub fn save_list(&self, chat: &str, name: &str, list: &List) -> Result<(), String> {
        let path = self.chat(chat)?.join(name).with_extension("list");
        write(&path, list.print().as_bytes())
    }

    pub fn drop_list(&self, chat: &str, name: &str) {
        if let Ok(dir) = self.chat(chat) {
            let _ = std::fs::remove_file(dir.join(name).with_extension("list"));
        }
    }

    fn copy(&self, among: &str, hash: u128) -> PathBuf {
        let name = format!("{hash:032x}");
        self.dir.join(among).join(&name[..2]).join(&name[2..])
    }

    fn keep(&self, among: &str, bytes: &[u8]) -> Result<u128, String> {
        let hash = hash::name(bytes);
        let path = self.copy(among, hash);
        // A crash or a full disk may have left a part of it.
        if std::fs::metadata(&path).is_ok_and(|m| m.len() == bytes.len() as u64) {
            return Ok(hash);
        }
        std::fs::create_dir_all(path.parent().expect("it has a folder"))
            .and_then(|()| std::fs::write(&path, bytes))
            .map_err(cannot)?;
        Ok(hash)
    }

    /// The content of a file, exactly as it was.
    pub fn content(&self, entry: &Entry) -> Option<Vec<u8>> {
        let hash = entry.hash?;
        let bytes = [TEXTS, DATA].map(|among| std::fs::read(self.copy(among, hash)).ok());
        let bytes = bytes.into_iter().flatten().next()?;
        (hash::name(&bytes) == hash).then_some(bytes)
    }

    /// Whether the copy of a file is a text that can be shown. `None` if there is no copy, or no longer.
    pub fn is_text(&self, entry: &Entry) -> Option<bool> {
        let hash = entry.hash?;
        let kept = |among: &str| self.copy(among, hash).exists();
        kept(TEXTS)
            .then_some(true)
            .or_else(|| kept(DATA).then_some(false))
    }

    fn seen_path(&self, folder: &Folder) -> PathBuf {
        // The number is a new one whenever more is kept than before, so that every file is read again.
        let name = format!("2 {}", folder.root().display());
        let name = hash::name(name.as_bytes());
        self.dir.join("seen").join(format!("{name:032x}"))
    }

    /// What was there when somebody last looked. It spares reading the files that did not change since.
    pub fn seen(&self, folder: &Folder) -> List {
        std::fs::read_to_string(self.seen_path(folder))
            .ok()
            .and_then(|text| List::read(&text))
            .unwrap_or_default()
    }

    /// Looks at every file of the folder and keeps the content of those that are new.
    pub fn look(&self, folder: &Folder) -> Result<List, String> {
        let seen = self.seen(folder);
        let at = clock::of_files();
        let read = self.read.load(Ordering::Relaxed);
        let found = Mutex::new(BTreeMap::new());
        // The folders that were looked into, and everything in them. The walk does not tell what it leaves out.
        let near = Mutex::new((HashSet::new(), Vec::new()));
        let problem = Mutex::new(None);
        let walk = || {
            let home = self.home.clone();
            let mut walk = folder.walk(folder.root(), move |e| {
                // Checkpoints of checkpoints would never end.
                e.path() != home && !SKIPPED.iter().any(|name| e.file_name() == *name)
            });
            walk.ignore(false);
            walk
        };
        if seen.part {
            // Counting is much faster than reading them again to come to the same end.
            let is_file = |e: &DirEntry| e.file_type().is_some_and(|kind| kind.is_file());
            if walk().build().flatten().filter(is_file).nth(MOST).is_some() {
                return Ok(List {
                    at,
                    part: true,
                    ..List::default()
                });
            }
        }
        walk().build_parallel().run(|| {
            Box::new(|file| {
                let Ok(file) = file else {
                    return WalkState::Continue;
                };
                let path = file.path().strip_prefix(folder.root()).ok();
                let path = path.and_then(|p| p.to_str().map(|_| with_slashes(p)));
                let (Some(path), Ok(about)) = (path, file.metadata()) else {
                    return WalkState::Continue;
                };
                if about.is_dir() {
                    let all = self.beside(file.path(), &path);
                    let mut near = near.lock().expect("nothing panics here");
                    near.0.insert(path);
                    near.1.extend(all);
                    return WalkState::Continue;
                }
                if !about.is_file() || path.contains('\n') {
                    return WalkState::Continue;
                }
                match self.entry(file.path(), &about, &seen, &path, self.most / 4) {
                    Ok(entry) => {
                        let mut found = found.lock().expect("nothing panics here");
                        found.insert(path, entry);
                        if found.len() <= MOST {
                            return WalkState::Continue;
                        }
                    }
                    Err(why) => *problem.lock().expect("nothing panics here") = Some(why),
                }
                WalkState::Quit
            })
        });
        if let Some(why) = problem.into_inner().expect("nothing panics here") {
            return Err(why);
        }
        let mut files = found.into_inner().expect("nothing panics here");
        let part = files.len() > MOST;
        if part {
            // Which files were found before the end is a matter of chance.
            files.clear();
        }
        let (walked, mut near) = near.into_inner().expect("nothing panics here");
        near.retain(|(path, _)| !walked.contains(path) && !files.contains_key(path));
        near.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        let (aside, ignored): (Vec<_>, Vec<_>) = near.into_iter().partition(|(_, m)| m.is_dir());
        let all = !part && files.len() + ignored.len() <= MOST;
        // There are too many of them to look at any, so the folders that they are in are named.
        let folder_of = |path: &str| {
            path.rsplit_once('/')
                .map_or(".", |(dir, _)| dir)
                .to_string()
        };
        let crowded: BTreeSet<String> = ignored.iter().map(|(path, _)| folder_of(path)).collect();
        let mut room = MOST_IGNORED;
        for (path, about) in ignored.into_iter().filter(|_| all) {
            let size = about.len();
            let entry = if size <= SMALL.min(room) {
                room -= size;
                let full = folder.root().join(&path);
                self.entry(&full, &about, &seen, &path, self.most / 4)?
            } else {
                Entry::of(&about)
            };
            files.insert(path, entry);
        }
        let mut aside: Vec<String> = aside.into_iter().map(|(path, _)| path).collect();
        if !all {
            aside.extend(crowded);
            aside.sort_unstable();
        }
        let list = List {
            at,
            part,
            all,
            aside,
            files,
        };
        if list.files != seen.files || read != self.read.load(Ordering::Relaxed) {
            write(&self.seen_path(folder), list.print().as_bytes())?;
        }
        Ok(list)
    }

    /// The files and folders in a folder, but no links and nothing of a version control system.
    fn beside(&self, dir: &Path, path: &str) -> Vec<(String, Metadata)> {
        let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
        let all = all.filter_map(|e| {
            let (name, about) = (e.file_name(), e.metadata().ok()?);
            let name = name.to_str()?;
            let is_ours = SKIPPED[..3].contains(&name) || e.path() == self.home;
            let is_known = about.is_dir() || about.is_file() && !name.contains('\n');
            let start = if path.is_empty() { "" } else { "/" };
            (!is_ours && is_known).then(|| (format!("{path}{start}{name}"), about))
        });
        all.collect()
    }

    /// Looks at one file, and keeps its content also if a look at the whole folder had no more room for it. `None` if there
    /// is none, or a link or folder in its place.
    pub fn look_at(
        &self,
        folder: &Folder,
        path: &str,
        seen: &List,
    ) -> Result<Option<Entry>, String> {
        let Some(full) = place(folder, path) else {
            return Ok(None);
        };
        match std::fs::symlink_metadata(&full) {
            Ok(about) if about.is_file() => {
                self.entry(&full, &about, seen, path, u64::MAX).map(Some)
            }
            _ => Ok(None),
        }
    }

    fn entry(
        &self,
        full: &Path,
        about: &Metadata,
        seen: &List,
        path: &str,
        room: u64,
    ) -> Result<Entry, String> {
        let mut entry = Entry::of(about);
        if let Some(known) = seen.files.get(path)
            && (known.size, known.time) == (entry.size, entry.time)
            && known.time + SETTLED < seen.at
            && (known.hash.is_some() || room < u64::MAX)
        {
            entry.hash = known.hash;
            return Ok(entry);
        }
        let (set, get) = (Ordering::Relaxed, Ordering::Relaxed);
        // Reading a large file only to find out that there is no room for it would take long.
        let fits = self.fresh.load(get).saturating_add(entry.size) <= room;
        if (entry.size <= LONGEST || entry.size <= LARGEST && fits)
            && let Ok(bytes) = self.read(full)
        {
            entry.size = bytes.len() as u64;
            if entry.size <= LONGEST && !bytes.iter().take(8000).any(|b| *b == 0) {
                entry.hash = Some(self.keep(TEXTS, &bytes)?);
            } else {
                let add = |sum: u64| Some(sum + entry.size).filter(|sum| *sum <= room);
                // A full disk is no reason to have no checkpoints of texts either.
                if self.fresh.try_update(set, get, add).is_ok() {
                    entry.hash = self.keep(DATA, &bytes).ok();
                }
            }
        }
        Ok(entry)
    }

    fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        self.read.fetch_add(1, Ordering::Relaxed);
        std::fs::read(path)
    }

    /// All copies: their names, and where they are.
    fn copies(&self, among: &str) -> Vec<(u128, PathBuf)> {
        let dirs = inside(&self.dir.join(among));
        let files = dirs.iter().flat_map(|dir| inside(dir));
        let named = files.filter_map(|file| {
            let (dir, name) = (file.parent()?.file_name()?, file.file_name()?);
            let name = format!("{}{}", dir.display(), name.display());
            Some((u128::from_str_radix(&name, 16).ok()?, file))
        });
        named.collect()
    }

    /// Once a day, removes what nobody needs any more. As soon as there is too much data, also what was needed longest ago,
    /// but never the copies in `next`.
    pub fn sweep(&self, next: &[u128]) {
        let old = |path: &Path, age: Duration| {
            let changed = std::fs::metadata(path).and_then(|m| m.modified());
            changed.is_ok_and(|at| at.elapsed().is_ok_and(|e| e > age))
        };
        let mark = self.dir.join("swept");
        let is_new = !mark.exists();
        let due = is_new || old(&mark, Duration::from_secs(24 * 60 * 60));
        if due && std::fs::write(&mark, "").is_err() {
            return;
        }
        let mut data = HashMap::new();
        if self.fresh.load(Ordering::Relaxed) > 0 {
            let size = |file: PathBuf| std::fs::metadata(file).map_or(0, |about| about.len());
            data.extend(
                self.copies(DATA)
                    .into_iter()
                    .map(|(n, file)| (n, size(file))),
            );
        }
        let is_full = data.values().sum::<u64>() > self.most;
        if !is_full && (is_new || !due) {
            return;
        }
        // Not only just enough, or every new file would bring us here again.
        let mut room = if is_full { self.most / 4 * 3 } else { u64::MAX };
        // What needs copies: how long ago it was written, where that stands, and their names.
        let mut needs = Vec::new();
        let since = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
        let hashes = |path: &Path| {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            let files = List::read(&text).unwrap_or_default().files;
            files.into_values().filter_map(|e| e.hash)
        };
        for seen in inside(&self.dir.join("seen")) {
            if old(&seen, KEPT) {
                let _ = std::fs::remove_file(&seen);
            } else {
                needs.push((since(&seen), hashes(&seen).collect::<Vec<_>>(), Some(seen)));
            }
        }
        for chat in inside(&self.dir.join("chats")) {
            if old(&chat.join("book.json"), KEPT) {
                let _ = std::fs::remove_dir_all(&chat);
                continue;
            }
            for list in inside(&chat) {
                needs.push((since(&list), hashes(&list).collect(), None));
            }
            let id = chat.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let Ok(book) = self.book(id) else { return };
            let kept = book.kept.into_values().map(|(was, _)| was);
            let tracks = book.files.into_values();
            let tracks = tracks.flat_map(|t| [t.was, t.left, t.first]);
            let entries = tracks.chain(kept).flatten();
            let of_book = entries.filter_map(|e| e.hash).collect();
            needs.push((since(&chat.join("book.json")), of_book, None));
        }
        needs.sort_by_key(|(since, ..)| Reverse(*since));
        let mut needed: HashSet<u128> = next.iter().copied().collect();
        for (_, hashes, seen) in needs {
            for hash in hashes {
                let size = data.get(&hash).copied().unwrap_or(0);
                if needed.contains(&hash) {
                } else if size <= room {
                    room -= size;
                    needed.insert(hash);
                } else if let Some(seen) = &seen {
                    // The next look would take it for granted that there is a copy.
                    let _ = std::fs::remove_file(seen);
                }
            }
        }
        for (hash, file) in [TEXTS, DATA].iter().flat_map(|among| self.copies(among)) {
            if !needed.contains(&hash) {
                let _ = std::fs::remove_file(&file);
            }
        }
    }
}

fn inside(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    entries.map(|e| e.path()).collect()
}

/// Where a file of a list is. `None` if a link is on the way, because the file would really be somewhere else.
pub fn place(folder: &Folder, path: &str) -> Option<PathBuf> {
    let (parent, name) = path.rsplit_once('/').unwrap_or((".", path));
    let there = folder.place(parent).ok()?;
    let straight = there.inside && one_name(there.shown.as_ref()) == one_name(parent.as_ref());
    straight.then(|| there.full.join(name))
}

/// Where the program with this number writes a file before it takes its place.
pub fn half(path: &Path, by: u32) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{by}.tmp"));
    path.with_file_name(name)
}

/// Puts a file in its place. A crash never leaves half a file.
pub fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("Cannot write {}: {e}", path.display());
    std::fs::create_dir_all(path.parent().expect("it has a folder")).map_err(fail)?;
    let beside = half(path, std::process::id());
    std::fs::write(&beside, bytes)
        .and_then(|()| std::fs::rename(&beside, path))
        .map_err(fail)
        .inspect_err(|_| drop(std::fs::remove_file(&beside)))
}

pub fn nanos(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
}

#[cfg(unix)]
fn mode(about: &Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    about.permissions().mode() & 0o7777
}

/// Windows only knows whether a file may be written.
#[cfg(not(unix))]
fn mode(about: &Metadata) -> u32 {
    if about.permissions().readonly() {
        0o444
    } else {
        0o644
    }
}

/// Puts one of the person's files back, with the rights it had.
pub fn put(path: &Path, bytes: &[u8], mode: u32) -> Result<(), String> {
    let is_file = std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file());
    if is_file {
        make_writable(path);
    }
    write(path, bytes).or_else(|why| {
        // Another program may hold the file open in a way that forbids replacing but allows writing.
        let written = is_file && std::fs::write(path, bytes).is_ok();
        if written { Ok(()) } else { Err(why) }
    })?;
    set_mode(path, mode).map_err(|e| format!("Cannot set the rights of {}: {e}", path.display()))
}

/// Deletes one of the person's files, and the folders that are empty then.
pub fn remove(path: &Path, folder: &Folder) -> Result<(), String> {
    make_writable(path);
    std::fs::remove_file(path).map_err(|e| format!("Cannot delete {}: {e}", path.display()))?;
    let above = path.ancestors().skip(1);
    for dir in above.take_while(|dir| *dir != folder.root()) {
        if std::fs::remove_dir(dir).is_err() {
            break;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn make_writable(_path: &Path) {}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, PermissionsExt::from_mode(mode))
}

/// Windows neither replaces nor deletes a file that is marked as read-only.
#[cfg(not(unix))]
fn make_writable(path: &Path) {
    let _ = set_mode(path, 0o644);
}

#[cfg(not(unix))]
fn set_mode(path: &Path, mode: u32) -> std::io::Result<()> {
    let mut rights = std::fs::metadata(path)?.permissions();
    if rights.readonly() != (mode == 0o444) {
        rights.set_readonly(mode == 0o444);
        std::fs::set_permissions(path, rights)?;
    }
    Ok(())
}
