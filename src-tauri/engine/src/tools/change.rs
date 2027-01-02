//! Tools that change files: write and edit.

use super::{At, Does, Outcome, flag, text};
use crate::exec::{Folder, Place, Text};
use novifex_rules::policy::Touch;
use novifex_rules::record::Tool;
use serde_json::{Value, json};
use std::ops::Range;

pub struct Write;
pub struct Edit;

/// Outside the folder nothing is looked at yet, because nobody has allowed it.
fn writes(arguments: &Value, folder: &Folder) -> Result<Vec<Touch>, String> {
    let place = folder.place(&text(arguments, "path")?)?;
    if place.inside {
        not_a_folder(&place)?;
        not_in_a_repository(&place)?;
    }
    Ok(vec![place.write()])
}

fn not_a_folder(place: &Place) -> Result<(), String> {
    if place.shown == "." || place.full.is_dir() {
        return Err(format!("{} is a folder. Name a file.", place.shown));
    }
    Ok(())
}

/// What git runs or follows if it lies next to a file HEAD.
const NEXT_TO_HEAD: [&str; 7] = [
    "commondir",
    "config",
    "config.worktree",
    "hooks",
    "modules",
    "objects",
    "worktrees",
];

/// Any folder is a repository for git if it has a HEAD, whatever its name is. Nobody is asked about its other files, so
/// they are left to git. The person was asked about those in `.git`.
fn not_in_a_repository(place: &Place) -> Result<(), String> {
    if place.shown.split('/').any(|part| part == ".git") {
        return Ok(());
    }
    let is_head = |text: Vec<u8>| {
        let name = text.get(..40);
        text.starts_with(b"ref:") || name.is_some_and(|n| n.iter().all(u8::is_ascii_hexdigit))
    };
    for (part, up) in place.full.iter().rev().zip(place.full.ancestors().skip(1)) {
        let part = part.to_string_lossy().to_lowercase();
        if NEXT_TO_HEAD.contains(&part.as_str())
            && std::fs::read(up.join("HEAD")).is_ok_and(is_head)
        {
            return Err(format!(
                "{} is the data of a git repository, because it has a file HEAD. Use git commands to change it.",
                up.display()
            ));
        }
    }
    Ok(())
}

impl Does for Write {
    fn tool(&self) -> Tool {
        Tool {
            name: "write".into(),
            description:
                "Create a file or replace all of it. Use edit for a change in an existing file."
                    .into(),
            parameters: json!({
                "type": "object",
                "properties": {"path": {"type": "string"}, "content": {"type": "string"}},
                "required": ["path", "content"]
            }),
        }
    }

    fn title(&self, arguments: &Value) -> String {
        format!("Write {}", arguments["path"].as_str().unwrap_or("?"))
    }

    fn touches(&self, arguments: &Value, folder: &Folder) -> Result<Vec<Touch>, String> {
        content(arguments)?;
        writes(arguments, folder)
    }

    fn detail(&self, arguments: &Value) -> String {
        format!(
            "{}\n\n{}",
            arguments["path"].as_str().unwrap_or("?"),
            content(arguments).unwrap_or_default()
        )
    }

    fn run(&self, arguments: &Value, at: &mut At) -> Outcome {
        let place = at.folder.reach(&text(arguments, "path")?)?;
        not_a_folder(&place)?;
        not_in_a_repository(&place)?;
        let there = place.full.exists();
        let before = Text::read(&place.full).ok();
        let file = Text::new(&content(arguments)?, before.as_ref());
        file.write(&place.full)?;
        let lines = file.text.lines().count();
        Ok(match before {
            Some(before) => format!(
                "Replaced {} ({} lines before, {lines} now).",
                place.shown,
                before.text.lines().count()
            ),
            None if there => format!(
                "Replaced {} ({lines} lines now). What was there before could not be read as text.",
                place.shown
            ),
            None => format!("Created {} ({lines} lines).", place.shown),
        })
    }
}

/// Models that write JSON files often send the object itself instead of its text.
pub fn content(arguments: &Value) -> Result<String, String> {
    match &arguments["content"] {
        value @ (Value::Object(_) | Value::Array(_)) => {
            Ok(serde_json::to_string_pretty(value).expect("a JSON value prints") + "\n")
        }
        _ => text(arguments, "content"),
    }
}

