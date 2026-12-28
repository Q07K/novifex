//! A browser of the family of Chromium that runs beside the app without a window, and the way to speak with it: the
//! DevTools protocol through two pipes. No port is open, so no other program can give it orders. When the pipes close, it
//! ends, also if the app crashed.

use super::Answer;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use tauri::async_runtime::{Sender, channel};

/// What it leaves out of a browser that people start themselves. Nothing here takes away a protection.
const FLAGS: [&str; 13] = [
    "--headless=new",
    "--no-first-run",
    "--no-default-browser-check",
    // It would ask hosts of its own maker, through our gate.
    "--disable-background-networking",
    "--disable-component-update",
    "--disable-sync",
    "--disable-breakpad",
    // These three it asks all the same, for updates and for who is signed in. The browser itself refuses to use this port.
    "--component-updater=url-source=http://127.0.0.1:1/",
    "--apps-gallery-update-url=http://127.0.0.1:1/",
    "--gaia-url=http://127.0.0.1:1",
    // A page that comes back out of memory asks nobody, so nobody could say whether it may. And one that is loaded before
    // anybody wants it is not ours yet. The last one asks its maker for the time.
    "--disable-features=BackForwardCache,Prerender2,Translate,MediaRouter,OptimizationHints,NetworkTimeServiceQuerying",
    // Without these, the system may ask the person for the password of their key ring.
    "--password-store=basic",
    "--use-mock-keychain",
];

pub const GONE: &str = "The browser ended.";

/// Something that happened. `session` says in which page, or is empty.
pub struct Message {
    pub session: String,
    pub method: String,
    pub params: Value,
}

pub struct Browser {
    /// Goes to a thread of its own, because a pipe that is full holds up whoever writes.
    say: mpsc::Sender<String>,
    /// Those who wait for an answer, or `None` once it has ended.
    asked: Mutex<Option<HashMap<u64, Sender<Answer<Value>>>>>,
    count: AtomicU64,
}

impl Browser {
    pub fn is_running(&self) -> bool {
        self.waiting(|asked| asked.is_some())
    }

    fn waiting<T>(
        &self,
        work: impl FnOnce(&mut Option<HashMap<u64, Sender<Answer<Value>>>>) -> T,
    ) -> T {
        let mut asked = self
            .asked
            .lock()
            .expect("nothing panics while it holds this");
        work(&mut asked)
    }

    fn send(&self, number: u64, session: &str, method: &str, params: &Value) {
        let mut line = json!({ "id": number, "method": method, "params": params });
        if !session.is_empty() {
            line["sessionId"] = session.into();
        }
        // Nobody is left to hear it if this fails, and whoever waits gets to know that.
        let _ = self.say.send(line.to_string());
    }

    /// An order that nobody waits for. Orders arrive one after the other.
    pub fn tell(&self, session: &str, method: &str, params: &Value) {
        let number = self.count.fetch_add(1, Ordering::Relaxed);
        self.send(number, session, method, params);
    }

    /// An error is what the protocol said, as JSON.
    pub async fn ask(&self, session: &str, method: &str, params: Value) -> Answer<Value> {
        let number = self.count.fetch_add(1, Ordering::Relaxed);
        let (done, mut answer) = channel(1);
        let runs = self.waiting(|asked| {
            asked.as_mut().is_some_and(|asked| {
                asked.insert(number, done);
                true
            })
        });
        if !runs {
            return Err(GONE.into());
        }
        self.send(number, session, method, &params);
        answer.recv().await.unwrap_or_else(|| Err(GONE.into()))
    }

    fn answered(&self, number: u64, mut line: Value) {
        let waits = self.waiting(|asked| asked.as_mut().and_then(|asked| asked.remove(&number)));
        let Some(waits) = waits else { return };
        let _ = waits.try_send(match line.get_mut("error") {
            Some(error) => Err(error.to_string()),
            None => Ok(line["result"].take()),
        });
    }
}

/// Starts it. `hear` gets what happens there, on a thread of its own, and `ended` runs when it is over. It goes on for as
/// long as somebody holds what this gives. Only one can use `folder`, so this first waits until `alone` is free.
pub fn start(
    program: PathBuf,
    folder: PathBuf,
    flags: Vec<String>,
    alone: &'static Mutex<()>,
    hear: impl Fn(&Arc<Browser>, Message) + Send + 'static,
    ended: impl FnOnce() + Send + 'static,
) -> io::Result<Arc<Browser>> {
    let (made, wait) = mpsc::channel();
    thread::spawn(move || {
        let _alone = alone.lock().unwrap_or_else(|broken| broken.into_inner());
        let (mut child, to, from) = match launch(&program, &folder, &flags) {
            Ok(all) => all,
            Err(error) => {
                let _ = made.send(Err(error));
                return;
            }
        };
        let (say, lines) = mpsc::channel();
        let browser = Arc::new(Browser {
            say,
            asked: Mutex::new(Some(HashMap::new())),
            count: AtomicU64::new(1),
        });
        thread::spawn(move || write(to, &lines));
        // Whoever closes the last page must be able to end it, so it is not held here.
        let seen = Arc::downgrade(&browser);
        let _ = made.send(Ok(browser));
        read(from, |line| {
            let Some(browser) = seen.upgrade() else {
                return;
            };
            take(&browser, line, &hear);
        });
        if let Some(browser) = seen.upgrade() {
            browser.waiting(Option::take);
        }
        ended();
        let _ = child.wait();
    });
    wait.recv().map_err(io::Error::other)?
}

