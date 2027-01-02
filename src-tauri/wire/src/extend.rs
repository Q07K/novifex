//! Skills, plugins and MCP servers.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    /// `folder` is the project, or empty.
    List {
        folder: String,
    },
    /// `kind` is `skill`, `offer` (the model may choose the skill itself), `plugin`, `mcp`, or `hooks` for those of the
    /// plugin `name`.
    /// A skill is named by its `path`, because two of them can have the same name.
    /// Turning on a plugin, its hooks or a server says that the person has seen what it starts.
    Turn {
        kind: String,
        name: String,
        on: bool,
        /// The project a skill belongs to.
        #[serde(default)]
        folder: String,
    },
    /// The whole text of a skill.
    ReadSkill {
        folder: String,
        path: String,
    },
    /// Copies a plugin from a folder on this computer. It is off until it is turned on.
    AddPlugin {
        path: String,
    },
    RemovePlugin {
        name: String,
    },
    /// Adds a server, or changes the one with this name. A value `(saved)` stays as it was.
    SaveMcp(McpServer),
    RemoveMcp {
        name: String,
    },
    /// Ends the server in every chat, also while it starts. It starts again when a chat needs it.
    EndMcp {
        name: String,
    },
    /// Starts the server, lists its tools and ends it. Says that the person has seen what it starts.
    TryMcp {
        name: String,
        folder: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    List {
        skills: Vec<Skill>,
        plugins: Vec<Plugin>,
        mcp: Vec<Mcp>,
        /// Tokens that everything turned on takes in each request of a new chat.
        #[serde(default)]
        cost: u32,
        /// The folder where the person keeps skills of their own.
        #[serde(default)]
        place: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        problems: Vec<String>,
    },
    Tools(Vec<McpTool>),
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Skill {
    /// What the person types after `/`.
    pub name: String,
    pub about: String,
    /// The extra tools it works with, as `with` of a new chat names them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
    /// `app`, `person`, `project` or the name of a plugin.
    pub from: String,
    pub path: String,
    /// Works with `/name`. Skills of a project do too, so say where a skill comes from wherever it can be chosen.
    pub on: bool,
    /// The model may also choose it itself.
    #[serde(default)]
    pub offered: bool,
    /// Rough size of its text in tokens.
    pub size: u32,
    /// Tokens that offering it takes in every request.
    #[serde(default)]
    pub cost: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plugin {
    pub name: String,
    pub version: String,
    pub about: String,
    pub on: bool,
    pub skills: u32,
    pub mcp: u32,
    /// The folder it was copied from.
    #[serde(default)]
    pub source: String,
    /// Also those that never run here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hooks: Vec<Hook>,
    #[serde(default)]
    pub hooks_on: bool,
    /// They are on, but the person has allowed others than these. Until they say yes again, none of them runs.
    #[serde(default)]
    pub hooks_wait: bool,
    /// Parts of it that Novifex does not use: `commands`, `agents`, `lsp`, `styles`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

/// A program that a plugin wants to run at a set time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hook {
    /// The name that Claude Code has for the time, such as `PreToolUse`.
    pub on: String,
    pub matcher: String,
    pub command: String,
    /// It can make the model work again in a chat that rests.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wakes: bool,
    /// Why it never runs here: `event`, `kind`, `matcher`, `if`, `modules` or `skill`. Of the last two, `command` is a
    /// file and the name of the skill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unused: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mcp {
    /// What the person saved in `env` and `headers` reads `(saved)`.
    pub server: McpServer,
    /// `person` or the name of a plugin.
    pub from: String,
    pub on: bool,
    pub running: bool,
    /// The person has seen exactly this command or address and allowed it.
    #[serde(default)]
    pub known: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    /// The end of what it printed the last time.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub output: String,
}

/// Either a program to start or an address to reach.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct McpServer {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Sent with every request to `url`, for example a key.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct McpTool {
    pub name: String,
    pub about: String,
    /// Tokens its full description would take in every request.
    #[serde(default)]
    pub size: u32,
}
