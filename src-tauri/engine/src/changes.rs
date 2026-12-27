//! What a chat changed in its folder: differences, checkpoints and worktrees.
//!
//! Every tool that may change files runs between `point` and `settle`. What differs between the two may be what the chat
//! changed, also if a command did it. What differs between `settle` and the next `point` is somebody else's work. While a
//! command runs, others can write too, and only the times tell them apart. Whatever is not surely the work of the chat is
//! marked, and putting files back never touches it without asking.

pub mod diff;
mod git;
pub mod hash;
mod patch;
mod shelf;

use crate::clock;
use crate::desk::Inner;
use crate::exec::{self, Folder, Writes};

use crate::locked;
use crate::settings::Settings;
use crate::show;
use crate::store::Lock;
pub use git::{marks, new_worktree, renew_worktree};
use novifex_model::{Stop, base64};
use novifex_rules::policy::Touch;
use novifex_rules::record::{Kind, Line};
use novifex_wire::work::{self, Change, Command, Point, Yours};
use novifex_wire::{Answer, Event};
use shelf::{Back, Book, Entry, List, MOST, OPEN, Rest, Shelf, Track, same};
use std::collections::hash_map::Entry as Slot;
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::Ordering;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

/// A check that takes longer has probably got stuck.
const LIMIT: Duration = Duration::from_secs(30 * 60);
/// Said before a file is overwritten that is too large for a copy.
pub const TOO_LARGE: &str =
    "This file is too large to keep a copy of it, so what is in it now cannot be put back later.";
/// How often the screens hear how many files are back. Whoever has few files hears nothing.
const PAUSE: Duration = Duration::from_millis(500);
/// Lines that are shown at once. The rest of the files is only counted.
const SHOWN: usize = 60_000;

/// Who worked between `point` and `settle`.
pub enum By {
    /// A tool that changes these files and no others.
    Tool(Vec<String>),
    Command(Writes),
    /// The app was closed meanwhile, so nobody knows.
    Unknown,
}

pub fn order(desk: &Arc<Inner>, command: Command) -> Result<Answer, String> {
    use work::Answer as A;
    let answer = match command {
        Command::Changes { chat } => A::Changes(Files::open(desk, &chat)?.changes()?),
        Command::Keep { chat, paths } => {
            Files::open(desk, &chat)?.keep(&paths)?;
            return Ok(Answer::Nothing);
        }
        Command::Unkeep { chat } => {
            Files::open(desk, &chat)?.unkeep()?;
            return Ok(Answer::Nothing);
        }
        Command::Revert { chat, paths, yours } => {
            let files = Files::open(desk, &chat)?;
            let back = files.book.files.iter();
            let back = back.filter(|(path, _)| paths.contains(path));
            let back = back.map(|(path, t)| (path.clone(), t.was.clone(), u64::MAX));
            let back = back.collect();
            return files.put_back(back, yours);
        }
        Command::Restore { chat, point, yours } => {
            let files = Files::open(desk, &chat)?;
            let points = &files.book.points;
            let point = points.iter().find(|p| p.id == point);
            let point = point.ok_or("There is no such checkpoint.")?.clone();
            let back = files.back_to(&point)?;
            return files.put_back(back, yours);
        }
        Command::Picture { chat, path } => {
            let files = Files::open(desk, &chat)?;
            let track = files.book.files.get(&path);
            let track = track.ok_or("This file is not among the changes any more.")?;
            let now = files.now(&path, &files.shelf.seen(&files.folder))?;
            let content = |entry: Option<&Entry>| files.shelf.content(entry?);
            A::Picture {
                was: content(track.was.as_ref()).map(|bytes| base64(&bytes)),
                now: content(now.as_ref()).map(|bytes| base64(&bytes)),
            }
        }
        Command::Finish { chat, yours } => {
            let files = Files::open(desk, &chat)?;
            let rest = files.book.rest.as_ref();
            let back = rest.map(|rest| rest.files.clone()).unwrap_or_default();
            return files.put_back(back, yours);
        }
        Command::Besides { chat } => {
            let files = Files::open(desk, &chat)?;
            A::Besides {
                rest: files.missing()?,
                aside: files.book.aside,
            }
        }
        Command::Points { chat } => A::Points(Files::open(desk, &chat)?.book.points),
        Command::Check { chat, command } => check(desk, &chat, command)?,
        Command::StopCheck { chat } => {
            if let Some(stop) = checks().get(&chat) {
                stop.press();
            }
            return Ok(Answer::Nothing);
        }
        Command::Sum { chat } => {
            let changes = Files::open(desk, &chat)?.changes()?;
            A::Sum {
                files: changes.len(),
                added: changes.iter().map(|c| c.added).sum(),
                removed: changes.iter().map(|c| c.removed).sum(),
            }
        }
        Command::Branch { folder } => A::Branch(git::branch(desk, folder.as_ref())),
        Command::Worktrees { folder } => A::Worktrees(git::worktrees(desk, folder.as_ref())?),
        Command::CanCopy { folder } => A::Left(git::can_copy(desk, folder.as_ref())?),
        Command::RemoveWorktree { path, force } => {
            git::remove_worktree(desk, path.as_ref(), force)?;
            return Ok(Answer::Nothing);
        }
        Command::Incoming { path } => A::Incoming(git::incoming(desk, path.as_ref())?),
        Command::BringBack { path, message } => {
            match git::bring_back(desk, path.as_ref(), &message)? {
                Some(answer) => answer,
                None => return Ok(Answer::Nothing),
            }
        }
    };
    Ok(Answer::Work(answer))
}

