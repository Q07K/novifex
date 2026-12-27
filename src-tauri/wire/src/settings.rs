//! Settings of the person and of a project, and where each value comes from.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    /// What applies in a folder. Without one, the person's own settings.
    Read {
        #[serde(default)]
        folder: Option<String>,
    },
    /// Changes the given keys and leaves the rest. `null` removes a key.
    Write {
        scope: Scope,
        #[serde(default)]
        folder: Option<String>,
        values: Value,
    },
    /// Notes that new chats in this folder start with.
    Memories { folder: String },
    /// Adds or replaces a note. An empty text removes it.
    SaveMemory {
        folder: String,
        name: String,
        text: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    pub name: String,
    pub text: String,
    /// Milliseconds since 1970.
    pub at: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Person,
    /// The person's own choice for one folder. It is kept with the settings of the person, not in the folder, so nobody
    /// else gets it. So far it holds `roles`.
    Folder,
    /// Shared with everyone who works in the folder. It can only make things stricter.
    Project,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Settings {
        /// The values that apply now.
        values: Value,
        /// Key and `default`, `person`, `project` or `locked`. For `roles`, each role and `person` or `folder`.
        from: Value,
        /// Lines that were ignored, in words for the person.
        problems: Vec<String>,
        /// By the address of a server: the folders where a model of it was chosen for some kind of work.
        #[serde(default)]
        used_in: BTreeMap<String, Vec<String>>,
        /// Where the person's own settings are, for the person to read.
        #[serde(default)]
        file: String,
    },
    Memories(Vec<Memory>),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_without_the_newer_parts_can_be_read() {
        let old = r#"{"settings": {"values": {}, "from": {}, "problems": []}}"#;
        let Ok(Answer::Settings { used_in, file, .. }) = serde_json::from_str(old) else {
            panic!()
        };
        assert!(used_in.is_empty() && file.is_empty());
    }
}
