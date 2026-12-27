//! A program that stays open and talks with us in lines, such as another agent.

use super::job::Job;
use super::writes::Writes;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A longer line than this is not a message.
const LONGEST: u64 = 32 << 20;
/// Kept of what it prints as errors.
const COMPLAINTS: usize = 4 << 10;

/// It ends with everything it started as soon as this is dropped.
pub struct Program {
    child: Child,
    job: Option<Job>,
    /// Gone when the program should read no more.
    words: Option<Sender<String>>,
    complaints: Arc<Mutex<Vec<u8>>>,
    /// Bytes of its output and its errors that have arrived.
    printed: Arc<AtomicU64>,
}

impl Program {
    /// `more` is added to its environment. `on` gets each line that it prints, and `None` when nothing more can come. It
    /// returns false when nobody listens.
    pub fn start(
        file: &Path,
        arguments: &[String],
        more: &[(&str, &str)],
        folder: &Path,
        on: impl Fn(Option<String>) -> bool + Send + 'static,
    ) -> Result<Self, String> {
        let mut command = Command::new(file);
        command
            .args(arguments)
            .current_dir(folder)
            .env("NOVIFEX_INSIDE", "1")
            .envs(more.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let (mut child, job) = Job::start(&mut command).map_err(|e| e.to_string())?;
        let (mut stdin, stdout, mut stderr) = (
            child.stdin.take().ok_or("no input")?,
            child.stdout.take().ok_or("no output")?,
            child.stderr.take().ok_or("no errors")?,
        );
        let printed = Arc::new(AtomicU64::new(0));
        let (out, err) = (Arc::clone(&printed), Arc::clone(&printed));
        let complaints = Arc::new(Mutex::new(Vec::new()));
        let heard = Arc::clone(&complaints);
        let errors = std::thread::spawn(move || {
            let mut some = [0; 1 << 10];
            // It would stand still if nobody emptied this pipe.
            while let Ok(n @ 1..) = stderr.read(&mut some) {
                err.fetch_add(n as u64, Ordering::Relaxed);
                let mut all = heard.lock().expect("nothing panics with it locked");
                all.extend_from_slice(&some[..n]);
                let extra = all.len().saturating_sub(COMPLAINTS);
                all.drain(..extra);
            }
        });
        std::thread::spawn(move || {
            let mut from = BufReader::new(stdout);
            loop {
                let mut line = Vec::new();
                // Bytes, because one letter that is not UTF-8 must not end the conversation.
                let read = (&mut from).take(LONGEST).read_until(b'\n', &mut line);
                if !matches!(read, Ok(1..)) {
                    break;
                }
                out.fetch_add(line.len() as u64, Ordering::Relaxed);
                let line = String::from_utf8_lossy(&line).trim().to_string();
                if !line.is_empty() && !on(Some(line)) {
                    return;
                }
            }
            // Its last words often say why. Something that it left behind can keep this pipe open.
            let since = Instant::now();
            while !errors.is_finished() && since.elapsed() < Duration::from_millis(300) {
                std::thread::sleep(Duration::from_millis(5));
            }
            on(None);
        });
        let (words, said) = channel::<String>();
        std::thread::spawn(move || {
            // A thread of its own, because a program that does not read would hold us up.
            for line in said {
                if stdin.write_all(line.as_bytes()).is_err() || stdin.flush().is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            job,
            words: Some(words),
            complaints,
            printed,
        })
    }

    /// Runs a quick question such as "--version". Returns the exit code and what it printed.
    pub fn ask(
        file: &Path,
        arguments: &[&str],
        folder: &Path,
        patience: Duration,
    ) -> Result<(i32, String), String> {
        let arguments: Vec<String> = arguments.iter().map(|a| a.to_string()).collect();
        let (tell, heard) = channel();
        let mut program = Self::start(file, &arguments, &[], folder, move |line| {
            tell.send(line).is_ok()
        })?;
        program.words = None;
        let since = Instant::now();
        let mut all = String::new();
        let late = "It did not answer in time.";
        while let Some(line) = heard
            .recv_timeout(patience.saturating_sub(since.elapsed()))
            .map_err(|_| late)?
        {
            all.push_str(&line);
            all.push('\n');
        }
        let code = program.wait(patience.saturating_sub(since.elapsed()));
        Ok((code.ok_or(late)?, all))
    }

    /// Says these lines and listens until `pick` finds what it looks for.
    pub fn ask_lines<T>(
        file: &Path,
        arguments: &[String],
        lines: &[String],
        folder: &Path,
        patience: Duration,
        pick: impl Fn(&str) -> Option<T>,
    ) -> Option<T> {
        let (tell, heard) = channel();
        let program = Self::start(file, arguments, &[], folder, move |line| {
            tell.send(line).is_ok()
        })
        .ok()?;
        lines.iter().for_each(|line| program.say(line.clone()));
        let since = Instant::now();
        loop {
            let left = patience.saturating_sub(since.elapsed());
            let line = heard.recv_timeout(left).ok()??;
            if let Some(found) = pick(&line) {
                return Some(found);
            }
        }
    }

    /// To be called many times a second, so that `writes` knows when it and what it started wrote something.
    pub fn watch(&self, writes: &mut Writes) {
        writes.look(self.job.as_ref(), self.printed.load(Ordering::Relaxed));
    }

    pub fn say(&self, mut line: String) {
        line.push('\n');
        if let Some(words) = &self.words {
            let _ = words.send(line);
        }
    }

    /// Lets it end by itself, so that it can write down what it has to, but not for long.
    pub fn close(&mut self, patience: Duration) {
        self.words = None;
        self.wait(patience);
    }

    /// Its exit code, if it ends in time.
    pub fn wait(&mut self, patience: Duration) -> Option<i32> {
        let since = Instant::now();
        loop {
            if let Ok(Some(status)) = self.child.try_wait() {
                return status.code();
            }
            if since.elapsed() > patience {
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The end of what it printed as errors.
    pub fn complaints(&self) -> String {
        let all = self
            .complaints
            .lock()
            .expect("nothing panics with it locked");
        String::from_utf8_lossy(&all).into_owned()
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        if let Some(job) = &self.job {
            job.end();
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Temp;
    use std::sync::mpsc::Receiver;

    fn node(temp: &Temp, script: &str) -> (Program, Receiver<Option<String>>) {
        temp.write("a.mjs", script);
        let (tell, heard) = channel();
        let program = Program::start(
            "node".as_ref(),
            &["a.mjs".into()],
            &[],
            temp.path(),
            move |line| tell.send(line).is_ok(),
        );
        (program.unwrap(), heard)
    }

    fn next(heard: &Receiver<Option<String>>) -> Option<String> {
        heard.recv_timeout(Duration::from_secs(20)).unwrap()
    }

    #[test]
    fn talks_in_lines_and_keeps_the_errors_apart() {
        let temp = Temp::new();
        let (mut program, heard) = node(
            &temp,
            "process.stdout.write(Buffer.from([0xff, 0x41, 10, 10]))
             console.error('oh')
             process.stdin.on('data', (d) => console.log('you said ' + d)).on('end', () => process.exit(3))",
        );
        assert_eq!(next(&heard).as_deref(), Some("\u{fffd}A"));
        program.say("ha".into());
        assert_eq!(next(&heard).as_deref(), Some("you said ha"));
        program.close(Duration::from_secs(20));
        assert_eq!(next(&heard), None);
        assert_eq!(program.wait(Duration::ZERO), Some(3));
        assert_eq!(program.complaints().trim(), "oh");
    }

    #[test]
    fn ends_with_its_children_and_never_waits_for_a_program_that_does_not_read() {
        let temp = Temp::new();
        let (program, heard) = node(
            &temp,
            "import { spawn } from 'node:child_process'
             import { writeFileSync } from 'node:fs'
             spawn(process.execPath, ['-e', 'setInterval(() => require(\"fs\").writeFileSync(\"beat\", String(Date.now())), 50)'], { stdio: 'ignore' })
             console.log('up'); setInterval(() => {}, 1000)",
        );
        assert_eq!(next(&heard).as_deref(), Some("up"));
        while !temp.path().join("beat").exists() {
            std::thread::sleep(Duration::from_millis(20));
        }
        let since = Instant::now();
        program.say("x".repeat(4 << 20));
        drop(program);
        assert!(since.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(150));
        let last = temp.read("beat");
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(temp.read("beat"), last, "the child still runs");
    }
}
