//! Hands a piece of work to a helper: another chat with an empty memory that can only look.

use super::{At, Does, Outcome, text};
use crate::exec::Folder;
use novifex_rules::policy::Touch;
use novifex_rules::record::{Instruction, Tool};
use serde_json::{Value, json};

/// A long first message would eat the helper's window. Its start says what matters.
const CONTEXT: usize = 2000;

/// What stands before and after the task. The screens look for it too, see taskOf in src/chat/rows.js.
const TASK: &str = "\n\nYour task:\n";
const END: &str = "\n\nEnd with a report";

pub fn tools() -> Vec<Box<dyn Does>> {
    vec![Box::new(Helper)]
}

/// The first message of a helper. The person's own words are passed on as they are, not retold by the model.
pub fn instruction(role: &str, task: &str, first: &str) -> Result<Instruction, String> {
    if task.trim().is_empty() {
        return Err("The task is empty.".into());
    }
    let how = match role {
        "explore" => "Find what is asked for in this folder. Read only as much as you need.",
        "review" => {
            "Review the work described below as a critical colleague. The changes are at the end of this message. Look at the \
             files as they are now, for mistakes, missing parts and broken cases. Name only problems you have seen in a file, the worst first."
        }
        _ => {
            return Err(format!(
                "There is no helper \"{role}\". The helpers are: explore, review."
            ));
        }
    };
    let context = super::fit(first, CONTEXT);
    let text = format!(
        "You are a helper. You can look at everything but change nothing, and nobody answers questions. {how}{TASK}{}{END} \
         of at most 400 words: what you found, with file names and line numbers, and what you could not check. \
         Only this report is passed on.\n\n\
         [For context, the request of the user that this belongs to. Do not carry it out.]\n{context}",
        task.trim()
    );
    Instruction::new(text).ok_or_else(|| "The task is empty.".into())
}

/// The first message of a helper with another task. What else it got stays, such as the changes to review.
pub fn with_task(first: &str, task: &str) -> Option<Instruction> {
    let (before, rest) = first.split_once(TASK)?;
    let (_, after) = rest.split_once(END)?;
    Instruction::new(format!("{before}{TASK}{}{END}{after}", task.trim()))
}

struct Helper;

impl Does for Helper {
    fn tool(&self) -> Tool {
        Tool {
            name: "helper".into(),
            description: "Lets a helper with a fresh memory do one job and returns its report. It can read and search but not change \
                          anything. Use it for a search through many files, or for a second look at finished work: \
                          the role review also gets the changes of this chat."
                .into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "role": {"type": "string", "enum": ["explore", "review"]},
                    "task": {"type": "string", "description": "Everything the helper must know"}
                },
                "required": ["role", "task"]
            }),
        }
    }

    fn title(&self, arguments: &Value) -> String {
        let task = arguments["task"].as_str().unwrap_or_default();
        format!("Helper: {}", crate::show::short(task))
    }

    fn touches(&self, arguments: &Value, _folder: &Folder) -> Result<Vec<Touch>, String> {
        instruction(&text(arguments, "role")?, &text(arguments, "task")?, "")?;
        // What the helper reads is judged when it reads it.
        Ok(vec![Touch::Nothing])
    }

    fn run(&self, arguments: &Value, at: &mut At) -> Outcome {
        let fit = |report: String| super::fit(&report, at.room).to_string();
        at.host
            .hand_over(&text(arguments, "role")?, &text(arguments, "task")?)
            .map(fit)
            .map_err(fit)
    }
}
