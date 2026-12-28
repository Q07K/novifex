//! Finds every program that was started in a terminal. Only Windows has jobs, which know that by themselves.

use std::collections::{HashMap, HashSet};
use std::time::Duration;
use system::Program;

/// What we start carries a mark in its environment, and what it starts inherits that. The engine does the same, see
/// engine/src/exec/job.rs. One novifex can run in another, so this is a list.
pub const MARKS: &str = "NOVIFEX_STARTED_BY";

pub struct Programs {
    mark: String,
    /// The shell. It leads a session, and what it starts is in there, too, unless it leaves on purpose.
    first: u32,
    /// Those of the terminal that still run, by their number.
    ours: HashMap<u32, Program>,
    /// Those that have nothing to do with it. They never will, so nobody asks about them again.
    others: HashSet<u32>,
}

impl Programs {
    /// `others`: what `all()` gave before the shell began.
    pub fn new(mark: String, first: u32, others: HashSet<u32>) -> Self {
        let ours = Program::read(first).map(|shell| (first, shell));
        Self {
            mark,
            first,
            ours: ours.into_iter().collect(),
            others,
        }
    }

    /// Those that run now. This is asked several times a second, so it only looks closer at new ones.
    fn look(&mut self) -> &HashMap<u32, Program> {
        let now = system::all();
        // Another program can get the number of one that has ended.
        self.ours
            .retain(|id, old| Program::read(*id).is_some_and(|new| new.began == old.began));
        // Nobody else gets the number of the session while someone is left in there.
        let session = self.ours.values().any(|one| one.session == self.first);
        let (ours, others) = (&mut self.ours, &mut self.others);
        others.retain(|id| now.contains(id));
        let is_new = |id: &&u32| !ours.contains_key(id) && !others.contains(id);
        let new: Vec<_> = now
            .iter()
            .filter(is_new)
            .filter_map(|id| Program::read(*id))
            .collect();
        let (known, mut unknown): (Vec<_>, Vec<_>) = new.into_iter().partition(|one| {
            (session && one.session == self.first) || system::has_mark(one.id, &self.mark)
        });
        ours.extend(known.into_iter().map(|one| (one.id, one)));
        // Some are started without our environment and leave the session. They still have a parent, at least for a while.
        while let Some(at) = unknown
            .iter()
            .position(|one| ours.contains_key(&one.parent))
        {
            let one = unknown.swap_remove(at);
            ours.insert(one.id, one);
        }
        others.extend(unknown.iter().map(|one| one.id));
        ours
    }

    pub fn count(&mut self) -> u32 {
        self.look().len() as u32
    }

    /// The files of the programs, for example "node".
    pub fn names(&mut self) -> Vec<String> {
        let ids = self.look().keys();
        ids.filter_map(|id| system::name(*id)).collect()
    }

    /// The terminal is gone: tells those that still belong to it. Most end then, and a shell writes its history first.
    pub fn hang_up(&mut self) {
        let first = self.first;
        for one in self.look().values().filter(|one| one.session == first) {
            one.send(libc::SIGHUP);
            // One that was stopped with Ctrl+Z hears nothing before it goes on.
            one.send(libc::SIGCONT);
        }
    }

    /// Whether one of them may still print there.
    pub fn is_held(&mut self) -> bool {
        let first = self.first;
        self.look().values().any(|one| one.session == first)
    }

