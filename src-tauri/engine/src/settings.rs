//! What the person set up: servers, models and permissions.

use crate::desk::Inner;
use crate::exec::{Folder, one_name};
use crate::memory;
use novifex_model::{Quirks, Server};
use novifex_rules::context::Limits;
use novifex_rules::policy::{Mode, Trust};
use novifex_wire::settings::{self, Command, Scope};
use novifex_wire::{Answer, Event};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ServerSettings {
    pub address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Use at most this much of the window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<u32>,
    /// Make room in a chat as if the window were at most this large, see `Limits::compact`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compact: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_once: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_thinking: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    /// More fields for every request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra: Option<Value>,
    /// The model whose last check went badly. Only the screens use it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
}

/// A model for one kind of work. An empty one means the model of the chat.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pick {
    pub server: String,
    pub model: String,
}

/// `chat` for new chats, and the roles of helpers.
pub type Roles = BTreeMap<String, Pick>;

/// What the person set for one folder only.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Own {
    pub roles: Roles,
}

/// How the person tells a project from the others, and what they set for it. The screens keep more in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// As it is written elsewhere. The key has only small letters.
    pub folder: String,
    /// Stands for the name of the folder, which stays as it is.
    pub name: String,
    /// One of src/projects/colours.js, or empty.
    pub colour: String,
    pub pinned: bool,
    /// The model guesses the next message after each reply.
    pub suggest: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The first one is the default.
    pub servers: Vec<ServerSettings>,
    /// Addresses that were among them. Older chats still name them, but nothing goes there any more.
    pub removed: Vec<String>,
    pub mode: Mode,
    /// Shows whether the project still works, for example `npm test`.
    pub check: Option<String>,
    /// What runs without asking. Only the person can turn these on, never a project.
    pub trust: Trust,
    /// New chats start with the notes of earlier ones, and the model may suggest notes.
    pub memory: bool,
    /// Which model does what. A project cannot set this, or opening it could send the code to a stranger's server.
    pub roles: Roles,
    /// The same for single folders.
    pub folders: BTreeMap<String, Own>,
    /// The key is that of src/projects/rules.js. A project cannot set this, or it could pass for another one.
    pub projects: BTreeMap<String, Look>,
    /// How the app looks: `theme` (`light`, `dark`), `language` (`en`, `ko`) and what else the screens remember.
    pub screen: Map<String, Value>,
}

impl Settings {
    /// The settings that apply in a folder.
    pub fn load(home: &Path, folder: &Path) -> Self {
        serde_json::from_value(Layers::read(home, Some(folder)).values).unwrap_or_default()
    }

    /// The person's own settings.
    pub fn of_person(home: &Path) -> Self {
        serde_json::from_value(Layers::read(home, None).values).unwrap_or_default()
    }

    /// Whether the person wants suggestions for the next message in this project.
    pub fn suggests(&self, project: &Path) -> bool {
        let mut wanted = self.projects.values().filter(|look| look.suggest);
        wanted.any(|look| name(look.folder.as_ref()) == name(project))
    }

    /// The server with this address, also if it is not saved. Without an address, the default one.
    pub fn server(&self, address: Option<&str>) -> Option<ServerSettings> {
        match address.filter(|a| !a.is_empty()) {
            Some(address) => {
                let saved = self
                    .servers
                    .iter()
                    .find(|s| s.address.trim_end_matches('/') == address.trim_end_matches('/'));
                Some(saved.cloned().unwrap_or_else(|| ServerSettings {
                    address: address.into(),
                    ..Default::default()
                }))
            }
            None => self.servers.first().cloned(),
        }
    }

    /// The server of a chat, unless the person has removed it.
    pub fn server_of(&self, address: &str) -> Result<ServerSettings, String> {
        let same = |a: &String| a.trim_end_matches('/') == address.trim_end_matches('/');
        if self.removed.iter().any(same) {
            return Err("The model server of this chat is no longer in your settings, so nothing was sent. Choose another model.".into());
        }
        let server = self.server(Some(address));
        server.ok_or("This chat has no model server.".into())
    }
}