/// The changes of a chat for a model that reviews them, in about `most` tokens.
pub fn for_review(desk: &Inner, chat: &str, most: u32) -> String {
    match Files::open(desk, chat).and_then(Files::changes) {
        Ok(changes) => patch::text(&changes, most),
        Err(why) => format!("[The changes of this chat could not be read: {why}]"),
    }
}

/// Remembers the files as they are before a change after message `line`. Before the first one, that is a checkpoint.
/// `paths` are the files that a tool is about to write.
pub fn point(desk: &Inner, chat: &str, line: usize, paths: &[String]) -> Result<(), String> {
    let mut files = Files::open(desk, chat)?;
    // The last tool did not come to an end if the program was closed meanwhile.
    files.settle(&By::Unknown)?;
    let list = files.look(paths)?;
    if list.part && paths.is_empty() {
        // A command could change any of the others, and nobody would know.
        return Err(format!("the folder has more than {MOST} files."));
    }
    for (path, track) in &mut files.book.files {
        let now = list.files.get(path).cloned();
        if !same(now.as_ref(), track.left.as_ref()) {
            track.found(now);
        }
    }
    let known = |p: &Point| p.line == line && !p.title.is_empty();
    if !files.book.points.iter().any(known) {
        files.add_point(line, files.title(line), Vec::new(), &list)?;
    }
    files.shelf.save(chat, &files.book)?;
    files.shelf.save_list(chat, OPEN, &list)?;
    let next = paths.iter().filter_map(|path| list.files.get(path)?.hash);
    files.shelf.sweep(&next.collect::<Vec<_>>());
    Ok(())
}

/// Notes what was changed since `point`, and tells the screens if it was anything.
pub fn settle(desk: &Inner, chat: &str, by: &By) -> Result<(), String> {
    let mut files = Files::open(desk, chat)?;
    let any = files.settle(by)?;
    files.shelf.sweep(&[]);
    drop(files);
    if any {
        changed(desk, chat);
    }
    Ok(())
}

/// Whether a tool would overwrite a file of the folder of which no copy can be kept.
pub fn is_too_large(folder: &Folder, touch: &Touch) -> bool {
    let Touch::Write { path, inside: true } = touch else {
        return false;
    };
    let about = shelf::place(folder, path).and_then(|path| std::fs::metadata(path).ok());
    about.is_some_and(|about| about.is_file() && about.len() > shelf::LARGEST)
}

/// Puts the files back to how they were before message `line`. What the person changed since then stays.
pub fn restore_before(desk: &Inner, chat: &str, line: usize) -> Result<(), String> {
    let files = Files::open(desk, chat)?;
    let points = files.book.points.iter();
    // Without a point there was no change since that message.
    let Some(point) = points
        .clone()
        .find(|p| p.line >= line && !p.title.is_empty())
    else {
        return Ok(());
    };
    let back = files.back_to(point)?;
    let theirs = files.theirs(&back)?;
    files.put_back(back, Yours::Leave)?;
    if !theirs.is_empty() {
        let text = format!(
            "These files stayed as they are, because you, another chat or another program may have changed them too: {}",
            theirs.join(", ")
        );
        (desk.tell)(Event::Notice { text });
    }
    Ok(())
}