impl Does for Edit {
    fn tool(&self) -> Tool {
        Tool {
            name: "edit".into(),
            description: "Replace old with new in a file. old must be copied exactly and appear once, or set all to change every place.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string"},
                    "old": {"type": "string"},
                    "new": {"type": "string"},
                    "all": {"type": "boolean"}
                },
                "required": ["path", "old", "new"]
            }),
        }
    }

    fn title(&self, arguments: &Value) -> String {
        format!("Edit {}", arguments["path"].as_str().unwrap_or("?"))
    }

    fn touches(&self, arguments: &Value, folder: &Folder) -> Result<Vec<Touch>, String> {
        if text(arguments, "old")?.is_empty() {
            return Err(
                "old is empty. Copy the lines to replace, or use write for a new file.".into(),
            );
        }
        text(arguments, "new")?;
        writes(arguments, folder)
    }

    fn detail(&self, arguments: &Value) -> String {
        let part = |key: &str, sign: &str| {
            let text = arguments[key].as_str().unwrap_or("");
            text.lines()
                .map(|l| format!("{sign} {l}\n"))
                .collect::<String>()
        };
        let all = if flag(arguments, "all") {
            "In all places of the file:\n"
        } else {
            ""
        };
        format!(
            "{}\n{all}{}{}",
            arguments["path"].as_str().unwrap_or("?"),
            part("old", "-"),
            part("new", "+")
        )
    }

    fn run(&self, arguments: &Value, at: &mut At) -> Outcome {
        let place = at.folder.reach(&text(arguments, "path")?)?;
        not_in_a_repository(&place)?;
        let mut file = Text::read(&place.full)?;
        let old = text(arguments, "old")?.replace("\r\n", "\n");
        let new = text(arguments, "new")?.replace("\r\n", "\n");
        if old == new {
            return Err("old and new are the same, so nothing would change.".into());
        }
        let (places, new) = find(&file.text, &old, &new);
        match places.len() {
            0 => return Err(not_found(&file.text, &old, &new, at.room)),
            1 => {}
            n if !flag(arguments, "all") => {
                let lines: Vec<String> = places
                    .iter()
                    .take(10)
                    .map(|p| line_of(&file.text, p.start).to_string())
                    .collect();
                return Err(format!(
                    "old appears {n} times, at lines {}. Add lines around it to make it unique, or set all.",
                    lines.join(", ")
                ));
            }
            _ => {}
        }
        let first = line_of(&file.text, places[0].start);
        file.replace(&places, &new);
        file.write(&place.full)?;
        let more = if places.len() > 1 {
            format!(" and {} other places", places.len() - 1)
        } else {
            String::new()
        };
        Ok(format!("Changed {} at line {first}{more}.", place.shown))
    }
}

/// The text with `old` replaced in the one place where it is.
pub fn replace_one(text: &str, old: &str, new: &str, room: usize) -> Outcome {
    let (old, new) = (old.replace("\r\n", "\n"), new.replace("\r\n", "\n"));
    if old == new {
        return Err("old and new are the same, so nothing would change.".into());
    }
    let (places, new) = find(text, &old, &new);
    match places.as_slice() {
        [place] => Ok([&text[..place.start], &new, &text[place.end..]].concat()),
        [] => Err(not_found(text, &old, &new, room)),
        _ => Err(format!(
            "old appears {} times. Add lines around it to make it unique.",
            places.len()
        )),
    }
}

fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

/// Where `old` is, and `new` with its indentation corrected if `old` only matched without looking at it.
fn find(text: &str, old: &str, new: &str) -> (Vec<Range<usize>>, String) {
    let exact: Vec<_> = text
        .match_indices(old)
        .map(|(at, s)| at..at + s.len())
        .collect();
    if !exact.is_empty() {
        return (exact, new.to_string());
    }
    // Small models lose spaces at the end of lines and shift the indentation. Accept that when only one place fits.
    for loose in [str::trim_end as fn(&str) -> &str, str::trim] {
        let found = by_line(text, old, loose);
        if found.len() == 1 {
            let new = shift(new, old, &text[found[0].clone()]);
            return (found, new);
        }
    }
    (Vec::new(), new.to_string())
}

