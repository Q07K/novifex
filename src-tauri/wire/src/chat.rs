//! Chats: starting, steering, stopping, and what the screen shows of them.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    /// Every chat, newest first.
    List,
    /// The agent programs a chat can be started with.
    Guests,
    Start(Start),
    /// Keeps a PNG or JPEG file for a message. The answer has the name that the message brings along.
    AddPicture {
        base64: String,
    },
    /// Such a picture, to show it.
    Picture {
        name: String,
    },
    /// Answers with the whole chat. Its events follow from then on.
    Open {
        chat: String,
    },
    /// What fills the context of a chat now, see `Context`.
    Context {
        chat: String,
    },
    /// Looks whether another program has gone on with these chats or stopped working on them. What is new follows as events,
    /// and so do the cards of chats that another program has started since the last list.
    /// A screen sends this every one or two seconds for what it shows. Only the names and sizes of files are looked at.
    Follow {
        chats: Vec<String>,
    },
    /// `seen` is the number of the last line on the screen. An idle chat that has grown since then refuses the message,
    /// because the person may be answering a question that is no longer the last one. Messages that wait in an idle chat go
    /// out first, and an empty `text` sends only them.
    Send {
        chat: String,
        text: String,
        #[serde(default)]
        when: When,
        #[serde(default)]
        seen: Option<usize>,
        /// Names of pictures, see `AddPicture`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pictures: Vec<String>,
    },
    /// Takes back the message with this `place` if it is still in the queue.
    Unsend {
        chat: String,
        place: usize,
    },
    Stop {
        chat: String,
    },
    /// Goes on after a stop, a failure or a restart. With `hide`, no model of this chat gets the pictures so far any more.
    Continue {
        chat: String,
        #[serde(default)]
        hide: bool,
    },
    /// Goes back to right before message `line` and says `text` instead. With `files`, the files go back too.
    Resend {
        chat: String,
        line: usize,
        text: String,
        #[serde(default)]
        files: bool,
        /// Names of pictures, see `AddPicture`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pictures: Vec<String>,
    },
    /// A new chat with everything up to and including `line`.
    Fork {
        chat: String,
        line: usize,
    },
    /// Goes on with a chat whose copy of the folder was removed: in a new copy, or as a new chat in the person's folder.
    GoOn {
        chat: String,
        copy: bool,
    },
    /// A quick question about this chat that does not disturb it. It cannot change anything.
    Side {
        chat: String,
        text: String,
        /// Names of pictures, see `AddPicture`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pictures: Vec<String>,
    },
    /// Lets a helper with an empty memory work next to this chat. `role` is `explore` or `review`.
    /// Its last reply is its report. Nothing reaches this chat unless the person sends it there.
    /// With `carry`, it starts with a copy of the chat instead and always has the same model.
    Help {
        chat: String,
        role: String,
        text: String,
        #[serde(default)]
        carry: bool,
        /// Without these, the settings decide.
        #[serde(default)]
        server: Option<String>,
        #[serde(default)]
        model: Option<String>,
        /// Names of pictures, see `AddPicture`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pictures: Vec<String>,
    },
    Rename {
        chat: String,
        title: String,
    },
    /// Moves the chat to the bin folder. Nothing is erased.
    Remove {
        chat: String,
    },
    /// Takes a chat out of the bin again.
    Unremove {
        chat: String,
    },
    SetMode {
        chat: String,
        mode: Mode,
    },
    SetModel {
        chat: String,
        server: String,
        model: String,
    },
    /// How much the model thinks from its next request on. Without it, the server decides. `SetModel` takes it back,
    /// because another model may not know it.
    SetEffort {
        chat: String,
        #[serde(default)]
        effort: Option<Effort>,
    },
    /// Groups of tools that a running chat gets from now on, named as in `Start`. It keeps those it has.
    Give {
        chat: String,
        with: Vec<String>,
    },
    /// The person's word on an `Ask`.
    Decide {
        ask: String,
        verdict: Verdict,
        #[serde(default)]
        note: String,
    },
    /// The result of an `AppTool`.
    ToolDone {
        ask: String,
        ok: bool,
        text: String,
        /// Names from `AddPicture`: what the tool saw.
        #[serde(default)]
        pictures: Vec<String>,
    },
    /// What is written in the message boxes but not sent.
    Drafts,
    /// Keeps the content of a message box until it is sent. Its name is `new`, a chat, or `side-` and a chat. What a
    /// draft looks like is up to the screens. Without one, the box is empty.
    Keep {
        name: String,
        #[serde(default)]
        draft: Option<Value>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Start {
    pub folder: String,
    pub text: String,
    /// The address of a server from the settings. Without it, the default one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Without it, the server decides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<Effort>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    /// Work in a new worktree of the folder's repository.
    #[serde(default)]
    pub worktree: bool,
    /// Tools beyond the basic ones: `helper`, `browser`, `canvas`, `design`. More can follow with `Give`, but then the
    /// server has to read the whole chat again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<String>,
    /// The id of a `Guest`. Without it, our own engine works on the chat. It cannot change later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guest: Option<String>,
    /// Names of pictures, see `AddPicture`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<String>,
}

/// A picture of a message. Its name leads to the file, its size is in pixels.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    pub name: String,
    pub width: u32,
    pub height: u32,
}

