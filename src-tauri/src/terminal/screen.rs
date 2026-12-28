//! The way of what a shell prints to the page that shows it.

use super::kept::Kept;
use super::pty::{Output, ready};
use serde::Serialize;
use std::io::Read;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The most in one message.
const PART: usize = 16 * 1024;
/// So far the page may be behind. A program that prints faster than that has to wait, as in any terminal.
const AHEAD: u64 = 512 * 1024;
/// Programs print in many small pieces. For so long they are collected.
const COLLECT: Duration = Duration::from_millis(4);
/// The same while one piece follows the other. A message costs the page more time than what is in it.
const COLLECT_MORE: Duration = Duration::from_millis(16);

/// What the page hears besides the output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Event {
    /// Whether something runs in the shell.
    Busy { busy: bool },
    /// The code of the shell, and how many bytes were printed until then. They come another way and may still be on it.
    Ended { ended: i32, at: u64 },
}

type Say<T> = Box<dyn Fn(T) + Send>;

/// The page that shows a terminal. Nothing in it may wait.
pub struct Viewer {
    pub output: Say<Vec<u8>>,
    pub event: Say<Event>,
}

struct Shown {
    viewer: Viewer,
    /// Numbers of the last byte that was sent, and of the last one that the page has drawn.
    sent: u64,
    drawn: u64,
}

#[derive(Default)]
struct State {
    kept: Kept,
    shown: Option<Shown>,
    busy: bool,
    ended: Option<i32>,
    /// The tab is closed.
    over: bool,
}

#[derive(Default)]
pub struct Screen {
    state: Mutex<State>,
    wake: Condvar,
}

impl State {
    fn tell(&self, event: Event) {
        if let Some(shown) = &self.shown {
            (shown.viewer.event)(event);
        }
    }

    fn tell_end(&self) {
        if let Some(ended) = self.ended {
            let at = self.kept.total();
            self.tell(Event::Ended { ended, at });
        }
    }
}

/// Reads what is there, and nothing only at the end. `last`: when it did so before.
fn collect(output: &mut Output, room: &mut [u8], last: Instant) -> usize {
    let mut len = output.read(room).unwrap_or(0);
    let since = Instant::now();
    let time = if since - last < COLLECT {
        COLLECT_MORE
    } else {
        COLLECT
    };
    while len > 0 && len < room.len() && since.elapsed() < time {
        if ready(output) == 0 {
            std::thread::sleep(Duration::from_millis(1));
            continue;
        }
        len += output.read(&mut room[len..]).unwrap_or(0);
    }
    len
}