fn by_line(text: &str, old: &str, plain: fn(&str) -> &str) -> Vec<Range<usize>> {
    let old_ends = old.ends_with('\n');
    let wanted: Vec<&str> = old.lines().map(plain).collect();
    if wanted.iter().all(|l| l.trim().is_empty()) {
        return Vec::new();
    }
    let mut at = 0;
    let lines: Vec<(usize, &str)> = text
        .split_inclusive('\n')
        .map(|l| {
            at += l.len();
            (at - l.len(), l)
        })
        .collect();
    let fits = lines.windows(wanted.len()).filter(|w| {
        w.iter()
            .zip(&wanted)
            .all(|((_, l), want)| plain(l.trim_end_matches('\n')) == *want)
    });
    fits.map(|w| {
        let (start, last) = (w[0].0, w[w.len() - 1]);
        start
            ..last.0
                + if old_ends {
                    last.1.len()
                } else {
                    last.1.trim_end_matches('\n').len()
                }
    })
    .collect()
}

/// Moves `new` by the difference between the indentation the model wrote and the one in the file.
fn shift(new: &str, old: &str, found: &str) -> String {
    let indent = |t: &str| {
        t.lines()
            .find(|l| !l.trim().is_empty())
            .map_or(String::new(), |l| {
                l[..l.len() - l.trim_start().len()].to_string()
            })
    };
    let (wrote, real) = (indent(old), indent(found));
    if wrote == real {
        return new.to_string();
    }
    new.split_inclusive('\n')
        .map(|line| match line.strip_prefix(wrote.as_str()) {
            Some(rest) if !line.trim().is_empty() => format!("{real}{rest}"),
            _ => line.to_string(),
        })
        .collect()
}

/// Shows the lines that look most like `old`, so that the model can copy them instead of reading the whole file again.
fn not_found(text: &str, old: &str, new: &str, room: usize) -> String {
    if !new.trim().is_empty() && text.contains(new) {
        return "old is not in the file, but new already is. This change seems to be done.".into();
    }
    let lines: Vec<&str> = text.lines().collect();
    let wanted: Vec<&str> = old.lines().collect();
    let size = wanted.len().clamp(1, lines.len().max(1));
    let score = |window: &[&str]| -> f64 {
        window
            .iter()
            .zip(&wanted)
            .map(|(a, b)| alike(a.trim(), b.trim()))
            .sum::<f64>()
            / size as f64
    };
    let best = lines
        .windows(size)
        .map(score)
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1));
    match best {
        Some((at, score)) if score > 0.4 => {
            let (from, to) = (at.saturating_sub(1), (at + size + 1).min(lines.len()));
            let near = lines[from..to].join("\n");
            let near = super::fit(&near, room.clamp(300, 4000));
            format!(
                "old is not in the file. The most similar lines are {} to {to}:\n{near}\n[Copy the lines to replace exactly from here.]",
                from + 1
            )
        }
        _ => "old is not in the file, and nothing looks like it. Read the file first.".into(),
    }
}

/// Share of letter pairs that two lines have in common.
fn alike(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    let pairs = |t: &str| t.chars().zip(t.chars().skip(1)).collect::<Vec<_>>();
    let (a, mut b) = (pairs(a), pairs(b));
    let total = a.len() + b.len();
    if total == 0 {
        return 0.0;
    }
    let common = a
        .iter()
        .filter(|p| {
            b.iter()
                .position(|q| q == *p)
                .map(|n| b.swap_remove(n))
                .is_some()
        })
        .count();
    2.0 * common as f64 / total as f64
}

#[cfg(test)]
mod tests {
    use super::super::testing::go;
    use super::*;
    use crate::testing::Temp;

    fn edit(temp: &Temp, old: &str, new: &str) -> Outcome {
        go(
            temp,
            &Edit,
            &json!({"path": "a.py", "old": old, "new": new}),
        )
    }

    #[test]
    fn writes_new_and_existing_files() {
        let temp = Temp::new();
        assert_eq!(
            go(
                &temp,
                &Write,
                &json!({"path": "d/a.txt", "content": "1\n2\n"})
            )
            .unwrap(),
            "Created d/a.txt (2 lines)."
        );
        assert!(
            go(&temp, &Write, &json!({"path": "d/a.txt", "content": "1\n"}))
                .unwrap()
                .contains("2 lines before, 1 now")
        );
        go(
            &temp,
            &Write,
            &json!({"path": "a.json", "content": {"a": 1}}),
        )
        .unwrap();
        assert_eq!(temp.read("a.json"), "{\n  \"a\": 1\n}\n");
        assert!(
            go(&temp, &Write, &json!({"path": "d", "content": ""}))
                .unwrap_err()
                .contains("folder")
        );
        temp.write("w.txt", "a\r\nb\r\n");
        go(&temp, &Write, &json!({"path": "w.txt", "content": "c\n"})).unwrap();
        assert_eq!(temp.read("w.txt"), "c\r\n");
    }