fn changed(desk: &Inner, chat: &str) {
    (desk.tell)(Event::Changed { chat: chat.into() });
}

/// One file that an undo changes: its path, how it should be, when it was like that, and how it is now.
type Step = (String, Option<Entry>, u64, Option<Entry>);

/// How far an undo is. Its end is told however it ends: the page offers nothing else until then.
struct Progress<'a> {
    desk: &'a Inner,
    chat: &'a str,
    of: usize,
}

impl Progress<'_> {
    fn tell(&self, done: usize) {
        let (chat, of) = (self.chat.into(), self.of);
        (self.desk.tell)(Event::PuttingBack { chat, done, of });
    }
}

impl Drop for Progress<'_> {
    fn drop(&mut self) {
        self.tell(self.of);
    }
}

/// The files of one chat and what is remembered about them.
struct Files<'a> {
    desk: &'a Inner,
    chat: &'a str,
    folder: Folder,
    shelf: Shelf,
    book: Book,
}

impl<'a> Files<'a> {
    fn open(desk: &'a Inner, chat: &'a str) -> Result<Self, String> {
        let about = desk.room(chat)?.chat().about();
        let folder = Folder::open(about.folder.as_ref())?;
        let shelf = Shelf::open(&desk.home)?;
        let mut book = shelf.book(chat)?;
        book.folder = folder.root().into();
        let mut files = Self {
            desk,
            chat,
            folder,
            shelf,
            book,
        };
        files.catch_up()?;
        Ok(files)
    }

    /// Whoever puts files back holds the shelf until all are back. So if somebody still seems to, that program is gone.
    fn catch_up(&mut self) -> Result<(), String> {
        let Some(Rest {
            by: by @ 1..,
            files,
        }) = &mut self.book.rest
        else {
            return Ok(());
        };
        let (by, files) = (std::mem::take(by), std::mem::take(files));
        let seen = self.shelf.seen(&self.folder);
        let mut rest = Vec::new();
        for (path, wanted, at) in files {
            if let Some(full) = shelf::place(&self.folder, &path) {
                let _ = std::fs::remove_file(shelf::half(&full, by));
            }
            let now = self.now(&path, &seen)?;
            if !same(now.as_ref(), wanted.as_ref()) {
                rest.push((path, wanted, at));
            } else if let Some(track) = self.book.files.get_mut(&path) {
                track.left = now;
            }
        }
        self.leave(0, rest);
        self.shelf.save(self.chat, &self.book)
    }

    /// How many files are not back yet. The person may have brought some of them back in another way.
    fn missing(&self) -> Result<usize, String> {
        let seen = self.shelf.seen(&self.folder);
        let mut missing = 0;
        for (path, wanted, _) in self.book.rest.iter().flat_map(|rest| &rest.files) {
            let now = self.now(path, &seen)?;
            missing += usize::from(!same(now.as_ref(), wanted.as_ref()));
        }
        Ok(missing)
    }

    /// Notes the files that are not back yet.
    fn leave(&mut self, by: u32, files: Back) {
        self.book.rest = (!files.is_empty()).then_some(Rest { by, files });
    }

    /// These files are no longer waiting to be put back.
    fn forget(&mut self, is_done: impl Fn(&str) -> bool) {
        let mut files = self.book.rest.take().map_or(Vec::new(), |rest| rest.files);
        files.retain(|(path, ..)| !is_done(path));
        self.leave(0, files);
    }

    /// Looks at the folder. The files of the chat and those in `paths` count also if git ignores them.
    fn look(&self, paths: &[String]) -> Result<List, String> {
        let mut list = self.shelf.look(&self.folder)?;
        for path in self.book.files.keys().chain(paths) {
            let mut names = list.files.keys();
            // The model may have written the name in another way than the system does.
            let path = match list.files.contains_key(path) {
                true => path.clone(),
                false => names
                    .find(|n| exec::is_same(n, path))
                    .unwrap_or(path)
                    .clone(),
            };
            let is_kept = list.files.get(&path).is_some_and(|e| e.hash.is_some());
            if !is_kept && let Some(entry) = self.now(&path, &list)? {
                list.files.insert(path, entry);
            }
        }
        Ok(list)
    }

