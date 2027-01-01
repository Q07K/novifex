//! Looking at the files of a folder. Nothing here changes one, and nothing outside the folder is opened.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    /// What is directly in each of these folders. "" is the folder itself.
    List {
        folder: String,
        paths: Vec<String>,
    },
    Read {
        folder: String,
        path: String,
    },
    /// A piece of a file, for a film or a sound. These are too large for one answer.
    Piece {
        folder: String,
        path: String,
        /// The first byte of it. How long it is, the engine says.
        from: u64,
    },
    /// Files whose path has all of these words. What git ignores is left out.
    Find {
        folder: String,
        words: String,
    },
    /// Lines that have this text, large or small letters. What git ignores is left out.
    Search {
        folder: String,
        text: String,
    },
    /// Which of these paths there are. A model or a program may have written them, so any text is fine.
    Known {
        folder: String,
        paths: Vec<String>,
    },
    /// What is not committed, as git sees it. Nothing without git.
    Marks {
        folder: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    /// In the order of the question.
    Listed(Vec<Listing>),
    Content(Content),
    Piece(Piece),
    /// The best ones first.
    Found(Vec<String>),
    Hits {
        hits: Vec<Hit>,
        /// There are others, or it took too long.
        more: bool,
    },
    /// In the order of the question.
    Known(Vec<Known>),
    /// A folder that is new as a whole stands for all that is in it.
    Marks(BTreeMap<String, Mark>),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Listing {
    pub path: String,
    /// Folders first, then by name.
    pub entries: Vec<Entry>,
    /// There are others.
    pub more: bool,
    /// Why it cannot be read, for the person. Otherwise empty.
    pub why: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub folder: bool,
    pub size: u64,
    /// Milliseconds since 1970.
    pub changed: u64,
    /// Git ignores it. What is inside an ignored folder does not say so itself.
    pub ignored: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Content {
    /// With `/` and without links in it.
    pub path: String,
    pub size: u64,
    pub changed: u64,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// An SVG is text, too.
    Text {
        text: String,
        /// Only the beginning, because the file is long.
        cut: bool,
    },
    Picture {
        base64: String,
        /// For example `image/png`, from its first bytes.
        kind: String,
    },
    /// A film or a sound. It is read in pieces.
    Media {
        /// For example `video/mp4`, from its first bytes. Whether there is a picture in it, only the player knows.
        kind: String,
    },
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    /// Empty at the end of the file.
    pub base64: String,
    /// Of the whole file. If one of them is another than before, the pieces do not belong together.
    pub size: u64,
    pub changed: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hit {
    pub path: String,
    /// Counted from 1.
    pub line: usize,
    /// The line, or the part of it around the hit.
    pub text: String,
    /// Where the hit is in `text`, counted the way JavaScript does.
    pub from: usize,
    pub to: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Known {
    /// As the app writes it, "." for the folder itself, or empty if there is no such thing in the folder.
    pub path: String,
    pub folder: bool,
    pub size: u64,
    pub changed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    New,
    Changed,
    Removed,
    Moved,
    Clash,
}
