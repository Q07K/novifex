//! Notes that outlive a chat: small Markdown files for each project, which the person can read and change.

use crate::clock;
use crate::exec::{Folder, one_name};
use crate::tools::{At, Does, Host, Outcome, fit, text};
use novifex_rules::policy::Touch;
use novifex_rules::record::Tool;
use novifex_wire::settings::Memory;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// All notes together may take this many characters of every request.
const MOST: usize = 4000;
const NO_NAME: &str = "The note needs a name.";

fn place(home: &Path, folder: &Path) -> PathBuf {
    let path = one_name(folder);
    let path = path.trim_start_matches("//?/").trim_end_matches('/');
    let name = path.rsplit('/').next().unwrap_or_default();
    // FNV-1a: the same in every version of Rust, or the notes would get lost with an update.
    let hash = path.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    home.join("memory")
        .join(format!("{}-{hash:016x}", file_name(name)))
}

/// Letters, digits and dashes only, so that a name can never point anywhere else.
pub fn file_name(name: &str) -> String {
    let name: String = name
        .trim()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .take(60)
        .collect();
    name.trim_matches('-').to_lowercase()
}

pub fn list(home: &Path, folder: &Path) -> Vec<Memory> {
    let files = std::fs::read_dir(place(home, folder))
        .into_iter()
        .flatten()
        .flatten();
    let mut notes: Vec<Memory> = files
        .filter_map(|file| {
            let path = file.path();
            let name = path.file_stem()?.to_str()?.to_string();
            let at = file
                .metadata()
                .and_then(|m| m.modified())
                .map(clock::millis)
                .unwrap_or(0);
            let text = std::fs::read_to_string(&path).ok()?;
            path.extension()
                .is_some_and(|e| e == "md")
                .then_some(Memory { name, text, at })
        })
        .collect();
    notes.sort_by(|a, b| a.name.cmp(&b.name));
    notes
}

fn file(home: &Path, folder: &Path, name: &str) -> PathBuf {
    place(home, folder).join(format!("{}.md", file_name(name)))
}

/// Asks the disk, for which "Build.md" and "build.md" can be the same.
fn text_of(home: &Path, folder: &Path, name: &str) -> Option<String> {
    let bytes = std::fs::read(file(home, folder, name)).ok()?;
    Some(String::from_utf8_lossy(&bytes).trim().into())
}

/// An empty text removes the note.
pub fn save(home: &Path, folder: &Path, name: &str, text: &str) -> Result<(), String> {
    if file_name(name).is_empty() {
        return Err(NO_NAME.into());
    }
    let file = file(home, folder, name);
    let result = if text.trim().is_empty() {
        std::fs::remove_file(&file)
    } else {
        std::fs::create_dir_all(place(home, folder))
            .and_then(|()| std::fs::write(&file, format!("{}\n", text.trim())))
    };
    result.map_err(|e| format!("The note could not be saved: {e}"))
}

/// The notes as part of the system prompt.
pub fn for_model(home: &Path, folder: &Path) -> String {
    let notes: Vec<String> = list(home, folder)
        .iter()
        .map(|n| format!("- {}: {}", n.name, n.text.trim()))
        .collect();
    fit(&notes.join("\n"), MOST).to_string()
}

pub fn tool(home: &Path) -> Box<dyn Does> {
    // The real name, because the place after the yes is compared with it.
    let home = Folder::open(home).map_or_else(|_| home.into(), |f| f.root().into());
    Box::new(Remember { home })
}

struct Remember {
    home: PathBuf,
}

impl Does for Remember {
    fn tool(&self) -> Tool {
        Tool {
            name: "remember".into(),
            description: "Saves a short note for later chats in this folder. Only for facts that took effort to find and will matter again. \
                          The same name replaces a note, and an empty text deletes it. The user must allow it."
                .into(),
            parameters: json!({
                "type": "object",
                "properties": {"name": {"type": "string"}, "text": {"type": "string"}},
                "required": ["name", "text"]
            }),
        }
    }

    fn title(&self, arguments: &Value) -> String {
        let name = text(arguments, "name").unwrap_or_default();
        if text(arguments, "text").is_ok_and(|text| text.is_empty()) {
            return format!("Delete the note {}", file_name(&name));
        }
        format!("Remember {name}")
    }

    fn detail(&self, arguments: &Value) -> String {
        text(arguments, "text").unwrap_or_default()
    }

    fn question(
        &self,
        arguments: &Value,
        folder: &Folder,
        _app: &dyn Host,
    ) -> Result<(String, String), String> {
        let name = &text(arguments, "name").unwrap_or_default();
        let new = self.detail(arguments);
        let Some(old) = text_of(&self.home, folder.root(), name) else {
            return Ok((self.title(arguments), new));
        };
        let title = if new.is_empty() {
            self.title(arguments)
        } else {
            format!("Replace the note {}", file_name(name))
        };
        let lines = |sign: &str, text: &str| -> String {
            let lines = text.lines().map(|line| format!("{sign} {line}\n"));
            lines.collect()
        };
        Ok((title, lines("-", &old) + &lines("+", new.trim())))
    }

    fn touches(&self, arguments: &Value, folder: &Folder) -> Result<Vec<Touch>, String> {
        let (name, text) = (text(arguments, "name")?, text(arguments, "text")?);
        if file_name(&name).is_empty() {
            return Err(NO_NAME.into());
        }
        if !text.is_empty() && text.trim().is_empty() {
            return Err("The text is only spaces, so nothing was changed.".into());
        }
        if text.is_empty() && text_of(&self.home, folder.root(), &name).is_none() {
            return Err("There is no note with this name.".into());
        }
        Ok(vec![Touch::Note {
            name: file_name(&name),
        }])
    }

    fn run(&self, arguments: &Value, at: &mut At) -> Outcome {
        save(
            &self.home,
            at.folder.root(),
            &text(arguments, "name")?,
            &text(arguments, "text")?,
        )?;
        Ok("Done. New chats in this folder will see it.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Temp;
    use crate::tools::testing::Alone;

    #[test]
    fn notes_stay_with_their_folder() {
        let (home, folder) = (Temp::new(), Temp::new());
        let (home, folder) = (home.path(), folder.path());
        save(home, folder, "Build: how", "Run make first.").unwrap();
        save(home, folder, "../../evil", "x").unwrap();
        let names: Vec<String> = list(home, folder).into_iter().map(|n| n.name).collect();
        assert_eq!(names, ["build--how", "evil"]);
        save(home, folder, "evil", " ").unwrap();
        assert_eq!(for_model(home, folder), "- build--how: Run make first.");
        assert!(list(home, home).is_empty());
        assert!(save(home, folder, "//", "x").is_err());
    }

    /// The person can also put files there. For Windows, both names are the same file.
    #[test]
    fn a_note_with_capitals_is_not_replaced_unseen() {
        let (home, work) = (Temp::new(), Temp::new());
        let folder = Folder::open(work.path()).unwrap();
        save(home.path(), folder.root(), "build", "Old.").unwrap();
        let file = file(home.path(), folder.root(), "build");
        std::fs::rename(&file, file.with_file_name("Build.md")).unwrap();
        let note = json!({"name": "build", "text": "New."});
        let asked = tool(home.path()).question(&note, &folder, &Alone);
        let (title, _) = asked.unwrap();
        let is_same = file.exists();
        assert_eq!(title.starts_with("Replace"), is_same, "{title}");
    }
}
