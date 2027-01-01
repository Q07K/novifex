//! What the person has turned on, in `extend.json` in the data folder.

use crate::exec::{Folder, Text, is_far, one_name};
use novifex_wire::extend::McpServer;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct State {
    /// Skills of the app, the person and plugins, by path.
    pub skills: BTreeMap<String, Choice>,
    /// Skills of projects, by folder and by path inside it.
    pub projects: BTreeMap<String, BTreeMap<String, Choice>>,
    pub plugins: BTreeMap<String, Added>,
    /// The servers the person added.
    pub mcp: Vec<McpServer>,
    /// By name, also for servers of plugins.
    pub servers: BTreeMap<String, Server>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
    pub offered: bool,
    /// What a skill of a project said when the person allowed it. Another text has to be allowed again.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub seen: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Added {
    pub on: bool,
    pub source: String,
    /// The hooks that the person saw when they allowed them. Others have to be allowed again.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hooks_seen: String,
    /// The person wants the rest of it without its hooks.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hooks_off: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Server {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
    /// What the person saw when they allowed it. Something else has to be allowed again.
    pub seen: String,
}

fn place(home: &Path) -> PathBuf {
    home.join("extend.json")
}

pub fn load(home: &Path) -> Result<State, String> {
    let place = place(home);
    if !place.exists() {
        return Ok(State::default());
    }
    let text = Text::read(&place).map(|t| t.text);
    text.and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
        .map_err(|why| {
            format!(
                "{} has a mistake, so everything in it is off: {why}",
                place.display()
            )
        })
}

/// Reads, changes and writes the file. A broken file is never written over.
pub fn change<T>(
    home: &Path,
    how: impl FnOnce(&mut State) -> Result<T, String>,
) -> Result<T, String> {
    /// Orders arrive at the same time, and two changes must not undo each other.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut state = load(home)?;
    let result = how(&mut state)?;
    let text = serde_json::to_string_pretty(&state).expect("it is always valid JSON") + "\n";
    Text::new(&text, None).write(&place(home))?;
    Ok(result)
}

/// One name for a project, however its folder was typed. A worktree belongs to the folder it was made from.
pub fn project(folder: &Path) -> String {
    let root = Folder::open(folder).map_or_else(|_| folder.to_path_buf(), |f| f.root().into());
    let main = made_from(&root).unwrap_or(root);
    one_name(&main)
}

fn made_from(worktree: &Path) -> Option<PathBuf> {
    let own = worktree.join(".git");
    if !Folder::open(worktree).ok()?.is_ruled_here(worktree) {
        return None;
    }
    // A file with this line is only in a worktree: "gitdir: <main folder>/.git/worktrees/<name>".
    let link = std::fs::read_to_string(&own).ok()?;
    let link = PathBuf::from(link.strip_prefix("gitdir:")?.trim());
    // A stranger's folder could claim to belong to a trusted one, but it cannot make git point back at it.
    let back = std::fs::read_to_string(link.join("gitdir")).ok()?;
    let back = Path::new(back.trim());
    if is_far(back) && !is_far(worktree) {
        return None;
    }
    let same = back.canonicalize().ok()? == own.canonicalize().ok()?;
    let main = link.parent()?.parent()?.parent()?;
    same.then(|| Folder::open(main).ok().map(|f| f.root().into()))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Temp;

    #[test]
    fn a_broken_file_is_reported_and_left_alone() {
        let home = Temp::new();
        change(home.path(), |s| {
            s.plugins.insert("a".into(), Added::default());
            Ok(())
        })
        .unwrap();
        assert_eq!(load(home.path()).unwrap().plugins.len(), 1);
        home.write("extend.json", "{oops");
        assert!(load(home.path()).unwrap_err().contains("mistake"));
        assert!(change(home.path(), |_| Ok(())).is_err());
        assert_eq!(home.read("extend.json"), "{oops");
    }

    #[test]
    fn changes_at_the_same_time_are_all_kept() {
        let home = Temp::new();
        std::thread::scope(|all| {
            for n in 0..8 {
                let home = home.path();
                all.spawn(move || {
                    change(home, |s| {
                        s.plugins.insert(n.to_string(), Added::default());
                        Ok(())
                    })
                    .unwrap()
                });
            }
        });
        assert_eq!(load(home.path()).unwrap().plugins.len(), 8);
    }

    #[test]
    fn a_worktree_belongs_to_its_project_but_nobody_can_pretend() {
        let temp = Temp::new();
        let at = |name: &str| temp.path().join(name);
        temp.write("main/.git/worktrees/w/x", "");
        temp.write("w/a", "");
        temp.write("evil/a", "");
        let link = format!("gitdir: {}\n", at("main/.git/worktrees/w").display());
        temp.write("w/.git", &link);
        temp.write("evil/.git", &link);
        let back = at("w/.git").to_string_lossy().into_owned();
        temp.write("main/.git/worktrees/w/gitdir", &back);
        assert_eq!(project(&at("w")), project(&at("main")));
        assert_ne!(project(&at("evil")), project(&at("main")));
        assert!(project(&at("evil")).ends_with("/evil"));
    }
}
