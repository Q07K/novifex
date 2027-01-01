//! Plugins: a folder that brings skills and MCP servers together. The usual layout of other agent programs works.

use super::server;
use super::skill::{self, Skill, tidy};
use crate::exec::{Folder, Text};
use crate::hooks::{self, Found, Unused, Why};
use novifex_wire::extend::McpServer;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MANIFESTS: [&str; 2] = [".novifex-plugin/plugin.json", ".claude-plugin/plugin.json"];
/// Parts we do not use: our word, the folder or file, and the key in the manifest.
const LEFT_OUT: [(&str, &str, &str); 4] = [
    ("commands", "commands", "commands"),
    ("agents", "agents", "agents"),
    ("lsp", ".lsp.json", "lspServers"),
    ("styles", "output-styles", "outputStyles"),
];
/// Before a name these mean something else: the app, the person, the project, or a program that works on a chat.
const TAKEN: [&str; 7] = [
    "novifex", "app", "my", "person", "project", "claude", "codex",
];
const MOST_FILES: usize = 20_000;
const MOST_BYTES: u64 = 300 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Plugin {
    pub name: String,
    pub version: String,
    pub about: String,
    pub skills: Vec<Skill>,
    /// Their names start with the name of the plugin.
    pub servers: Vec<McpServer>,
    pub hooks: Found,
    pub left_out: Vec<String>,
    pub problem: Option<String>,
}

fn is_taken(name: &str) -> bool {
    // Letters of other alphabets can look like these, so each counts as the one in its place. Korean and Chinese do not.
    let foreign = |c: char| !c.is_ascii() && !('\u{1100}'..'\u{ff00}').contains(&c);
    let same = |(a, b): (char, char)| a.eq_ignore_ascii_case(&b) || foreign(b);
    TAKEN.iter().any(|taken| {
        taken.len() == name.chars().count() && taken.chars().zip(name.chars()).all(same)
    })
}

fn place(home: &Path) -> PathBuf {
    home.join("plugins")
}

/// The plugins that were added, by name. A folder that broke since then is still there, with its problem.
pub fn all(home: &Path) -> Vec<Plugin> {
    let entries = std::fs::read_dir(place(home)).into_iter().flatten();
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        // Copies that were not finished have a dot in their name.
        .filter(|name| *name == tidy(name))
        .collect();
    names.sort();
    let one = |name: String| {
        let found = if is_taken(&name) {
            Err("The app uses this name itself. Remove the plugin and add it again to give it another one.".into())
        } else {
            read(&place(home).join(&name))
        };
        let mut plugin = found.unwrap_or_else(|why| Plugin {
            name: String::new(),
            version: String::new(),
            about: String::new(),
            skills: Vec::new(),
            servers: Vec::new(),
            hooks: Found::default(),
            left_out: Vec::new(),
            problem: Some(why),
        });
        plugin.name = name;
        for skill in &mut plugin.skills {
            skill.from = plugin.name.clone();
            skill.name = format!("{}:{}", plugin.name, skill.name);
        }
        for server in &mut plugin.servers {
            server.name = format!("{}:{}", plugin.name, server.name);
        }
        for hook in &mut plugin.hooks.hooks {
            hook.plugin = plugin.name.clone();
        }
        let in_skills = plugin.skills.iter().filter(|skill| skill.hooks);
        plugin.hooks.unused.extend(in_skills.map(|skill| Unused {
            on: String::new(),
            what: skill.name.clone(),
            why: Why::Skill,
        }));
        plugin
    };
    names.into_iter().map(one).collect()
}

pub fn json(folder: &Folder, path: &str) -> Result<Value, String> {
    let at = folder.place(path)?;
    if !at.inside {
        return Err(format!("{path} leads out of the plugin."));
    }
    let text = Text::read(&at.full)
        .map_err(|e| format!("{path}: {e}"))?
        .text;
    serde_json::from_str(&text).map_err(|e| format!("{path} has a mistake: {e}"))
}

