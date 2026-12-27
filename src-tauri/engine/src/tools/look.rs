//! Tools that only look: read, list and search.

use super::{At, Does, Outcome, fit, number, text};
use crate::browse::{PICTURE, picture_in};
use crate::exec::{Folder, Place, Text, with_slashes};
use ignore::overrides::OverrideBuilder;
use novifex_model::base64;
use novifex_rules::policy::Touch;
use novifex_rules::record::Tool;
use serde_json::{Value, json};
use std::path::Path;

const DESIGN: &str = "This is a design, and only the canvas of the app can read it. Use canvas_look if you have it. \
Otherwise ask the user to open the design next to this chat, which gives you the canvas tools. Do not take the file apart.";

/// The room that a picture can take at most, in characters. The app makes its longer side 1280 pixels or shorter.
const PICTURE_ROOM: usize = 1280 * 1280 / 784 * 4;

pub struct Read;
pub struct List;
pub struct Search;

fn path_of(arguments: &Value) -> Result<String, String> {
    match &arguments["path"] {
        Value::Null => Ok(".".into()),
        _ => text(arguments, "path"),
    }
}

fn reads(folder: &Folder, path: &str) -> Result<Vec<Touch>, String> {
    Ok(vec![folder.place(path)?.read()])
}

impl Does for Read {
    fn tool(&self) -> Tool {
        Tool {
            name: "read".into(),
            description:
                "Read a text file or look at a picture (PNG, JPEG, WebP, GIF and others). A long text comes in parts; ask for the \
                 next part with from. To compare pictures, read them all in one reply."
                    .into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string"},
                    "from": {"type": "integer", "description": "First line, counted from 1"},
                    "lines": {"type": "integer", "description": "How many lines"}
                },
                "required": ["path"]
            }),
        }
    }

    fn title(&self, arguments: &Value) -> String {
        let from = number(arguments, "from")
            .filter(|n| *n > 1)
            .map_or(String::new(), |n| format!(" from line {n}"));
        format!("Read {}{from}", arguments["path"].as_str().unwrap_or("?"))
    }

    fn touches(&self, arguments: &Value, folder: &Folder) -> Result<Vec<Touch>, String> {
        reads(folder, &text(arguments, "path")?)
    }

    fn run(&self, arguments: &Value, at: &mut At) -> Outcome {
        let place = at.folder.reach(&text(arguments, "path")?)?;
        // Models take the file apart with commands if nobody tells them.
        if place
            .full
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("fig"))
        {
            return Err(DESIGN.into());
        }
        if let Some(kind) = picture_in(&place.full) {
            return look(&place, kind, at);
        }
        let file = Text::read(&place.full)?.text;
        if file.is_empty() {
            return Ok(format!("{} is empty.", place.shown));
        }
        let all: Vec<&str> = file.split_inclusive('\n').collect();
        let from = number(arguments, "from").unwrap_or(1).max(1);
        if from > all.len() {
            return Err(format!("{} has only {} lines.", place.shown, all.len()));
        }
        let wanted = number(arguments, "lines").unwrap_or(2000).max(1);
        let part: String = all[from - 1..].iter().take(wanted).copied().collect();
        // Whole files are worth more than a piece of each.
        if part.len() > at.room && at.room < at.whole / 2 {
            return Err(super::NO_ROOM.into());
        }
        let mut shown = fit(&part, at.room.max(200));
        // One very long line: show its start rather than nothing.
        if shown.is_empty() {
            shown = &part[..part.floor_char_boundary(at.room.max(200))];
        }
        let last = from + shown.split_inclusive('\n').count() - 1;
        if from == 1 && last == all.len() && shown.len() == part.len() {
            return Ok(file);
        }
        let mut out = format!(
            "[{} lines {from} to {last} of {}]\n{shown}",
            place.shown,
            all.len()
        );
        if !out.ends_with('\n') {
            out.push('\n');
        }
        if last < all.len() {
            out.push_str(&format!(
                "[There is more. Continue with from: {}]",
                last + 1
            ));
        }
        Ok(out)
    }
}

