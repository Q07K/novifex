//! The task list.

use super::{At, Does, Outcome};
use crate::exec::Folder;
use novifex_rules::policy::Touch;
use novifex_rules::record::Tool;
use novifex_rules::todo;
use serde_json::{Value, json};

pub struct Todo;

impl Does for Todo {
    fn tool(&self) -> Tool {
        Tool {
            name: todo::TOOL.into(),
            description: "Your task list. add puts items at the end, done and drop take item numbers. Returns what is left.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "add": {"type": "array", "items": {"type": "string"}},
                    "done": {"type": "array", "items": {"type": "integer"}},
                    "drop": {"type": "array", "items": {"type": "integer"}}
                }
            }),
        }
    }

    fn title(&self, arguments: &Value) -> String {
        let count = |key: &str| arguments[key].as_array().map_or(0, Vec::len);
        match (count("add"), count("done")) {
            (0, 0) => "Update the task list".into(),
            (0, done) => format!("Finish {done} task{}", if done == 1 { "" } else { "s" }),
            (add, _) => format!("Plan {add} task{}", if add == 1 { "" } else { "s" }),
        }
    }

    fn touches(&self, _arguments: &Value, _folder: &Folder) -> Result<Vec<Touch>, String> {
        Ok(vec![Touch::Nothing])
    }

    fn run(&self, arguments: &Value, at: &mut At) -> Outcome {
        let mut items = todo::list(at.chat);
        todo::apply(&mut items, arguments)?;
        Ok(todo::show(&items, 5))
    }
}
