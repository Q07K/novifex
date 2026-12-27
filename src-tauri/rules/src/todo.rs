//! The task list a model keeps while it works. It is rebuilt from the calls in the chat, so it survives when older
//! messages are removed. Items are changed by number: sending a long list again for every step would fill a small window.

use crate::record::{Chat, Line};
use serde_json::Value;
use std::collections::HashSet;

pub const TOOL: &str = "todo";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Open,
    Done,
    Dropped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub text: String,
    pub state: State,
}

/// The list after every `todo` call that was answered well.
pub fn list(chat: &Chat) -> Vec<Item> {
    list_at(chat, usize::MAX)
}

/// The list as it was at this line.
pub fn list_at(chat: &Chat, line: usize) -> Vec<Item> {
    let good: HashSet<u32> = chat
        .live()
        .take_while(|(n, _)| *n < line)
        .filter_map(|(_, line)| match line {
            Line::Answered { call, ok: true, .. } => Some(*call),
            _ => None,
        })
        .collect();
    let mut items = Vec::new();
    for (_, line) in chat.live() {
        let Line::Replied { calls, .. } = line else {
            continue;
        };
        for call in calls
            .iter()
            .filter(|c| c.tool == TOOL && good.contains(&c.id))
        {
            if let Ok(arguments) = serde_json::from_str(&call.arguments) {
                let _ = apply(&mut items, &arguments);
            }
        }
    }
    items
}

/// Applies one call. Numbers start at 1, as the model sees them.
pub fn apply(items: &mut Vec<Item>, arguments: &Value) -> Result<(), String> {
    let mut changed = items.clone();
    for text in strings(&arguments["add"]) {
        if !text.trim().is_empty() {
            changed.push(Item {
                text: text.trim().to_string(),
                state: State::Open,
            });
        }
    }
    for (key, state) in [("done", State::Done), ("drop", State::Dropped)] {
        for number in numbers(&arguments[key]) {
            match number.checked_sub(1).and_then(|n| changed.get_mut(n)) {
                Some(item) => item.state = state,
                None => {
                    return Err(format!(
                        "There is no item {number}. The list has {} items.",
                        changed.len()
                    ));
                }
            }
        }
    }
    if changed == *items {
        return Err(
            "Nothing changed. Use add with new texts, or done or drop with item numbers.".into(),
        );
    }
    *items = changed;
    Ok(())
}

fn strings(value: &Value) -> Vec<String> {
    match value {
        Value::String(one) => vec![one.clone()],
        Value::Array(many) => many
            .iter()
            .filter_map(|v| {
                v.as_str()
                    .or_else(|| v["text"].as_str())
                    .map(str::to_string)
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn numbers(value: &Value) -> Vec<usize> {
    let one = |v: &Value| {
        v.as_u64()
            .or_else(|| v.as_str()?.trim().parse().ok())
            .map(|n| n as usize)
    };
    match value {
        Value::Array(many) => many.iter().filter_map(one).collect(),
        other => one(other).into_iter().collect(),
    }
}

/// Whether an item that was open in `old` is closed in `new`. More items alone are no progress.
pub fn went_on(old: &[Item], new: &[Item]) -> bool {
    old.iter()
        .zip(new)
        .any(|(old, new)| old.state == State::Open && new.state != State::Open)
}

pub fn open(items: &[Item]) -> usize {
    items.iter().filter(|i| i.state == State::Open).count()
}

/// What the model reads back: how far it is and the next open items.
pub fn show(items: &[Item], at_most: usize) -> String {
    let left = open(items);
    if left == 0 {
        return format!("All {} items are done.", items.len());
    }
    let mut text = format!("{} of {} items left:", left, items.len());
    for (n, item) in items
        .iter()
        .enumerate()
        .filter(|(_, i)| i.state == State::Open)
        .take(at_most)
    {
        text.push_str(&format!("\n{}. {}", n + 1, item.text));
    }
    if left > at_most {
        text.push_str(&format!("\n… and {} more", left - at_most));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn items_change_by_number() {
        let mut items = Vec::new();
        apply(&mut items, &json!({"add": ["a", "b", {"text": "c"}]})).unwrap();
        apply(&mut items, &json!({"done": [1], "drop": "2"})).unwrap();
        assert_eq!(open(&items), 1);
        assert_eq!(show(&items, 5), "1 of 3 items left:\n3. c");
        assert!(
            apply(&mut items, &json!({"done": [9]}))
                .unwrap_err()
                .contains("no item 9")
        );
        assert!(apply(&mut items, &json!({"done": [0]})).is_err());
        assert!(apply(&mut items, &json!({})).is_err());
        apply(&mut items, &json!({"done": 3})).unwrap();
        assert_eq!(show(&items, 5), "All 3 items are done.");
    }
}