    /// Notes the differences since the open list was made.
    fn settle(&mut self, by: &By) -> Result<bool, String> {
        let Some(before) = self.shelf.list(self.chat, OPEN) else {
            return Ok(false);
        };
        let now = self.look(match by {
            By::Tool(own) => own,
            _ => &[],
        })?;
        let paths: BTreeSet<&String> = before.files.keys().chain(now.files.keys()).collect();
        let differ = |path: &&String| !same(before.files.get(*path), now.files.get(*path));
        let paths: Vec<&String> = paths.into_iter().filter(differ).collect();
        let rules = before.all != now.all || paths.iter().any(|p| p.ends_with(".gitignore"));
        let mut any = false;
        if !matches!(by, By::Tool(_)) && self.book.aside != now.aside {
            self.book.aside.clone_from(&now.aside);
            any = true;
        }
        let others = self.shelf.others(self.chat, self.folder.root(), before.at);
        let working = others.iter().any(|(id, open, _)| {
            // One that nobody works on any more was left behind by a crash.
            *open && !matches!(self.desk.store.lock(id), Ok(Some(_)))
        });
        for path in paths {
            let was = before.files.get(path);
            let is_meant = match by {
                By::Tool(own) => own.iter().any(|p| exec::is_same(p, path)),
                // It is only new to us if there were too many files to look at then and there are fewer now.
                _ => was.is_some() || !before.part || now.part,
            };
            if !is_meant {
                continue;
            }
            let mut left = now.files.get(path).cloned();
            if left.is_none() {
                // It may only be ignored from now on, or there may be too many files now.
                left = self.shelf.look_at(&self.folder, path, &before)?;
            }
            // It may have been there all the time and only be no longer ignored.
            // Then nobody knows how it was, and whoever took it for new would delete it to undo that.
            let old = |left: &Entry| {
                let is_known = self.book.files.contains_key(path);
                left.time < before.at || !is_known && self.made(path).is_some_and(|t| t < before.at)
            };
            let old = rules && was.is_none() && left.as_ref().is_some_and(old);
            if same(was, left.as_ref()) || old {
                continue;
            }
            let ours = match by {
                By::Tool(_) => true,
                By::Command(writes) => self.wrote(writes, &before, path, left.as_ref()),
                By::Unknown => false,
            };
            let full = self.folder.root().join(path);
            let theirs = others.iter().any(|(_, _, book)| {
                let path = full.strip_prefix(&book.folder).ok();
                let path = path.map(exec::with_slashes);
                let track = path.and_then(|p| book.files.get(&p));
                track.is_some_and(|t| same(t.left.as_ref(), left.as_ref()))
            });
            if theirs && !ours {
                continue;
            }
            any = true;
            self.forget(|done| done == path);
            let track = self.book.files.entry(path.clone());
            let track = track.or_insert_with(|| Track::new(was));
            let command = !matches!(by, By::Tool(_));
            track.command |= command;
            if ours && !(command && (theirs || working)) {
                track.changed(left);
            } else {
                track.found(left);
            }
        }
        self.shelf.save(self.chat, &self.book)?;
        self.shelf.drop_list(self.chat, OPEN);
        Ok(any)
    }

    /// Whether a command left the file like this, as far as its times can tell.
    fn wrote(&self, writes: &Writes, before: &List, path: &str, left: Option<&Entry>) -> bool {
        // Putting back a file that is gone, or its old rights, destroys nothing.
        let Some(left) = left else { return true };
        let same_text = |old: &Entry| old.hash.is_some() && old.hash == left.hash;
        if writes.at(left.time) || before.files.get(path).is_some_and(same_text) {
            return true;
        }
        // Copying, moving and unpacking keep the old time. A file from right before can have the very same one.
        left.time <= before.at
            && !before.files.contains_key(path)
            && (before.files.values().any(same_text)
                || self.made(path).is_some_and(|time| writes.at(time)))
    }

    /// When the file came to its place, in nanoseconds since 1970.
    fn made(&self, path: &str) -> Option<u64> {
        let about = std::fs::symlink_metadata(shelf::place(&self.folder, path)?);
        about.ok()?.created().ok().map(shelf::nanos)
    }

