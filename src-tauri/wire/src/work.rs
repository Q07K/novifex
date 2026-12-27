//! The files a chat changed: looking, keeping, taking back, checkpoints and worktrees.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    /// The files this chat changed and that differ from how they were before that, or from the last `Keep`.
    /// What the person or another chat changed in the folder is not among them.
    Changes {
        chat: String,
    },
    Keep {
        chat: String,
        paths: Vec<String>,
    },
    /// Takes the last `Keep` back: its files are on the list again, as they were before the chat changed them.
    Unkeep {
        chat: String,
    },
    /// Puts the files back. The state before that becomes a point too.
    Revert {
        chat: String,
        paths: Vec<String>,
        #[serde(default)]
        yours: Yours,
    },
    /// Goes on with putting files back after the program had ended in the middle of it.
    Finish {
        chat: String,
        #[serde(default)]
        yours: Yours,
    },
    /// What the list of changes does not tell.
    Besides {
        chat: String,
    },
    /// Runs the project's check command, or `command`.
    Check {
        chat: String,
        #[serde(default)]
        command: Option<String>,
    },
    /// Ends the check that runs for this chat.
    StopCheck {
        chat: String,
    },
    /// What a file looked like before the chat changed it, and how it is now. For pictures.
    Picture {
        chat: String,
        path: String,
    },
    Points {
        chat: String,
    },
    /// Puts the files this chat changed back to how they were at that moment.
    Restore {
        chat: String,
        point: String,
        #[serde(default)]
        yours: Yours,
    },
    /// How many files the chat changed, without their lines. The answer is `Answer::Sum`.
    Sum {
        chat: String,
    },
    /// The branch that a folder is on. The answer is `Answer::Branch`.
    Branch {
        folder: String,
    },
    Worktrees {
        folder: String,
    },
    /// Whether a worktree of this folder can be made. If not, it is refused with the reason. The answer is `Answer::Left`.
    CanCopy {
        folder: String,
    },
    /// Removes a worktree. Refuses if files would be lost, unless `force`.
    RemoveWorktree {
        path: String,
        force: bool,
    },
    /// What `BringBack` would do.
    Incoming {
        path: String,
    },
    /// Commits what is open in a worktree and merges its branch into the one it came from. If files are in the way, nothing
    /// changes there and the answer is `Answer::InTheWay`.
    BringBack {
        path: String,
        /// For the commit.
        message: String,
    },
}

/// What happens to files that are not only the work of the chat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Yours {
    /// If there are any, nothing is done and the answer is `Answer::Yours`.
    #[default]
    Ask,
    Leave,
    Overwrite,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Changes(Vec<Change>),
    /// Nothing was put back, because these files are not only the work of the chat. Ask, then send the order again.
    Yours(Vec<String>),
    Besides {
        /// How many files are not back yet, because the program ended while it put them back.
        rest: usize,
        /// Folders in which a command could have changed something, but nobody looked: git ignores them, or programs fill
        /// them.
        aside: Vec<String>,
    },
    Checked {
        command: String,
        ok: bool,
        output: String,
    },
    /// Both as base64, or nothing if there is no such file or no copy of it.
    Picture {
        was: Option<String>,
        now: Option<String>,
    },
    Points(Vec<Point>),
    Sum {
        files: usize,
        added: u32,
        removed: u32,
    },
    /// Nothing if the folder is in no repository or on no branch.
    Branch(Option<String>),
    Worktrees(Vec<Worktree>),
    /// Files that are not committed, so a new worktree would not have them.
    Left(Vec<String>),
    Incoming(Incoming),
    /// Files that both sides have changed.
    InTheWay(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub path: String,
    /// `added`, `changed` or `removed`.
    pub kind: String,
    pub added: u32,
    pub removed: u32,
    /// Empty if there is a `note` that says why.
    pub hunks: Vec<Hunk>,
    /// `large` or `binary`: there are no lines to show. `unkept`: there is no copy, so it cannot be put back either.
    /// `long`: too many lines to show.
    /// `ends`: line ends or invisible marks differ as well. `mode`: only the rights of the file differ.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// It is not only the work of the chat: the person, another chat or another program changed it too, or may have.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub yours: bool,
    /// Commands had a part in it. Then the times of the file are the only sign of who changed it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub command: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hunk {
    pub old: u32,
    pub new: u32,
    pub lines: Vec<DiffLine>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DiffLine {
    /// `+`, `-` or a space. `\` marks that the line before it has no newline at its end.
    pub sign: char,
    pub text: String,
}

/// The files as they were at one moment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub id: String,
    pub at: u64,
    /// The message it was made for.
    pub line: usize,
    /// The start of that message. Empty if the point was made right before files were put back.
    pub title: String,
    /// The files that were put back then, if there is no title.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Worktree {
    pub path: String,
    pub branch: String,
    pub changed: bool,
    /// Files and folders that are not committed. Without any, a submodule can still be the reason for `changed`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub open: Vec<String>,
    /// Files and folders that git ignores. They are in no commit, so they go with the folder.
    pub ignored: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
}

/// The work in a worktree that is not yet on the branch it came from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Incoming {
    /// The branch it goes to, and the folder that has it.
    pub into: String,
    pub folder: String,
    pub files: Vec<IncomingFile>,
    /// Some of it is not committed yet.
    pub open: bool,
    /// Files with open changes in `folder` that are in the way.
    pub blocked: Vec<String>,
    /// Other files that are staged there. Git merges nothing before they are committed or unstaged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub staged: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IncomingFile {
    pub path: String,
    pub added: u32,
    pub removed: u32,
}
