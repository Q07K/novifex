//! Trying models on small real tasks and keeping the results.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    Tasks,
    /// Runs in the background, one task at a time. Progress comes as events.
    Run {
        server: String,
        model: String,
        tasks: Vec<String>,
        times: u32,
    },
    Stop,
    Records,
    /// What real work says about the models: the jobs of the last `days`, or all of them.
    Used {
        days: Option<u32>,
    },
    /// What runs right now, for a screen that was opened later.
    Now,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Tasks(Vec<Task>),
    Records(Vec<Record>),
    Used(Used),
    Now(Option<Now>),
}

/// Taken from the records of the chats that are there. It is no comparison, because every model had other jobs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Used {
    /// The one with the most jobs comes first.
    pub models: Vec<Worked>,
    pub guests: Vec<Guest>,
}

/// What a model did in the chats. A job is a message and the work until the model was finished, somebody stopped it or
/// it broke off.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Worked {
    pub server: String,
    pub model: String,
    pub chats: u32,
    /// Jobs that the model ended by itself. That does not say whether they were done well.
    pub finished: u32,
    /// How many of those the command that checks the project confirmed, and how many it did not. The others were not checked.
    pub passed: u32,
    pub refuted: u32,
    pub stopped: u32,
    pub failed: u32,
    /// At work, or left behind when the app closed.
    pub open: u32,
    /// Tool calls, and how many of them went wrong.
    pub calls: u32,
    pub failed_calls: u32,
    /// Commands that ended with an error. That can be just right, for example for a test that fails.
    pub commands: u32,
    /// Edits, and how many of them did not fit the file.
    pub edits: u32,
    pub misfits: u32,
    /// Median seconds to the first word.
    pub first_word: Option<f64>,
    /// Tokens per second.
    pub reads: Option<f64>,
    pub writes: Option<f64>,
    pub prompt: u64,
    pub cached: u64,
    pub written: u64,
    /// How often older parts of a chat had to go.
    pub space: u32,
    /// The tool with the most comes first.
    pub troubles: Vec<Trouble>,
}

/// Calls of one tool that went wrong.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trouble {
    pub tool: String,
    pub times: u32,
    /// The most frequent messages, and how often each one came.
    pub messages: Vec<(String, u32)>,
}

/// Chats in which another agent program did the work. Its model is not one of ours.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Guest {
    pub program: String,
    /// Empty if the program chose it.
    pub model: String,
    pub chats: u32,
    pub jobs: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub about: String,
    /// A rough time for a mid-size local model.
    pub minutes: u32,
}

/// One run of one task. Records are only ever added.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub at: u64,
    pub engine: String,
    pub server: String,
    pub model: String,
    /// The size of the context that the app used.
    pub window: u32,
    /// What is known of the server.
    #[serde(default)]
    pub about: ServerFacts,
    #[serde(default, skip_serializing_if = "Asked::is_plain")]
    pub asked: Asked,
    pub task: String,
    /// Checks passed and checks in total.
    pub passed: u32,
    pub checks: u32,
    /// The model ended the task by itself.
    pub finished: bool,
    pub seconds: f64,
    pub requests: u32,
    pub prompt: u64,
    pub cached: u64,
    pub written: u64,
    /// Tool calls, and how many of them failed.
    pub calls: u32,
    pub failed_calls: u32,
    /// Median seconds to the first word.
    pub first_word: Option<f64>,
    /// Tokens per second while writing.
    pub speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    /// The checks that failed, in a few words each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missed: Vec<String>,
    /// The chat of this run. It can be opened like any other, but not changed.
    #[serde(default)]
    pub chat: String,
}

/// What the person set for the server that changes how the model answers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub send_thinking: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra: Option<Value>,
}

impl Asked {
    fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

/// What a server told about itself. Two settings of one model can be told apart by it. Empty means that it did not tell.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerFacts {
    /// llama.cpp, vLLM, Ollama or LM Studio.
    pub kind: String,
    pub version: String,
    /// How the model was made smaller, for example "Q4_K_M".
    pub quant: String,
    /// Who said how large the context is: `server`, `settings`, or `app` if nobody did or it was too much.
    pub window_from: String,
}

/// The task at work.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Now {
    pub server: String,
    pub model: String,
    /// The chosen tasks. They run in this order, and then again from the first one.
    pub tasks: Vec<String>,
    /// When the first one started, in milliseconds since 1970.
    pub since: u64,
    pub task: String,
    pub chat: String,
    /// It is number `turn` of `of`, counted from 1, and started `at`.
    pub turn: u32,
    pub of: u32,
    pub at: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Started(Now),
    Record(Box<Record>),
    /// With the reason if it could not go on. Nothing is recorded for a task that was not measured.
    Finished {
        problem: Option<String>,
    },
}
