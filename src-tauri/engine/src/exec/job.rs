//! Makes sure that no process outlives the thing it was started for.

#[cfg(windows)]
mod windows {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command};
    use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
    use windows_sys::Win32::System::Console::{
        GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT,
        JOB_OBJECT_LIMIT_BREAKAWAY_OK, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_BASIC_AND_IO_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectBasicAndIoAccountingInformation, JobObjectExtendedLimitInformation,
        QueryInformationJobObject, SetInformationJobObject, TerminateJobObject,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    /// No console window may pop up when the app has none.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    const ERROR_ACCESS_DENIED: i32 = 5;

    /// Windows ends every process in the job when the last handle to it closes, also after a crash.
    pub struct Job(OwnedHandle);

    impl Job {
        /// Starts a program in a job of its own. The job is `None` if the system does not allow one.
        pub fn start(command: &mut Command) -> std::io::Result<(Child, Option<Self>)> {
            Self::start_as(command, CREATE_NO_WINDOW)
        }

        /// The same outside of the job that ends with this program. What is let go afterwards outlives it.
        pub fn start_apart(command: &mut Command) -> std::io::Result<(Child, Option<Self>)> {
            match Self::start_as(command, CREATE_NO_WINDOW | CREATE_BREAKAWAY_FROM_JOB) {
                // Somebody else holds us in a job that nobody may leave.
                Err(e) if e.raw_os_error() == Some(ERROR_ACCESS_DENIED) => Self::start(command),
                started => started,
            }
        }

        fn start_as(command: &mut Command, flags: u32) -> std::io::Result<(Child, Option<Self>)> {
            command.creation_flags(flags);
            let job = Self::new(JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE);
            let child = command.spawn()?;
            if let Some(job) = &job {
                job.add(&child);
            }
            Ok((child, job))
        }

        fn new(limits: JOB_OBJECT_LIMIT) -> Option<Self> {
            // SAFETY: a new unnamed job with default security; the handle is checked before it is owned.
            let raw = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if raw.is_null() {
                return None;
            }
            // SAFETY: `raw` was just created and nobody else owns it.
            let job = Self(unsafe { OwnedHandle::from_raw_handle(raw) });
            job.limit(limits).then_some(job)
        }

        fn limit(&self, flags: JOB_OBJECT_LIMIT) -> bool {
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = flags;
            // SAFETY: the pointer and the size describe `limits`, which lives through the call.
            let ok = unsafe {
                SetInformationJobObject(
                    self.0.as_raw_handle(),
                    JobObjectExtendedLimitInformation,
                    (&raw const limits).cast(),
                    size_of_val(&limits) as u32,
                )
            };
            ok != 0
        }

        /// What is still in it may go on by itself.
        pub fn let_go(self) {
            self.limit(0);
        }

        fn add(&self, child: &Child) -> bool {
            // SAFETY: both handles are open for as long as the borrows last.
            unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), child.as_raw_handle()) != 0 }
        }

        fn add_this_process(&self) -> bool {
            // SAFETY: the pseudo handle of the current process is always valid.
            unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), GetCurrentProcess()) != 0 }
        }

        /// How many bytes all programs in it have written so far, into files and pipes.
        pub fn written(&self) -> Option<u64> {
            let mut about = JOBOBJECT_BASIC_AND_IO_ACCOUNTING_INFORMATION::default();
            // SAFETY: the pointer and the size describe `about`, which lives through the call.
            let ok = unsafe {
                QueryInformationJobObject(
                    self.0.as_raw_handle(),
                    JobObjectBasicAndIoAccountingInformation,
                    (&raw mut about).cast(),
                    size_of_val(&about) as u32,
                    std::ptr::null_mut(),
                )
            };
            (ok != 0).then_some(about.IoInfo.WriteTransferCount)
        }

        pub fn end(&self) {
            // SAFETY: the job handle is open.
            unsafe { TerminateJobObject(self.0.as_raw_handle(), 1) };
        }
    }

    /// From now on everything this program starts ends with it, however it ends.
    pub fn die_with_me() {
        // What should outlive it has to leave this job.
        let limits = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_BREAKAWAY_OK;
        if let Some(job) = Job::new(limits)
            && job.add_this_process()
        {
            // The handle must stay open until the very end of the program.
            std::mem::forget(job);
        }
    }

    /// The same as below.
    pub fn keep_pipes_private() {
        for which in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            // SAFETY: a missing or invalid handle only makes the call fail.
            unsafe { SetHandleInformation(GetStdHandle(which), HANDLE_FLAG_INHERIT, 0) };
        }
    }
}

