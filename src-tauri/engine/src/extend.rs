//! Skills, plugins and MCP servers.

mod client;
mod live;
mod plugin;
mod server;
mod skill;
mod state;
mod tools;

pub use live::Live;
pub use plugin::json;
pub use tools::inner;

use crate::desk::Inner;
use crate::exec::Folder;
use crate::guest;
use crate::hooks::{Hook, Run, Why};
use crate::tools::Does;
use novifex_model::Stop;
use novifex_rules::context::weigh;
use novifex_rules::record::{About, Kind};
use novifex_wire::extend::{self as wire, Command, McpServer};
use novifex_wire::{Answer, Event, extend};
use server::shown;
use skill::Skill;
use state::State;
use std::path::Path;
use std::sync::Arc;

pub fn order(desk: &Arc<Inner>, command: Command) -> Result<Answer, String> {
    let home = desk.home.as_path();
    let done = |()| Answer::Nothing;
    match command {
        Command::List { folder } => list(desk, &folder),
        Command::Turn {
            kind,
            name,
            on,
            folder,
        } => turn(desk, &kind, &name, on, &folder).map(done),
        Command::ReadSkill { folder, path } => {
            let state = state::load(home).unwrap_or_default();
            let skills = skills(home, project(&folder), &state);
            let skill = skills.into_iter().find(|s| s.path == path);
            let text = skill.ok_or("This skill is no longer there.")?.text;
            Ok(Answer::Extend(extend::Answer::Text(text)))
        }
        Command::AddPlugin { path } => {
            // Whatever it brings now has not been seen by anyone, also if an older one was on.
            let source = path.trim().trim_matches('"');
            state::load(home)?;
            end_servers(desk, &plugin::name_of(source.as_ref())?);
            let name = plugin::add(home, source.as_ref())?;
            state::change(home, |state| {
                forget(state, &name);
                let added = state::Added {
                    source: source.into(),
                    ..Default::default()
                };
                state.plugins.insert(name.clone(), added);
                Ok(())
            })?;
            Ok(Answer::Extend(extend::Answer::Text(name)))
        }
        Command::RemovePlugin { name } => {
            state::load(home)?;
            end_servers(desk, &name);
            plugin::remove(home, &name)
                .map_err(|why| format!("The plugin cannot be removed: {why}"))?;
            // Without the plugin, nobody knows what it is. A program of it may still hold a file.
            let _ = std::fs::remove_dir_all(crate::hooks::data(home, &name));
            state::change(home, |state| {
                forget(state, &name);
                Ok(())
            })
            .map(done)
        }
        Command::SaveMcp(server) => save(desk, server).map(done),
        Command::RemoveMcp { name } => {
            state::change(home, |state| {
                state.mcp.retain(|s| s.name != name);
                state.servers.remove(&name);
                Ok(())
            })?;
            desk.servers.end_server(&name);
            Ok(Answer::Nothing)
        }
        Command::EndMcp { name } => {
            desk.servers.end_server(&name);
            Ok(Answer::Nothing)
        }
        Command::TryMcp { name, folder } => try_out(desk, &name, &folder),
    }
}

fn project(folder: &str) -> Option<&Path> {
    (!folder.is_empty()).then(|| Path::new(folder))
}

fn end_servers(desk: &Inner, plugin: &str) {
    let old = plugin::all(&desk.home)
        .into_iter()
        .filter(|p| p.name == plugin);
    for server in old.flat_map(|p| p.servers) {
        desk.servers.end_server(&server.name);
    }
}

/// Drops everything that was decided about a plugin.
fn forget(state: &mut State, plugin: &str) {
    state.plugins.remove(plugin);
    let own = format!("{plugin}:");
    state.servers.retain(|name, _| !name.starts_with(&own));
    let place = ["plugins", plugin, ""].join(std::path::MAIN_SEPARATOR_STR);
    state.skills.retain(|path, _| !path.contains(&place));
}

/// Every skill, also those that are off.
pub fn skills(home: &Path, folder: Option<&Path>, state: &State) -> Vec<Skill> {
    let plugins = plugin::all(home);
    let from_plugins = plugins.into_iter().flat_map(|p| p.skills).collect();
    let mut all = skill::all(home, folder, state, from_plugins);
    for skill in &mut all {
        let fixed = ["app", "person", "project"].contains(&skill.from.as_str());
        if !fixed && !state.plugins.get(&skill.from).is_some_and(|p| p.on) {
            (skill.on, skill.offered) = (false, false);
        }
    }
    all
}

