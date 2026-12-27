//! The servers that are running. Each chat has its own, so that chats cannot disturb each other.

use super::client::{Client, Log};
use novifex_model::Stop;
use novifex_wire::extend::McpServer;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// The first start of a server often has to download it.
const START: Duration = Duration::from_secs(60);
const CALL: Duration = Duration::from_secs(120);
/// How long servers stay after the work of their chat is done. The next message often goes on where they are.
const STAY: Duration = Duration::from_secs(300);

pub struct Live {
    pub start: Duration,
    pub call: Duration,
    stay: Duration,
    /// By chat and name of the server.
    running: Mutex<HashMap<(String, String), Arc<Client>>>,
    last: Mutex<HashMap<String, Last>>,
}

/// How it went the last time a server was started, by its name.
#[derive(Clone, Default)]
pub struct Last {
    pub log: Arc<Log>,
    pub problem: Option<String>,
    /// Ends a start that is still going on. Not the stop of a chat, whose work goes on without the server.
    stop: Stop,
}

impl Default for Live {
    fn default() -> Self {
        Self {
            start: START,
            call: CALL,
            stay: STAY,
            running: Mutex::default(),
            last: Mutex::default(),
        }
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl Live {
    #[cfg(test)]
    pub fn hurried(start: Duration, call: Duration, stay: Duration) -> Self {
        Self {
            start,
            call,
            stay,
            ..Self::default()
        }
    }

    /// Starts a server that nobody else uses, and learns its tools.
    pub fn open(&self, server: &McpServer, folder: &Path, stop: &Stop) -> Result<Client, String> {
        let last = Last::default();
        locked(&self.last).insert(server.name.clone(), last.clone());
        let opened = std::thread::scope(|both| {
            let opening = both.spawn(|| {
                let client = Client::open(server, folder, &last.log, self.start, &last.stop)?;
                client.tools(self.start, &last.stop)?;
                Ok(client)
            });
            while !opening.is_finished() {
                if stop.pressed() {
                    last.stop.press();
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            opening.join().expect("nothing in it panics")
        });
        opened.map_err(|why: String| self.failed(&server.name, why))
    }

    /// The server of this chat, started if it is not running.
    pub fn client(
        &self,
        chat: &str,
        server: &McpServer,
        folder: &Path,
        stop: &Stop,
    ) -> Result<Arc<Client>, String> {
        let key = (chat.to_string(), server.name.clone());
        if let Some(client) = locked(&self.running).get(&key).filter(|c| c.alive()) {
            return Ok(Arc::clone(client));
        }
        let client = Arc::new(self.open(server, folder, stop)?);
        let mut running = locked(&self.running);
        // It may have been turned off in the last moment.
        if self.last(&server.name).stop.pressed() {
            return Err("Stopped.".into());
        }
        running.insert(key, Arc::clone(&client));
        Ok(client)
    }

    /// Remembers a problem for the screen. Gives it back with the end of the output, which often says more.
    pub fn failed(&self, name: &str, why: String) -> String {
        let mut last = locked(&self.last);
        let last = last.entry(name.to_string()).or_default();
        // That a person stopped it is no problem of the server.
        if last.stop.pressed() {
            return why;
        }
        last.problem = Some(why.clone());
        let output = last.log.end(600);
        if output.is_empty() {
            why
        } else {
            format!("{why}\nThe end of its output:\n{output}")
        }
    }

    pub fn last(&self, name: &str) -> Last {
        locked(&self.last).get(name).cloned().unwrap_or_default()
    }

    pub fn is_running(&self, name: &str) -> bool {
        let running = locked(&self.running);
        running
            .iter()
            .any(|((_, server), c)| server == name && c.alive())
    }

    pub fn end_chat(&self, chat: &str) {
        self.keep(|of, _, _| of != chat);
    }

    /// Ends a server everywhere, also while it starts.
    pub fn end_server(&self, name: &str) {
        self.last(name).stop.press();
        self.keep(|_, server, _| server != name);
    }

    fn keep(&self, fits: impl Fn(&str, &str, &Client) -> bool) {
        locked(&self.running).retain(|(chat, server), client| {
            let stays = fits(chat, server, client);
            if !stays {
                client.end();
            }
            stays
        });
    }

    /// The chat has done its work. Its servers go a while later, unless they are needed again.
    pub fn rest(self: &Arc<Self>, chat: String) {
        if !locked(&self.running).keys().any(|(of, _)| *of == chat) {
            return;
        }
        let live = Arc::clone(self);
        std::thread::spawn(move || {
            std::thread::sleep(live.stay);
            live.keep(|of, _, client| of != chat || locked(&client.used).elapsed() < live.stay);
        });
    }
}
