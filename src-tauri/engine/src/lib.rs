//! Does what the rules decide and writes it down. `Desk` is the only thing outsiders can use.

mod browse;
mod changes;
mod check;
mod clock;
mod coming;
mod design;
mod desk;
mod drafts;
mod drive;
mod evaluate;
mod exec;
mod extend;
mod files;
mod guest;
mod hooks;
mod memory;
mod opening;
mod pictures;
mod room;
#[cfg(test)]
mod safety_tests;
mod settings;
mod show;
mod skills;
mod store;
#[cfg(test)]
mod testing;
mod titles;
mod tools;

pub use desk::{Desk, default_home, version};
pub use exec::{die_with_me, keep_pipes_private};

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Locks also what a thread held while it panicked. One broken order must not take all others with it.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
