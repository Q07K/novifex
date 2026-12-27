//! Starts the command line program, which holds the engine, and carries lines between it and the windows.

use crate::job::Job;
use novifex_wire::{Command as Do, ENDING, Order};
use serde_json::json;
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State, Webview};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// An engine that keeps ending is not started again and again.
const TRIES: usize = 3;
const WITHIN: Duration = Duration::from_secs(60);
/// The last words of the engine, for the person when it ends by itself.
const LAST_WORDS: usize = 20;

#[derive(Default)]
pub struct Engine(Mutex<Running>);

#[derive(Default)]
struct Running {
    /// See `queue`. Without it, the engine is not running.
    orders: Option<Sender<String>>,
    child: Option<Child>,
    job: Option<Job>,
    /// Counts the engines, so that the reader of an old one cannot speak for the new one.
    turn: u32,
    starts: VecDeque<Instant>,
    /// When its last line came.
    heard: Option<Instant>,
    /// The app is closing.
    over: bool,
    /// One channel for each window, by its label.
    watchers: HashMap<String, Channel<String>>,
}

/// Lets a thread of its own write to the engine, which reads an order only when somebody takes what it writes itself.
/// Whoever waited for that with the lock in hand would keep the reader from taking it, for good. When the sender is gone,
/// the rest is written and the input closes.
fn queue(mut input: impl Write + Send + 'static) -> Sender<String> {
    let (orders, all) = channel::<String>();
    std::thread::spawn(move || {
        for order in all {
            let written = input.write_all(order.as_bytes());
            if written.and_then(|()| input.flush()).is_err() {
                // The engine is gone. Its reader tells the windows.
                return;
            }
        }
    });
    orders
}

impl Engine {
    /// The lock is held only for a moment, never while something waits for the engine.
    fn lock(&self) -> MutexGuard<'_, Running> {
        self.0
            .lock()
            .expect("nothing panics while it holds the engine")
    }

    /// Gives one window a line that does not come from the engine.
    pub fn say_to(&self, label: &str, line: &str) -> Result<(), String> {
        let running = self.lock();
        let watcher = running
            .watchers
            .get(label)
            .ok_or("There is no such window.")?;
        watcher.send(line.to_string()).map_err(|e| e.to_string())
    }

    fn tell(&self, line: String) -> Result<(), String> {
        let running = self.lock();
        let given = running.orders.as_ref().map(|orders| orders.send(line));
        let Some(Ok(())) = given else {
            return Err("The engine is not running.".into());
        };
        Ok(())
    }

    pub fn forget(&self, label: &str) {
        self.lock().watchers.remove(label);
    }
}

impl Running {
    fn say(&self, line: &str) {
        for watcher in self.watchers.values() {
            let _ = watcher.send(line.to_string());
        }
    }
}

/// `NOVIFEX_ENGINE`, or the program next to this one.
fn program() -> PathBuf {
    if let Some(path) = std::env::var_os("NOVIFEX_ENGINE") {
        return path.into();
    }
    let here = std::env::current_exe().unwrap_or_default();
    here.with_file_name(format!("novifex{}", std::env::consts::EXE_SUFFIX))
}

