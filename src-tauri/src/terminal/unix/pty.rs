//! A program in a pseudo terminal, together with everything that it starts.

use super::super::Size;
use super::programs::{self, MARKS, Programs};
use std::ffi::OsString;
use std::fs::File;
use std::io::{Error, PipeReader, PipeWriter, Read, Result};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Command, ExitStatus};
use std::ptr::null_mut;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, UNIX_EPOCH};

/// So long, those that were told that the terminal is gone may still print.
const LAST_WORDS: Duration = Duration::from_secs(1);

pub struct Pty {
    /// Our end of it, to say how large it is.
    end: File,
    programs: Mutex<Programs>,
    /// How the first program has ended.
    code: Arc<(Mutex<Option<u32>>, Condvar)>,
    /// `None` after it was closed. Whoever reads hears of that.
    open: Mutex<Option<PipeWriter>>,
}

/// What the programs print.
pub struct Output {
    end: File,
    closed: PipeReader,
}

fn check(result: i32) -> Result<()> {
    if result == -1 {
        return Err(Error::last_os_error());
    }
    Ok(())
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Size {
    fn cells(self) -> libc::winsize {
        libc::winsize {
            ws_row: self.rows.max(1),
            ws_col: self.columns.max(1),
            ws_xpixel: 0,
            ws_ypixel: 0,
        }
    }
}

/// Our end and the end of the programs.
fn both_ends(size: Size) -> Result<(File, OwnedFd)> {
    let (mut ours, mut theirs) = (-1, -1);
    let mut size = size.cells();
    // SAFETY: all places are ours, and the ends are only owned if the call worked.
    unsafe {
        check(libc::openpty(
            &raw mut ours,
            &raw mut theirs,
            null_mut(),
            null_mut(),
            &raw mut size,
        ))?;
        let (ours, theirs) = (File::from_raw_fd(ours), OwnedFd::from_raw_fd(theirs));
        // Another program that has our end would keep the terminal open.
        for end in [ours.as_raw_fd(), theirs.as_raw_fd()] {
            check(libc::fcntl(end, libc::F_SETFD, libc::FD_CLOEXEC))?;
        }
        // Without this, a line that no program edits loses a third of a Korean letter with Backspace.
        let mut modes: libc::termios = std::mem::zeroed();
        check(libc::tcgetattr(theirs.as_raw_fd(), &raw mut modes))?;
        modes.c_iflag |= libc::IUTF8;
        check(libc::tcsetattr(
            theirs.as_raw_fd(),
            libc::TCSANOW,
            &raw const modes,
        ))?;
        Ok((ours, theirs))
    }
}

/// Runs in the new program before the shell takes its place. Nothing in here may need memory.
fn take_terminal() -> Result<()> {
    // What the app does not hear, such as Ctrl+C when it was started in the background, a program would not hear either.
    const HEARD: [i32; 9] = [
        libc::SIGHUP,
        libc::SIGINT,
        libc::SIGQUIT,
        libc::SIGTERM,
        libc::SIGPIPE,
        libc::SIGCHLD,
        libc::SIGTSTP,
        libc::SIGTTIN,
        libc::SIGTTOU,
    ];
    // SAFETY: plain calls with numbers, allowed between fork and exec.
    unsafe {
        for signal in HEARD {
            libc::signal(signal, libc::SIG_DFL);
        }
        // The browser under our pages leaves files open for everything that is started. Nobody opens more than this.
        for file in 3..1024 {
            libc::fcntl(file, libc::F_SETFD, libc::FD_CLOEXEC);
        }
        check(libc::setsid())?;
        check(libc::ioctl(0, libc::TIOCSCTTY as _, 0))
    }
}

/// The code of a program, or as shells write it, 128 and the signal that has ended it.
fn code_of(status: ExitStatus) -> u32 {
    let signal = || 128 + status.signal().unwrap_or(0);
    status.code().unwrap_or_else(signal).cast_unsigned()
}

impl Pty {
    /// Starts `program` and gives what to type into and what to read from. Somebody has to read until the end, or the
    /// program stops at some time.
    pub fn start(
        program: &Path,
        arguments: &[&str],
        folder: &str,
        variables: &[(OsString, OsString)],
        size: Size,
    ) -> Result<(Self, File, Output)> {
        let (ours, theirs) = both_ends(size)?;
        let time = UNIX_EPOCH.elapsed().unwrap_or_default().as_nanos();
        let mark = format!("{}-{time}", std::process::id());
        let mut marks = std::env::var_os(MARKS).unwrap_or_default();
        if !marks.is_empty() {
            marks.push(":");
        }
        marks.push(&mark);

        let others = programs::all();
        let mut command = Command::new(program);
        command
            .args(arguments)
            .current_dir(folder)
            .env_clear()
            .envs(variables.iter().map(|(name, value)| (name, value)))
            .env(MARKS, marks)
            .stdin(theirs.try_clone()?)
            .stdout(theirs.try_clone()?)
            .stderr(theirs);
        // SAFETY: see there.
        unsafe { command.pre_exec(take_terminal) };
        let mut child = command.spawn()?;
        // It holds the other end, and there would be no end to what we read.
        drop(command);

        let programs = Programs::new(mark, child.id(), others);
        let code = Arc::new((Mutex::new(None), Condvar::new()));
        std::thread::spawn({
            let code = Arc::clone(&code);
            move || {
                let status = child.wait().unwrap_or_default();
                *lock(&code.0) = Some(code_of(status));
                code.1.notify_all();
            }
        });
        let (closed, open) = std::io::pipe()?;
        let output = Output {
            end: ours.try_clone()?,
            closed,
        };
        let input = ours.try_clone()?;
        let pty = Self {
            end: ours,
            programs: Mutex::new(programs),
            code,
            open: Mutex::new(Some(open)),
        };
        Ok((pty, input, output))
    }

    pub fn resize(&self, size: Size) {
        let size = size.cells();
        // SAFETY: it only reads `size`.
        unsafe { libc::ioctl(self.end.as_raw_fd(), libc::TIOCSWINSZ, &raw const size) };
    }

    /// Tells the programs that the terminal is gone, and lets them print the rest. Then whoever reads comes to the end.
    pub fn close_console(&self) {
        let Some(open) = lock(&self.open).take() else {
            return;
        };
        lock(&self.programs).hang_up();
        let since = Instant::now();
        while lock(&self.programs).is_held() && since.elapsed() < LAST_WORDS {
            std::thread::sleep(Duration::from_millis(10));
        }
        drop(open);
    }

    /// Waits for the end of the first program and gives its code, or `None` if it goes on after this time.
    pub fn wait(&self, time: Duration) -> Option<u32> {
        let (code, ended) = &*self.code;
        let wait = ended.wait_timeout_while(lock(code), time, |code| code.is_none());
        *wait.unwrap_or_else(PoisonError::into_inner).0
    }

    /// How many programs run in it, with the first one.
    pub fn count(&self) -> u32 {
        lock(&self.programs).count()
    }

    /// The files of the programs in it, for example "node".
    pub fn names(&self) -> Vec<String> {
        lock(&self.programs).names()
    }

    /// Ends all programs in it at once.
    pub fn end(&self) {
        lock(&self.programs).end();
    }
}

/// Waits until one of the two has something to read or is closed, and gives for each whether it is so. A time of 0 does not
/// wait, and one of -1 waits for ever.
#[cfg(not(target_os = "macos"))]
fn either(ends: [RawFd; 2], time: i32) -> [bool; 2] {
    let mut both = ends.map(|fd| libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    });
    // SAFETY: the pointer and the number describe `both`.
    unsafe { libc::poll(both.as_mut_ptr(), 2, time) };
    both.map(|one| one.revents != 0)
}