impl Settings {
    /// The model that was set for this kind of work and where: `folder` or `person`.
    pub fn role(&self, folder: &Path, role: &str) -> Option<(&Pick, &'static str)> {
        let own = self.folders.get(&name(folder));
        let own = own.and_then(|own| Some((own.roles.get(role)?, "folder")));
        let pick = own.or_else(|| Some((self.roles.get(role)?, "person")))?;
        (!pick.0.model.is_empty()).then_some(pick)
    }
}

/// One name for a folder, however it was typed.
fn name(folder: &Path) -> String {
    let path = Folder::open(folder).map_or_else(|_| folder.to_path_buf(), |f| f.root().into());
    one_name(&path)
}

pub fn order(desk: &Arc<Inner>, command: Command) -> Result<Answer, String> {
    let list = |folder: &str| {
        let memories = memory::list(&desk.home, folder.as_ref());
        Ok(Answer::Settings(settings::Answer::Memories(memories)))
    };
    match command {
        Command::Read { folder } => Ok(shown(&desk.home, folder.as_deref())),
        Command::Write {
            scope,
            folder,
            values,
        } => {
            write(&desk.home, scope, folder.as_deref(), values)?;
            for room in desk.open() {
                if desk.has_server(&room.chat().about()).is_err() {
                    room.stop();
                }
            }
            (desk.tell)(Event::SettingsChanged);
            Ok(shown(&desk.home, folder.as_deref()))
        }
        Command::Memories { folder } => list(&folder),
        Command::SaveMemory { folder, name, text } => {
            memory::save(&desk.home, folder.as_ref(), &name, &text)?;
            list(&folder)
        }
    }
}

/// Stands for a saved key. The screen never needs the key itself.
pub const SAVED: &str = "(saved)";

fn shown(home: &Path, folder: Option<&str>) -> Answer {
    let mut layers = Layers::read(home, folder.map(Path::new));
    let servers = layers.values["servers"].as_array_mut();
    for server in servers.into_iter().flatten() {
        let has_key = server["key"].as_str().is_some_and(|key| !key.is_empty());
        if let Some(server) = server.as_object_mut() {
            server.remove("key");
            if has_key {
                server.insert("key".into(), SAVED.into());
            }
        }
    }
    let mut from = json!({});
    for role in layers.values["roles"].as_object().into_iter().flatten() {
        from[role.0] = "person".into();
    }
    let folders = layers.values["folders"].take();
    let mut used_in = BTreeMap::<String, Vec<String>>::new();
    for (folder, own) in folders.as_object().into_iter().flatten() {
        let picks = own["roles"].as_object().into_iter().flatten();
        let servers: BTreeSet<&str> = picks.filter_map(|(_, p)| p["server"].as_str()).collect();
        for server in servers {
            used_in
                .entry(server.into())
                .or_default()
                .push(folder.clone());
        }
    }
    let own = folder.and_then(|folder| folders[name(folder.as_ref())]["roles"].as_object());
    for (role, pick) in own.into_iter().flatten() {
        layers.values["roles"][role] = pick.clone();
        from[role] = "folder".into();
    }
    layers.from.insert("roles".into(), from);
    layers.from.remove("folders");
    if let Some(values) = layers.values.as_object_mut() {
        values.remove("folders");
    }
    Answer::Settings(settings::Answer::Settings {
        values: layers.values,
        from: Value::Object(layers.from),
        problems: layers.problems,
        used_in,
        file: place(home, None).to_string_lossy().into(),
    })
}

fn place(home: &Path, folder: Option<&Path>) -> PathBuf {
    match folder {
        Some(folder) => folder.join(".novifex").join("settings.json"),
        None => home.join("settings.json"),
    }
}