/// Every MCP server, also those that are off. The values in it may be keys.
pub fn servers(home: &Path, state: &State) -> Vec<wire::Mcp> {
    let own = state.mcp.iter().map(|s| (s.clone(), "person".to_string()));
    let plugins = plugin::all(home).into_iter();
    let brought = plugins.flat_map(|p| {
        let name = p.name;
        p.servers.into_iter().map(move |s| (s, name.clone()))
    });
    own.chain(brought)
        .map(|(server, from)| {
            let choice = state.servers.get(&server.name).cloned().unwrap_or_default();
            let known = !choice.seen.is_empty() && choice.seen == seen(&server, &from);
            let on = if from == "person" {
                choice.on == Some(true)
            } else {
                state.plugins.get(&from).is_some_and(|p| p.on) && choice.on.unwrap_or(true)
            };
            wire::Mcp {
                server,
                from,
                on: on && known,
                running: false,
                known,
                problem: None,
                output: String::new(),
            }
        })
        .collect()
}

/// The hooks that may run now.
pub fn hooks_on(home: &Path) -> Vec<Hook> {
    hooks(home, &state::load(home).unwrap_or_default()).0
}

/// The hooks that may run, and the plugins whose hooks wait for another yes.
fn hooks(home: &Path, state: &State) -> (Vec<Hook>, Vec<String>) {
    let (mut run, mut wait) = (Vec::new(), Vec::new());
    for plugin in plugin::all(home) {
        match state.plugins.get(&plugin.name).map(|a| a.hooks(&plugin)) {
            Some(Hooks::Run) => run.extend(plugin.hooks.hooks),
            Some(Hooks::Wait) => wait.push(plugin.name),
            _ => {}
        }
    }
    (run, wait)
}

enum Hooks {
    Off,
    Run,
    Wait,
}

impl state::Added {
    fn hooks(&self, plugin: &plugin::Plugin) -> Hooks {
        let found = &plugin.hooks;
        if !self.on || self.hooks_off || found.hooks.is_empty() {
            Hooks::Off
        } else if self.hooks_seen == found.seen() {
            Hooks::Run
        } else {
            Hooks::Wait
        }
    }
}

fn hooks_of(plugin: &plugin::Plugin) -> Vec<wire::Hook> {
    let hooks = plugin.hooks.hooks.iter().map(|hook| wire::Hook {
        on: hook.on.name().into(),
        matcher: hook.matcher.clone(),
        command: match &hook.run {
            Run::Line { command, .. } => command.clone(),
            Run::Program { command, args } => format!("{command} {}", args.join(" ")),
        },
        wakes: hook.later == crate::hooks::Later::Wake,
        unused: None,
    });
    let unused = plugin.hooks.unused.iter().map(|unused| wire::Hook {
        on: unused.on.clone(),
        matcher: String::new(),
        command: unused.what.clone(),
        wakes: false,
        unused: Some(
            match unused.why {
                Why::Event => "event",
                Why::Kind => "kind",
                Why::Matcher => "matcher",
                Why::If => "if",
                Why::Modules => "modules",
                Why::Skill => "skill",
            }
            .into(),
        ),
    });
    hooks.chain(unused).collect()
}

/// What the person sees of a server before they allow it. A changed command has to be allowed again.
fn seen(server: &McpServer, from: &str) -> String {
    let server = if from == "person" {
        shown(server.clone())
    } else {
        server.clone()
    };
    serde_json::to_string(&server).expect("it is always valid JSON")
}