    fn title(&self, line: usize) -> String {
        let room = self.desk.room(self.chat);
        let text = room.ok().and_then(|room| {
            Some(match room.chat().lines().get(line)? {
                Line::Said { text, .. } => show::short_words(text),
                Line::Opened { first, .. } => show::short_words(first.as_str()),
                _ => return None,
            })
        });
        text.unwrap_or_else(|| "?".into())
    }

    fn add_point(
        &mut self,
        line: usize,
        title: String,
        files: Vec<String>,
        list: &List,
    ) -> Result<(), String> {
        let point = Point {
            id: clock::new_id(),
            at: clock::now(),
            line,
            title,
            files,
        };
        self.shelf.save_list(self.chat, &point.id, list)?;
        self.book.points.push(point);
        Ok(())
    }

    fn now(&self, path: &str, seen: &List) -> Result<Option<Entry>, String> {
        self.shelf.look_at(&self.folder, path, seen)
    }

    fn changes(mut self) -> Result<Vec<Change>, String> {
        // While nobody works on the chat, an open list was left behind by a crash. The lock is only tried then, because
        // a message that is sent while we hold it is refused.
        if self.shelf.list(self.chat, OPEN).is_some()
            && let Ok(Some(_lock)) = self.desk.store.lock(self.chat)
        {
            self.settle(&By::Unknown)?;
        }
        let seen = self.shelf.seen(&self.folder);
        let mut room = SHOWN;
        let mut changes = Vec::new();
        for (path, track) in &self.book.files {
            let now = self.now(path, &seen)?;
            if same(track.was.as_ref(), now.as_ref()) {
                continue;
            }
            changes.push(Change {
                path: path.clone(),
                yours: track.loses(now.as_ref(), track.was.as_ref(), u64::MAX),
                command: track.command,
                ..self.change(track.was.as_ref(), now.as_ref(), &mut room)
            });
        }
        Ok(changes)
    }

    /// `room` is how many lines may still be shown.
    fn change(&self, was: Option<&Entry>, now: Option<&Entry>, room: &mut usize) -> Change {
        let kind = match (was, now) {
            (None, _) => "added",
            (_, None) => "removed",
            _ => "changed",
        };
        let mut change = Change {
            path: String::new(),
            kind: kind.into(),
            added: 0,
            removed: 0,
            hunks: Vec::new(),
            note: None,
            yours: false,
            command: false,
        };
        let states = || was.into_iter().chain(now);
        let are_texts: Option<Vec<bool>> = states().map(|e| self.shelf.is_text(e)).collect();
        let note = match are_texts {
            None => Some("unkept"),
            Some(texts) if texts.iter().all(|is_text| *is_text) => None,
            _ if was.map(|e| e.hash) == now.map(|e| e.hash) => Some("mode"),
            _ if states().any(|e| e.size > shelf::LONGEST) => Some("large"),
            _ => Some("binary"),
        };
        if note.is_some() {
            change.note = note.map(Into::into);
            return change;
        }
        let text = |entry: Option<&Entry>| {
            let bytes = entry.and_then(|e| self.shelf.content(e));
            exec::decode(&bytes.unwrap_or_default())
        };
        let (old, new) = (text(was), text(now));
        let plain = |text: &str| text.trim_start_matches('\u{feff}').to_string();
        let Some(found) = diff::diff(&plain(&old), &plain(&new)) else {
            change.note = Some("long".into());
            return change;
        };
        (change.added, change.removed) = (found.added, found.removed);
        let lines: usize = found.hunks.iter().map(|h| h.lines.len()).sum();
        if lines > *room {
            change.note = Some("long".into());
            return change;
        }
        *room -= lines;
        change.hunks = found.hunks;
        if kind == "changed" && old == new {
            change.note = Some("mode".into());
        } else if kind == "changed" && (change.hunks.is_empty() || ends(&old) != ends(&new)) {
            change.note = Some("ends".into());
        }
        change
    }

    fn keep(mut self, paths: &[String]) -> Result<(), String> {
        let seen = self.shelf.seen(&self.folder);
        self.book.kept.clear();
        for path in paths {
            let now = self.now(path, &seen)?;
            let Some(track) = self.book.files.get_mut(path) else {
                continue;
            };
            let before = (track.was.clone(), track.command);
            self.book.kept.insert(path.clone(), before);
            if !same(now.as_ref(), track.left.as_ref()) {
                track.found(now.clone());
            }
            (track.was, track.command) = (now, false);
        }
        self.forget(|path| paths.iter().any(|p| p == path));
        self.shelf.save(self.chat, &self.book)?;
        changed(self.desk, self.chat);
        Ok(())
    }

