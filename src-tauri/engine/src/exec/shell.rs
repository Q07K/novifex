//! Running a command and reading what it prints.

use super::job::Job;
use super::writes::Writes;
use novifex_model::Stop;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Kept from the start and from the end of a long output.
const HEAD: usize = 60_000;
const TAIL: usize = 60_000;

/// The shell of this computer. Models know Unix commands best, so Git's bash wins over PowerShell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shell {
    Bash(PathBuf),
    PowerShell,
}

impl Shell {
    pub fn find() -> Self {
        if !cfg!(windows) {
            let usual = PathBuf::from("/bin/bash");
            let paths = std::env::var_os("PATH").unwrap_or_default();
            // Some systems have it elsewhere.
            let other = std::env::split_paths(&paths)
                .map(|dir| dir.join("bash"))
                .find(|file| !usual.is_file() && file.is_absolute() && file.is_file());
            return Self::Bash(other.unwrap_or(usual));
        }
        let from_git = std::env::var_os("PATH")
            .into_iter()
            .flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
            .find_map(|dir| {
                // git.exe is in Git\cmd or Git\bin, bash.exe is in Git\bin. C:\Windows\System32\bash.exe is something else.
                dir.join("git.exe")
                    .is_file()
                    .then(|| dir.parent().map(|git| git.join("bin/bash.exe")))
                    .flatten()
                    .filter(|b| b.is_file())
            });
        let usual =
            || Some(PathBuf::from(r"C:\Program Files\Git\bin\bash.exe")).filter(|b| b.is_file());
        from_git.or_else(usual).map_or(Self::PowerShell, Self::Bash)
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Bash(_) if cfg!(windows) => "bash (Git for Windows)",
            Self::Bash(_) => "bash",
            Self::PowerShell => "Windows PowerShell 5.1",
        }
    }

    /// What runs one line in it.
    pub fn command(&self, line: &str) -> Command {
        match self {
            Self::Bash(path) => {
                let mut c = Command::new(path);
                c.args(["-c", line]);
                c
            }
            Self::PowerShell => {
                let mut c = Command::new("powershell.exe");
                let line = format!(
                    "[Console]::OutputEncoding=[Text.Encoding]::UTF8; {line}\nif ($LASTEXITCODE) {{ exit $LASTEXITCODE }}"
                );
                c.args([
                    "-NoLogo",
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    &line,
                ]);
                c
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran {
    /// `None` if it was stopped or took too long.
    pub code: Option<i32>,
    pub output: String,
    pub late: bool,
    pub writes: Writes,
}

/// Names of variables that usually hold a password or key.
pub fn is_secret(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    let ends = ["_KEY", "_PASS", "_PWD", "_AUTH", "_PAT", "_DSN"];
    ends.iter().any(|end| name.ends_with(end))
        || [
            "TOKEN",
            "SECRET",
            "PASSWORD",
            "PASSWD",
            "PASSPHRASE",
            "AUTH_CONFIG",
            "API_KEY",
            "APIKEY",
            "ACCESS_KEY",
            "PRIVATE_KEY",
            "CREDENTIAL",
            "DATABASE_URL",
            "CONNECTION_STRING",
        ]
        .iter()
        .any(|w| name.contains(w))
}

/// An address with a password in it: `scheme://name:password@host`, or with a long key in place of the name.
pub fn has_password(value: &str) -> bool {
    value.split("://").skip(1).any(|rest| {
        let place = rest.split(['/', '?', '#']).next().unwrap_or(rest);
        let login = place.rsplit_once('@').map_or("", |(login, _)| login);
        login
            .split_once(':')
            .map_or(login.len() >= 20, |(_, word)| !word.is_empty())
    })
}

/// Takes the variables that hold a password or key away from a program that the agent starts.
pub fn keep_secrets(command: &mut Command) {
    for (name, value) in std::env::vars_os() {
        if is_secret(&name.to_string_lossy()) || has_password(&value.to_string_lossy()) {
            command.env_remove(name);
        }
    }
}

#[derive(Default)]
struct Output {
    head: Vec<u8>,
    tail: Vec<u8>,
    skipped: usize,
}

impl Output {
    fn take(&mut self, bytes: &[u8]) {
        let first = bytes.len().min(HEAD - self.head.len());
        self.head.extend_from_slice(&bytes[..first]);
        self.tail.extend_from_slice(&bytes[first..]);
        if self.tail.len() > 2 * TAIL {
            let extra = self.tail.len() - TAIL;
            self.tail.drain(..extra);
            self.skipped += extra;
        }
    }

    /// Bytes that have arrived.
    fn size(&self) -> u64 {
        (self.head.len() + self.skipped + self.tail.len()) as u64
    }

    fn text(&self) -> String {
        let mut text = decode(&self.head);
        if self.skipped > 0 {
            text.push_str(&format!("\n[… {} bytes left out …]\n", self.skipped));
        }
        text.push_str(&decode(&self.tail));
        text.replace("\r\n", "\n")
    }
}

/// Runs one line in the shell, with standard output and errors in the order they were printed.
/// `on` gets new output about four times a second.
pub fn run(
    shell: &Shell,
    line: &str,
    folder: &Path,
    limit: Duration,
    stop: &Stop,
    on: &mut dyn FnMut(&str),
) -> Result<Ran, String> {
    let fail = |e: std::io::Error| format!("Cannot start the command: {e}");
    let (mut from, to) = std::io::pipe().map_err(fail)?;
    let mut command = shell.command(line);
    keep_secrets(&mut command);
    command
        .current_dir(folder)
        .envs([
            ("NO_COLOR", "1"),
            ("PAGER", "cat"),
            ("GIT_PAGER", "cat"),
            ("GIT_TERMINAL_PROMPT", "0"),
        ])
        .envs([
            ("PYTHONUTF8", "1"),
            ("PYTHONIOENCODING", "utf-8"),
            ("NOVIFEX_INSIDE", "1"),
        ])
        .stdin(Stdio::null())
        .stdout(to.try_clone().map_err(fail)?)
        .stderr(to);
    let mut writes = Writes::default();
    writes.begin();
    let (mut child, job) = Job::start(&mut command).map_err(fail)?;
    // The command keeps our end of the pipe open until it is dropped.
    drop(command);
    let output = Arc::new(Mutex::new(Output::default()));
    let filled = Arc::clone(&output);
    let reader = std::thread::spawn(move || {
        let mut some = [0; 16 << 10];
        while let Ok(n @ 1..) = from.read(&mut some) {
            filled
                .lock()
                .expect("nothing panics with the output locked")
                .take(&some[..n]);
        }
    });
    let started = Instant::now();
    let mut late = false;
    let mut shown = 0;
    let mut show = |on: &mut dyn FnMut(&str)| {
        let text = output
            .lock()
            .expect("nothing panics with the output locked")
            .text();
        if text.len() > shown && text.is_char_boundary(shown) {
            on(&text[shown..]);
            shown = text.len();
        }
    };
    let size = || {
        let output = output.lock();
        output
            .expect("nothing panics with the output locked")
            .size()
    };
    let mut told = Instant::now();
    let code = loop {
        writes.look(job.as_ref(), size());
        if let Some(status) = child.try_wait().map_err(fail)? {
            break status.code();
        }
        late = started.elapsed() > limit;
        if late || stop.pressed() {
            break None;
        }
        if told.elapsed() > Duration::from_millis(250) {
            told = Instant::now();
            show(on);
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    if code.is_none() {
        if let Some(job) = &job {
            job.end();
        }
        let _ = child.kill();
        let _ = child.wait();
    }
    writes.look(job.as_ref(), size());
    // A program left running in the background keeps the pipe open. Do not wait for it forever.
    let patience = Instant::now();
    while !reader.is_finished() && patience.elapsed() < Duration::from_millis(500) {
        std::thread::sleep(Duration::from_millis(5));
    }
    show(on);
    let output = output
        .lock()
        .expect("nothing panics with the output locked")
        .text();
    Ok(Ran {
        code,
        output,
        late,
        writes,
    })
}

/// Many Windows programs still print in the code page of the country.
pub fn decode(bytes: &[u8]) -> String {
    #[cfg(windows)]
    if std::str::from_utf8(bytes).is_err_and(|e| e.error_len().is_some())
        && let Some(text) = from_code_page(bytes)
    {
        return text;
    }
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(windows)]
fn from_code_page(bytes: &[u8]) -> Option<String> {
    use windows_sys::Win32::Globalization::{CP_OEMCP, MB_ERR_INVALID_CHARS, MultiByteToWideChar};
    let length = i32::try_from(bytes.len()).ok()?;
    // SAFETY: the first call only measures; the second writes at most `wide.len()` units into `wide`.
    unsafe {
        let units = MultiByteToWideChar(
            CP_OEMCP,
            MB_ERR_INVALID_CHARS,
            bytes.as_ptr(),
            length,
            std::ptr::null_mut(),
            0,
        );
        let mut wide = vec![0; usize::try_from(units).ok().filter(|n| *n > 0)?];
        MultiByteToWideChar(
            CP_OEMCP,
            MB_ERR_INVALID_CHARS,
            bytes.as_ptr(),
            length,
            wide.as_mut_ptr(),
            units,
        );
        Some(String::from_utf16_lossy(&wide))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Temp;

    fn go(line: &str, limit: u64, stop: &Stop) -> Ran {
        let temp = Temp::new();
        run(
            &Shell::find(),
            line,
            temp.path(),
            Duration::from_secs(limit),
            stop,
            &mut |_| {},
        )
        .unwrap()
    }

    #[test]
    fn returns_the_output_and_the_code() {
        let ran = go("echo one; echo two 1>&2; exit 3", 20, &Stop::default());
        assert_eq!(
            (ran.code, ran.output.as_str(), ran.late),
            (Some(3), "one\ntwo\n", false)
        );
    }

    #[test]
    fn ends_late_and_stopped_commands_with_their_children() {
        let since = Instant::now();
        let ran = go("echo start; sleep 30 & sleep 30", 1, &Stop::default());
        assert!(ran.late && ran.code.is_none() && ran.output.starts_with("start"));
        let stop = Stop::default();
        stop.press();
        assert_eq!(go("sleep 30", 60, &stop).code, None);
        assert!(since.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_long_output_keeps_its_start_and_its_end() {
        let mut out = Output::default();
        out.take(b"first\n");
        (0..200).for_each(|_| out.take(&[b'x'; 2000]));
        out.take(b"\nlast");
        let text = out.text();
        assert!(
            text.starts_with("first\n")
                && text.ends_with("\nlast")
                && text.contains("left out")
                && text.len() < 200_000
        );
    }

    #[test]
    fn commands_do_not_get_keys() {
        assert!(
            is_secret("OPENAI_API_KEY")
                && is_secret("github_token")
                && !is_secret("PATH")
                && !is_secret("KEYBOARD")
        );
    }
}
