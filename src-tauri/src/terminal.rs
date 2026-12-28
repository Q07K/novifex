//! Terminals: shells of the person, each in a tab of the app.
//!
//! A shell lives as long as its tab, not as long as the page that shows it: the page may load again, or the tab may go to
//! another window. Each has three threads: one reads, one writes, and one waits for its end and looks whether something
//! runs in it. A shell can do whatever the person can, so only our own windows may come near one, and only the page that
//! has it on the screen.

#[cfg(windows)]
mod clipboard;
mod kept;
#[cfg(windows)]
mod pty;
mod screen;
#[cfg(windows)]
mod shells;
#[cfg(unix)]
mod unix;

use crate::windows::OURS;
use pty::Pty;
use screen::{Event, Screen, Viewer};
use serde::Serialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{Manager, State, Webview, Window, WindowEvent};
#[cfg(unix)]
use unix::{clipboard, pty, shells};

/// Columns and rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub columns: u16,
    pub rows: u16,
}

const MOST: usize = 32;
/// How often somebody looks whether something runs in a shell.
const LOOK: Duration = Duration::from_millis(250);
/// Programs that are told to end may save something. Then they are ended.
const LAST: Duration = Duration::from_secs(1);
/// A tab may be on its way to another window while its own closes. The page there needs a moment to load.
const MOVE: Duration = Duration::from_secs(5);

struct Terminal {
    /// Its id, such as "pwsh" or "bash", see `Shell::id`.
    shell: &'static str,
    /// Of how many programs the shell itself is made.
    parts: u32,
    pty: Pty,
    screen: Screen,
    typed: Sender<String>,
    about: Mutex<About>,
}

struct About {
    /// The label of its window.
    owner: String,
    size: Size,
    /// A line was typed.
    used: bool,
}

/// All terminals, by the id that their tab gave them.
#[derive(Default)]
pub struct Terminals {
    all: Mutex<HashMap<String, Arc<Terminal>>>,
    /// Starting one takes a while, and nothing else should wait for that. But the same one must not start twice.
    starting: Mutex<()>,
    /// What the person and the model call them. No number comes twice, because a yes may be for a number.
    numbers: Mutex<HashMap<String, usize>>,
}

/// What the page wants to show.
struct Wanted<'a> {
    id: &'a str,
    folder: &'a str,
    /// The best one if it is empty, or if there is no such shell any more.
    shell: &'a str,
    size: Size,
    from: u64,
}

/// The answer to it. The bytes `from` to `until` were printed before, for the size in `columns` and `rows`.
#[derive(Debug, Serialize)]
pub struct Opened {
    number: usize,
    shell: &'static str,
    from: u64,
    until: u64,
    /// It was there already.
    again: bool,
    columns: u16,
    rows: u16,
    /// The number of this Windows, or 0 elsewhere. Its console behaves a little differently from one to the next.
    build: u32,
}

/// Finds out whether something runs in a shell: more programs than right after it has started. That is one or two, and
/// more if the person starts others in a profile.
#[derive(Default)]
struct Work {
    /// Of how many programs the shell itself is made. It may still be starting them when the first line is typed.
    parts: u32,
    /// Without anything at work. 0 while it is not known.
    rest: u32,
    last: u32,
    same: u32,
    more: u32,
}

impl Work {
    /// Is told the number of programs every `LOOK`. `used`: something was typed that may run.
    fn is_busy(&mut self, count: u32, used: bool) -> bool {
        self.same = if count == self.last { self.same + 1 } else { 0 };
        self.last = count;
        if self.rest == 0 {
            if self.same < 4 && !used {
                return false;
            }
            // If a line was typed so soon, nobody can say what of this belongs to the start.
            self.rest = if used { self.parts } else { count };
        }
        self.rest = self.rest.min(count).max(self.parts);
        // A prompt may ask git something every time. That is over before the second look.
        self.more = if count > self.rest { self.more + 1 } else { 0 };
        self.more > 1
    }
}

/// Lets a thread of its own type, because the pipe is full when a program does not read.
fn type_all(mut input: File, typed: Receiver<String>) {
    for text in typed {
        if input.write_all(text.as_bytes()).is_err() {
            return;
        }
    }
}

