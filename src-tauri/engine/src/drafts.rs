//! What a person has written but not sent: one small file for each message box, so that it outlives a crash.

use crate::files::replace;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// No model could take more in one message.
const LARGEST: usize = 4 << 20;

fn dir(home: &Path) -> PathBuf {
    home.join("drafts")
}

/// Every draft by the name of its box. Files that cannot be read are left out.
pub fn all(home: &Path) -> BTreeMap<String, Value> {
    let files = std::fs::read_dir(dir(home)).into_iter().flatten().flatten();
    let paths = files.map(|f| f.path());
    paths
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .filter_map(|path| {
            let draft = serde_json::from_slice(&std::fs::read(&path).ok()?).ok()?;
            Some((path.file_stem()?.to_str()?.to_string(), draft))
        })
        .collect()
}

/// Without a draft, the box is empty and its file goes away.
pub fn keep(home: &Path, name: &str, draft: Option<&Value>) -> Result<(), String> {
    // The name becomes the name of a file. It must not point anywhere else.
    if name.is_empty()
        || name.len() > 100
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err("There is no such message box.".into());
    }
    let path = dir(home).join(format!("{name}.json"));
    let result = match draft {
        Some(draft) => {
            let text = draft.to_string();
            if text.len() > LARGEST {
                return Err("This message is too large to keep it until it is sent.".into());
            }
            replace(&path, text.as_bytes())
        }
        None => match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
    };
    result.map_err(|e| format!("The message that is not sent yet could not be kept: {e}"))
}

/// The draft of a chat goes with it when it is removed, and comes back with it.
pub fn bin(home: &Path, chat: &str) {
    let bin = dir(home).join("bin");
    let _ = std::fs::create_dir_all(&bin);
    move_draft(&dir(home), &bin, chat);
}

pub fn unbin(home: &Path, chat: &str) {
    move_draft(&dir(home).join("bin"), &dir(home), chat);
}

/// Most chats have none. For the others, the chat itself matters more than an error about its draft.
fn move_draft(from: &Path, to: &Path, chat: &str) {
    let name = format!("{chat}.json");
    let _ = std::fs::rename(from.join(&name), to.join(name));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Temp;
    use serde_json::json;

    #[test]
    fn drafts_stay_until_they_are_sent() {
        let temp = Temp::new();
        let home = temp.path();
        assert!(all(home).is_empty());
        keep(home, "new", None).unwrap();
        keep(home, "new", Some(&json!({ "text": "안녕", "pieces": [] }))).unwrap();
        keep(home, "side-a1", Some(&json!({ "text": "b" }))).unwrap();
        keep(home, "new", Some(&json!({ "text": "안녕하세요" }))).unwrap();
        // What a crash may leave behind does not hide the others.
        std::fs::write(home.join("drafts/broken.json"), "{\"text\":").unwrap();
        std::fs::write(home.join("drafts/new.json.12.tmp"), "{}").unwrap();
        let found = all(home);
        assert_eq!(found.keys().collect::<Vec<_>>(), ["new", "side-a1"]);
        assert_eq!(found["new"]["text"], "안녕하세요");
        keep(home, "new", None).unwrap();
        assert_eq!(all(home).keys().collect::<Vec<_>>(), ["side-a1"]);
    }

    #[test]
    fn a_draft_cannot_leave_its_folder_or_fill_the_disk() {
        let temp = Temp::new();
        let draft = json!("x");
        for name in [
            "",
            "../settings",
            "a/b",
            "a\\b",
            "c:x",
            "a.b",
            &"x".repeat(101),
        ] {
            assert!(keep(temp.path(), name, Some(&draft)).is_err(), "{name}");
            assert!(keep(temp.path(), name, None).is_err(), "{name}");
        }
        let huge = json!("x".repeat(LARGEST));
        assert!(keep(temp.path(), "new", Some(&huge)).is_err());
        assert!(all(temp.path()).is_empty());
    }
}
