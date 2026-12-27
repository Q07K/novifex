//! What the app and the engine say to each other: one JSON value per line, orders in and events out.
//! Only shapes live here. The engine's own types never appear, so the record of a chat can change without the screen.

pub mod chat;
pub mod design;
pub mod evaluate;
pub mod extend;
pub mod files;
pub mod model;
pub mod settings;
pub mod work;

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Goes up when an older app could misread something below.
pub const VERSION: u32 = 1;
/// How long the engine may take to end if it still changes files of the person. While it puts files back, the time starts
/// again with each one. Whoever started it waits a bit longer after its last line.
pub const ENDING: Duration = Duration::from_secs(60);

/// One line from the app. The answer carries the same `id`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Order {
    pub id: u64,
    #[serde(rename = "do")]
    pub command: Command,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    /// The first line. The engine answers with its own version and does nothing if they differ.
    Hello {
        app: String,
        version: u32,
    },
    Ping,
    /// Answers as soon as no order changes files of the person any more. Until then nobody should close the app.
    Finished,
    /// Stop everything, write it down and end.
    Quit,
    Chat(chat::Command),
    Model(model::Command),
    Evaluate(evaluate::Command),
    Work(work::Command),
    Extend(extend::Command),
    Design(design::Command),
    Files(files::Command),
    Settings(settings::Command),
}

/// One line from the engine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    /// Goes up by one. A gap means a line was lost.
    pub n: u64,
    pub event: Event,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    /// The answer to an order.
    Done {
        id: u64,
        answer: Answer,
    },
    /// The order was not carried out. `why` is for the person.
    Refused {
        id: u64,
        why: String,
    },
    Chat(chat::Event),
    Evaluate(evaluate::Event),
    Model(model::Event),
    /// Files of this chat changed, so a shown diff is out of date.
    Changed {
        chat: String,
    },
    /// So many files of this chat are back as they were, and there is more to do until `done` is `of`.
    PuttingBack {
        chat: String,
        done: usize,
        of: usize,
    },
    /// What the check that runs for this chat has printed since the last time.
    Checking {
        chat: String,
        text: String,
    },
    /// The person's settings changed, maybe in another window.
    SettingsChanged,
    /// Something the person should know that belongs to no chat.
    Notice {
        text: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Nothing,
    Hello {
        engine: String,
        version: u32,
        /// The folder with the settings, chats and notes.
        #[serde(default)]
        home: String,
    },
    Chat(chat::Answer),
    Model(model::Answer),
    Evaluate(evaluate::Answer),
    Work(work::Answer),
    Extend(extend::Answer),
    Design(design::Answer),
    Files(files::Answer),
    Settings(settings::Answer),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The screen is written in JavaScript and depends on these exact words.
    #[test]
    fn orders_and_notes_look_like_this() {
        let order = Order {
            id: 3,
            command: Command::Chat(chat::Command::Stop { chat: "a".into() }),
        };
        let json = r#"{"id":3,"do":{"chat":{"stop":{"chat":"a"}}}}"#;
        assert_eq!(serde_json::to_string(&order).unwrap(), json);
        assert_eq!(serde_json::from_str::<Order>(json).unwrap(), order);
        assert_eq!(
            serde_json::from_str::<Order>(r#"{"id":1,"do":"ping"}"#)
                .unwrap()
                .command,
            Command::Ping
        );
        let note = Note {
            n: 1,
            event: Event::Done {
                id: 3,
                answer: Answer::Nothing,
            },
        };
        assert_eq!(
            serde_json::to_string(&note).unwrap(),
            r#"{"n":1,"event":{"done":{"id":3,"answer":"nothing"}}}"#
        );
        let step = Event::Model(model::Event::Checking {
            address: "a".into(),
            step: model::Step::Look,
            findings: Vec::new(),
        });
        assert_eq!(
            serde_json::to_string(&step).unwrap(),
            r#"{"model":{"checking":{"address":"a","step":"look","findings":[]}}}"#
        );
        assert_eq!(
            serde_json::to_string(&Event::SettingsChanged).unwrap(),
            r#""settings_changed""#
        );
    }

    #[test]
    fn a_start_needs_only_a_folder_and_a_text() {
        let json = r#"{"id":1,"do":{"chat":{"start":{"folder":"/w","text":"hi"}}}}"#;
        let Command::Chat(chat::Command::Start(start)) =
            serde_json::from_str::<Order>(json).unwrap().command
        else {
            panic!()
        };
        assert_eq!(
            (start.folder.as_str(), start.text.as_str(), start.mode),
            ("/w", "hi", None)
        );
    }
}
