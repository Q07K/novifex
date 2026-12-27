//! Model servers: adding one and finding out what it can do.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Without a key, or with "(saved)", the one that is saved with the address is used. An empty key means none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    /// Looks for servers on the usual ports of this computer.
    Find,
    /// Models at an address, before it is saved.
    Models {
        address: String,
        #[serde(default)]
        key: Option<String>,
    },
    /// Checks a server the way real work would use it. Takes a few short requests and tells about each step.
    /// A server that cannot be used is a finding, not a refusal.
    Check {
        address: String,
        #[serde(default)]
        key: Option<String>,
        /// May be empty if it is only looked at.
        #[serde(default)]
        model: String,
        /// Only looks: is it there, which models does it have, how large is the window.
        #[serde(default)]
        quick: bool,
        /// What the person typed as the size of the window, 0 for nothing. Without it, the one that is saved with the
        /// address counts.
        #[serde(default)]
        window: Option<u32>,
    },
    /// Ends the check of this address. Its report holds what was found until then.
    Stop { address: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    /// A check began this step. `findings` are those of the steps before.
    Checking {
        address: String,
        step: Step,
        findings: Vec<Finding>,
    },
}

/// The steps of a check in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Look,
    /// Only while a chat is using the server.
    Wait,
    Answer,
    Tools,
    Result,
    Many,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Found(Vec<Found>),
    Models {
        models: Vec<String>,
        window: Option<u32>,
    },
    Report(Report),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub address: String,
    /// llama.cpp, vLLM, SGLang, Ollama, LM Studio or "unknown".
    pub kind: String,
    pub models: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub kind: String,
    #[serde(default)]
    pub models: Vec<String>,
    pub window: Option<u32>,
    pub at_once: Option<u32>,
    /// Whether the model reads pictures, if the server tells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pictures: Option<bool>,
    /// Whether it can be told how much to think, if the server tells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub efforts: Option<bool>,
    /// Tokens per second, reading and writing.
    pub reads: Option<f64>,
    pub writes: Option<f64>,
    pub findings: Vec<Finding>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    /// A name that never changes, such as "window.small". The screens translate by it.
    #[serde(default)]
    pub id: String,
    /// The numbers and names inside the text.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, String>,
    pub level: Level,
    /// What was looked at, in a few words.
    pub title: String,
    pub text: String,
    /// What the person can do, for example a flag to start the server with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Good,
    Warning,
    Bad,
}