#[cfg(windows)]
pub use windows::{Job, die_with_me, keep_pipes_private};

#[cfg(target_os = "linux")]
mod linux {
    use crate::clock::new_uuid;
    use std::collections::HashSet;
    use std::ffi::{OsStr, OsString};
    use std::io::{PipeReader, Read};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command};
    use std::time::Duration;

    /// Linux has no job that every program may use. So whatever we start gets a mark in its environment, and what it
    /// starts inherits the mark. One novifex can run in another, so this is a list.
    const MARKS: &str = "NOVIFEX_STARTED_BY";

    fn marks_and(mark: &str) -> OsString {
        let mut all = std::env::var_os(MARKS).unwrap_or_default();
        if !all.is_empty() {
            all.push(":");
        }
        all.push(mark);
        all
    }

    /// A program and everything that it started. They end when this is dropped.
    pub struct Job {
        mark: String,
        first: u32,
        /// When the first one began. Another program can get its number later.
        began: Option<u64>,
    }

    impl Job {
        /// Starts a program in a job of its own.
        pub fn start(command: &mut Command) -> std::io::Result<(Child, Option<Self>)> {
            let mark = new_uuid();
            let marks = marks_and(&mark);
            Self::start_with(command, mark, &marks)
        }

        /// The same without the marks by which it would end with this program. What is let go afterwards outlives it.
        pub fn start_apart(command: &mut Command) -> std::io::Result<(Child, Option<Self>)> {
            let mark = new_uuid();
            let marks = OsString::from(&mark);
            Self::start_with(command, mark, &marks)
        }

        fn start_with(
            command: &mut Command,
            mark: String,
            marks: &OsStr,
        ) -> std::io::Result<(Child, Option<Self>)> {
            command.env(MARKS, marks);
            // SAFETY: `setsid` is safe between fork and exec. It takes the terminal away, where a question for a
            // password would wait for the person forever.
            unsafe {
                command.pre_exec(|| match libc::setsid() {
                    -1 => Err(std::io::Error::last_os_error()),
                    _ => Ok(()),
                });
            }
            let child = command.spawn()?;
            let first = child.id();
            let began = Process::read(first).map(|p| p.began);
            Ok((child, Some(Self { mark, first, began })))
        }

        /// Linux only counts for each program by itself, and forgets the count when one ends.
        pub fn written(&self) -> Option<u64> {
            None
        }

        /// What is still in it may go on by itself.
        pub fn let_go(self) {
            std::mem::forget(self);
        }

        pub fn end(&self) {
            end_all(&self.mark, |all| {
                let same = |p: &Process| p.id != self.first || Some(p.began) == self.began;
                // It leads a session, and nobody gets its number while someone is left in there.
                all.iter().all(same).then_some(self.first)
            });
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            self.end();
        }
    }

    struct Process {
        id: u32,
        parent: u32,
        session: u32,
        /// In ticks since the computer started.
        began: u64,
        /// It has ended, and its parent has not asked how.
        ended: bool,
    }

    impl Process {
        fn read(id: u32) -> Option<Self> {
            let about = std::fs::read_to_string(format!("/proc/{id}/stat")).ok()?;
            // The name of the program comes before this and can hold anything.
            let rest: Vec<&str> = about.rsplit_once(") ")?.1.split(' ').collect();
            Some(Self {
                id,
                parent: rest.get(1)?.parse().ok()?,
                session: rest.get(3)?.parse().ok()?,
                began: rest.get(19)?.parse().ok()?,
                ended: matches!(rest[0], "Z" | "X"),
            })
        }

        fn has(&self, mark: &str) -> bool {
            let all = std::fs::read(format!("/proc/{}/environ", self.id)).unwrap_or_default();
            all.split(|b| *b == 0)
                .filter_map(|one| one.strip_prefix(MARKS.as_bytes())?.strip_prefix(b"="))
                .any(|marks| marks.split(|b| *b == b':').any(|m| m == mark.as_bytes()))
        }
    }

    fn all() -> Vec<Process> {
        let names = std::fs::read_dir("/proc").into_iter().flatten().flatten();
        names
            .filter_map(|e| {
                std::str::from_utf8(e.file_name().as_bytes())
                    .ok()?
                    .parse()
                    .ok()
            })
            .filter_map(Process::read)
            .collect()
    }

    /// Ends every program with this mark, in this session, or started by one of those.
    fn end_all(mark: &str, session: impl Fn(&[Process]) -> Option<u32>) {
        // They can start new ones while we look. A program that belongs to someone else never ends by this.
        for _ in 0..50 {
            let all = all();
            let session = session(&all);
            let mut found: HashSet<u32> = all
                .iter()
                .filter(|p| Some(p.session) == session || p.has(mark))
                .map(|p| p.id)
                .collect();
            loop {
                let before = found.len();
                let more = all.iter().filter(|p| found.contains(&p.parent));
                found.extend(more.map(|p| p.id).collect::<Vec<_>>());
                if found.len() == before {
                    break;
                }
            }
            let mut left = false;
            for p in all.iter().filter(|p| found.contains(&p.id) && !p.ended) {
                // SAFETY: it only sends a signal.
                left |= unsafe { libc::kill(p.id as libc::pid_t, libc::SIGKILL) } == 0;
            }
            if !left {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// From now on everything this program starts ends with it, however it ends. To be called before there are threads.
    pub fn die_with_me() {
        let mark = new_uuid();
        // SAFETY: there is no other thread that could read the environment.
        unsafe { std::env::set_var(MARKS, marks_and(&mark)) };
        // The system closes our end when this program ends, also after a crash.
        let Ok((until, ours)) = std::io::pipe() else {
            return;
        };
        // SAFETY: there is no other thread that could hold a lock which the copy of this program needs.
        if unsafe { libc::fork() } == 0 {
            drop(ours);
            wait_and_end_all(until, &mark);
        }
        std::mem::forget(ours);
    }

    fn wait_and_end_all(mut until: PipeReader, mark: &str) -> ! {
        // SAFETY: plain calls with numbers and constant texts.
        unsafe {
            // What ends the program from its terminal must not end this one too.
            libc::setsid();
            libc::signal(libc::SIGTERM, libc::SIG_IGN);
            libc::chdir(c"/".as_ptr());
            // Whoever reads from the program waits until nobody holds the other end any more.
            let nothing = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR);
            for which in 0..=2 {
                libc::dup2(nothing, which);
            }
        }
        let _ = until.read_to_end(&mut Vec::new());
        end_all(mark, |_| None);
        // SAFETY: nothing of the program that this is a copy of may run at its end.
        unsafe { libc::_exit(0) }
    }
}

#[cfg(target_os = "linux")]
pub use linux::{Job, die_with_me};

#[cfg(not(any(windows, target_os = "linux")))]
mod other {
    use std::process::{Child, Command};

    pub struct Job;

    impl Job {
        pub fn start(command: &mut Command) -> std::io::Result<(Child, Option<Self>)> {
            Ok((command.spawn()?, None))
        }
        pub fn start_apart(command: &mut Command) -> std::io::Result<(Child, Option<Self>)> {
            Self::start(command)
        }
        pub fn let_go(self) {}
        pub fn written(&self) -> Option<u64> {
            None
        }
        pub fn end(&self) {}
    }

    pub fn die_with_me() {}
}

#[cfg(not(any(windows, target_os = "linux")))]
pub use other::{Job, die_with_me};

/// Programs we start must not get our own pipe to the app, or they could speak to the app as if they were the engine.
#[cfg(unix)]
pub fn keep_pipes_private() {
    for which in 0..=2 {
        // SAFETY: a missing one only makes the call fail.
        unsafe { libc::fcntl(which, libc::F_SETFD, libc::FD_CLOEXEC) };
    }
}

#[cfg(any(windows, target_os = "linux"))]
#[cfg(test)]
mod tests {
    use super::Job;
    use crate::exec::Shell;
    use crate::testing::Temp;
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};

    type Started = std::io::Result<(Child, Option<Job>)>;

    /// Starts a line in the shell and waits until each of these files gets new text all the time.
    fn beating(temp: &Temp, line: &str, files: &[&str]) -> (Child, Option<Job>) {
        beating_by(Job::start, temp, line, files)
    }

    fn beating_by(
        start: fn(&mut Command) -> Started,
        temp: &Temp,
        line: &str,
        files: &[&str],
    ) -> (Child, Option<Job>) {
        let Shell::Bash(bash) = Shell::find() else {
            panic!("this needs bash");
        };
        let mut command = Command::new(bash);
        command
            .args(["-c", line])
            .current_dir(temp.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let started = start(&mut command).unwrap();
        let since = Instant::now();
        while !files.iter().all(|f| temp.path().join(f).exists()) {
            assert!(since.elapsed() < Duration::from_secs(20), "it began");
            std::thread::sleep(Duration::from_millis(20));
        }
        started
    }

    fn sizes(temp: &Temp, files: &[&str]) -> Vec<usize> {
        files.iter().map(|f| temp.read(f).len()).collect()
    }

    fn all_ended(temp: &Temp, files: &[&str]) -> bool {
        std::thread::sleep(Duration::from_millis(100));
        let before = sizes(temp, files);
        std::thread::sleep(Duration::from_millis(400));
        sizes(temp, files) == before
    }

    const BEAT: &str =
        "beat() { while [ ! -e stop ]; do echo x >> $1; sleep 0.05; done; }; export -f beat;";

    #[test]
    fn what_a_command_leaves_behind_ends_with_it() {
        let temp = Temp::new();
        let line = format!("{BEAT} beat a & (beat b &) & wait %2; sleep 0.2");
        let (mut child, job) = beating(&temp, &line, &["a", "b"]);
        child.wait().unwrap();
        assert!(!all_ended(&temp, &["a"]), "control: they go on");
        drop(job);
        assert!(all_ended(&temp, &["a", "b"]));
    }

    /// Some programs leave the session on purpose, and some start others without our environment.
    #[cfg(target_os = "linux")]
    #[test]
    fn nobody_gets_away() {
        let temp = Temp::new();
        let line = format!(
            "{BEAT} setsid bash -c 'beat a' & env -i PATH=\"$PATH\" bash -c 'while true; do echo x >> b; sleep 0.05; done' & \
             sleep 0.3"
        );
        let (mut child, job) = beating(&temp, &line, &["a", "b"]);
        child.wait().unwrap();
        assert!(!all_ended(&temp, &["a"]), "control: they go on");
        job.unwrap().end();
        assert!(all_ended(&temp, &["a", "b"]));
    }

    #[test]
    fn ends_only_its_own() {
        let temp = Temp::new();
        let line = |file: &str| format!("{BEAT} beat {file}");
        let (mut one, first) = beating(&temp, &line("a"), &["a"]);
        let (mut two, second) = beating(&temp, &line("b"), &["b"]);
        drop(first);
        one.wait().unwrap();
        assert!(all_ended(&temp, &["a"]) && !all_ended(&temp, &["b"]));
        drop(second);
        two.wait().unwrap();
        assert!(all_ended(&temp, &["b"]));
    }

    #[test]
    fn what_is_let_go_lives_on_and_what_is_not_ends() {
        let temp = Temp::new();
        let line = |file: &str| format!("{BEAT} beat {file} & sleep 0.2");
        let (mut one, kept) = beating_by(Job::start_apart, &temp, &line("a"), &["a"]);
        let (mut two, dropped) = beating_by(Job::start_apart, &temp, &line("b"), &["b"]);
        one.wait().unwrap();
        two.wait().unwrap();
        kept.unwrap().let_go();
        drop(dropped);
        let (a, b) = (all_ended(&temp, &["a"]), all_ended(&temp, &["b"]));
        // The test ends what it left behind.
        temp.write("stop", "");
        assert!(!a && b);
    }

    /// This test starts itself again as the program that ends.
    #[test]
    fn what_is_let_go_outlives_the_program_that_started_it() {
        const INSIDE: &str = "NOVIFEX_TEST_LET_GO";
        let line = |file: &str| format!("{BEAT} beat {file} & sleep 0.2");
        if let Some(folder) = std::env::var_os(INSIDE) {
            super::die_with_me();
            let temp = Temp::at(folder.into());
            let (mut child, job) = beating_by(Job::start_apart, &temp, &line("a"), &["a"]);
            child.wait().unwrap();
            job.unwrap().let_go();
            std::mem::forget(beating(&temp, &line("b"), &["b"]));
            std::process::exit(0);
        }
        let temp = Temp::new();
        let name = "exec::job::tests::what_is_let_go_outlives_the_program_that_started_it";
        let done = Command::new(std::env::current_exe().unwrap())
            .args([name, "--exact", "--test-threads=1"])
            .env(INSIDE, temp.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let (a, b) = (all_ended(&temp, &["a"]), all_ended(&temp, &["b"]));
        temp.write("stop", "");
        assert!(done.unwrap().success());
        assert!(
            !a,
            "the program that was let go ended with the one that started it"
        );
        assert!(b, "the other one did not");
    }
}