fn list(desk: &Arc<Inner>, folder: &str) -> Result<Answer, String> {
    let home = desk.home.as_path();
    let mut problems = Vec::new();
    let state = state::load(home).unwrap_or_else(|why| {
        problems.push(why);
        State::default()
    });
    let place = home.join("skills");
    // The screen offers to open it.
    let _ = std::fs::create_dir_all(&place);

    let all = skills(home, project(folder), &state);
    let skills = all.iter().map(|skill| {
        // Two of the same place cannot be told apart.
        let hidden = skill.on && skill::call(&all, skill).is_none();
        let hidden = hidden.then(|| "Another skill with this name goes first.".to_string());
        let changed = skill.changed.then(|| {
            "It has changed since you allowed it. Read it and allow it again if you still want it."
                .to_string()
        });
        wire::Skill {
            name: skill.name.clone(),
            about: skill.about.clone(),
            needs: skill.needs.clone(),
            from: skill.from.clone(),
            path: skill.path.clone(),
            on: skill.on,
            offered: skill.offered,
            size: weigh(&skill.text),
            cost: weigh(&tools::line(&skill.name, &skill.about)),
            problem: skill.problem.clone().or(changed).or(hidden),
        }
    });
    let plugins = plugin::all(home).into_iter().map(|plugin| {
        let added = state.plugins.get(&plugin.name).cloned().unwrap_or_default();
        let hooks = hooks_of(&plugin);
        let hooks_wait = matches!(added.hooks(&plugin), Hooks::Wait);
        wire::Plugin {
            version: plugin.version,
            about: plugin.about,
            on: added.on,
            hooks,
            hooks_on: added.on && !added.hooks_off,
            hooks_wait,
            skills: plugin.skills.len() as u32,
            mcp: plugin.servers.len() as u32,
            source: added.source,
            left_out: plugin.left_out,
            problem: plugin.problem,
            name: plugin.name,
        }
    });
    let mcp = servers(home, &state).into_iter().map(|mut mcp| {
        let last = desk.servers.last(&mcp.server.name);
        mcp.running = desk.servers.is_running(&mcp.server.name);
        mcp.problem = server::ready(mcp.server.clone()).err().or(last.problem);
        mcp.output = last.log.end(4000);
        if mcp.from == "person" {
            mcp.server = shown(mcp.server);
        }
        mcp
    });
    let tools = tools_for(home, &desk.servers, &state, project(folder), Kind::Main);
    let cost = tools
        .iter()
        .map(|t| weigh(&serde_json::to_string(&t.tool()).unwrap_or_default()));
    Ok(Answer::Extend(extend::Answer::List {
        cost: cost.sum(),
        skills: skills.collect(),
        plugins: plugins.collect(),
        mcp: mcp.collect(),
        place: place.to_string_lossy().into(),
        problems,
    }))
}

fn turn(desk: &Arc<Inner>, kind: &str, name: &str, on: bool, folder: &str) -> Result<(), String> {
    let home = desk.home.as_path();
    match kind {
        "skill" | "offer" => state::change(home, |state| {
            let all = skills(home, project(folder), state);
            let skill = all.iter().find(|s| s.path == name);
            let skill = skill.ok_or("This skill is no longer there.")?;
            let choices = match project(folder) {
                Some(folder) if skill.from == "project" => {
                    state.projects.entry(state::project(folder)).or_default()
                }
                _ => &mut state.skills,
            };
            let choice = choices.entry(skill.path.clone()).or_default();
            if skill.changed {
                *choice = Default::default();
            }
            if on && skill.from == "project" {
                choice.seen = skill.seen();
            }
            if kind == "skill" {
                choice.on = Some(on);
            } else {
                choice.offered = on;
                // Something the model may use is also there for the person.
                if on {
                    choice.on = Some(true);
                }
            }
            Ok(())
        }),
        "plugin" => {
            let plugin = plugin::all(home).into_iter().find(|p| p.name == name);
            let plugin = plugin.ok_or("There is no such plugin.")?;
            state::change(home, |state| {
                let added = state.plugins.entry(name.into()).or_default();
                added.on = on;
                added.hooks_off = false;
                added.hooks_seen = if on {
                    plugin.hooks.seen()
                } else {
                    String::new()
                };
                for server in &plugin.servers {
                    let choice = state.servers.entry(server.name.clone()).or_default();
                    choice.on = None;
                    choice.seen = if on {
                        seen(server, name)
                    } else {
                        String::new()
                    };
                }
                Ok(())
            })?;
            if !on {
                end_servers(desk, name);
            }
            Ok(())
        }
        "hooks" => {
            let plugin = plugin::all(home).into_iter().find(|p| p.name == name);
            let plugin = plugin.ok_or("There is no such plugin.")?;
            state::change(home, |state| {
                let added = state.plugins.get_mut(name).filter(|a| a.on);
                let added = added.ok_or("Turn on its plugin first.")?;
                added.hooks_off = !on;
                if on {
                    added.hooks_seen = plugin.hooks.seen();
                }
                Ok(())
            })
        }
        "mcp" => {
            state::change(home, |state| {
                let all = servers(home, state);
                let mcp = all.iter().find(|m| m.server.name == name);
                let mcp = mcp.ok_or("There is no such server.")?;
                let plugin = state.plugins.get(&mcp.from);
                if on && mcp.from != "person" && !plugin.is_some_and(|p| p.on) {
                    return Err("Turn on its plugin first.".into());
                }
                let choice = state.servers.entry(name.into()).or_default();
                choice.on = Some(on);
                if on {
                    choice.seen = seen(&mcp.server, &mcp.from);
                }
                Ok(())
            })?;
            if !on {
                desk.servers.end_server(name);
            }
            Ok(())
        }
        _ => Err(format!("\"{kind}\" cannot be turned on or off.")),
    }
}