pub fn start(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<Engine>();
    let mut running = state.lock();
    if running.over {
        return Err("The app is closing.".into());
    }
    let now = Instant::now();
    running.starts.retain(|at| now.duration_since(*at) < WITHIN);
    if running.starts.len() >= TRIES {
        return Err(
            "The engine keeps ending. Restart Novifex, and report this if it happens again.".into(),
        );
    }
    running.starts.push_back(now);
    let program = program();
    let mut command = Command::new(&program);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, CREATE_NO_WINDOW);
    let mut child = command
        .arg("serve")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("The engine did not start ({}): {e}", program.display()))?;
    running.job = Job::around(&child);
    running.orders = child.stdin.take().map(queue);
    let (output, errors) = (child.stdout.take(), child.stderr.take());
    running.child = Some(child);
    running.turn += 1;
    let turn = running.turn;
    drop(running);

    let words = Arc::new(Mutex::new(VecDeque::new()));
    if let Some(errors) = errors {
        let words = Arc::clone(&words);
        std::thread::spawn(move || {
            for line in BufReader::new(errors).lines().map_while(Result::ok) {
                let mut words = words.lock().expect("nothing panics here");
                words.push_back(line);
                if words.len() > LAST_WORDS {
                    words.pop_front();
                }
            }
        });
    }
    let app = app.clone();
    std::thread::spawn(move || {
        for line in output
            .into_iter()
            .flat_map(|o| BufReader::new(o).lines())
            .map_while(Result::ok)
        {
            let engine = app.state::<Engine>();
            let mut running = engine.lock();
            running.heard = Some(Instant::now());
            running.say(&line);
        }
        let words: Vec<String> = words
            .lock()
            .expect("nothing panics here")
            .drain(..)
            .collect();
        ended(&app, turn, &words.join("\n"));
    });
    Ok(())
}

/// The engine is gone. Tells the windows and starts another one, unless the app is closing.
fn ended(app: &AppHandle, turn: u32, words: &str) {
    let engine = app.state::<Engine>();
    let child = {
        let mut running = engine.lock();
        if running.over || running.turn != turn {
            return;
        }
        running.orders = None;
        running.child.take()
    };
    if let Some(mut child) = child {
        let _ = child.wait();
    }
    let again = start(app);
    let why = again.as_ref().err().cloned().unwrap_or_default();
    let line = json!({ "engine": { "ended": words, "again": again.is_ok(), "why": why } });
    engine.lock().say(&line.to_string());
}

/// Lets the engine write everything down before the app ends. As long as it tells that it gets on, nobody cuts it off, or
/// files of the person would stay half put back.
pub fn stop(app: &AppHandle) {
    let engine = app.state::<Engine>();
    let child = {
        let mut running = engine.lock();
        running.over = true;
        // The engine stops its work and ends when its input closes.
        running.orders = None;
        running.child.take()
    };
    if let Some(mut child) = child {
        let since = Instant::now();
        while matches!(child.try_wait(), Ok(None)) {
            let last = engine.lock().heard.map_or(since, |heard| heard.max(since));
            if last.elapsed() > ENDING + Duration::from_secs(5) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = child.kill();
    }
}

/// From now on this window gets every line of the engine.
#[tauri::command]
pub fn watch(webview: Webview, engine: State<Engine>, lines: Channel<String>) {
    engine
        .lock()
        .watchers
        .insert(webview.label().to_string(), lines);
}

/// Gives the engine one order.
#[tauri::command]
pub fn tell(engine: State<Engine>, order: String) -> Result<(), String> {
    let order: Order = serde_json::from_str(&order).map_err(|e| e.to_string())?;
    if order.command == Do::Quit {
        return Err("Only the app ends the engine.".into());
    }
    let mut line = serde_json::to_string(&order).map_err(|e| e.to_string())?;
    line.push('\n');
    engine.tell(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn a_large_order_holds_up_nothing() {
        let (mut read, write) = std::io::pipe().unwrap();
        let engine = Engine::default();
        assert!(engine.tell("a\n".into()).is_err());
        engine.lock().orders = Some(queue(write));
        // Much more than fits into a pipe, and nobody reads yet.
        let large = "x".repeat(1 << 20) + "\n";
        for _ in 0..3 {
            engine.tell(large.clone()).unwrap();
        }
        engine.forget("app-0");
        // Closing loses nothing of it.
        engine.lock().orders = None;
        let mut all = String::new();
        read.read_to_string(&mut all).unwrap();
        assert!(all == large.repeat(3));
    }

    #[test]
    fn an_engine_that_is_gone_takes_no_orders() {
        let (read, write) = std::io::pipe().unwrap();
        let orders = queue(write);
        drop(read);
        let since = Instant::now();
        while orders.send("a\n".into()).is_ok() {
            assert!(since.elapsed() < Duration::from_secs(5));
        }
    }
}