fn take(browser: &Arc<Browser>, mut line: Value, hear: &impl Fn(&Arc<Browser>, Message)) {
    if let Some(number) = line["id"].as_u64() {
        return browser.answered(number, line);
    }
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    hear(
        browser,
        Message {
            session: text(&line["sessionId"]),
            method: text(&line["method"]),
            params: line["params"].take(),
        },
    );
}

fn write(mut to: impl Write, lines: &mpsc::Receiver<String>) {
    for line in lines {
        let sent = to
            .write_all(line.as_bytes())
            .and_then(|()| to.write_all(&[0]));
        if sent.is_err() {
            return;
        }
    }
}

/// Until it has nothing more to say.
fn read(from: impl io::Read, mut each: impl FnMut(Value)) {
    let mut from = BufReader::with_capacity(1 << 16, from);
    let mut line = Vec::new();
    while matches!(from.read_until(0, &mut line), Ok(1..)) {
        if line.pop() != Some(0) {
            return;
        }
        if let Ok(line) = serde_json::from_slice(&line) {
            each(line);
        }
        line.clear();
    }
}

fn command(program: &Path, folder: &Path, flags: &[String]) -> Command {
    let mut command = Command::new(program);
    let mut place = std::ffi::OsString::from("--user-data-dir=");
    place.push(folder);
    command
        .args(FLAGS)
        .arg(place)
        .args(flags)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

type Launched = (Child, io::PipeWriter, io::PipeReader);

#[cfg(unix)]
fn launch(program: &Path, folder: &Path, flags: &[String]) -> io::Result<Launched> {
    use std::os::fd::AsRawFd;
    use std::os::unix::process::CommandExt;
    let (orders, to) = io::pipe()?;
    let (from, news) = io::pipe()?;
    let ends = [orders.as_raw_fd(), news.as_raw_fd()];
    let mut command = command(program, folder, flags);
    command.arg("--remote-debugging-pipe").arg("about:blank");
    // SAFETY: only calls that are allowed between fork and exec. The two ends are open until the program has started.
    unsafe {
        command.pre_exec(move || {
            // One of them may already have the number that the other one has to get.
            let mut high = [0; 2];
            for (high, end) in high.iter_mut().zip(ends) {
                *high = libc::fcntl(end, libc::F_DUPFD_CLOEXEC, 10);
                if *high < 0 {
                    return Err(io::Error::last_os_error());
                }
            }
            // It reads from 3 and writes to 4.
            for (place, high) in (3..).zip(high) {
                if libc::dup2(high, place) < 0 {
                    return Err(io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
    Ok((command.spawn()?, to, from))
}

#[cfg(windows)]
fn launch(program: &Path, folder: &Path, flags: &[String]) -> io::Result<Launched> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
    let (orders, to) = io::pipe()?;
    let (from, news) = io::pipe()?;
    let ends = [orders.as_raw_handle(), news.as_raw_handle()];
    for end in ends {
        // SAFETY: the handle is open until the end of this function.
        if unsafe { SetHandleInformation(end, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) } == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    let [orders_end, news_end] = ends.map(|end| end as usize);
    let child = command(program, folder, flags)
        .arg("--remote-debugging-pipe")
        .arg(format!(
            "--remote-debugging-io-pipes={orders_end},{news_end}"
        ))
        .arg("about:blank")
        .spawn()?;
    Ok((child, to, from))
}

/// One that the person has installed.
pub fn program() -> Option<PathBuf> {
    places().into_iter().find(|place| place.is_file())
}

#[cfg(target_os = "linux")]
fn places() -> Vec<PathBuf> {
    const NAMES: [&str; 6] = [
        "google-chrome-stable",
        "google-chrome",
        "chromium",
        "chromium-browser",
        "microsoft-edge-stable",
        "microsoft-edge",
    ];
    let path = std::env::var_os("PATH").unwrap_or_default();
    let folders: Vec<_> = std::env::split_paths(&path).collect();
    let all = NAMES
        .iter()
        .flat_map(|name| folders.iter().map(move |folder| folder.join(name)));
    all.collect()
}

#[cfg(target_os = "macos")]
fn places() -> Vec<PathBuf> {
    const NAMES: [&str; 3] = ["Google Chrome", "Chromium", "Microsoft Edge"];
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let roots = [Some(PathBuf::from("/")), home];
    let all = NAMES.iter().flat_map(|name| {
        let inside = format!("Applications/{name}.app/Contents/MacOS/{name}");
        roots
            .iter()
            .flatten()
            .map(move |root| root.join(&inside))
            .collect::<Vec<_>>()
    });
    all.collect()
}

#[cfg(windows)]
fn places() -> Vec<PathBuf> {
    let roots = ["ProgramFiles(x86)", "ProgramFiles"].map(std::env::var_os);
    let roots = roots.into_iter().flatten().map(PathBuf::from);
    roots
        .map(|root| root.join("Microsoft/Edge/Application/msedge.exe"))
        .collect()
}