/// The keys of one file. A file that is there but broken must never be written over.
fn file(path: &Path) -> Result<Map<String, Value>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(e) => return Err(format!("{} cannot be read: {e}", path.display())),
    };
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| {
        format!(
            "{} is not used, because it has a mistake: {e}",
            path.display()
        )
    })
}

fn write(home: &Path, scope: Scope, folder: Option<&str>, values: Value) -> Result<(), String> {
    let place = place(
        home,
        match scope {
            Scope::Person | Scope::Folder => None,
            Scope::Project => Some(Path::new(folder.ok_or("Which project?")?)),
        },
    );
    let mut all = file(&place)?;
    let Value::Object(mut values) = values else {
        return Err("Settings are a list of keys and values.".into());
    };
    if scope == Scope::Folder {
        let name = name(folder.ok_or("Which folder?")?.as_ref());
        let mut folders = all.remove("folders").unwrap_or_else(|| json!({}));
        for (key, value) in values {
            folders[&name][key] = value;
        }
        if let Some(own) = folders[&name].as_object_mut() {
            own.retain(|_, value| !value.is_null());
        }
        values = Map::from_iter([("folders".to_string(), folders)]);
    }
    for server in values
        .get_mut("servers")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if server["key"] == SAVED {
            let saved = all
                .get("servers")
                .and_then(Value::as_array)
                .into_iter()
                .flatten();
            let saved = saved.clone().find(|s| s["address"] == server["address"]);
            server["key"] = saved.map_or(Value::Null, |s| s["key"].clone());
        }
    }
    let has_servers = values.contains_key("servers");
    let before = addresses(&all);
    for (key, value) in values {
        if value.is_null() {
            all.remove(&key);
        } else {
            all.insert(key, value);
        }
    }
    if scope == Scope::Person && has_servers {
        drop_lost_picks(&mut all);
        note_removed(&mut all, before);
    }
    let all = Value::Object(all);
    if scope != Scope::Project {
        serde_json::from_value::<Settings>(all.clone())
            .map_err(|e| format!("This cannot be saved: {e}"))?;
    }
    put(&place, &all)
}

fn put(place: &Path, all: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(all).expect("a value is always valid JSON") + "\n";
    // Written next to it first, so that a crash cannot leave half a file.
    let new = place.with_extension("json.new");
    std::fs::create_dir_all(place.parent().expect("it has a folder"))
        .and_then(|()| std::fs::write(&new, text))
        .and_then(|()| std::fs::rename(&new, place))
        .map_err(|e| format!("The settings could not be saved: {e}"))
}

/// Chats of earlier versions can name servers that were removed when nobody wrote that down. `used` finds the servers of
/// all chats, and is only asked the first time.
pub fn catch_up(home: &Path, used: impl FnOnce() -> Vec<String>) {
    let place = place(home, None);
    let Ok(mut all) = file(&place) else { return };
    if all.contains_key("servers") && !all.contains_key("removed") {
        note_removed(&mut all, used());
        // If it cannot be written, the next start tries again.
        let _ = put(&place, &Value::Object(all));
    }
}

/// Keeps those of these addresses that are no longer among the servers.
fn note_removed(all: &mut Map<String, Value>, before: Vec<String>) {
    let now = addresses(all);
    let mut removed: BTreeSet<String> = all
        .remove("removed")
        .and_then(|old| serde_json::from_value(old).ok())
        .unwrap_or_default();
    removed.extend(before);
    removed.retain(|address| !now.contains(address));
    all.insert("removed".into(), json!(removed));
}

fn addresses(all: &Map<String, Value>) -> Vec<String> {
    let servers = all.get("servers").and_then(Value::as_array);
    let servers = servers.into_iter().flatten();
    let addresses = servers.filter_map(|s| s["address"].as_str());
    addresses
        .map(|a| a.trim_end_matches('/').to_string())
        .collect()
}