/// Only the app can open every kind of picture and make it small enough for a model.
fn look(place: &Place, kind: &str, at: &At) -> Outcome {
    let shown = &place.shown;
    if !at.sees {
        return Err(format!(
            "{shown} is a picture, and you cannot see pictures. Do not guess what it shows: tell the user."
        ));
    }
    // A model that got many at once would have no room left to say anything about them.
    if at.room < PICTURE_ROOM && at.room < at.whole / 2 {
        return Err(super::NO_ROOM.into());
    }
    let failed = |why: std::io::Error| format!("Cannot open {shown}: {why}");
    if place.full.metadata().map_err(failed)?.len() > PICTURE {
        return Err(format!(
            "{shown} is a picture of more than 32 MB, which is too large to look at."
        ));
    }
    let bytes = std::fs::read(&place.full).map_err(failed)?;
    let picture = json!({"kind": kind, "base64": base64(&bytes)});
    let size = at
        .host
        .app("app_picture", &picture)
        .map_err(|why| format!("{shown}: {why}"))?;
    Ok(format!(
        "{shown} is a picture ({size}). You see it after the results of this step."
    ))
}

/// Walks a folder the way git sees it: without ignored files and without `.git`.
pub fn walk(folder: &Folder, root: &Path, glob: Option<&str>) -> Result<ignore::Walk, String> {
    let mut walk = folder.walk(root, |_| true);
    walk.sort_by_file_name(Ord::cmp);
    let mut only = OverrideBuilder::new(root);
    if let Some(glob) = glob.filter(|g| !g.is_empty()) {
        only.add(glob)
            .map_err(|e| format!("The pattern does not work: {e}"))?;
    }
    only.add("!.git")
        .and_then(|o| o.add("!node_modules"))
        .map_err(|e| e.to_string())?;
    walk.overrides(only.build().map_err(|e| e.to_string())?);
    Ok(walk.build())
}

fn shown(path: &Path, root: &Path) -> String {
    with_slashes(path.strip_prefix(root).unwrap_or(path))
}

impl Does for List {
    fn tool(&self) -> Tool {
        Tool {
            name: "list".into(),
            description:
                "List files under a folder. files narrows it down, for example src/**/*.rs".into(),
            parameters: json!({
                "type": "object",
                "properties": {"path": {"type": "string", "description": "Folder, . by default"}, "files": {"type": "string"}}
            }),
        }
    }

    fn title(&self, arguments: &Value) -> String {
        let files = arguments["files"]
            .as_str()
            .map_or(String::new(), |f| format!(" ({f})"));
        format!("List {}{files}", arguments["path"].as_str().unwrap_or("."))
    }

    fn touches(&self, arguments: &Value, folder: &Folder) -> Result<Vec<Touch>, String> {
        reads(folder, &path_of(arguments)?)
    }

    fn run(&self, arguments: &Value, at: &mut At) -> Outcome {
        let place = at.folder.reach(&path_of(arguments)?)?;
        if !place.full.is_dir() {
            return Err(format!("{} is not a folder.", place.shown));
        }
        let glob = arguments["files"].as_str();
        let files = walk(at.folder, &place.full, glob)?
            .flatten()
            .filter(|e| e.file_type().is_some_and(|t| t.is_file()));
        let names: Vec<String> = files
            .map(|e| shown(e.path(), &place.full))
            .take(20_000)
            .collect();
        if names.is_empty() {
            return Ok("No files.".into());
        }
        let room = at.room.clamp(200, 12_000);
        let all = names.join("\n");
        if all.len() <= room {
            return Ok(all);
        }
        // Too many to name: say what is in each folder instead.
        let mut folders: Vec<(String, usize)> = Vec::new();
        for name in &names {
            let folder = name.rsplit_once('/').map_or("./", |(f, _)| f).to_string();
            match folders.last_mut().filter(|(f, _)| *f == folder) {
                Some((_, count)) => *count += 1,
                None => folders.push((folder, 1)),
            }
        }
        let lines: Vec<String> = folders
            .iter()
            .map(|(f, n)| format!("{f} ({n} files)"))
            .collect();
        let lines = lines.join("\n");
        Ok(format!(
            "{} files, too many to list. Name a folder or a pattern.\n{}",
            names.len(),
            fit(&lines, room)
        ))
    }
}

