//! The two tools of a chat that was started with "design".

use super::artifacts::{By, KINDS, Shelf, kind_of};
use super::files;
use crate::exec::Folder;
use crate::tools::{At, Does, Outcome, change, fit, number, text};
use novifex_rules::policy::Touch;
use novifex_rules::record::{Chat, Line, Tool};
use novifex_wire::design::{Artifact, Finding, Version};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A model that did not get it right after so many tries will not get it right, but may damage the page.
const TRIES: usize = 3;
const FOUND: &str = "The checks found";
/// A window draws a diagram in about a second.
const DRAWING: Duration = Duration::from_secs(6);

pub fn tools(home: &Path) -> Vec<Box<dyn Does>> {
    let home = home.to_path_buf();
    vec![
        Box::new(Make { home: home.clone() }),
        Box::new(Check { home }),
    ]
}

struct Make {
    home: PathBuf,
}

struct Check {
    home: PathBuf,
}

fn given(arguments: &Value, key: &str) -> Option<String> {
    text(arguments, key).ok().filter(|t| !t.is_empty())
}

/// Models wrap code in Markdown fences out of habit.
fn plain(content: &str) -> &str {
    let inner = content
        .trim()
        .strip_prefix("```")
        .and_then(|t| t.strip_suffix("```"));
    let inner = inner.filter(|t| !t.contains("\n```"));
    inner
        .and_then(|t| Some(t.split_once('\n')?.1))
        .unwrap_or(content)
}

impl Does for Make {
    fn tool(&self) -> Tool {
        Tool {
            name: "artifact".into(),
            description: "Shows the user a result beside the chat: a page, picture, diagram or text. With content it is created or replaced. \
                          For a small change send name, old and new; old must appear once. With only name you read it. \
                          A page is one complete HTML file with its CSS and scripts inside and nothing from the web. \
                          The answer says what to repair."
                .into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "name": {"type": "string", "description": "Short and fixed, such as order-list"},
                    "title": {"type": "string"},
                    "kind": {"type": "string", "enum": KINDS},
                    "content": {"type": "string"},
                    "old": {"type": "string"},
                    "new": {"type": "string"},
                    "from": {"type": "integer", "description": "Line to read from"}
                },
                "required": ["name"]
            }),
        }
    }

    fn title(&self, arguments: &Value) -> String {
        let name = given(arguments, "title").or_else(|| given(arguments, "name"));
        let does = if arguments["content"].is_string() {
            "Make"
        } else if arguments["old"].is_string() {
            "Change"
        } else {
            "Look at"
        };
        format!("{does} {}", name.unwrap_or("?".into()))
    }

    /// Nothing the person owns changes: the versions are kept in the folder of the app and none is ever replaced.
    fn touches(&self, arguments: &Value, _: &Folder) -> Result<Vec<Touch>, String> {
        text(arguments, "name")?;
        if let Some(kind) = given(arguments, "kind").filter(|k| !KINDS.contains(&k.as_str())) {
            return Err(format!(
                "There is no kind \"{kind}\". Use one of: {}.",
                KINDS.join(", ")
            ));
        }
        match (
            given(arguments, "content"),
            given(arguments, "old"),
            arguments["new"].is_string(),
        ) {
            (Some(_), Some(_), _) => {
                Err("Send either content for all of it, or old and new for a change.".into())
            }
            (None, Some(_), false) | (None, None, true) => {
                Err("A change needs both old and new.".into())
            }
            _ => Ok(vec![Touch::Nothing]),
        }
    }

    fn run(&self, arguments: &Value, at: &mut At) -> Outcome {
        let shelf = Shelf::of(&self.home, at.chat_id)?;
        let name = text(arguments, "name")?;
        let title = given(arguments, "title");
        let kind = given(arguments, "kind");
        let before = shelf.open(&name, None).ok();
        let saved = if let Some(content) = given(arguments, "content") {
            if let Some(before) = before.as_ref().filter(|b| has_unseen_work(at.chat, b)) {
                return Err(format!(
                    "The user changed \"{}\" ({}). Call artifact with only the name to see it, and keep these changes.",
                    before.card.name,
                    mark(before)
                ));
            }
            let content = plain(&content).to_string();
            let kind = kind.or_else(|| before.is_none().then(|| kind_of(&content).to_string()));
            shelf.save(&name, title.as_deref(), kind.as_deref(), content, By::Model)?
        } else {
            let before = match before {
                Some(before) => before,
                None => shelf.open(&name, None)?,
            };
            let Some(old) = given(arguments, "old") else {
                return show(&before, number(arguments, "from").unwrap_or(1), at.room);
            };
            let new = text(arguments, "new")?;
            let text = change::replace_one(&before.text, &old, &new, at.room)?;
            shelf.save(&name, title.as_deref(), kind.as_deref(), text, By::Model)?
        };
        let mut found = saved.findings.clone();
        if saved.card.kind == "html" {
            found.extend(files::unused_system(at.folder, &saved.text));
        }
        let seen = match drawn(at, &saved) {
            // They may look at another result. The app offers this one, and never puts it in the place of the other.
            Drawn::Yes => "The user can open it beside the chat.",
            Drawn::No(why) => {
                found.push(why);
                "It shows an error instead."
            }
            Drawn::Unknown => UNSEEN,
        };
        let lines = saved.text.lines().count();
        let head = format!(
            "Saved \"{}\" {} ({}, {lines} lines). {seen}",
            saved.card.name,
            mark(&saved),
            saved.card.kind
        );
        Ok(format!("{head}{}", for_model(&found, tries(at.chat))))
    }
}