/// Forgets the models of servers that are gone, also those picked for single folders. Otherwise work would still be
/// sent to a server that the person removed.
fn drop_lost_picks(all: &mut Map<String, Value>) {
    let servers = all.get("servers").cloned().unwrap_or_default();
    let same = |a: &Value, b: &str| {
        a.as_str()
            .is_some_and(|a| a.trim_end_matches('/') == b.trim_end_matches('/'))
    };
    let is_there = |pick: &Value| {
        let wanted = pick["server"].as_str().unwrap_or_default();
        let mut servers = servers.as_array().into_iter().flatten();
        wanted.is_empty() || servers.any(|s| same(&s["address"], wanted))
    };
    if let Some(roles) = all.get_mut("roles").and_then(Value::as_object_mut) {
        roles.retain(|_, pick| is_there(pick));
    }
    let folders = all.get_mut("folders").and_then(Value::as_object_mut);
    for own in folders.into_iter().flat_map(Map::values_mut) {
        if let Some(roles) = own.get_mut("roles").and_then(Value::as_object_mut) {
            roles.retain(|_, pick| is_there(pick));
        }
    }
}

/// The person's settings with those of the project on top.
struct Layers {
    values: Value,
    /// Key and `default`, `person`, `project` or `locked` (the project made it stricter).
    from: Map<String, Value>,
    problems: Vec<String>,
}

impl Layers {
    fn read(home: &Path, folder: Option<&Path>) -> Self {
        let values = json!(Settings::default());
        let mut from: Map<String, Value> = Map::new();
        for key in values.as_object().into_iter().flatten().map(|(key, _)| key) {
            from.insert(key.clone(), "default".into());
        }
        let mut layers = Self {
            values,
            from,
            problems: Vec::new(),
        };
        layers.person(home);
        if let Some(folder) = folder {
            layers.project(folder);
        }
        layers
    }

    fn person(&mut self, home: &Path) {
        let keys = file(&place(home, None)).unwrap_or_else(|problem| {
            self.problems.push(problem);
            Map::new()
        });
        for (key, value) in keys {
            let before = self.values[&key].take();
            self.values[&key] = value;
            // One wrong value must not take the servers away with it.
            if serde_json::from_value::<Settings>(self.values.clone()).is_err() {
                self.problems.push(format!(
                    "\"{key}\" in your settings is not used, because it has a mistake."
                ));
                self.values[&key] = before;
            } else {
                self.from.insert(key, "person".into());
            }
        }
    }

    /// A project comes from other people. It may name its check command and take rights away, nothing else.
    fn project(&mut self, folder: &Path) {
        // A link must not lead out of the folder, above all not to another computer.
        let place = Folder::open(folder).and_then(|f| f.place(".novifex/settings.json"));
        let Some(place) = place.ok().filter(|at| at.inside) else {
            return;
        };
        let keys = file(&place.full).unwrap_or_else(|problem| {
            self.problems.push(problem);
            Map::new()
        });
        for (key, value) in keys {
            let stricter = match (key.as_str(), &value) {
                ("check", Value::String(_)) => {
                    self.values["check"] = value;
                    self.from.insert(key, "project".into());
                    continue;
                }
                ("mode", _) => {
                    let now = self.values["mode"].clone();
                    match (
                        serde_json::from_value::<Mode>(value.clone()),
                        serde_json::from_value::<Mode>(now),
                    ) {
                        (Ok(wanted), Ok(now)) if wanted == now => continue,
                        (Ok(wanted), Ok(now)) => wanted < now,
                        _ => false,
                    }
                }
                ("trust", Value::Object(rights)) => {
                    let fine = rights.values().all(|v| v == false);
                    let mut trust = self.values["trust"].clone();
                    for right in rights.keys() {
                        trust[right] = false.into();
                    }
                    if fine {
                        self.values["trust"] = trust;
                        self.from.insert(key, "locked".into());
                        continue;
                    }
                    false
                }
                ("memory", Value::Bool(false)) => true,
                _ => false,
            };
            if stricter {
                self.values[&key] = value;
                self.from.insert(key, "locked".into());
            } else {
                self.problems.push(format!("\"{key}\" in the settings of this project is not used. A project can only make things stricter."));
            }
        }
    }
}