fn save(desk: &Arc<Inner>, mut server: McpServer) -> Result<(), String> {
    server::check(&server)?;
    let name = server.name.clone();
    state::change(&desk.home, |state| {
        let old = state.mcp.iter().position(|s| s.name == name);
        server::fill(&mut server, old.map(|at| &state.mcp[at]));
        match old {
            Some(at) => state.mcp[at] = server,
            None => state.mcp.push(server),
        }
        Ok(())
    })?;
    // What runs now was started with the old values.
    desk.servers.end_server(&name);
    Ok(())
}

/// Starts a server for the person, to see whether it works and what it can do.
fn try_out(desk: &Arc<Inner>, name: &str, folder: &str) -> Result<Answer, String> {
    let (home, live) = (desk.home.as_path(), &desk.servers);
    let mcp = state::change(home, |state| {
        let all = servers(home, state);
        let mcp = all.into_iter().find(|m| m.server.name == name);
        let mcp = mcp.ok_or("There is no such server.")?;
        let choice = state.servers.entry(name.into()).or_default();
        choice.seen = seen(&mcp.server, &mcp.from);
        // Trying a server does not turn it on.
        choice.on = Some(mcp.on);
        Ok(mcp)
    })?;
    let ready = server::ready(mcp.server)?;
    // Without a project, it must not find our own files next to it.
    let folder = match project(folder) {
        Some(folder) => Folder::open(folder)?,
        None => Folder::open(&std::env::temp_dir())?,
    };
    let stop = Stop::default();
    let client = live.open(&ready, folder.root(), &stop)?;
    let tools = client.tools(live.start, &stop);
    let tools = tools.map_err(|why| live.failed(name, why))?;
    let tools = tools.iter().map(|tool| wire::McpTool {
        name: tool.name.clone(),
        about: tool.about.trim().chars().take(2000).collect(),
        size: weigh(&tool.name) + weigh(&tool.about) + weigh(&tool.shape.to_string()),
    });
    Ok(Answer::Extend(extend::Answer::Tools(tools.collect())))
}

/// Says once for a new chat which skills of the project wait for another yes.
pub fn tell_changed(desk: &Inner, folder: &Path) {
    let state = state::load(&desk.home).unwrap_or_default();
    let skills = skills(&desk.home, Some(folder), &state);
    let names = skills.iter().filter(|s| s.changed);
    let names: Vec<String> = names.map(|s| format!("/{}", s.name)).collect();
    if !names.is_empty() {
        let text = format!(
            "These skills of the project have changed since you allowed them: {}. The model gets them again when you allow them under Extensions.",
            names.join(", ")
        );
        (desk.tell)(Event::Notice { text });
    }
}

/// Tells of hooks that the person believes to be on.
pub fn tell_waiting(desk: &Inner) {
    let state = state::load(&desk.home).unwrap_or_default();
    let (_, names) = hooks(&desk.home, &state);
    if !names.is_empty() {
        let text = format!(
            "The hooks of these plugins wait for your permission, so they do not run: {}. You find them under Extensions.",
            names.join(", ")
        );
        (desk.tell)(Event::Notice { text });
    }
}

/// A skill that a message names.
pub struct Meant {
    pub name: String,
    /// What the person wrote after the name.
    pub task: String,
    /// Where it comes from, as hooks hear it.
    pub source: &'static str,
}

