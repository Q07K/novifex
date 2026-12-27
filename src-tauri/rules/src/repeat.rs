//! Notices a model that goes round in circles.

use crate::record::{Call, Chat, Line};
use std::collections::HashMap;

/// The model is told after this many identical calls in a row.
pub const WARN: usize = 4;
/// The run stops after this many.
pub const STOP: usize = 8;

/// How many of the latest answered calls in a row were like this one: same tool, same arguments, same answer.
/// This one counts too.
pub fn in_a_row(chat: &Chat, call: &Call, answer: &str) -> usize {
    let mut answers = HashMap::new();
    let mut count = 1;
    for (_, line) in chat.live().rev() {
        match line {
            Line::Answered { call, text, .. } => {
                answers.insert(*call, text.as_str());
            }
            Line::Replied { calls, .. } => {
                for made in calls.iter().rev().filter(|c| c.id != call.id) {
                    // Not answered yet: it comes after this one.
                    let Some(text) = answers.get(&made.id) else {
                        continue;
                    };
                    // A warning may have been added to the end of the earlier answer.
                    if made.tool != call.tool
                        || made.arguments != call.arguments
                        || !text.starts_with(answer)
                    {
                        return count;
                    }
                    count += 1;
                }
            }
            // Something new was said, so trying again is fair.
            Line::Said { .. } | Line::Continued => break,
            _ => {}
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{About, Instruction};

    #[test]
    fn counts_only_the_same_call_with_the_same_answer() {
        let mut chat = Chat::new(Instruction::new("x").unwrap(), About::default());
        let mut go = |arguments: &str, answer: &str| {
            let call = Call {
                id: chat.next_id(),
                tool: "read".into(),
                arguments: arguments.into(),
            };
            let calls = vec![call.clone()];
            chat.push(Line::Replied {
                text: String::new(),
                thinking: String::new(),
                calls,
                usage: None,
            })
            .unwrap();
            let count = in_a_row(&chat, &call, answer);
            chat.push(Line::Answered {
                call: call.id,
                ok: true,
                text: format!("{answer}!"),
                pictures: Vec::new(),
            })
            .unwrap();
            count
        };
        assert_eq!(
            [
                go("a", "1"),
                go("a", "1"),
                go("a", "1"),
                go("a", "2"),
                go("b", "2"),
                go("a", "2")
            ],
            [1, 2, 3, 1, 1, 1]
        );
    }
}