impl Terminal {
    fn start(owner: &str, wanted: &Wanted, viewer: Viewer) -> Result<Arc<Self>, String> {
        let folder = Path::new(wanted.folder);
        if !folder.is_absolute() || !folder.is_dir() {
            return Err(format!("{} is not a folder.", wanted.folder));
        }
        let mut all = shells::all();
        let at = all.iter().position(|shell| shell.id() == wanted.shell);
        if all.is_empty() {
            return Err(shells::NONE.into());
        }
        let shell = all.swap_remove(at.unwrap_or(0));
        let (pty, input, output) = shell
            .start(wanted.folder, wanted.size)
            .map_err(|e| format!("The shell did not start: {e}"))?;
        let (typed, all_typed) = channel();
        let terminal = Arc::new(Self {
            shell: shell.id(),
            parts: shell.parts(),
            pty,
            screen: Screen::default(),
            typed,
            about: Mutex::new(About {
                owner: owner.into(),
                size: wanted.size,
                used: false,
            }),
        });
        terminal.screen.show(0, viewer);
        std::thread::spawn(move || type_all(input, all_typed));
        let reader = std::thread::spawn({
            let terminal = Arc::clone(&terminal);
            move || terminal.screen.read(output)
        });
        std::thread::spawn({
            let terminal = Arc::clone(&terminal);
            move || {
                let code = terminal.watch();
                let _ = reader.join();
                terminal.screen.end(code);
                terminal.watch_rest();
            }
        });
        Ok(terminal)
    }

    fn about(&self) -> MutexGuard<'_, About> {
        self.about
            .lock()
            .expect("nothing panics while it holds this")
    }

    /// The names of the programs in it, each one once. The shell is none of them, and bash is there once more for each job.
    fn programs(&self) -> Vec<String> {
        let mut names = self.pty.names();
        let shell = format!("{}{}", self.shell, std::env::consts::EXE_SUFFIX);
        // conhost.exe is the console of a window that was opened from here.
        let is_theirs = |name: &str| ![shell.as_str(), "conhost.exe"].contains(&name);
        names.retain(|name| is_theirs(&name.to_lowercase()));
        names.sort();
        names.dedup();
        names
    }

    /// Until the shell ends or its tab is closed. The console ends then, and the programs in it. Gives the code of the shell.
    fn watch(&self) -> i32 {
        let mut work = Work {
            parts: self.parts,
            ..Work::default()
        };
        let code = loop {
            if let Some(code) = self.pty.wait(LOOK) {
                break code;
            }
            if self.screen.is_over() {
                break 0;
            }
            let used = self.about().used;
            let busy = work.is_busy(self.pty.count(), used);
            self.screen.set_busy(busy);
        };
        // A program may take its time to end, and whoever reads waits for it. Older versions of Windows wait in here, too.
        std::thread::scope(|both| {
            both.spawn(|| self.pty.close_console());
            if self.screen.is_over() {
                self.end_soon();
            }
        });
        // Windows writes its own codes as negative numbers, and so does every shell.
        code.cast_signed()
    }

    /// Programs with a window of their own go on without the shell until the tab is closed.
    fn watch_rest(&self) {
        loop {
            let busy = self.pty.count() > 0;
            self.screen.set_busy(busy);
            if self
                .screen
                .over_within(if busy { LOOK } else { Duration::MAX })
            {
                break;
            }
        }
        self.end_soon();
    }

    fn end_soon(&self) {
        for _ in 0..LAST.as_millis() / LOOK.as_millis() {
            if self.pty.count() == 0 {
                return;
            }
            std::thread::sleep(LOOK);
        }
        self.pty.end();
    }
}