/// The skill that is on and that a message starts with.
pub fn meant(desk: &Inner, folder: &Path, text: &str) -> Option<Meant> {
    let (skill, _, task) = named(desk, folder, text).filter(|(skill, ..)| skill.on)?;
    Some(Meant {
        name: skill.name,
        task: task.into(),
        source: match skill.from.as_str() {
            "app" => "builtin",
            "person" => "userSettings",
            "project" => "projectSettings",
            _ => "plugin",
        },
    })
}

/// The skill that a message starts with, what the person called it, and the rest of the message.
fn named<'a>(desk: &Inner, folder: &Path, text: &'a str) -> Option<(Skill, &'a str, &'a str)> {
    let text = text.trim_start().strip_prefix('/')?;
    let (called, task) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    let state = state::load(&desk.home).unwrap_or_default();
    let skills = skills(&desk.home, Some(folder), &state);
    let skill = skill::named(&skills, called).filter(|_| !called.is_empty())?;
    Some((skill.clone(), called, task.trim()))
}

/// The instructions of the skill a message starts with, for example "/deploy the login page". `guest` is the program
/// that works on the chat. What is meant for that one is no skill.
pub fn chosen(desk: &Inner, folder: &Path, guest: Option<&str>, text: &str) -> Option<String> {
    if guest.is_some_and(|guest| guest::meant(guest, text).is_some()) {
        return None;
    }
    let (skill, called, task) = named(desk, folder, text)?;
    // The app has commands with these names. Whoever sends one as text does not mean a skill that is off.
    if !skill.on && ["review", "explore"].contains(&called.to_lowercase().as_str()) {
        return None;
    }
    let (name, origin) = (called, skill.origin());
    Some(if skill.on {
        format!(
            "[The user started this message with /{name}. That is the name of a skill ({origin}). Follow its instructions. \
             What the user wrote after the name is the task.]\n{}",
            skill.instructions(task)
        )
    } else {
        let why = if skill.text.is_empty() {
            "it cannot be read. Tell them that Extensions says why"
        } else {
            "the user has turned it off, so you cannot see it. Tell them that they can turn it on under Extensions"
        };
        format!(
            "[/{name} is the name of a skill ({origin}), but {why}, and do not guess what it would do.]"
        )
    })
}

/// Every tool that `tools` can return, for showing older chats.
pub fn every() -> Vec<Box<dyn Does>> {
    vec![
        Box::new(tools::Choose::default()),
        Box::new(tools::Look::default()),
        Box::new(tools::Use::default()),
    ]
}

/// Tools beyond the basic ones: only what the person has turned on. Nothing by default.
pub fn tools(desk: &Inner, about: &About, folder: &Folder) -> Vec<Box<dyn Does>> {
    let state = state::load(&desk.home).unwrap_or_default();
    let folder = Some(folder.root());
    tools_for(&desk.home, &desk.servers, &state, folder, about.kind)
}

fn tools_for(
    home: &Path,
    live: &Arc<Live>,
    state: &State,
    folder: Option<&Path>,
    kind: Kind,
) -> Vec<Box<dyn Does>> {
    let mut all: Vec<Box<dyn Does>> = Vec::new();
    // Helpers do one small thing and should have the room for it.
    if kind == Kind::Agent {
        return all;
    }
    let skills = skills(home, folder, state);
    let offered = skills.iter().filter(|s| s.offered);
    let named = |s: &Skill| Some((skill::call(&skills, s)?, s.about.clone()));
    let offered: Vec<_> = offered.filter_map(named).collect();
    if !offered.is_empty() {
        all.push(Box::new(tools::Choose {
            home: home.into(),
            folder: folder.map(Path::to_path_buf).unwrap_or_default(),
            offered,
        }));
    }
    let on = servers(home, state).into_iter().filter(|s| s.on);
    let names: Vec<String> = on.map(|s| s.server.name).collect();
    // A side question may only look, and nobody can tell what a server does.
    if !names.is_empty() && kind != Kind::Side {
        let reach = tools::Reach::new(home.into(), Arc::clone(live));
        all.push(Box::new(tools::Look {
            reach: Arc::clone(&reach),
            names,
        }));
        all.push(Box::new(tools::Use(reach)));
    }
    all
}

#[cfg(test)]
mod tests;