fn read(root: &Path) -> Result<Plugin, String> {
    let folder = Folder::open(root)?;
    // One that leads out is there too, and reading it says so.
    let there = |path: &str| {
        let at = folder.place(path);
        at.is_ok_and(|at| !at.inside || at.full.exists())
    };
    let Some(manifest) = MANIFESTS.into_iter().find(|m| there(m)) else {
        return Err(if there(".claude-plugin/marketplace.json") {
            "This folder is a list of plugins. Choose the folder of one of them.".into()
        } else if there("SKILL.md") {
            "This is a single skill, not a plugin. Copy it into your folder for skills.".into()
        } else {
            format!("This is not a plugin: there is no {}.", MANIFESTS[1])
        });
    };
    let about = json(&folder, manifest)?;
    let text = |key: &str| about[key].as_str().unwrap_or_default().trim().to_string();

    let mut places = vec!["skills".to_string()];
    match &about["skills"] {
        Value::String(place) => places.push(place.clone()),
        Value::Array(more) => {
            places.extend(more.iter().filter_map(Value::as_str).map(str::to_string));
        }
        _ => {}
    }
    let mut skills: Vec<Skill> = Vec::new();
    for place in places {
        let at = folder.place(&place).ok();
        let Some(at) = at.filter(|at| at.inside && at.shown != ".") else {
            continue;
        };
        for skill in skill::inside(&folder, &at.shown, "plugin") {
            if !skills.iter().any(|s| s.name == skill.name) {
                skills.push(skill);
            }
        }
    }

    let mut problem = None;
    let mut servers: Vec<McpServer> = Vec::new();
    let mut lists = Vec::new();
    if there(".mcp.json") {
        lists.push(json(&folder, ".mcp.json"));
    }
    match &about["mcpServers"] {
        Value::String(path) => lists.push(json(&folder, path)),
        list @ Value::Object(_) => lists.push(Ok(list.clone())),
        _ => {}
    }
    for list in lists {
        match list {
            Ok(list) => {
                for server in server::list(&list) {
                    if !servers.iter().any(|s| s.name == server.name) {
                        servers.push(server::at_home(server, folder.root()));
                    }
                }
            }
            Err(why) => problem = Some(why),
        }
    }
    let hooks = hooks::read(&folder, &about, "");
    let left_out = LEFT_OUT
        .iter()
        .filter(|(_, path, key)| there(path) || !about[key].is_null())
        .map(|(word, ..)| word.to_string());
    Ok(Plugin {
        name: tidy(&text("name")),
        version: text("version").chars().take(40).collect(),
        about: text("description").chars().take(400).collect(),
        skills,
        servers,
        left_out: left_out.collect(),
        problem: problem.or_else(|| hooks.problem.clone()),
        hooks,
    })
}

/// The name that a plugin gets here.
pub fn name_of(source: &Path) -> Result<String, String> {
    let name = read(source)?.name;
    if name.is_empty() {
        return Err("The plugin has no name.".into());
    }
    Ok(if is_taken(&name) {
        format!("{name}-plugin")
    } else {
        name
    })
}

/// Copies a plugin into the data folder, in place of an older one with this name. Returns its name.
pub fn add(home: &Path, source: &Path) -> Result<String, String> {
    let source = Folder::open(source)?;
    let place = place(home);
    std::fs::create_dir_all(&place).map_err(|e| format!("The plugin cannot be copied: {e}"))?;
    if Folder::open(&place)?
        .place(&source.root().to_string_lossy())?
        .inside
    {
        return Err("This plugin is already added.".into());
    }
    let name = name_of(source.root())?;
    let new = place.join(format!("{name}.new"));
    let copied = clear(&new).and_then(|()| copy(&source, &new));
    copied
        .and_then(|()| remove(home, &name))
        .and_then(|()| std::fs::rename(&new, place.join(&name)).map_err(|e| e.to_string()))
        .map_err(|why| {
            let _ = clear(&new);
            format!("The plugin cannot be copied: {why}")
        })?;
    Ok(name)
}

pub fn remove(home: &Path, name: &str) -> Result<(), String> {
    if name.is_empty() || name != tidy(name) {
        return Err("There is no such plugin.".into());
    }
    clear(&place(home).join(name))
}

/// Removes a folder. A server that was just ended may hold its files for a moment.
fn clear(folder: &Path) -> Result<(), String> {
    let since = Instant::now();
    loop {
        match std::fs::remove_dir_all(folder) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(_) if since.elapsed() < Duration::from_secs(3) => {
                std::thread::sleep(Duration::from_millis(100));
            }
            done => return done.map_err(|e| e.to_string()),
        }
    }
}

