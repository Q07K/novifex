//! Elsewhere, it is a lock on a file in the folder, which the system lets go when the program is gone, however it ends.
//! Nobody can ring yet. So whoever comes later waits until the first one is gone, and says so.

use super::{PAUSE, Start};
use std::fs::{File, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};

pub struct Bell(File);

impl Bell {
    pub fn answer(self, _come: impl Fn() -> bool + Send + 'static) {
        // The lock stays until the program ends.
        std::mem::forget(self.0);
    }
}

pub fn start(folder: &Path, patience: Option<Duration>) -> Option<Start> {
    let _ = std::fs::create_dir_all(folder);
    let mut wish = File::options();
    wish.create(true).truncate(false).write(true);
    let Ok(file) = wish.open(folder.join("app.lock")) else {
        return Some(Start::Go(None));
    };
    let since = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Some(Start::Go(Some(Bell(file)))),
            Err(TryLockError::Error(_)) => return Some(Start::Go(None)),
            Err(TryLockError::WouldBlock) => {}
        }
        if patience.is_some_and(|patience| since.elapsed() > patience) {
            return None;
        }
        std::thread::sleep(PAUSE);
    }
}