impl Terminals {
    fn all(&self) -> MutexGuard<'_, HashMap<String, Arc<Terminal>>> {
        self.all.lock().expect("nothing panics while it holds this")
    }

    /// The terminal with this id, if this window has it.
    fn find(&self, owner: &str, id: &str) -> Result<Arc<Terminal>, String> {
        let found = self.all().get(id).map(Arc::clone);
        found
            .filter(|terminal| terminal.about().owner == owner)
            .ok_or("There is no such terminal.".into())
    }

    /// Starts one, or shows the one with this id in this window.
    fn open(&self, owner: &str, wanted: &Wanted, viewer: Viewer) -> Result<Opened, String> {
        let _one = self.starting.lock();
        let old = self.all().get(wanted.id).map(Arc::clone);
        let again = old.is_some();
        let (terminal, (from, until)) = if let Some(old) = old {
            old.about().owner = owner.into();
            let part = old.screen.show(wanted.from, viewer);
            (old, part)
        } else {
            if self.all().len() >= MOST {
                return Err(format!(
                    "There are {MOST} terminals already. Close one that you do not need."
                ));
            }
            let new = Terminal::start(owner, wanted, viewer)?;
            self.all().insert(wanted.id.into(), Arc::clone(&new));
            (new, (0, 0))
        };
        let Size { columns, rows } = terminal.about().size;
        let mut numbers = self
            .numbers
            .lock()
            .expect("nothing panics while it holds this");
        let next = numbers.len() + 1;
        Ok(Opened {
            number: *numbers.entry(wanted.id.into()).or_insert(next),
            shell: terminal.shell,
            from,
            until,
            again,
            columns,
            rows,
            build: pty::build(),
        })
    }

    fn write(&self, owner: &str, id: &str, text: String) -> Result<(), String> {
        let terminal = self.find(owner, id)?;
        terminal.about().used |= text.contains('\r');
        // Nobody reads any more if the shell has ended.
        let _ = terminal.typed.send(text);
        Ok(())
    }

    fn resize(&self, owner: &str, id: &str, size: Size) -> Result<(), String> {
        let terminal = self.find(owner, id)?;
        let old = std::mem::replace(&mut terminal.about().size, size);
        if old != size {
            terminal.pty.resize(size);
        }
        Ok(())
    }

    fn close(&self, owner: &str, id: &str) -> Result<(), String> {
        let terminal = self.find(owner, id)?;
        self.all().remove(id);
        terminal.screen.close();
        Ok(())
    }

    /// The page of this window is gone, or it loads again.
    fn hide(&self, owner: &str) {
        for terminal in self.all().values() {
            if terminal.about().owner == owner {
                terminal.screen.hide();
            }
        }
    }

    fn close_all_of(&self, owner: &str) {
        // One that is just starting is not in the list yet.
        let _one = self.starting.lock();
        let gone: Vec<_> = {
            let mut all = self.all();
            all.extract_if(|_, terminal| terminal.about().owner == owner)
                .collect()
        };
        for (_, terminal) in gone {
            terminal.screen.close();
        }
    }
}

/// The label of a window of ours. Nothing else may do anything here, whatever comes to call us one day.
fn ours(label: &str) -> Result<&str, String> {
    if label.starts_with(OURS) {
        return Ok(label);
    }
    Err("Only the app itself can use a terminal.".into())
}

#[tauri::command]
pub async fn terminal_shells(webview: Webview) -> Result<Vec<&'static str>, String> {
    ours(webview.label())?;
    Ok(shells::all().iter().map(|shell| shell.id()).collect())
}

#[expect(clippy::too_many_arguments, reason = "src/host.js names each one")]
#[tauri::command]
pub async fn terminal_open(
    webview: Webview,
    terminals: State<'_, Terminals>,
    id: String,
    folder: String,
    shell: String,
    columns: u16,
    rows: u16,
    from: u64,
    output: Channel<InvokeResponseBody>,
    events: Channel<Event>,
) -> Result<Opened, String> {
    let owner = ours(webview.label())?;
    let viewer = Viewer {
        output: Box::new(move |part| drop(output.send(InvokeResponseBody::Raw(part)))),
        event: Box::new(move |event| drop(events.send(event))),
    };
    let wanted = Wanted {
        id: &id,
        folder: &folder,
        shell: &shell,
        size: Size { columns, rows },
        from,
    };
    terminals.open(owner, &wanted, viewer)
}

#[tauri::command]
pub fn terminal_type(
    webview: Webview,
    terminals: State<Terminals>,
    id: String,
    text: String,
) -> Result<(), String> {
    terminals.write(ours(webview.label())?, &id, text)
}