    /// Ends them all at once.
    pub fn end(&mut self) {
        // They can start new ones while we look. One that belongs to another user never ends by this.
        for _ in 0..50 {
            self.others.clear();
            let mut sent = false;
            for one in self.look().values() {
                sent |= one.send(libc::SIGKILL);
            }
            if !sent {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

impl Program {
    /// Whether it was sent.
    fn send(&self, signal: i32) -> bool {
        // SAFETY: it only sends a signal. The number is that of a program we have just looked at, and never 0 or less,
        // which would mean many.
        self.id > 1 && unsafe { libc::kill(self.id.cast_signed(), signal) } == 0
    }
}

#[cfg(test)]
impl Programs {
    pub fn ids(&mut self) -> Vec<u32> {
        self.look().keys().copied().collect()
    }
}

#[cfg(test)]
pub fn is_running(id: u32) -> bool {
    Program::read(id).is_some()
}

/// The numbers of all programs of this computer.
pub fn all() -> HashSet<u32> {
    system::all()
}

#[cfg(target_os = "linux")]
mod system {
    use super::MARKS;
    use std::collections::HashSet;

    pub struct Program {
        pub id: u32,
        pub parent: u32,
        pub session: u32,
        /// In ticks since the computer started.
        pub began: u64,
    }

    impl Program {
        /// `None` also for one that has ended while its parent has not asked how.
        pub fn read(id: u32) -> Option<Self> {
            let about = std::fs::read(format!("/proc/{id}/stat")).ok()?;
            let about = String::from_utf8_lossy(&about);
            // The name of the program comes before this and can hold anything.
            let rest: Vec<&str> = about.rsplit_once(") ")?.1.split(' ').collect();
            if matches!(rest[0], "Z" | "X") {
                return None;
            }
            Some(Self {
                id,
                parent: rest.get(1)?.parse().ok()?,
                session: rest.get(3)?.parse().ok()?,
                began: rest.get(19)?.parse().ok()?,
            })
        }
    }

    pub fn all() -> HashSet<u32> {
        let names = std::fs::read_dir("/proc").into_iter().flatten().flatten();
        names
            .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
            .collect()
    }

    pub fn has_mark(id: u32, mark: &str) -> bool {
        let all = std::fs::read(format!("/proc/{id}/environ")).unwrap_or_default();
        all.split(|byte| *byte == 0)
            .filter_map(|one| one.strip_prefix(MARKS.as_bytes())?.strip_prefix(b"="))
            .any(|marks| {
                marks
                    .split(|byte| *byte == b':')
                    .any(|one| one == mark.as_bytes())
            })
    }

    pub fn name(id: u32) -> Option<String> {
        // The file of a program of another user cannot be seen, only its name, and that is cut after 15 letters.
        let file = std::fs::read_link(format!("/proc/{id}/exe"));
        let file = file
            .ok()
            .and_then(|file| Some(file.file_name()?.to_string_lossy().into_owned()));
        let name = file.or_else(|| std::fs::read_to_string(format!("/proc/{id}/comm")).ok())?;
        // It was replaced by a newer one since it began.
        let name = name.trim_end();
        Some(name.strip_suffix(" (deleted)").unwrap_or(name).into())
    }
}

#[cfg(target_os = "macos")]
mod system {
    use std::collections::HashSet;
    use std::ptr::null_mut;

    pub struct Program {
        pub id: u32,
        pub parent: u32,
        pub session: u32,
        /// In microseconds.
        pub began: u64,
    }

    impl Program {
        /// `None` also for one that has ended while its parent has not asked how, and for those of other users.
        pub fn read(id: u32) -> Option<Self> {
            // SAFETY: zeros are fine for every field, and the size says how much may be written.
            let (about, session) = unsafe {
                let mut about: libc::proc_bsdinfo = std::mem::zeroed();
                let size = size_of_val(&about) as i32;
                let place = (&raw mut about).cast();
                let id = id.cast_signed();
                if libc::proc_pidinfo(id, libc::PROC_PIDTBSDINFO, 0, place, size) != size {
                    return None;
                }
                (about, libc::getsid(id))
            };
            if about.pbi_status == libc::SZOMB {
                return None;
            }
            Some(Self {
                id,
                parent: about.pbi_ppid,
                session: u32::try_from(session).ok()?,
                began: about.pbi_start_tvsec * 1_000_000 + about.pbi_start_tvusec,
            })
        }
    }

    pub fn all() -> HashSet<u32> {
        // SAFETY: without room it only says how many there are. The size says how much may be written.
        let ids = unsafe {
            // New ones can begin in between.
            let most = libc::proc_listallpids(null_mut(), 0).max(0) as usize + 100;
            let mut ids = vec![0u32; most];
            let size = size_of_val(ids.as_slice()) as i32;
            let count = libc::proc_listallpids(ids.as_mut_ptr().cast(), size);
            ids.truncate(count.max(0) as usize);
            ids
        };
        ids.into_iter().collect()
    }

    /// macOS does not show the environment of every program, so it is not asked. One that leaves the session is found
    /// as long as its parent runs.
    pub fn has_mark(_: u32, _: &str) -> bool {
        false
    }

    pub fn name(id: u32) -> Option<String> {
        let mut room = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: the size says how much may be written.
        let len = unsafe {
            libc::proc_pidpath(
                id.cast_signed(),
                room.as_mut_ptr().cast(),
                room.len() as u32,
            )
        };
        let path = String::from_utf8_lossy(room.get(..usize::try_from(len).ok()?)?).into_owned();
        Some(
            path.rsplit('/')
                .next()
                .filter(|name| !name.is_empty())?
                .into(),
        )
    }
}