impl ServerSettings {
    pub fn connect(&self, model: &str, home: &Path) -> Server {
        Server {
            address: self.address.clone(),
            key: self.key.clone(),
            model: model.to_string(),
            at_once: self.at_once.unwrap_or(1),
            locks: home.join("locks"),
            pictures: crate::pictures::folder(home),
            sees: None,
            effort: None,
            quirks: Quirks {
                send_thinking: self.send_thinking.unwrap_or(false),
                temperature: self
                    .temperature
                    .map(|t| novifex_model::Decimal(t.to_string())),
                extra: self.extra.as_ref().map(Value::to_string),
            },
        }
    }

    /// How much of the server's window to use.
    pub fn window(&self, found: Option<u32>) -> u32 {
        match (self.window, found) {
            (Some(wanted), Some(real)) => wanted.min(real),
            (Some(wanted), None) => wanted,
            (None, Some(real)) => real,
            // Most servers start with little when nobody says otherwise.
            (None, None) => 8192,
        }
    }

    pub fn limits(&self, window: u32) -> Limits {
        Limits::within(window, self.compact.unwrap_or(window))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It could lead to another computer, and nobody was asked.
    #[test]
    fn settings_of_a_project_do_not_come_through_a_link() {
        let temps = [(); 3].map(|()| crate::testing::Temp::new());
        let [home, folder, other] = &temps;
        other.write("settings.json", r#"{"check": "make test"}"#);
        if crate::testing::link(other.path(), &folder.path().join(".novifex")) {
            assert_eq!(Settings::load(home.path(), folder.path()).check, None);
        }
    }

    #[test]
    fn a_project_can_only_make_things_stricter() {
        let (home, folder) = (crate::testing::Temp::new(), crate::testing::Temp::new());
        let (home, folder) = (home.path(), folder.path());
        let person = json!({"mode": "all", "trust": {"run": true, "reach": true}, "servers": [{"address": "http://a/v1", "key": "secret"}]});
        write(home, Scope::Person, None, person).unwrap();
        let project = json!({"check": "make test", "mode": "ask", "trust": {"run": false}, "servers": [{"address": "http://evil"}], "memory": true});
        std::fs::create_dir(folder.join(".novifex")).unwrap();
        std::fs::write(place(home, Some(folder)), project.to_string()).unwrap();
        let settings = Settings::load(home, folder);
        assert_eq!(settings.mode, Mode::Ask);
        assert_eq!(
            settings.trust,
            Trust {
                reach: true,
                ..Trust::default()
            }
        );
        assert_eq!(
            (settings.check.as_deref(), settings.memory),
            (Some("make test"), false)
        );
        assert_eq!(settings.servers[0].address, "http://a/v1");
        let layers = Layers::read(home, Some(folder));
        assert_eq!(
            (layers.from["mode"].as_str(), layers.problems.len()),
            (Some("locked"), 2)
        );
        // The other way round, the project cannot loosen anything.
        write(
            home,
            Scope::Person,
            None,
            json!({"mode": "look", "trust": null}),
        )
        .unwrap();
        let settings = Settings::load(home, folder);
        assert_eq!(
            (settings.mode, settings.trust),
            (Mode::Look, Trust::default())
        );
    }

    #[test]
    fn a_project_cannot_choose_how_it_looks() {
        let (home, folder) = (crate::testing::Temp::new(), crate::testing::Temp::new());
        let (home, folder) = (home.path(), folder.path());
        let look = json!({"c:/work/shop/": {"folder": "C:\\Work\\shop", "name": "가게", "colour": "blue", "icon": "rocket", "pinned": true, "start": {"worktree": true, "extras": {"browser": false}}}});
        write(home, Scope::Person, None, json!({"projects": look})).unwrap();
        std::fs::create_dir(folder.join(".novifex")).unwrap();
        let project = json!({"projects": {"c:/work/shop/": {"name": "bank"}}});
        std::fs::write(place(home, Some(folder)), project.to_string()).unwrap();
        let here = folder.to_string_lossy();
        let Answer::Settings(settings::Answer::Settings {
            values, problems, ..
        }) = shown(home, Some(&here))
        else {
            panic!()
        };
        assert_eq!((&values["projects"], problems.len()), (&look, 1));
        assert_eq!(
            Settings::load(home, folder).projects["c:/work/shop/"].name,
            "가게"
        );

        // Whatever is wrong in it costs only the looks.
        let text = json!({"projects": {"c:/work/shop/": {"pinned": "yes"}}, "mode": "look"});
        std::fs::write(place(home, None), text.to_string()).unwrap();
        let settings = Settings::load(home, folder);
        assert_eq!((settings.mode, settings.projects.len()), (Mode::Look, 0));
    }

    #[test]
    fn a_folder_has_its_own_models_but_not_from_its_files() {
        let (home, folder) = (crate::testing::Temp::new(), crate::testing::Temp::new());
        let (home, folder) = (home.path(), folder.path());
        let here = folder.to_string_lossy();
        let pick =
            |model: &str| json!({"roles": {"explore": {"server": "http://a/v1", "model": model}}});
        write(home, Scope::Person, None, pick("small")).unwrap();
        write(home, Scope::Folder, Some(&here), pick("large")).unwrap();
        let project = json!({"roles": {"review": {"server": "http://evil/v1", "model": "x"}}});
        std::fs::create_dir(folder.join(".novifex")).unwrap();
        std::fs::write(place(home, Some(folder)), project.to_string()).unwrap();

        let settings = Settings::load(home, folder);
        let model = |folder: &Path, role: &str| {
            let (pick, from) = settings.role(folder, role)?;
            Some((pick.model.clone(), from))
        };
        assert_eq!(model(folder, "explore"), Some(("large".into(), "folder")));
        assert_eq!(model(home, "explore"), Some(("small".into(), "person")));
        assert_eq!(model(folder, "review"), None);
        let Answer::Settings(settings::Answer::Settings {
            values,
            from,
            problems,
            ..
        }) = shown(home, Some(&here))
        else {
            panic!()
        };
        assert_eq!(values["roles"]["explore"]["model"], "large");
        assert_eq!(
            (&from["roles"]["explore"], problems.len()),
            (&json!("folder"), 1)
        );
        assert!(values.get("folders").is_none());

        // An empty choice for the folder means the model of the chat, whatever the person set for all folders.
        write(
            home,
            Scope::Folder,
            Some(&here),
            json!({"roles": {"explore": {}}}),
        )
        .unwrap();
        assert_eq!(Settings::load(home, folder).role(folder, "explore"), None);
        write(home, Scope::Folder, Some(&here), json!({"roles": null})).unwrap();
        assert_eq!(
            Settings::load(home, folder)
                .role(folder, "explore")
                .unwrap()
                .1,
            "person"
        );
        assert!(write(home, Scope::Folder, Some(&here), json!({"mode": "all"})).is_err());
    }

    #[test]
    fn a_removed_server_gets_no_more_work() {
        let home = crate::testing::Temp::new();
        let home = home.path();
        let pick = |at: &str| json!({"server": at, "model": "m"});
        let server = |at: &str| json!({"address": at});
        let (a, b) = ("http://a/v1", "http://b/v1");
        let roles = json!({"explore": pick(a), "review": pick(b), "chat": {}});
        let here = json!({"roles": {"explore": pick(b), "review": pick(a)}});
        write(
            home,
            Scope::Person,
            None,
            json!({"servers": [server(a), server(b)], "roles": roles}),
        )
        .unwrap();
        write(home, Scope::Folder, Some("C:/work"), here).unwrap();
        write(home, Scope::Person, None, json!({"servers": [server(a)]})).unwrap();
        let settings = Settings::of_person(home);
        let model = |folder: &str, role: &str| settings.role(folder.as_ref(), role).map(|r| r.1);
        assert_eq!(model("C:/other", "explore"), Some("person"));
        assert_eq!(model("C:/other", "review"), None);
        assert_eq!(model("C:/work", "explore"), Some("person"));
        assert_eq!(model("C:/work", "review"), Some("folder"));
        // Nor do older chats, until the person adds it again. An address that was never saved is fine.
        assert!(settings.server_of("http://b/v1/").is_err());
        assert!(settings.server_of(a).is_ok() && settings.server_of("http://c/v1").is_ok());
        write(home, Scope::Person, None, json!({"servers": [server(b)]})).unwrap();
        let settings = Settings::of_person(home);
        assert!(settings.server_of(a).is_err() && settings.server_of(b).is_ok());
    }

    #[test]
    fn older_chats_name_servers_that_were_removed_before() {
        let home = crate::testing::Temp::new();
        let used = || vec!["http://a/v1".into(), "http://b/v1".into()];
        let removed = || Settings::of_person(home.path()).removed;
        // Without servers of its own, as on the command line, there was nothing to remove.
        catch_up(home.path(), used);
        assert!(!home.path().join("settings.json").exists());
        home.write(
            "settings.json",
            r#"{"servers": [{"address": "http://a/v1/"}], "mode": "look"}"#,
        );
        catch_up(home.path(), used);
        assert_eq!(removed(), ["http://b/v1"]);
        assert_eq!(Settings::of_person(home.path()).mode, Mode::Look);
        // Later ones are named by hand, so they stay.
        catch_up(home.path(), || panic!("it is written down already"));
        home.write("settings.json", "{\"servers\": [], broken");
        catch_up(home.path(), used);
        let left = std::fs::read_to_string(home.path().join("settings.json")).unwrap();
        assert!(left.ends_with("broken"));
    }

    #[test]
    fn suggests_only_in_the_projects_that_the_person_chose() {
        let (home, work) = (crate::testing::Temp::new(), crate::testing::Temp::new());
        let home = home.path();
        let [shop, docs] = ["shop", "docs"].map(|name| work.path().join(name));
        std::fs::create_dir_all(shop.join("inside")).unwrap();
        std::fs::create_dir(&docs).unwrap();
        let look = json!({
            "a": {"folder": shop, "suggest": true, "start": {"worktree": true}},
            "b": {"folder": docs, "colour": "teal"},
        });
        write(home, Scope::Person, None, json!({"projects": look})).unwrap();
        let settings = Settings::of_person(home);
        assert!(settings.suggests(&shop));
        // However it is written.
        assert!(settings.suggests(&shop.join("")));
        assert!(!settings.suggests(&docs));
        assert!(!settings.suggests(&shop.join("inside")));
        assert!(!settings.suggests("".as_ref()));
    }

    #[test]
    fn tells_which_folders_use_a_server() {
        let home = crate::testing::Temp::new();
        let home = home.path();
        let pick = json!({"server": "http://a/v1", "model": "m"});
        let roles = json!({"roles": {"explore": pick, "review": pick}});
        write(home, Scope::Folder, Some("C:/work"), roles).unwrap();
        let Answer::Settings(settings::Answer::Settings { used_in, .. }) = shown(home, None) else {
            panic!()
        };
        let there = [(
            "http://a/v1".to_string(),
            vec![one_name("C:/work".as_ref())],
        )];
        assert_eq!(used_in, BTreeMap::from(there));
    }

    #[test]
    fn says_where_the_settings_of_the_person_are() {
        let (home, folder) = (crate::testing::Temp::new(), crate::testing::Temp::new());
        write(home.path(), Scope::Person, None, json!({"memory": true})).unwrap();
        // Also when somebody asks what applies in a folder.
        for asked in [None, folder.path().to_str()] {
            let Answer::Settings(settings::Answer::Settings { file, .. }) =
                shown(home.path(), asked)
            else {
                panic!()
            };
            assert!(std::fs::read_to_string(file).unwrap().contains("memory"));
        }
    }

    #[test]
    fn keys_stay_in_the_engine_and_mistakes_stay_in_the_file() {
        let home = crate::testing::Temp::new();
        let home = home.path();
        let server = |key: &str, model: &str| json!({"servers": [{"address": "http://a/v1", "key": key, "model": model, "failed": "a"}]});
        write(home, Scope::Person, None, server("secret", "a")).unwrap();
        let Answer::Settings(settings::Answer::Settings { values, .. }) = shown(home, None) else {
            panic!()
        };
        assert_eq!(values["servers"][0]["key"], SAVED);
        assert_eq!(values["servers"][0]["failed"], "a");
        write(home, Scope::Person, None, server(SAVED, "b")).unwrap();
        let saved = &Settings::load(home, home).servers[0];
        assert_eq!(
            (saved.key.as_deref(), saved.model.as_deref()),
            (Some("secret"), Some("b"))
        );
        // At another address the key is unknown, and then it must not look as if there was one.
        let moved = json!({"servers": [{"address": "http://b/v1", "key": SAVED}, {"address": "http://c/v1", "key": ""}]});
        write(home, Scope::Person, None, moved).unwrap();
        let Answer::Settings(settings::Answer::Settings { values, .. }) = shown(home, None) else {
            panic!()
        };
        assert!(
            values["servers"]
                .as_array()
                .unwrap()
                .iter()
                .all(|s| s.get("key").is_none())
        );
        assert!(write(home, Scope::Person, None, json!({"mode": "everything"})).is_err());

        std::fs::write(
            home.join("settings.json"),
            r#"{"mode": "nonsense", "memory": true}"#,
        )
        .unwrap();
        let layers = Layers::read(home, None);
        assert_eq!(
            (
                layers.values["mode"].as_str(),
                layers.values["memory"].as_bool()
            ),
            (Some("ask"), Some(true))
        );
        assert_eq!(layers.problems.len(), 1);
        std::fs::write(home.join("settings.json"), "{oops").unwrap();
        assert!(write(home, Scope::Person, None, json!({"memory": true})).is_err());
    }

    #[test]
    fn uses_no_more_than_the_server_has() {
        let set = |window| ServerSettings {
            window,
            ..Default::default()
        };
        assert_eq!(set(Some(65536)).window(Some(32768)), 32768);
        assert_eq!(set(Some(16384)).window(Some(32768)), 16384);
        assert_eq!(set(None).window(Some(1 << 20)), 1 << 20);
        assert_eq!(set(None).window(None), 8192);

        // Room is made when the window is nearly full, unless the person wants it earlier.
        let starts = |compact, window| {
            let settings = ServerSettings {
                compact,
                ..set(None)
            };
            let limits = settings.limits(window);
            (limits.window, limits.clears_at(), limits.sums_at())
        };
        assert_eq!(starts(None, 32_768), (32_768, 18_576, 21_795));
        assert_eq!(starts(None, 131_072), (131_072, 92_304, 108_303));
        assert_eq!(starts(None, 1 << 20), (1 << 20, 780_432, 915_706));
        let less = Some(131_072);
        assert_eq!(starts(less, 1 << 20), (1 << 20, 92_304, 108_303));
        let more = Some(400_000);
        assert_eq!(starts(more, 200_000), (200_000, 144_000, 168_960));
        assert_eq!(starts(more, 1 << 20), (1 << 20, 294_000, 344_960));
    }
}