#[tauri::command]
pub fn terminal_resize(
    webview: Webview,
    terminals: State<Terminals>,
    id: String,
    columns: u16,
    rows: u16,
) -> Result<(), String> {
    terminals.resize(ours(webview.label())?, &id, Size { columns, rows })
}

#[tauri::command]
pub fn terminal_seen(
    webview: Webview,
    terminals: State<Terminals>,
    id: String,
    bytes: u64,
) -> Result<(), String> {
    let terminal = terminals.find(ours(webview.label())?, &id)?;
    terminal.screen.drawn(bytes);
    Ok(())
}

#[tauri::command]
pub fn terminal_close(
    webview: Webview,
    terminals: State<Terminals>,
    id: String,
) -> Result<(), String> {
    terminals.close(ours(webview.label())?, &id)
}

/// Whether this window has it.
#[tauri::command]
pub fn terminal_is_there(
    webview: Webview,
    terminals: State<Terminals>,
    id: String,
) -> Result<bool, String> {
    Ok(terminals.find(ours(webview.label())?, &id).is_ok())
}

#[tauri::command]
pub async fn terminal_programs(
    webview: Webview,
    terminals: State<'_, Terminals>,
    id: String,
) -> Result<Vec<String>, String> {
    Ok(terminals.find(ours(webview.label())?, &id)?.programs())
}

#[tauri::command]
pub async fn clipboard_text(webview: Webview) -> Result<String, String> {
    ours(webview.label())?;
    clipboard::text(webview.app_handle()).map_err(String::from)
}

/// The page of a window begins to load.
pub fn on_load(webview: &Webview) {
    webview.state::<Terminals>().hide(webview.label());
}

pub fn on_event(window: &Window, event: &WindowEvent) {
    if !matches!(event, WindowEvent::Destroyed) {
        return;
    }
    let (app, label) = (window.app_handle().clone(), window.label().to_string());
    app.state::<Terminals>().hide(&label);
    std::thread::spawn(move || {
        std::thread::sleep(MOVE);
        app.state::<Terminals>().close_all_of(&label);
    });
}

/// The app ends.
pub fn end_all(app: &tauri::AppHandle) {
    for terminal in app.state::<Terminals>().all().values() {
        terminal.pty.end();
    }
}

