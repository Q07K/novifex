//! Running commands.

use super::{At, Does, Outcome, number, text};
use crate::exec::{Folder, run};
use novifex_rules::policy::Touch;
use novifex_rules::record::Tool;
use serde_json::{Value, json};
use std::time::Duration;

pub struct Run;

const USUAL: usize = 120;
const LONGEST: usize = 1800;

impl Does for Run {
    fn tool(&self) -> Tool {
        Tool {
            name: "run".into(),
            description: "Run a shell command in the project folder and return its output. Nobody can answer questions it asks.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "command": {"type": "string"},
                    "seconds": {"type": "integer", "description": "Time limit, 120 by default"}
                },
                "required": ["command"]
            }),
        }
    }

    fn title(&self, arguments: &Value) -> String {
        let command = arguments["command"].as_str().unwrap_or("?");
        let first = command.lines().next().unwrap_or("");
        let short = &first[..first.floor_char_boundary(80)];
        format!(
            "Run {short}{}",
            if short.len() < command.trim_end().len() {
                " …"
            } else {
                ""
            }
        )
    }

    fn touches(&self, arguments: &Value, _folder: &Folder) -> Result<Vec<Touch>, String> {
        let command = text(arguments, "command")?;
        if command.trim().is_empty() {
            return Err("The command is empty.".into());
        }
        Ok(vec![Touch::Run { command }])
    }

    fn detail(&self, arguments: &Value) -> String {
        crate::show::visible(arguments["command"].as_str().unwrap_or(""))
    }

    fn run(&self, arguments: &Value, at: &mut At) -> Outcome {
        let command = text(arguments, "command")?;
        let limit = number(arguments, "seconds")
            .unwrap_or(USUAL)
            .clamp(1, LONGEST);
        let ran = run(
            at.shell,
            &command,
            at.folder.root(),
            Duration::from_secs(limit as u64),
            at.stop,
            &mut |text| at.host.output(text),
        )?;
        at.host.wrote(ran.writes);
        let output = shorten(ran.output.trim_end(), at.room.clamp(400, 16_000));
        let output = if output.is_empty() {
            "(no output)".to_string()
        } else {
            output
        };
        match ran.code {
            Some(0) => Ok(output),
            Some(code) => Err(format!("{output}\n[exit code {code}]")),
            None if ran.late => Err(format!(
                "{output}\n[stopped after {limit} seconds. Give it more seconds if it needs them, or run a smaller part.]"
            )),
            None => Err(format!("{output}\n[stopped]")),
        }
    }
}

/// Errors are mostly at the end of an output, and what it was about at the start.
pub fn shorten(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.to_string();
    }
    let head = super::fit(text, most / 3);
    let tail = &text[text.ceil_char_boundary(text.len() - most * 2 / 3)..];
    let tail = match tail.split_once('\n') {
        Some((part, rest)) if part.len() < most / 3 => rest,
        // One very long line. A piece of it is better than nothing.
        _ => tail,
    };
    format!(
        "{}\n[… {} characters left out …]\n{tail}",
        head.trim_end(),
        text.len() - head.len() - tail.len()
    )
}

#[cfg(test)]
mod tests {
    use super::super::testing::{go, with_room};
    use super::*;
    use crate::testing::Temp;

    #[test]
    fn says_how_a_command_ended() {
        let temp = Temp::new();
        temp.write("a.txt", "hello\n");
        assert_eq!(
            go(&temp, &Run, &json!({"command": "cat a.txt"})).unwrap(),
            "hello"
        );
        assert_eq!(
            go(&temp, &Run, &json!({"command": "exit 2"})).unwrap_err(),
            "(no output)\n[exit code 2]"
        );
        assert!(
            go(&temp, &Run, &json!({"command": "sleep 20", "seconds": 1}))
                .unwrap_err()
                .contains("stopped after 1 seconds")
        );
    }

    #[test]
    fn keeps_both_ends_of_a_long_output() {
        let temp = Temp::new();
        let out = with_room(
            &temp,
            &Run,
            &json!({"command": "for i in $(seq 1 2000); do echo line $i; done"}),
            1200,
        )
        .unwrap();
        assert!(
            out.starts_with("line 1\n")
                && out.ends_with("line 2000")
                && out.contains("left out")
                && out.len() < 1300,
            "{out}"
        );
    }
}