/// The same for macOS, whose `poll` does not know terminals. `select` cannot look at a file whose number is too large. Then
/// this says that there is something, and whoever reads waits for it.
#[cfg(any(target_os = "macos", test))]
fn either_by_select(ends: [RawFd; 2], time: i32) -> [bool; 2] {
    let fits = |end: RawFd| usize::try_from(end).is_ok_and(|n| n < libc::FD_SETSIZE);
    if !ends.into_iter().all(fits) {
        return [true, false];
    }
    // SAFETY: the set has room for both numbers, and zeros are an empty one.
    unsafe {
        let mut set: libc::fd_set = std::mem::zeroed();
        for end in ends {
            libc::FD_SET(end, &raw mut set);
        }
        let mut none = libc::timeval {
            tv_sec: 0,
            tv_usec: 0,
        };
        let time = if time < 0 { null_mut() } else { &raw mut none };
        let most = ends[0].max(ends[1]);
        if libc::select(most + 1, &raw mut set, null_mut(), null_mut(), time) < 1 {
            return [false; 2];
        }
        ends.map(|end| libc::FD_ISSET(end, &raw const set))
    }
}

#[cfg(target_os = "macos")]
use either_by_select as either;

impl Read for Output {
    fn read(&mut self, room: &mut [u8]) -> Result<usize> {
        loop {
            let [some, closed] = either([self.end.as_raw_fd(), self.closed.as_raw_fd()], -1);
            if some {
                match self.end.read(room) {
                    // Linux calls it an error that no program has the terminal any more.
                    Err(error) if error.raw_os_error() == Some(libc::EIO) => return Ok(0),
                    done => return done,
                }
            }
            // Programs that did not want to end may still have it.
            if closed {
                return Ok(0);
            }
        }
    }
}