/// Another agent program on this computer. The person installed it and signed in to it; we only start it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guest {
    pub id: String,
    pub title: String,
    /// Its version, if it is installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Why it cannot be used now, in words for the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum When {
    /// Before the model's next step.
    #[default]
    Now,
    /// When the work at hand is finished.
    After,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Look,
    #[default]
    Ask,
    All,
}

/// How much the model thinks before it answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effort {
    Low,
    Medium,
    High,
    Xhigh,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Once,
    /// Also for the same thing later in this chat, until the program ends. It is not written down, because a command could
    /// change a file.
    Always,
    No,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    List(Vec<Card>),
    Guests(Vec<Guest>),
    Chat(Box<View>),
    /// The id of a new chat.
    Started {
        chat: String,
    },
    /// By the name of the box.
    Drafts(BTreeMap<String, Value>),
    Added(Picture),
    /// A picture as a `data:` address.
    Picture(String),
    Context(Box<Context>),
}

/// What fills the context of a chat, sorted by what it is for. A server only counts the whole. So the parts are our own
/// guess, made to fit what it counted.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Context {
    /// The same number as `Meter::used`, and the sum of all `parts`.
    pub used: u32,
    /// 0 if nobody knows it.
    pub window: u32,
    /// Kept free for the next reply.
    pub reserve: u32,
    /// From here on, results of older tool calls are left out. 0 if the app does not decide that.
    pub clears_at: u32,
    /// From here on, older messages are summed up. 0 like above.
    pub sums_at: u32,
    /// What the server counted for the last request, and for the reply to it.
    pub prompt: u32,
    pub reply: u32,
    /// So much of `prompt` the server did not have to read again.
    pub cached: u32,
    /// Without it, no server has counted yet and `used` is a guess, too.
    pub counted: bool,
    /// Guess of what came after that reply and goes out with the next request.
    pub coming: u32,
    /// Results of tools that are left out by now, and what that saves.
    pub cleared: Freed,
    /// Messages that a summary stands for by now, and what that saves.
    pub summed: Freed,
    pub parts: Vec<Part>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Freed {
    pub count: usize,
    pub tokens: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub kind: Purpose,
    pub tokens: u32,
    /// The largest first.
    pub items: Vec<Piece>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    /// Empty for all the small ones that are not named.
    pub name: String,
    pub note: String,
    pub tokens: u32,
    /// How many things this is.
    pub count: usize,
    /// Its place in the chat, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
}

/// What something in the context is for. A call of a tool and its result are one thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    /// Our instructions how to work.
    Guide,
    /// Those for the canvas.
    Canvas,
    /// AGENTS.md of the project.
    Rules,
    /// Notes from earlier chats.
    Notes,
    /// The definitions of our tools.
    Tools,
    /// Messages of the person.
    Said,
    Pictures,
    /// Text of the model.
    Replies,
    Thinking,
    /// What the app told the model.
    Reminders,
    /// What stands for older messages.
    Summary,
    /// Reading, searching and changing files.
    Files,
    Commands,
    /// Work on the canvas and on results.
    Design,
    Browser,
    Helpers,
    Tasks,
    Skills,
    Mcp,
    Other,
    /// What the server counted and our guess does not explain.
    Rest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Main,
    Fork,
    Side,
    Agent,
    /// The record of a model test. It is not in the list and can only be read.
    Test,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Finished, or not started yet.
    Idle,
    /// Another request is using the model server.
    InLine,
    /// The server reads the request.
    Reading,
    /// The server did not answer as it should, and the request is sent again.
    Retrying,
    Writing,
    Running,
    /// Waits for the person.
    Asking,
    Stopped,
    Failed,
    /// Another program is working on this chat.
    Elsewhere,
}

/// One row in the list of chats.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub id: String,
    pub title: String,
    pub folder: String,
    /// The folder of the person, if the chat works in a copy of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<String>,
    /// That copy was removed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub state: State,
    pub server: String,
    pub model: String,
    /// Without it, the server decides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<Effort>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guest: Option<String>,
    /// Why it has this model: `hand` (picked for this chat), `folder` or `person` (from the settings), or `missing` (the
    /// server no longer has the one from the settings). Without it, a helper has the model of its chat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<String>,
    /// Milliseconds since 1970.
    pub changed: u64,
}

/// Everything needed to draw a chat.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub card: Card,
    pub mode: Mode,
    pub items: Vec<Item>,
    /// The number of lines in the record. Send it back as `seen`.
    pub lines: usize,
    /// The reply being written.
    pub draft: Draft,
    /// Messages that wait for their turn.
    pub queue: Vec<Queued>,
    pub asks: Vec<Ask>,
    pub meter: Meter,
    pub todo: Vec<Todo>,
    /// Why nothing comes from the model server, as `Event::Trouble` tells it.
    #[serde(default)]
    pub trouble: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    pub text: String,
    pub thinking: String,
    /// Tools the model has started to ask for.
    pub tools: Vec<Coming>,
}

