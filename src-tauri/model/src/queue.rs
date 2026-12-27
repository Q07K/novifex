//! Requests to one server take turns, also between two programs on the same computer. A local model that serves two
//! requests at once makes both slow and throws away its cache.

use crate::{Error, Server, Stop};
use std::fs::{File, OpenOptions, TryLockError};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Duration;

const LOOK: Duration = Duration::from_millis(20);
/// Longer than `LOOK`, so that whoever waits gets the next turn instead of the one who just had it.
const REST: Duration = Duration::from_millis(60);

/// Held for as long as the request runs.
pub struct Turn {
    _file: Option<File>,
}

/// Waits for a free turn. `waiting` is called once if there is a line.
pub fn take(server: &Server, stop: &Stop, waiting: &mut dyn FnMut()) -> Result<Turn, Error> {
    if server.locks.as_os_str().is_empty() {
        return Ok(Turn { _file: None });
    }
    let name = name(&server.address);
    let open = |n: u32| -> std::io::Result<File> {
        std::fs::create_dir_all(&server.locks)?;
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(server.locks.join(format!("{name}-{n}.lock")))
    };
    let mut told = false;
    loop {
        for n in 0..server.at_once.max(1) {
            // Without a lock file the request still goes out; taking turns is a courtesy, not a safety rule.
            let Ok(file) = open(n) else {
                return Ok(Turn { _file: None });
            };
            match file.try_lock() {
                Ok(()) => return Ok(Turn { _file: Some(file) }),
                Err(TryLockError::WouldBlock) => {}
                Err(TryLockError::Error(_)) => return Ok(Turn { _file: None }),
            }
        }
        if stop.pressed() {
            return Err(Error::Stopped);
        }
        if !told {
            told = true;
            waiting();
        }
        std::thread::sleep(LOOK);
    }
}

/// Call after a turn ended and before asking for the next one.
pub fn rest(server: &Server) {
    if !server.locks.as_os_str().is_empty() {
        std::thread::sleep(REST);
    }
}

/// `localhost` and `127.0.0.1` are the same server. The name must not change between versions of the app.
fn name(address: &str) -> String {
    let plain = address.trim().trim_end_matches('/').to_lowercase();
    let plain = plain
        .replace("://localhost", "://127.0.0.1")
        .replace("://[::1]", "://127.0.0.1");
    let host = plain
        .split("://")
        .nth(1)
        .unwrap_or(&plain)
        .split('/')
        .next()
        .unwrap_or("")
        .to_string();
    let safe: String = host
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if safe.len() <= 80 {
        return safe;
    }
    let mut hash = DefaultHasher::new();
    host.hash(&mut hash);
    format!("{:x}", hash.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_one_server_are_equal() {
        assert_eq!(
            name("http://localhost:8000/v1"),
            name("http://127.0.0.1:8000/v1/")
        );
        assert_eq!(name("http://[::1]:8000/v1"), "127.0.0.1_8000");
        assert_ne!(name("http://a:1/v1"), name("http://a:2/v1"));
    }

    #[test]
    fn one_at_a_time_and_a_stop_leaves_the_line() {
        let locks = std::env::temp_dir().join(format!("novifex-queue-{}", std::process::id()));
        let server = Server {
            address: "http://a:1/v1".into(),
            at_once: 1,
            locks: locks.clone(),
            ..Server::default()
        };
        let first = take(&server, &Stop::default(), &mut || {
            panic!("nobody else is here")
        })
        .unwrap();
        let stop = Stop::default();
        let mut waited = false;
        let press = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            press.press();
        });
        assert!(matches!(
            take(&server, &stop, &mut || waited = true),
            Err(Error::Stopped)
        ));
        assert!(waited);
        let two = Server {
            at_once: 2,
            ..server.clone()
        };
        assert!(
            take(&two, &Stop::default(), &mut || panic!(
                "the second place is free"
            ))
            .is_ok()
        );
        drop(first);
        assert!(take(&server, &Stop::default(), &mut || {}).is_ok());
        let _ = std::fs::remove_dir_all(locks);
    }
}