impl Does for Search {
    fn tool(&self) -> Tool {
        Tool {
            name: "search".into(),
            description: "Find a regular expression in files. Returns path:line: text.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "text": {"type": "string", "description": "Regular expression"},
                    "path": {"type": "string", "description": "File or folder, . by default"},
                    "files": {"type": "string", "description": "Only files like this, for example *.ts"}
                },
                "required": ["text"]
            }),
        }
    }

    fn title(&self, arguments: &Value) -> String {
        format!("Search for {}", arguments["text"].as_str().unwrap_or("?"))
    }

    fn touches(&self, arguments: &Value, folder: &Folder) -> Result<Vec<Touch>, String> {
        text(arguments, "text")?;
        reads(folder, &path_of(arguments)?)
    }

    fn run(&self, arguments: &Value, at: &mut At) -> Outcome {
        let wanted = text(arguments, "text")?;
        // Models often search for code such as `foo(` that is not a valid expression.
        let pattern = regex::Regex::new(&wanted)
            .or_else(|_| regex::Regex::new(&regex::escape(&wanted)))
            .map_err(|e| e.to_string())?;
        let place = at.folder.reach(&path_of(arguments)?)?;
        if !place.full.exists() {
            return Err(format!("There is no {}.", place.shown));
        }
        let room = at.room.clamp(200, 12_000);
        let mut out = String::new();
        let mut found = 0;
        let files = arguments["files"].as_str();
        for entry in walk(at.folder, &place.full, files)?.flatten() {
            if at.stop.pressed() {
                break;
            }
            let path = entry.path();
            let hidden = novifex_rules::policy::is_secret_file(&path.to_string_lossy());
            if hidden
                || !entry.file_type().is_some_and(|t| t.is_file())
                || entry.metadata().is_ok_and(|m| m.len() > 2 << 20)
            {
                continue;
            }
            let Ok(file) = Text::read(path) else { continue };
            for (n, line) in file
                .text
                .lines()
                .enumerate()
                .filter(|(_, l)| pattern.is_match(l))
            {
                found += 1;
                if out.len() < room {
                    let line = line.trim_end();
                    let short = &line[..line.floor_char_boundary(300)];
                    out.push_str(&format!(
                        "{}:{}: {short}\n",
                        shown(path, at.folder.root()),
                        n + 1
                    ));
                }
            }
        }
        if found == 0 {
            return Ok("Nothing found.".into());
        }
        let listed = out.lines().count();
        if listed < found {
            out.push_str(&format!(
                "[{} more. Search for something narrower.]",
                found - listed
            ));
        }
        Ok(out.trim_end().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{go, with_room};
    use super::*;
    use crate::testing::Temp;

    #[test]
    fn a_long_file_comes_in_parts() {
        let temp = Temp::new();
        temp.write("a.txt", "one\ntwo\nthree\n");
        assert_eq!(
            go(&temp, &Read, &json!({"path": "a.txt"})).unwrap(),
            "one\ntwo\nthree\n"
        );
        assert_eq!(
            go(
                &temp,
                &Read,
                &json!({"path": "a.txt", "from": "2", "lines": 1})
            )
            .unwrap(),
            "[a.txt lines 2 to 2 of 3]\ntwo\n[There is more. Continue with from: 3]"
        );
        temp.write("b.txt", &"0123456789\n".repeat(100));
        assert_eq!(
            with_room(&temp, &Read, &json!({"path": "b.txt"}), 330),
            Err(super::super::NO_ROOM.into())
        );
        temp.write("c.txt", &"0123456789\n".repeat(3000));
        let part = with_room(&temp, &Read, &json!({"path": "c.txt"}), 11_005).unwrap();
        assert!(
            part.starts_with("[c.txt lines 1 to 1000 of 3000]")
                && part.ends_with("[There is more. Continue with from: 1001]")
        );
        assert!(
            go(&temp, &Read, &json!({"path": "a.txt", "from": 9}))
                .unwrap_err()
                .contains("only 3")
        );
        assert!(
            go(&temp, &Read, &json!({}))
                .unwrap_err()
                .contains("missing")
        );
    }

    #[test]
    fn list_and_search_skip_what_git_skips() {
        let temp = Temp::new();
        temp.write(".gitignore", "out/\n");
        temp.write("out/x.js", "needle");
        temp.write("node_modules/y.js", "needle");
        temp.write("src/a.js", "let a = 1\nfoo(needle)\n");
        temp.write(".env", "needle=1");
        assert_eq!(
            go(&temp, &List, &json!({"files": "*.js"})).unwrap(),
            "src/a.js"
        );
        assert_eq!(
            go(&temp, &Search, &json!({"text": "foo("})).unwrap(),
            "src/a.js:2: foo(needle)"
        );
        assert_eq!(
            go(&temp, &Search, &json!({"text": "need.e", "files": "*.md"})).unwrap(),
            "Nothing found."
        );
        assert_eq!(
            go(
                &temp,
                &Search,
                &json!({"text": "needle", "path": "src/a.js"})
            )
            .unwrap(),
            "src/a.js:2: foo(needle)"
        );
    }

    #[test]
    fn a_huge_folder_is_summed_up() {
        let temp = Temp::new();
        (0..60).for_each(|n| temp.write(&format!("d/file-{n}.txt"), ""));
        let out = with_room(&temp, &List, &json!({}), 300).unwrap();
        assert!(
            out.contains("60 files") && out.contains("d (60 files)"),
            "{out}"
        );
    }
}