/// Not 0 if something waits there.
pub fn ready(output: &Output) -> usize {
    let mut count: libc::c_int = 0;
    let end = output.end.as_raw_fd();
    // SAFETY: only the number is asked for. If it cannot be told, it stays.
    unsafe { libc::ioctl(end, libc::FIONREAD, &raw mut count) };
    count.max(0) as usize
}

/// Only Windows has one.
pub fn build() -> u32 {
    0
}

#[cfg(test)]
impl From<File> for Output {
    /// Anything that can be read, such as a pipe.
    fn from(end: File) -> Self {
        // The other side stays open for as long as the test runs.
        let (closed, open) = std::io::pipe().unwrap();
        std::mem::forget(open);
        Self { end, closed }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::until;
    use super::*;
    use std::io::Write;

    const SIZE: Size = Size {
        columns: 80,
        rows: 24,
    };

    /// A bash without the settings of anybody, and all that it prints.
    struct Run {
        pty: Pty,
        input: File,
        text: Arc<Mutex<String>>,
        reader: std::thread::JoinHandle<()>,
    }

    impl Run {
        fn new() -> Self {
            let path = std::env::var_os("PATH").unwrap();
            let all = [
                ("PATH", path),
                ("PS1", "> ".into()),
                ("LC_ALL", "C.UTF-8".into()),
            ];
            let all = all.map(|(name, value)| (name.into(), value));
            let bash = Path::new("/bin/bash");
            let (pty, input, mut output) =
                Pty::start(bash, &["--norc", "--noprofile"], "/usr", &all, SIZE).unwrap();
            let text = Arc::new(Mutex::new(String::new()));
            let reader = std::thread::spawn({
                let text = Arc::clone(&text);
                move || {
                    let mut room = [0; 4096];
                    while let Ok(len @ 1..) = output.read(&mut room) {
                        let new = String::from_utf8_lossy(&room[..len]);
                        text.lock().unwrap().push_str(&new);
                    }
                }
            });
            Self {
                pty,
                input,
                text,
                reader,
            }
        }

        fn line(&mut self, text: &str) {
            self.input
                .write_all(format!("{text}\r").as_bytes())
                .unwrap();
        }

        fn has(&self, text: &str) -> bool {
            until(|| self.text.lock().unwrap().contains(text))
        }

        fn counts(&self, count: u32) -> bool {
            until(|| self.pty.count() == count)
        }
    }

    /// Whether one with this number runs. In a container, nobody may ask how it has ended.
    fn runs(id: u32) -> bool {
        programs::all().contains(&id) && programs::is_running(id)
    }

    #[test]
    fn everything_that_a_shell_starts_is_counted_and_ends_with_it() {
        let mut run = Run::new();
        assert!(run.counts(1));
        // A child of a child of the shell, which goes on for ever.
        run.line("bash -c 'bash -c \"echo be\\\"\\\"gun; sleep 1000; :\"; :'");
        assert!(run.has("begun") && run.counts(4));
        let mut names = run.pty.names();
        names.sort();
        assert_eq!(names, ["bash", "bash", "bash", "sleep"]);
        run.input.write_all(b"\x03").unwrap();
        assert!(run.counts(1), "{}", run.pty.count());
        assert_eq!(run.pty.wait(Duration::ZERO), None);

        // In the background, deaf to the end of the terminal, in a session of its own, and without our environment.
        run.line("sleep 1001 & nohup sleep 1002 >/dev/null 2>&1 &");
        assert!(run.counts(3));
        run.line("(setsid sleep 1003 &)");
        assert!(run.counts(4));
        run.line("setsid -w env -i sleep 1004 &");
        assert!(run.counts(6), "{}", run.pty.count());
        let all: Vec<u32> = lock(&run.pty.programs).ids();
        assert!(all.len() == 6 && all.iter().all(|id| runs(*id)));
        run.pty.end();
        assert!(until(|| !all.iter().any(|id| runs(*id))));
        assert_eq!(run.pty.count(), 0);
        // Ended by a signal.
        assert_eq!(run.pty.wait(Duration::from_secs(60)), Some(128 + 9));
        assert!(until(|| run.reader.is_finished()));
    }

    #[test]
    fn a_shell_that_ends_takes_the_others_along_except_the_deaf() {
        let mut run = Run::new();
        run.line("sleep 1000 & (trap '' HUP; exec sleep 1001) & echo re''ady");
        assert!(run.has("ready") && run.counts(3));
        run.line("echo last; exit 7");
        assert_eq!(run.pty.wait(Duration::from_secs(60)), Some(7));
        run.pty.close_console();
        // It still has the terminal, and yet whoever reads comes to the end.
        assert!(until(|| run.reader.is_finished()));
        assert!(run.text.lock().unwrap().contains("\nlast"));
        assert!(run.counts(1));
        run.pty.end();
        assert!(run.counts(0));
    }

    #[test]
    fn those_who_hear_that_the_terminal_is_gone_can_say_something() {
        let mut run = Run::new();
        run.line("bash -c 'trap \"sleep .2; echo by\"\"e; exit\" HUP; echo re\"\"ady; while :; do sleep .05; done'");
        assert!(run.has("ready"));
        run.pty.close_console();
        assert!(until(|| run.reader.is_finished()));
        assert!(run.text.lock().unwrap().contains("bye"));
        assert!(run.counts(0));
        // A second time, nothing happens.
        run.pty.close_console();
    }

    #[test]
    fn a_shell_gets_none_of_our_files() {
        let (ours, _other) = std::io::pipe().unwrap();
        // SAFETY: a copy that every new program would get.
        let copy = unsafe { OwnedFd::from_raw_fd(libc::dup(ours.as_raw_fd())) };
        let mut run = Run::new();
        run.line(&format!(
            "[ -e /dev/fd/{} ] || echo no''ne",
            copy.as_raw_fd()
        ));
        assert!(run.has("none"));
        run.pty.end();
    }

    #[test]
    #[ignore = "it only measures"]
    fn how_long_a_look_takes() {
        let run = Run::new();
        assert!(run.counts(1));
        let all = programs::all().len();
        let since = Instant::now();
        for _ in 0..1000 {
            run.pty.count();
        }
        println!("{all} programs: {:?} for each look", since.elapsed() / 1000);
        run.pty.end();
    }

    #[test]
    fn programs_know_the_size() {
        let mut run = Run::new();
        run.line("stty size");
        assert!(run.has("24 80"));
        run.pty.resize(Size {
            columns: 101,
            rows: 0,
        });
        run.line("stty size");
        assert!(run.has("1 101"));
        run.pty.end();
    }

    #[test]
    fn ctrl_c_works_in_an_app_that_does_not_hear_it() {
        // As when the app was started in the background of a script.
        // SAFETY: nothing else in the tests needs this signal.
        let old = unsafe { libc::signal(libc::SIGINT, libc::SIG_IGN) };
        let mut run = Run::new();
        // SAFETY: as before.
        unsafe { libc::signal(libc::SIGINT, old) };
        run.line("echo be''gun; sleep 1000");
        assert!(run.has("begun") && run.counts(2));
        run.input.write_all(b"\x03").unwrap();
        assert!(run.counts(1));
        run.pty.end();
    }

    #[test]
    fn backspace_takes_a_whole_korean_letter() {
        let mut run = Run::new();
        run.line("echo be''gun; cat");
        assert!(run.has("begun") && run.counts(2));
        run.line("한글\x7f!");
        assert!(run.has("\n한!"));
        run.pty.end();
    }

    #[test]
    fn what_does_not_exist_is_an_error() {
        let start = |program: &str, folder| {
            Pty::start(Path::new(program), &[], folder, &[], SIZE).map(|_| ())
        };
        assert!(start("/no/such/program", "/").is_err());
        assert!(start("/bin/bash", "/no/such/folder").is_err());
    }

    #[test]
    fn both_ways_to_wait_say_the_same() {
        let same = |ends: [&dyn AsRawFd; 2]| {
            let ends = ends.map(AsRawFd::as_raw_fd);
            assert_eq!(either(ends, 0), either_by_select(ends, 0));
            either(ends, 0)
        };
        let (ours, theirs) = both_ends(SIZE).unwrap();
        let (closed, open) = std::io::pipe().unwrap();
        assert_eq!(same([&ours, &closed]), [false, false]);
        File::from(theirs.try_clone().unwrap())
            .write_all(b"x")
            .unwrap();
        assert!(until(|| same([&ours, &closed]) == [true, false]));
        assert_eq!(
            either_by_select([ours.as_raw_fd(), closed.as_raw_fd()], -1),
            [true, false]
        );
        drop(open);
        // A program that another test starts just now may have a copy for a moment.
        assert!(until(|| same([&ours, &closed]) == [true, true]));
        let far = [libc::FD_SETSIZE as RawFd, 0];
        assert_eq!(either_by_select(far, -1), [true, false]);
    }
}