/// A call that is still being written.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coming {
    pub tool: String,
    /// The file it is about, as soon as the model has written that.
    pub path: String,
    /// How many lines of the file have come.
    pub lines: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Queued {
    /// Belongs to this message alone. `Unsend` takes it.
    pub place: usize,
    pub text: String,
    pub when: When,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<Picture>,
}

/// One line of the record, as the person sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    /// Its number in the record. `Resend` and `Fork` take it.
    pub line: usize,
    /// Milliseconds since 1970.
    pub at: u64,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    Said {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pictures: Vec<Picture>,
    },
    /// The app reminded the model of something.
    Reminded {
        text: String,
    },
    Replied {
        text: String,
        #[serde(default)]
        thinking: String,
        calls: Vec<Call>,
        #[serde(default)]
        spent: Option<Spent>,
    },
    /// A reply that broke off. `why` is `person`, `length` or `server`.
    Cut {
        text: String,
        why: String,
    },
    /// The answer of tool call `call`.
    Answered {
        call: u32,
        ok: bool,
        text: String,
        /// What the tool saw.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pictures: Vec<Picture>,
    },
    /// Older tool results are no longer sent to the model.
    Cleared {
        count: usize,
    },
    /// The older part of the chat was replaced by these notes for the model. The person still sees all of it.
    Summed {
        text: String,
    },
    Failed {
        reason: String,
        /// The server refuses pictures. `Continue` with `hide` helps then.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        pictures: bool,
    },
    /// The model gets none of the pictures before this any more.
    Hidden,
    /// A hook of a plugin has blocked the message in this line, so the model did not get it.
    Barred {
        line: usize,
        reason: String,
    },
    /// The rules file of the project is too long. The model got `sent` of its `all` characters.
    RulesCut {
        sent: usize,
        all: usize,
    },
    Continued,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub id: u32,
    pub tool: String,
    /// A few words, such as "Read src/a.rs".
    pub title: String,
    pub arguments: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spent {
    pub prompt: u32,
    pub cached: u32,
    pub reply: u32,
}

/// How full the context window is, in tokens.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meter {
    pub used: u32,
    pub window: u32,
    /// From this many tokens on, older results of tools are taken out. 0 if another program works on the chat, which
    /// has its own rules.
    #[serde(default)]
    pub clears_at: u32,
    /// From this many tokens on, the older part is summed up.
    #[serde(default)]
    pub sums_at: u32,
    /// With which effort the server has read the chat. With another one, most read all of it again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<Effort>,
    /// With which other efforts it has read the chat before, `null` for its own default. It may still have what it read then.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub earlier: Vec<Option<Effort>>,
    /// Tokens that it read in a second when it last read many. 0 if nobody knows.
    #[serde(default)]
    pub speed: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Todo {
    pub text: String,
    /// `open`, `done` or `dropped`.
    pub state: String,
}

/// Something only the person may allow.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ask {
    /// Never used twice, also not after a restart.
    pub id: String,
    pub chat: String,
    pub tool: String,
    pub title: String,
    /// The command, the path or the change, in full.
    pub detail: String,
    pub why: String,
    pub folder: String,
    /// What `Verdict::Always` would cover, in a few words for each thing. If it is empty, there is nothing to choose.
    #[serde(default)]
    pub always: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    /// A chat is new or its row changed.
    Card(Card),
    Removed {
        chat: String,
    },
    Item {
        chat: String,
        item: Item,
    },
    /// The chat went back, so everything on the screen is out of date.
    View(Box<View>),
    /// More of the reply being written. `kind` is `text`, `thinking` or `tool`.
    Draft {
        chat: String,
        kind: String,
        text: String,
    },
    /// What is known of the last tool in the draft by now.
    Coming {
        chat: String,
        path: String,
        lines: usize,
    },
    /// Forget the draft: the reply is complete, or it starts again.
    DraftGone {
        chat: String,
    },
    Queue {
        chat: String,
        queue: Vec<Queued>,
    },
    Meter {
        chat: String,
        meter: Meter,
    },
    /// Why nothing comes from the model server: what it answered, while the request is sent again, or that it has been
    /// silent for some minutes. The work goes on. `why` is empty as soon as something comes.
    Trouble {
        chat: String,
        why: String,
    },
    Todo {
        chat: String,
        todo: Vec<Todo>,
    },
    /// What the person may want to say next. It holds until the chat goes on.
    Suggestion {
        chat: String,
        text: String,
    },
    Ask(Ask),
    /// Decided, or no longer needed.
    AskGone {
        chat: String,
        ask: String,
    },
    /// Only the app can run this tool. It answers with `ToolDone`.
    AppTool {
        ask: String,
        chat: String,
        tool: String,
        arguments: String,
    },
    /// Output of a running command.
    Output {
        chat: String,
        call: u32,
        text: String,
    },
}
