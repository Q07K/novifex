//! What the model can do. A tool says what it would touch before it runs, so that the rules can judge it.

pub mod browser;
pub mod canvas;
pub mod change;
mod command;
pub mod helper;
mod look;
pub mod marks;
pub mod panes;
mod tasks;

pub use command::shorten;
pub use look::walk;

use crate::exec::{Folder, Shell, Writes};
use novifex_model::Stop;
use novifex_rules::policy::Touch;
use novifex_rules::record::{Chat, Tool};
use serde_json::Value;
use std::time::Duration;

/// Where and for whom a tool runs.
pub struct At<'a> {
    pub folder: &'a Folder,
    pub shell: &'a Shell,
    pub stop: &'a Stop,
    pub chat: &'a Chat,
    pub chat_id: &'a str,
    /// Characters of output that still fit in this step.
    pub room: usize,
    /// What fits in a step that has nothing else in it.
    pub whole: usize,
    /// The model can see pictures, and the person has not taken them away.
    pub sees: bool,
    pub host: &'a dyn Host,
    /// What the rules have judged.
    pub touches: &'a [Touch],
}

/// What a tool can ask of the program around it.
pub trait Host {
    /// Shows output of a running command to the person.
    fn output(&self, text: &str);
    /// Hears when a command wrote something.
    fn wrote(&self, _writes: Writes) {}
    /// Runs a tool that only the app has, such as its browser.
    fn app(&self, tool: &str, arguments: &Value) -> Outcome;
    /// The same for something that is only worth a short wait. None means that no window answered.
    fn app_within(&self, _tool: &str, _arguments: &Value, _most: Duration) -> Option<Outcome> {
        None
    }
    /// Lets a helper that can only look do a piece of work, and returns its report.
    fn hand_over(&self, role: &str, task: &str) -> Outcome;
}

/// Said instead of a result that would have to be cut only because other results came first.
pub const NO_ROOM: &str = "[Not run: the results above already fill this step. Write down what you need from them, then call this again.]";

/// Text for the model. An error is text too: the model reads it and tries another way.
pub type Outcome = Result<String, String>;

pub trait Does: Send + Sync {
    fn tool(&self) -> Tool;
    /// A few words for the person, such as "Read src/a.rs".
    fn title(&self, arguments: &Value) -> String;
    /// What it would touch. An error means that the arguments make no sense, and nothing runs.
    fn touches(&self, arguments: &Value, folder: &Folder) -> Result<Vec<Touch>, String>;
    /// The same for a tool that has to ask the app about it.
    fn touches_in_app(
        &self,
        arguments: &Value,
        folder: &Folder,
        _app: &dyn Host,
    ) -> Result<Vec<Touch>, String> {
        self.touches(arguments, folder)
    }
    /// What the person sees in full before allowing it.
    fn detail(&self, arguments: &Value) -> String {
        serde_json::to_string_pretty(arguments).unwrap_or_default()
    }
    /// Title and detail of the question to the person, for a tool that has to look first at what is there or ask the app what
    /// its arguments stand for.
    fn question(
        &self,
        arguments: &Value,
        _folder: &Folder,
        _app: &dyn Host,
    ) -> Result<(String, String), String> {
        Ok((self.title(arguments), self.detail(arguments)))
    }
    fn run(&self, arguments: &Value, at: &mut At) -> Outcome;
}

/// The tools every chat has.
pub fn basic() -> Vec<Box<dyn Does>> {
    vec![
        Box::new(look::Read),
        Box::new(look::List),
        Box::new(look::Search),
        Box::new(change::Write),
        Box::new(change::Edit),
        Box::new(command::Run),
        Box::new(tasks::Todo),
    ]
}

/// Tools that are no use to a chat that may only look.
pub const ACT: [&str; 10] = [
    "write",
    "edit",
    "run",
    "remember",
    "browser_act",
    "terminal_run",
    "terminal_type",
    "canvas_change",
    "mcp_tools",
    "mcp_call",
];

/// Every tool this version knows, for showing older chats.
pub fn all() -> Vec<Box<dyn Does>> {
    let more = [
        vec![crate::memory::tool("".as_ref())],
        helper::tools(),
        browser::tools(),
        canvas::tools(),
        panes::tools(),
        crate::design::tools("".as_ref()),
        crate::extend::every(),
    ];
    basic()
        .into_iter()
        .chain(more.into_iter().flatten())
        .collect()
}

/// A text argument. Models also send numbers where text belongs.
pub fn text(arguments: &Value, key: &str) -> Result<String, String> {
    match &arguments[key] {
        Value::String(text) => Ok(text.clone()),
        Value::Number(number) => Ok(number.to_string()),
        Value::Null => Err(format!("The argument \"{key}\" is missing.")),
        _ => Err(format!("The argument \"{key}\" must be text.")),
    }
}

pub fn number(arguments: &Value, key: &str) -> Option<usize> {
    let value = &arguments[key];
    value
        .as_u64()
        .or_else(|| value.as_f64().map(|n| n as u64))
        .or_else(|| value.as_str()?.trim().parse().ok())
        .map(|n| n as usize)
}

pub fn flag(arguments: &Value, key: &str) -> bool {
    arguments[key].as_bool().unwrap_or(arguments[key] == "true")
}

/// Cuts a text to `most` characters at a line end, if it has one.
pub fn fit(text: &str, most: usize) -> &str {
    if text.len() <= most {
        return text;
    }
    let cut = &text[..text.floor_char_boundary(most)];
    cut.rfind('\n').map_or(cut, |n| &cut[..=n])
}

#[cfg(test)]
pub mod testing {
    use super::*;
    use crate::testing::Temp;
    use novifex_rules::record::{About, Instruction};

    /// Runs one tool the way the loop does, without asking anyone.
    pub fn go(temp: &Temp, tool: &dyn Does, arguments: &Value) -> Outcome {
        with_room(temp, tool, arguments, 20_000)
    }

    pub fn with_room(temp: &Temp, tool: &dyn Does, arguments: &Value, room: usize) -> Outcome {
        with_host(temp, tool, arguments, room, &Alone)
    }

    pub fn with_host(
        temp: &Temp,
        tool: &dyn Does,
        arguments: &Value,
        room: usize,
        host: &dyn Host,
    ) -> Outcome {
        let folder = Folder::open(temp.path()).unwrap();
        let touches = tool.touches(arguments, &folder)?;
        let chat = Chat::new(Instruction::new("x").unwrap(), About::default());
        let (shell, stop) = (Shell::find(), Stop::default());
        let whole = room.max(20_000);
        tool.run(
            arguments,
            &mut At {
                folder: &folder,
                shell: &shell,
                stop: &stop,
                chat: &chat,
                chat_id: "t",
                room,
                whole,
                sees: false,
                host,
                touches: &touches,
            },
        )
    }

    pub struct Alone;

    impl Host for Alone {
        fn output(&self, _text: &str) {}
        fn app(&self, _tool: &str, _arguments: &Value) -> Outcome {
            Err("no app".into())
        }
        fn hand_over(&self, _role: &str, _task: &str) -> Outcome {
            Err("nobody else".into())
        }
    }
}