    fn unkeep(mut self) -> Result<(), String> {
        for (path, (was, command)) in std::mem::take(&mut self.book.kept) {
            if let Some(track) = self.book.files.get_mut(&path) {
                track.was = was;
                // One may have run since then as well.
                track.command |= command;
            }
        }
        self.shelf.save(self.chat, &self.book)?;
        changed(self.desk, self.chat);
        Ok(())
    }

    /// How the files of this chat were at a point.
    fn back_to(&self, point: &Point) -> Result<Back, String> {
        let list = self.shelf.list(self.chat, &point.id);
        let mut list = list.ok_or("This checkpoint is damaged.")?;
        let seen = self.shelf.seen(&self.folder);
        let back = self.book.files.iter().map(|(path, track)| {
            let then = list.files.remove(path);
            // That the list lacks it may only mean that git ignores it or that there were too many files, and then nobody
            // had looked at it yet.
            let is_unknown = list.part || !list.all || !seen.files.contains_key(path);
            let then = then.or_else(|| track.first_after(point.at).filter(|_| is_unknown));
            (path.clone(), then, point.at)
        });
        Ok(back.collect())
    }

    /// The files that would change and that are not only the work of the chat.
    fn theirs(&self, back: &Back) -> Result<Vec<String>, String> {
        let seen = self.shelf.seen(&self.folder);
        let mut theirs = Vec::new();
        for (path, wanted, at) in back {
            let now = self.now(path, &seen)?;
            if self.book.files[path].loses(now.as_ref(), wanted.as_ref(), *at) {
                theirs.push(path.clone());
            }
        }
        Ok(theirs)
    }

    fn put_back(mut self, mut back: Back, yours: Yours) -> Result<Answer, String> {
        let _lock: Lock = self
            .desk
            .store
            .lock(self.chat)?
            .ok_or("The chat is still at work. Stop it first.")?;
        self.settle(&By::Unknown)?;
        let all: BTreeSet<String> = back.iter().map(|(path, ..)| path.clone()).collect();
        if yours != Yours::Overwrite {
            let theirs = self.theirs(&back)?;
            if yours == Yours::Ask && !theirs.is_empty() {
                return Ok(Answer::Work(work::Answer::Yours(theirs)));
            }
            back.retain(|(path, ..)| !theirs.contains(path));
        }
        self.forget(|path| all.contains(path));
        let list = self.look(&[])?;
        let mut plan = Vec::new();
        for (path, wanted, at) in back {
            let now = list.files.get(&path).cloned();
            if !same(now.as_ref(), wanted.as_ref()) {
                // It has to be known if this is taken back.
                if let Some(track) = self.book.files.get_mut(&path)
                    && !same(now.as_ref(), track.left.as_ref())
                {
                    track.found(now.clone());
                }
                plan.push((path, wanted, at, now));
            }
        }
        if plan.is_empty() {
            self.shelf.save(self.chat, &self.book)?;
            return Ok(Answer::Nothing);
        }
        // Whatever happens now can be taken back as well.
        let room = self.desk.room(self.chat)?;
        let said = room.chat().live().fold(1, |last, (n, line)| {
            if matches!(line, Line::Said { .. }) {
                n
            } else {
                last
            }
        });
        let files = plan.iter().map(|(path, ..)| path.clone()).collect();
        self.add_point(said, String::new(), files, &list)?;
        // Files that go make place for others: a folder may have taken the name of a file.
        plan.sort_by_key(|(_, wanted, ..)| wanted.is_some());
        // The program may end at any moment.
        let open = self.book.rest.take().map_or(Vec::new(), |rest| rest.files);
        let rest = plan
            .iter()
            .map(|(p, wanted, at, _)| (p.clone(), wanted.clone(), *at));
        self.leave(std::process::id(), rest.chain(open.clone()).collect());
        self.shelf.save(self.chat, &self.book)?;
        let of = plan.len();
        let progress = Progress {
            desk: self.desk,
            chat: self.chat,
            of,
        };
        let failed = self.put_all(plan, &list, open, &progress);
        drop(progress);
        changed(self.desk, self.chat);
        let failed = failed?;
        if !failed.is_empty() {
            let text = format!("These files were not put back: {}", failed.join(", "));
            (self.desk.tell)(Event::Notice { text });
        }
        Ok(Answer::Nothing)
    }

