//! Elsewhere, a lock on a file in the folder says who runs. The system lets it go when the program is gone, however it ends.
//! The bell is a socket next to it. Whoever connects rings, and hears one byte when the window has come.
//!
//! With Wayland, a program may only come to the front with a pass, and the system gives it to the program that the person
//! starts. So whoever rings hands it over.

use super::{PAUSE, Start};
use std::fs::{File, TryLockError};
use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// A window that comes needs less.
const ANSWER: Duration = Duration::from_secs(1);
/// Of a pass, in bytes. Known ones have less than a hundred.
const LONGEST: u64 = 1024;

static PASS: OnceLock<String> = OnceLock::new();

/// Keeps the pass that this program got. GTK takes it out of the environment, so this comes before everything else.
pub fn keep_pass() {
    let pass = ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"];
    if let Some(pass) = pass.iter().find_map(|name| std::env::var(name).ok()) {
        let _ = PASS.set(pass);
    }
}

/// What the other one hands over, if it is a pass.
fn pass_from(other: &UnixStream) -> Option<String> {
    let mut pass = String::new();
    // It may not say anything, and must not keep others waiting.
    other.set_read_timeout(Some(ANSWER)).ok()?;
    other.take(LONGEST).read_to_string(&mut pass).ok()?;
    (!pass.is_empty() && pass.bytes().all(|b| b.is_ascii_graphic())).then_some(pass)
}

pub struct Bell {
    lock: File,
    socket: PathBuf,
}

impl Bell {
    /// Calls `come` whenever another program rings, and answers if it says that it could.
    pub fn answer(self, come: impl Fn(Option<String>) -> bool + Send + 'static) {
        // One that is left over belongs to a program that is gone, because only one can have the lock.
        let _ = std::fs::remove_file(&self.socket);
        // Without a bell, for example because the path is too long for one, a second start waits until this one ends.
        let bell = UnixListener::bind(&self.socket);
        // The lock stays until the program ends.
        std::mem::forget(self.lock);
        let Ok(bell) = bell else { return };
        std::thread::spawn(move || {
            loop {
                match bell.accept() {
                    Ok((mut other, _)) if come(pass_from(&other)) => {
                        let _ = other.write_all(&[1]);
                    }
                    // It rings again.
                    Ok(_) => {}
                    Err(_) => std::thread::sleep(PAUSE),
                }
            }
        });
    }
}

/// Whether somebody answered in this time.
fn ring(socket: &Path, pass: &str, time: Duration) -> bool {
    let answer = || -> std::io::Result<()> {
        let mut bell = UnixStream::connect(socket)?;
        bell.write_all(pass.as_bytes())?;
        bell.shutdown(Shutdown::Write)?;
        // Without a limit, it would wait for ever for one that hangs.
        bell.set_read_timeout(Some(time))?;
        bell.read_exact(&mut [0])
    };
    answer().is_ok()
}

pub fn start(folder: &Path, patience: Option<Duration>) -> Option<Start> {
    let _ = std::fs::create_dir_all(folder);
    let mut wish = File::options();
    wish.create(true).truncate(false).write(true);
    let Ok(lock) = wish.open(folder.join("app.lock")) else {
        return Some(Start::Go(None));
    };
    let socket = folder.join("app.sock");
    let since = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => return Some(Start::Go(Some(Bell { lock, socket }))),
            Err(TryLockError::Error(_)) => return Some(Start::Go(None)),
            Err(TryLockError::WouldBlock) => {}
        }
        if ring(&socket, PASS.get().map_or("", String::as_str), ANSWER) {
            return Some(Start::Leave);
        }
        if patience.is_some_and(|patience| since.elapsed() > patience) {
            return None;
        }
        std::thread::sleep(PAUSE);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{folder, go};
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    const SHORT: Option<Duration> = Some(Duration::from_secs(3));

    #[test]
    fn the_second_start_calls_the_first_and_ends() {
        let folder = folder("two");
        // Left over from a program that is gone.
        std::fs::create_dir_all(&folder).unwrap();
        drop(UnixListener::bind(folder.join("app.sock")).unwrap());
        let calls = Arc::new(AtomicU32::new(0));
        let heard = Arc::clone(&calls);
        // The first time, its window is still closing.
        go(&folder).answer(move |_| heard.fetch_add(1, Ordering::SeqCst) > 0);
        assert!(matches!(start(&folder, SHORT), Some(Start::Leave)));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        // Another folder is another app.
        go(&super::super::tests::folder("other"));
        for name in ["two", "other"] {
            let _ = std::fs::remove_dir_all(super::super::tests::folder(name));
        }
    }

    #[test]
    fn a_pass_goes_along_and_nothing_else_does() {
        let folder = folder("pass");
        let (say, heard) = std::sync::mpsc::channel();
        go(&folder).answer(move |pass| say.send(pass).is_ok());
        let socket = folder.join("app.sock");
        for (said, hears) in [
            ("3aab-0_TIME12", Some("3aab-0_TIME12")),
            ("", None),
            ("two words", None),
        ] {
            assert!(ring(&socket, said, ANSWER));
            assert_eq!(heard.recv().unwrap().as_deref(), hears);
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn without_a_bell_the_second_start_waits() {
        let folder = folder(&"long".repeat(40));
        go(&folder).answer(|_| true);
        let quiet = Some(Duration::from_millis(300));
        assert!(start(&folder, quiet).is_none());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