enum Drawn {
    Yes,
    No(Finding),
    Unknown,
}

const UNSEEN: &str = "Nobody has checked yet whether this diagram can be drawn. Tell the user so.";

/// Only a window can draw a diagram. Everything else can be seen as it is.
fn drawn(at: &At, artifact: &Artifact) -> Drawn {
    if artifact.card.kind != "mermaid" {
        return Drawn::Yes;
    }
    let text = json!({"text": artifact.text});
    match at.host.app_within("design_draw", &text, DRAWING) {
        Some(Ok(why)) if why.is_empty() => Drawn::Yes,
        Some(Ok(why)) => Drawn::No(Finding {
            level: "error".into(),
            rule: "diagram".into(),
            line: 0,
            text: format!("The diagram cannot be drawn: {why}"),
        }),
        _ => Drawn::Unknown,
    }
}

/// How a version is named in every answer, so that it can be found again in the chat.
fn mark(artifact: &Artifact) -> String {
    format!("version {}", artifact.version)
}

fn answers(chat: &Chat) -> impl DoubleEndedIterator<Item = (usize, &str)> {
    chat.live().filter_map(|(n, line)| match line {
        Line::Answered { text, .. } => Some((n, text.as_str())),
        _ => None,
    })
}

/// Whether the person changed it and the model never read it since. A new text would drop these changes.
fn has_unseen_work(chat: &Chat, artifact: &Artifact) -> bool {
    let Some(own) = artifact.history.iter().rposition(|v| v.by == "person") else {
        return false;
    };
    let is_seen = |v: &Version| {
        let start = format!("Here is \"{}\" version {} ", artifact.card.name, v.version);
        answers(chat).any(|(_, text)| text.starts_with(&start))
    };
    !artifact.history[own..].iter().any(is_seen)
}

/// How often the checks complained since the person last said something.
fn tries(chat: &Chat) -> usize {
    let said = chat
        .live()
        .rev()
        .find(|(_, l)| matches!(l, Line::Said { .. } | Line::Opened { .. }));
    let since = said.map_or(0, |(n, _)| n);
    answers(chat)
        .filter(|(n, text)| *n > since && text.contains(FOUND))
        .count()
}