    /// The names of the files that could not be put back, each with the reason. `open` stays as what is left of an older undo.
    fn put_all(
        &mut self,
        plan: Vec<Step>,
        list: &List,
        open: Back,
        progress: &Progress,
    ) -> Result<Vec<String>, String> {
        let mut told = Instant::now();
        let mut failed = Vec::new();
        for (done, (path, wanted, _, now)) in plan.into_iter().enumerate() {
            if told.elapsed() > PAUSE {
                progress.tell(done);
                told = Instant::now();
            }
            self.desk.put_back.fetch_add(1, Ordering::Relaxed);
            if let Err(why) = self.put_one(&path, wanted.as_ref(), now.as_ref()) {
                failed.push(format!("{path} ({why})"));
            }
            match (self.now(&path, list), self.book.files.get_mut(&path)) {
                (Ok(left), Some(track)) => track.left = left,
                (Ok(_), None) => {}
                (Err(why), _) => failed.push(format!("{path} ({why})")),
            }
        }
        self.leave(0, open);
        self.shelf.save(self.chat, &self.book)?;
        Ok(failed)
    }

    fn put_one(
        &self,
        path: &str,
        wanted: Option<&Entry>,
        now: Option<&Entry>,
    ) -> Result<(), String> {
        const UNKEPT: &str = "there is no copy of it";
        if now.is_some_and(|e| self.shelf.content(e).is_none()) {
            // It could not be brought back again.
            return Err(UNKEPT.into());
        }
        let full = shelf::place(&self.folder, path).ok_or("a link is in the way")?;
        match wanted {
            Some(entry) => shelf::put(&full, &self.shelf.content(entry).ok_or(UNKEPT)?, entry.mode),
            None => shelf::remove(&full, &self.folder),
        }
    }
}

/// Whether an invisible mark is at the start, and whether the first line ends as on Windows.
fn ends(text: &str) -> (bool, bool) {
    let first = text.split('\n').next().unwrap_or("");
    (text.starts_with('\u{feff}'), first.ends_with('\r'))
}

/// Checks that run now, by chat.
fn checks() -> std::sync::MutexGuard<'static, HashMap<String, Stop>> {
    static CHECKS: LazyLock<Mutex<HashMap<String, Stop>>> = LazyLock::new(Mutex::default);
    locked(&CHECKS)
}

fn check(desk: &Inner, chat: &str, command: Option<String>) -> Result<work::Answer, String> {
    let about = desk.room(chat)?.chat().about();
    let folder = Folder::open(about.folder.as_ref())?;
    let command = command
        .or_else(|| Settings::load(&desk.home, folder.root()).check)
        .filter(|c| !c.trim().is_empty())
        .ok_or("There is no command to check the project with.")?;
    let stop = Stop::default();
    match checks().entry(chat.into()) {
        Slot::Occupied(_) => return Err("A check is still running.".into()),
        Slot::Vacant(slot) => slot.insert(stop.clone()),
    };
    let ran = exec::run(
        &desk.shell,
        &command,
        folder.root(),
        LIMIT,
        &stop,
        &mut |text| {
            let (chat, text) = (chat.into(), text.into());
            (desk.tell)(Event::Checking { chat, text });
        },
    );
    checks().remove(chat);
    let ran = ran?;
    let ok = ran.code == Some(0);
    // Whether the work was right is worth keeping. Nobody is told that it could not be written, because the answer is here.
    if (ran.code.is_some() || ran.late) && about.kind != Kind::Test {
        let command = command.clone();
        let _ = desk.note(chat, Line::Checked { command, ok });
    }
    let mut output = ran.output;
    match ran.code {
        Some(0) => {}
        Some(code) => output.push_str(&format!("\n[exit code {code}]")),
        None if ran.late => output.push_str("\n[stopped after 30 minutes]"),
        None => output.push_str("\n[stopped]"),
    }
    Ok(work::Answer::Checked {
        command,
        ok,
        output: output.trim().into(),
    })
}

#[cfg(test)]
mod tests;