/// Waits until this is true. A busy computer may need many seconds for a program that takes none otherwise.
#[cfg(test)]
fn until(is: impl Fn() -> bool) -> bool {
    let since = std::time::Instant::now();
    while !is() {
        if since.elapsed() > Duration::from_secs(60) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What one system has and the other does not.
    #[cfg(windows)]
    mod here {
        pub const SHELL: &str = "cmd";
        pub const FOLDER: &str = "C:/Windows";
        pub const PROMPT: &str = "C:\\Windows>";
        pub const SPEAK: &str = "echo 한글-🙂 %TERM%\r";
        /// A program that goes on for ever, what it prints when it has begun, and its name.
        pub const LONG: [&str; 3] = ["ping -t 127.0.0.1\r", "TTL=", "ping.exe"];
    }
    #[cfg(unix)]
    mod here {
        pub const SHELL: &str = "bash";
        pub const FOLDER: &str = "/usr";
        pub const PROMPT: &str = "$";
        pub const SPEAK: &str = "echo 한글-🙂 $TERM\r";
        pub const LONG: [&str; 3] = ["echo be''gun; sleep 1000\r", "begun", "sleep"];
    }
    use here::{FOLDER, LONG, PROMPT, SHELL, SPEAK};

    /// A page that remembers everything.
    #[derive(Clone, Default)]
    struct Page(Arc<Mutex<(Vec<u8>, Vec<Event>)>>);

    impl Page {
        fn viewer(&self) -> Viewer {
            let (output, events) = (self.clone(), self.clone());
            Viewer {
                output: Box::new(move |part| output.0.lock().unwrap().0.extend(part)),
                event: Box::new(move |event| events.0.lock().unwrap().1.push(event)),
            }
        }
    }

    impl Page {
        fn text(&self) -> String {
            String::from_utf8_lossy(&self.0.lock().unwrap().0).into_owned()
        }
        fn has(&self, text: &str) -> bool {
            until(|| self.text().contains(text))
        }
        fn is_busy(&self) -> bool {
            let last = |event: &Event| match event {
                Event::Busy { busy } => Some(*busy),
                Event::Ended { .. } => None,
            };
            let events = &self.0.lock().unwrap().1;
            events.iter().rev().find_map(last).unwrap_or(false)
        }
        fn ended(&self) -> Option<Event> {
            let events = &self.0.lock().unwrap().1;
            let is_end = |event: &&Event| matches!(event, Event::Ended { .. });
            events.iter().find(is_end).copied()
        }
    }

    fn usual(id: &str) -> Wanted<'_> {
        Wanted {
            id,
            folder: FOLDER,
            shell: SHELL,
            size: Size {
                columns: 100,
                rows: 30,
            },
            from: 0,
        }
    }

    #[test]
    fn a_shell_starts_in_its_folder_and_speaks_korean() {
        let (all, page) = (Terminals::default(), Page::default());
        let opened = all.open("app-0", &usual("a"), page.viewer()).unwrap();
        assert_eq!(
            (opened.shell, opened.again, opened.until),
            (SHELL, false, 0)
        );
        assert_eq!(opened.build > 17000, cfg!(windows), "{}", opened.build);
        assert!(page.has(PROMPT), "{}", page.text());
        all.write("app-0", "a", SPEAK.into()).unwrap();
        assert!(page.has("한글-🙂 xterm-256color"), "{}", page.text());
        all.write("app-0", "a", "exit 7\r".into()).unwrap();
        assert!(until(|| page.ended().is_some()));
        let at = page.0.lock().unwrap().0.len() as u64;
        assert_eq!(page.ended(), Some(Event::Ended { ended: 7, at }));
        // Its output is still there for a page that loads again.
        let next = Page::default();
        let opened = all.open("app-0", &usual("a"), next.viewer()).unwrap();
        assert_eq!((opened.again, opened.until), (true, at));
        assert_eq!(next.text(), page.text());
        assert_eq!(next.ended(), page.ended());
        // Nothing happens, and nothing breaks.
        all.write("app-0", "a", "dir\r".into()).unwrap();
        all.resize(
            "app-0",
            "a",
            Size {
                columns: 50,
                rows: 20,
            },
        )
        .unwrap();
        all.close("app-0", "a").unwrap();
        assert!(all.write("app-0", "a", "dir\r".into()).is_err());
    }

    #[test]
    fn a_terminal_belongs_to_one_window_and_ends_with_it() {
        let (all, first, second) = (Terminals::default(), Page::default(), Page::default());
        all.open("app-0", &usual("a"), first.viewer()).unwrap();
        assert!(first.has(PROMPT));
        assert!(all.write("app-1", "a", "x".into()).is_err());

        let opened = all.open("app-1", &usual("a"), second.viewer()).unwrap();
        assert!(opened.again && opened.until > 0);
        assert!(second.has(PROMPT));
        assert!(all.write("app-0", "a", "x".into()).is_err());
        assert!(all.close("app-0", "a").is_err());
        let before = first.text();
        all.write("app-1", "a", LONG[0].into()).unwrap();
        assert!(second.has(LONG[1]) && until(|| second.is_busy()));
        assert_eq!(first.text(), before);

        // Its old window closes, and then its own.
        all.close_all_of("app-0");
        let terminal = all.find("app-1", "a").unwrap();
        assert_eq!(terminal.pty.count(), 2);
        all.close_all_of("app-1");
        assert!(all.all().is_empty());
        assert!(until(|| terminal.pty.count() == 0));
    }

    #[test]
    fn says_whether_something_runs() {
        let (all, page) = (Terminals::default(), Page::default());
        all.open("app-0", &usual("a"), page.viewer()).unwrap();
        assert!(page.has(PROMPT));
        std::thread::sleep(6 * LOOK);
        assert!(!page.is_busy());
        all.write("app-0", "a", LONG[0].into()).unwrap();
        // Ctrl+C only reaches a program that has begun.
        assert!(page.has(LONG[1]) && until(|| page.is_busy()));
        let terminal = all.find("app-0", "a").unwrap();
        assert_eq!(terminal.programs().join(" ").to_lowercase(), LONG[2]);
        all.write("app-0", "a", "\x03".into()).unwrap();
        assert!(until(|| !page.is_busy()));
        assert!(terminal.programs().is_empty());
        all.close("app-0", "a").unwrap();
    }

    #[test]
    fn counts_what_is_more_than_at_rest() {
        // The first line is typed before look number `typed`.
        let looks = |counts: &[u32], typed: usize| {
            let mut work = Work {
                parts: 1,
                ..Work::default()
            };
            let looks = counts.iter().enumerate();
            let busy = looks.map(|(n, count)| work.is_busy(*count, n >= typed));
            busy.map(|busy| if busy { 'x' } else { '.' })
                .collect::<String>()
        };
        // A profile starts some programs, and two of them stay.
        let start = [1, 3, 5, 2, 2, 2, 2, 2];
        assert_eq!(looks(&start, 8), "........");
        let then = |more: &[u32]| looks(&[&start, more].concat(), 8)[8..].to_string();
        assert_eq!(then(&[3, 3, 4, 3, 2, 2]), ".xxx..");
        // A prompt asks git something.
        assert_eq!(then(&[3, 2, 3, 2]), "....");
        // Something of the profile ends later.
        assert_eq!(then(&[1, 2, 2]), "..x");
        // The person is faster than the first looks.
        assert_eq!(looks(&[1, 1, 2, 2, 2, 1], 2), "...xx.");
        assert_eq!(looks(&[2, 2, 2, 2], 1), "..xx");
    }

    #[cfg(windows)]
    #[test]
    fn git_bash_is_at_rest_when_its_two_programs_run() {
        if !shells::all().iter().any(|shell| shell.id() == "bash") {
            return;
        }
        let (all, page) = (Terminals::default(), Page::default());
        let bash = Wanted {
            shell: "bash",
            ..usual("a")
        };
        all.open("app-0", &bash, page.viewer()).unwrap();
        // Before it is ready.
        all.write("app-0", "a", "echo $((40 + 2)) $COLORTERM\r".into())
            .unwrap();
        assert!(page.has("42 truecolor"), "{}", page.text());
        assert!(until(|| !page.is_busy()));
        std::thread::sleep(4 * LOOK);
        assert!(!page.is_busy());
        all.write("app-0", "a", "ping -t 127.0.0.1\r".into())
            .unwrap();
        assert!(page.has("TTL=") && until(|| page.is_busy()));
        all.write("app-0", "a", "\x03".into()).unwrap();
        assert!(until(|| !page.is_busy()));
        all.close("app-0", "a").unwrap();
    }

    #[test]
    fn there_is_an_end_to_the_number_of_terminals() {
        let all = Terminals::default();
        let one = Terminal::start("app-0", &usual("a"), Page::default().viewer()).unwrap();
        for id in 0..MOST {
            all.all().insert(id.to_string(), Arc::clone(&one));
        }
        let more = all.open("app-0", &usual("one more"), Page::default().viewer());
        assert!(more.unwrap_err().contains("32"));
        assert!(
            all.open("app-0", &usual("3"), Page::default().viewer())
                .is_ok()
        );
        all.close_all_of("app-0");
    }

    #[test]
    fn every_command_asks_who_calls_it() {
        let code = include_str!("terminal.rs");
        let (code, _) = code.split_once("#[cfg(test)]").unwrap();
        let commands: Vec<_> = code.split("#[tauri::command]").skip(1).collect();
        assert_eq!(commands.len(), 9);
        for command in commands {
            let (_, body) = command.split_once(" {\n").unwrap();
            let first = body.lines().next().unwrap();
            assert!(first.contains("ours(webview.label())?"), "{first}");
        }
    }

    #[test]
    fn only_a_window_of_ours_gets_a_terminal() {
        assert_eq!(ours("app-0"), Ok("app-0"));
        for label in ["waiting", "", "browser", "App-0", " app-0"] {
            assert!(ours(label).is_err(), "{label}");
        }
        let wrong = |folder| Wanted {
            folder,
            ..usual("a")
        };
        for folder in ["", "Windows", "C:\\no\\such", "C:\\Windows\\win.ini"] {
            let opened =
                Terminals::default().open("app-0", &wrong(folder), Page::default().viewer());
            assert!(opened.is_err(), "{folder}");
        }
    }
}
