//! The only door to a model server. Every request leaves through `ask`, one at a time for each server.

mod chat;
mod http;
mod picture;
mod probe;
mod queue;
mod repair;

pub use chat::{Decimal, Delta, Quirks, Reply, ask, ask_once};
pub use http::{Answer, Call, Stop, look_up, send_as};
pub use picture::{base64, picture, picture_file};
pub use probe::{Kind, Probe, WEB_PAGE, find, probe};
pub use queue::{Turn, take as take_turn};
pub use repair::calls_in_text;

use novifex_rules::record::Effort;
use std::path::PathBuf;

/// A server that speaks the OpenAI chat protocol, and the model to use on it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Server {
    /// Ends in `/v1` for most servers.
    pub address: String,
    pub key: Option<String>,
    pub model: String,
    /// How many requests may run at once.
    pub at_once: u32,
    /// Where the lock files live, so that two programs on this computer take turns.
    pub locks: PathBuf,
    /// Where the pictures are that a request names.
    pub pictures: PathBuf,
    /// Whether the model can see pictures, if the server tells. One that cannot gets a line of text instead of each.
    pub sees: Option<bool>,
    /// How much the model thinks. Without it, the server decides.
    pub effort: Option<Effort>,
    pub quirks: Quirks,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The address cannot be used at all.
    Address(String),
    /// Nobody knows a computer with this name.
    Unknown(String),
    /// Nobody answers at the address.
    Unreachable(String),
    /// The connection broke or fell silent.
    Broken(String),
    Status {
        code: u16,
        message: String,
    },
    /// The request is larger than the context window.
    TooLong {
        prompt: Option<u32>,
        window: Option<u32>,
    },
    Stopped,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Address(why) => write!(f, "The server address does not work: {why}"),
            Self::Unknown(name) => write!(
                f,
                "No computer with the name {name} was found. Check the address and the network."
            ),
            Self::Unreachable(why) => write!(f, "No answer from the model server: {why}"),
            Self::Broken(why) => write!(f, "The connection to the model server broke: {why}"),
            Self::Status { code, message } => {
                write!(f, "The model server answered {code}: {message}")
            }
            Self::TooLong { prompt, window } => {
                write!(f, "The request does not fit in the context window")?;
                match (prompt, window) {
                    (Some(p), Some(w)) => write!(f, " ({p} tokens, window {w})"),
                    _ => Ok(()),
                }
            }
            Self::Stopped => write!(f, "Stopped"),
        }
    }
}

impl std::error::Error for Error {}