    /// Windows does not tell `head` from `HEAD`, and many projects have a folder with that name.
    #[test]
    fn only_what_git_reads_of_a_repository_is_left_to_it() {
        let temp = Temp::new();
        temp.write("src/head/index.js", "x");
        temp.write("src/config/a.js", "x");
        temp.write("bin/head", "#!/bin/sh\n");
        temp.write("bare/HEAD", "ref: refs/heads/main\n");
        temp.write("loose/HEAD", &"0a".repeat(20));
        temp.write("bare/config", "old");
        let write = |path: &str| {
            let write = json!({"path": path, "content": "x"});
            go(&temp, &Write, &write)
        };
        for fine in [
            "src/a.js",
            "src/config/b.js",
            "bin/config",
            "bare/main/a.txt",
        ] {
            assert!(write(fine).is_ok(), "{fine}");
        }
        for git in ["bare/hooks/a", "bare/Config", "loose/objects/info/a"] {
            assert!(write(git).unwrap_err().contains("HEAD"), "{git}");
        }
        // Nobody is asked for something that is refused anyway.
        let folder = Folder::open(temp.path()).unwrap();
        let hook = json!({"path": "bare/hooks/a", "content": "x"});
        assert!(Write.touches(&hook, &folder).is_err());
        // Such a folder can be the open one, and then its name is in no path.
        let bare = Folder::open(&temp.path().join("bare")).unwrap();
        let config = bare.place("config").unwrap();
        assert!(not_in_a_repository(&config).is_err());
        let edit = json!({"path": "bare/config", "old": "old", "new": "new"});
        assert!(go(&temp, &Edit, &edit).unwrap_err().contains("HEAD"));
    }

    /// One after the other, this would take minutes.
    #[test]
    fn many_places_change_at_once() {
        let temp = Temp::new();
        temp.write("a.txt", &"one two\r\nthree\n".repeat(50_000));
        let all = json!({"path": "a.txt", "old": "two\n", "new": "2\n2\n", "all": true});
        assert!(
            go(&temp, &Edit, &all)
                .unwrap()
                .contains("49999 other places")
        );
        let after = "one 2\r\n2\nthree\n".repeat(50_000);
        assert!(temp.read("a.txt") == after);
    }

    #[test]
    fn edits_one_place() {
        let temp = Temp::new();
        temp.write(
            "a.py",
            "def f():\r\n    return 1\r\n\r\ndef g():\r\n    return 2\r\n",
        );
        assert_eq!(
            edit(&temp, "    return 1\n", "    x = 1\n    return x\n").unwrap(),
            "Changed a.py at line 2."
        );
        assert_eq!(
            temp.read("a.py"),
            "def f():\r\n    x = 1\r\n    return x\r\n\r\ndef g():\r\n    return 2\r\n"
        );
        let twice = edit(&temp, "return", "yield").unwrap_err();
        assert!(twice.contains("2 times, at lines 3, 6"), "{twice}");
        go(
            &temp,
            &Edit,
            &json!({"path": "a.py", "old": "return", "new": "yield", "all": true}),
        )
        .unwrap();
        assert_eq!(temp.read("a.py").matches("yield").count(), 2);
        assert!(edit(&temp, "", "x").is_err());
        assert!(edit(&temp, "yield", "yield").is_err());
    }

    #[test]
    fn forgives_a_wrong_indentation_but_keeps_the_right_one() {
        let temp = Temp::new();
        temp.write("a.py", "class A:\n    def f(self):  \n        return 1\n");
        edit(
            &temp,
            "def f(self):\n    return 1",
            "def f(self):\n    if x:\n        return 2",
        )
        .unwrap();
        assert_eq!(
            temp.read("a.py"),
            "class A:\n    def f(self):\n        if x:\n            return 2\n"
        );
    }

    #[test]
    fn a_miss_shows_the_closest_lines() {
        let temp = Temp::new();
        temp.write(
            "a.py",
            "import os\n\ndef load(path):\n    return open(path).read()\n",
        );
        let miss = edit(&temp, "def load(file):\n    return open(file).read()", "x").unwrap_err();
        assert!(
            miss.contains("def load(path):\n    return open(path).read()"),
            "{miss}"
        );
        assert!(
            edit(&temp, "completely different words", "x")
                .unwrap_err()
                .contains("nothing looks like it")
        );
        assert!(
            edit(&temp, "import sys", "import os")
                .unwrap_err()
                .contains("seems to be done")
        );
    }
}