fn show(artifact: &Artifact, from: usize, room: usize) -> Outcome {
    let all: Vec<&str> = artifact.text.split_inclusive('\n').collect();
    let from = from.clamp(1, all.len().max(1));
    let rest = all[from - 1..].concat();
    let part = fit(&rest, room.saturating_sub(300).max(500));
    let last = from - 1 + part.lines().count();
    let head = format!(
        "Here is \"{}\" {} ({}, \"{}\"), lines {from} to {last} of {}:\n",
        artifact.card.name,
        mark(artifact),
        artifact.card.kind,
        artifact.card.title,
        all.len()
    );
    let more = if part.len() < rest.len() {
        format!("\n[Cut here. Go on with from: {}.]", last + 1)
    } else {
        String::new()
    };
    Ok(format!("{head}{part}{more}"))
}

/// The findings as short orders. A few at a time, because a small model that gets twenty repairs none.
fn for_model(found: &[Finding], tries: usize) -> String {
    let line = |f: &Finding| {
        if f.line > 0 {
            format!("\n- line {}: {}", f.line, f.text)
        } else {
            format!("\n- {}", f.text)
        }
    };
    let (errors, hints): (Vec<_>, Vec<_>) = found.iter().partition(|f| f.level == "error");
    let mut text = String::new();
    if !errors.is_empty() {
        text.push_str(&format!("\n\n{FOUND} {} to repair:", errors.len()));
        text.extend(errors.iter().take(5).map(|f| line(f)));
        if errors.len() > 5 {
            text.push_str("\nThe others follow after that.");
        }
        text.push_str(if tries >= TRIES {
            "\nYou tried this several times. Leave it now and tell the user what is still wrong."
        } else {
            "\nRepair them now with old and new."
        });
    }
    if !hints.is_empty() && tries == 0 {
        text.push_str("\n\nLess important:");
        text.extend(hints.iter().take(3).map(|f| line(f)));
    }
    text
}

impl Does for Check {
    fn tool(&self) -> Tool {
        Tool {
            name: "check_design".into(),
            description: "Checks an HTML or CSS file, or an artifact, for contrast, missing names, sizes and what breaks on a phone.".into(),
            parameters: json!({
                "type": "object",
                "properties": {"path": {"type": "string"}, "artifact": {"type": "string", "description": "Name of an artifact"}}
            }),
        }
    }

    fn title(&self, arguments: &Value) -> String {
        let what = given(arguments, "path").or_else(|| given(arguments, "artifact"));
        format!("Check the design of {}", what.unwrap_or("?".into()))
    }

    fn touches(&self, arguments: &Value, folder: &Folder) -> Result<Vec<Touch>, String> {
        if let Some(path) = given(arguments, "path") {
            let place = folder.place(&path)?;
            files::is_known(&place.shown)?;
            return Ok(vec![place.read()]);
        }
        text(arguments, "artifact")
            .map_err(|_| "Send the path of a file or the name of an artifact.")?;
        Ok(vec![Touch::Nothing])
    }

    fn run(&self, arguments: &Value, at: &mut At) -> Outcome {
        let found = match given(arguments, "path") {
            Some(path) => files::check(at.folder, &at.folder.place(&path)?)?,
            None => {
                let shelf = Shelf::of(&self.home, at.chat_id)?;
                let mut artifact = shelf.open(&text(arguments, "artifact")?, None)?;
                match drawn(at, &artifact) {
                    Drawn::Yes => {}
                    Drawn::No(why) => artifact.findings.push(why),
                    Drawn::Unknown => return Ok(UNSEEN.into()),
                }
                artifact.findings
            }
        };
        if found.is_empty() {
            return Ok("The checks found nothing. They do not see whether it looks good: compare it with the wishes of the user.".into());
        }
        Ok(for_model(&found, 0).trim_start().to_string())
    }
}