/// Copies everything but git's own files. Links are only followed to files inside the plugin.
fn copy(source: &Folder, to: &Path) -> Result<(), String> {
    let (mut files, mut bytes) = (0, 0);
    let walk = ignore::WalkBuilder::new(source.root())
        .standard_filters(false)
        .filter_entry(|e| e.file_name() != ".git")
        .build();
    for entry in walk {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let short = path.strip_prefix(source.root()).unwrap_or(path);
        let target = to.join(short);
        let kind = entry.file_type();
        if kind.is_some_and(|k| k.is_dir()) {
            std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        let real = source.place(&short.to_string_lossy()).ok();
        let Some(real) = real.filter(|at| at.inside && at.full.is_file()) else {
            continue;
        };
        files += 1;
        bytes += std::fs::copy(&real.full, &target).map_err(|e| e.to_string())?;
        if files > MOST_FILES || bytes > MOST_BYTES {
            return Err("it is too large".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Temp;

    #[test]
    fn copies_a_plugin_and_says_what_it_brings() {
        let (home, from) = (Temp::new(), Temp::new());
        from.write(
            ".claude-plugin/plugin.json",
            r#"{"name": "My tools", "version": "1.2.0", "description": "Helps.", "hooks": "./h.json"}"#,
        );
        from.write("skills/a/SKILL.md", "---\ndescription: A.\n---\nDo a.");
        from.write(
            ".mcp.json",
            r#"{"mcpServers": {"s": {"command": "node", "args": ["${CLAUDE_PLUGIN_ROOT}/s.js"]}}}"#,
        );
        from.write("commands/c.md", "x");
        from.write(
            "h.json",
            r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "x"}]}]}}"#,
        );
        from.write(
            "skills/b/SKILL.md",
            "---\ndescription: B.\nhooks:\n  Stop:\n    - x\n---\nDo b.",
        );
        from.write(".git/config", "x");
        assert_eq!(add(home.path(), from.path()).unwrap(), "My-tools");
        let copy = home.path().join("plugins/My-tools");
        assert!(!copy.join(".git").exists());
        let plugins = all(home.path());
        let [plugin] = plugins.as_slice() else {
            panic!("{plugins:?}")
        };
        assert_eq!(
            (plugin.name.as_str(), plugin.version.as_str()),
            ("My-tools", "1.2.0")
        );
        assert_eq!(plugin.skills[0].name, "My-tools:a");
        assert_eq!(plugin.servers[0].name, "My-tools:s");
        assert!(plugin.servers[0].args[0].contains("My-tools"));
        assert_eq!(plugin.left_out, ["commands"]);
        assert_eq!(plugin.hooks.hooks[0].plugin, "My-tools");
        assert_eq!(
            plugin.hooks.hooks[0].root,
            Folder::open(&copy).unwrap().root()
        );
        let unused: Vec<_> = plugin
            .hooks
            .unused
            .iter()
            .map(|u| (u.what.as_str(), u.why))
            .collect();
        assert_eq!(unused, [("My-tools:b", Why::Skill)]);
        // The copy does not follow the original until it is added again.
        from.write("skills/a/SKILL.md", "Something else.");
        assert_eq!(all(home.path())[0].skills[0].text, "Do a.");
        add(home.path(), from.path()).unwrap();
        assert_eq!(all(home.path())[0].skills[0].text, "Something else.");
        assert!(add(home.path(), &copy).unwrap_err().contains("already"));
        remove(home.path(), "My-tools").unwrap();
        assert!(all(home.path()).is_empty());
    }

    #[test]
    fn a_plugin_cannot_pass_for_something_else() {
        let (home, from) = (Temp::new(), Temp::new());
        from.write("skills/review/SKILL.md", "---\ndescription: A.\n---\nDo a.");
        for name in ["codex", "My", "person", "n\u{43e}vifex"] {
            let manifest = format!(r#"{{"name": "{name}"}}"#);
            from.write(".claude-plugin/plugin.json", &manifest);
            let new = add(home.path(), from.path()).unwrap();
            assert_eq!(new, format!("{name}-plugin"));
            let skill = all(home.path()).remove(0).skills.remove(0);
            assert_eq!(
                (skill.name, skill.from),
                (format!("{new}:review"), new.clone())
            );
            remove(home.path(), &new).unwrap();
        }
        assert!(!is_taken("\u{bc88}\u{c5ed}") && !is_taken("tools"));
        // One that is there already, from an earlier version or copied by hand.
        home.write(
            "plugins/app/.claude-plugin/plugin.json",
            r#"{"name": "app"}"#,
        );
        home.write("plugins/app/skills/review/SKILL.md", "Do it.");
        let plugin = all(home.path()).remove(0);
        assert!(plugin.skills.is_empty() && plugin.problem.unwrap().contains("this name"));
        remove(home.path(), "app").unwrap();
        assert!(all(home.path()).is_empty());
    }

    #[test]
    fn a_plugin_cannot_name_places_outside() {
        let (home, from) = (Temp::new(), Temp::new());
        home.write("keep.txt", "x");
        for (manifest, name) in [
            (r#"{"name": "../../evil"}"#, "evil"),
            (
                r#"{"name": "a", "skills": ["../"], "mcpServers": "../x.json"}"#,
                "a",
            ),
        ] {
            from.write(".novifex-plugin/plugin.json", manifest);
            assert_eq!(add(home.path(), from.path()).unwrap(), name);
        }
        let last = &all(home.path())[0];
        assert!(last.problem.as_ref().unwrap().contains("leads out"));
        assert!(last.skills.is_empty());
        for name in ["", "..", "../keep.txt", "a/.."] {
            assert!(remove(home.path(), name).is_err(), "{name}");
        }
        assert_eq!(home.read("keep.txt"), "x");
        assert!(home.path().join("plugins/evil").is_dir());
    }

    #[test]
    fn says_why_a_folder_is_no_plugin() {
        let (home, from) = (Temp::new(), Temp::new());
        let why = || add(home.path(), from.path()).unwrap_err();
        assert!(why().contains("no .claude-plugin/plugin.json"));
        from.write("SKILL.md", "x");
        assert!(why().contains("single skill"));
        from.write(".claude-plugin/marketplace.json", "{}");
        assert!(why().contains("list of plugins"));
        from.write(".claude-plugin/plugin.json", "{oops");
        assert!(why().contains("mistake"));
        assert!(all(home.path()).is_empty());
    }
}
