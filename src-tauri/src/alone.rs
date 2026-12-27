//! Keeps one app for each data folder. Whoever starts it again gets the one that runs already.
//!
//! The one that runs has a bell, which the system keeps until the last program that holds it is gone. Another one
//! rings it and ends as soon as somebody has turned it off again. If nobody does, the other one is closing. It may still put
//! files back then, and two programs must never do that at once. So whoever came later waits until it is gone.

#[cfg(not(windows))]
#[path = "alone/elsewhere.rs"]
mod native;
#[cfg(windows)]
#[path = "alone/win32.rs"]
mod native;

use native::Bell;
use std::path::Path;
use std::time::Duration;

/// Most apps that are closing are gone by then. After that, the person should hear why nothing opens.
pub const QUIET: Duration = Duration::from_secs(2);
const PAUSE: Duration = Duration::from_millis(100);

pub enum Start {
    /// Nobody else runs with this folder. The bell is missing if the system gives none.
    Go(Option<Bell>),
    /// The one that runs has come to the front.
    #[cfg_attr(not(windows), expect(dead_code, reason = "nobody can ring there yet"))]
    Leave,
}

/// `None` if the other one neither answers nor ends in this time. Without a time, it waits for that however long it takes.
pub fn start(folder: &Path, patience: Option<Duration>) -> Option<Start> {
    native::start(folder, patience)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    pub fn folder(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("novifex-alone-{}-{name}", std::process::id()))
    }

    pub fn go(folder: &Path) -> Bell {
        match start(folder, None) {
            Some(Start::Go(bell)) => bell.unwrap(),
            _ => panic!("somebody else runs"),
        }
    }

    #[test]
    fn a_later_start_waits_until_the_first_is_gone() {
        let folder = folder("gone");
        let first = go(&folder);
        // It does not answer, because it is closing. However long that takes, nobody goes ahead.
        let quiet = Some(Duration::from_millis(300));
        assert!(start(&folder, quiet).is_none());
        let is_gone = Arc::new(AtomicU32::new(0));
        let gone = Arc::clone(&is_gone);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            gone.store(1, Ordering::SeqCst);
            drop(first);
        });
        let second = go(&folder);
        assert_eq!(is_gone.load(Ordering::SeqCst), 1);
        drop(second);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