impl Screen {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .expect("nothing panics while it holds this")
    }

    /// Reads until the end, on a thread of its own.
    pub fn read(&self, mut output: Output) {
        let mut room = vec![0; PART];
        let mut last = Instant::now();
        loop {
            let is_behind = |state: &mut State| {
                let far = |shown: &Shown| shown.sent - shown.drawn >= AHEAD;
                !state.over && state.shown.as_ref().is_some_and(far)
            };
            drop(self.wake.wait_while(self.lock(), is_behind));
            let len = collect(&mut output, &mut room, last);
            last = Instant::now();
            if len == 0 {
                return;
            }
            let mut state = self.lock();
            state.kept.add(&room[..len]);
            let sent = state.kept.total();
            if let Some(shown) = &mut state.shown {
                (shown.viewer.output)(room[..len].to_vec());
                shown.sent = sent;
            }
        }
    }

    /// Another page takes the place of the one before. It gets what was printed since byte `from`, and then all that
    /// follows. Gives the numbers of the first and of the last byte of that.
    pub fn show(&self, from: u64, viewer: Viewer) -> (u64, u64) {
        let mut state = self.lock();
        let (from, bytes) = state.kept.since(from);
        for part in bytes.chunks(PART) {
            (viewer.output)(part.to_vec());
        }
        let sent = state.kept.total();
        state.shown = Some(Shown {
            viewer,
            sent,
            drawn: from,
        });
        let busy = state.busy;
        state.tell(Event::Busy { busy });
        state.tell_end();
        self.wake.notify_all();
        (from, sent)
    }

    /// Nobody looks. The shell goes on, and nothing is lost.
    pub fn hide(&self) {
        self.lock().shown = None;
        self.wake.notify_all();
    }

    /// The page has drawn everything up to this byte.
    pub fn drawn(&self, to: u64) {
        if let Some(shown) = &mut self.lock().shown {
            shown.drawn = to.clamp(shown.drawn, shown.sent);
        }
        self.wake.notify_all();
    }

    pub fn set_busy(&self, busy: bool) {
        let mut state = self.lock();
        if state.busy != busy {
            state.busy = busy;
            state.tell(Event::Busy { busy });
        }
    }

    /// The shell has ended, and everything it printed was read.
    pub fn end(&self, code: i32) {
        let mut state = self.lock();
        state.ended = Some(code);
        state.tell_end();
    }

    pub fn close(&self) {
        let mut state = self.lock();
        state.over = true;
        state.shown = None;
        self.wake.notify_all();
    }

    pub fn is_over(&self) -> bool {
        self.lock().over
    }

    /// Waits until the tab is closed, but not longer than this. Gives whether it is.
    pub fn over_within(&self, time: Duration) -> bool {
        let wait = self
            .wake
            .wait_timeout_while(self.lock(), time, |state| !state.over);
        wait.expect("nothing panics while it holds this").0.over
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    #[cfg(unix)]
    use std::os::fd::OwnedFd as Owned;
    #[cfg(windows)]
    use std::os::windows::io::OwnedHandle as Owned;
    use std::sync::Arc;
    use std::sync::mpsc::{Receiver, channel};

    fn viewer() -> (Viewer, Receiver<Vec<u8>>, Receiver<Event>) {
        let (bytes, output) = channel();
        let (say, events) = channel();
        let viewer = Viewer {
            output: Box::new(move |part| drop(bytes.send(part))),
            event: Box::new(move |event| say.send(event).unwrap_or_default()),
        };
        (viewer, output, events)
    }

    fn pipe() -> (Output, File) {
        let (read, write) = std::io::pipe().unwrap();
        let read = File::from(Owned::from(read));
        #[cfg(unix)]
        let read = Output::from(read);
        (read, Owned::from(write).into())
    }

    /// The number of bytes that come: at least so many, and then until nothing comes for a while.
    fn all(output: &Receiver<Vec<u8>>, least: u64) -> u64 {
        let mut len = 0;
        loop {
            let wait = if len < least { 60_000 } else { 300 };
            let Ok(part) = output.recv_timeout(Duration::from_millis(wait)) else {
                return len;
            };
            assert!(part.len() <= PART);
            len += part.len() as u64;
        }
    }

    #[test]
    fn a_program_waits_for_a_page_that_is_far_behind_but_not_for_nobody() {
        let screen = Arc::new(Screen::default());
        let (read, mut write) = pipe();
        let (first, output, _events) = viewer();
        assert_eq!(screen.show(0, first), (0, 0));
        let reader = std::thread::spawn({
            let screen = Arc::clone(&screen);
            move || screen.read(read)
        });
        let much = vec![b'x'; 3 * AHEAD as usize];
        let writer = std::thread::spawn(move || write.write_all(&much).unwrap());

        let mut came = all(&output, AHEAD);
        assert!((AHEAD..AHEAD + PART as u64).contains(&came), "{came}");
        assert!(!writer.is_finished());
        // It has drawn a part of it, and gets as much again.
        screen.drawn(100_000);
        came += all(&output, AHEAD + 100_000 - came);
        assert!(
            (AHEAD + 100_000..AHEAD + 100_000 + PART as u64).contains(&came),
            "{came}"
        );
        // More than there is, and less than before, count for nothing.
        screen.drawn(5);
        assert_eq!(all(&output, 0), 0);

        screen.hide();
        writer.join().unwrap();
        reader.join().unwrap();
        assert_eq!(all(&output, 0), 0);
        let (next, output, _events) = viewer();
        let (from, to) = screen.show(came, next);
        assert_eq!((from, to), (came, 3 * AHEAD));
        assert_eq!(all(&output, to - from), to - from);
    }

    #[test]
    fn a_closed_tab_holds_up_nothing() {
        let screen = Arc::new(Screen::default());
        let (read, mut write) = pipe();
        let (page, output, _events) = viewer();
        screen.show(0, page);
        let writer =
            std::thread::spawn(move || write.write_all(&[b'x'; 3 * AHEAD as usize]).unwrap());
        let reader = std::thread::spawn({
            let screen = Arc::clone(&screen);
            move || screen.read(read)
        });
        all(&output, AHEAD);
        assert!(!reader.is_finished() && !screen.over_within(Duration::ZERO));
        screen.close();
        writer.join().unwrap();
        reader.join().unwrap();
        assert!(screen.over_within(Duration::from_secs(60)));
    }

    #[test]
    fn the_next_page_hears_how_it_stands() {
        let screen = Screen::default();
        let (first, _output, events) = viewer();
        screen.show(0, first);
        screen.set_busy(true);
        screen.set_busy(true);
        let busy = |busy| Event::Busy { busy };
        assert_eq!(
            events.try_iter().collect::<Vec<_>>(),
            [busy(false), busy(true)]
        );
        screen.lock().kept.add(b"bye");
        screen.end(-1);
        let end = Event::Ended { ended: -1, at: 3 };
        assert_eq!(events.try_iter().collect::<Vec<_>>(), [end]);
        let (next, output, events) = viewer();
        screen.show(0, next);
        assert_eq!(events.try_iter().collect::<Vec<_>>(), [busy(true), end]);
        assert_eq!(output.try_recv().unwrap(), b"bye");
        assert_eq!(
            serde_json::to_string(&end).unwrap(),
            r#"{"ended":-1,"at":3}"#
        );
    }
}
