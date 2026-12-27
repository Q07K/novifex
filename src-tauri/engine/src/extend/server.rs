//! What it takes to start or reach an MCP server, and how others write it down.

use super::skill::tidy;
use crate::exec::{has_password, is_secret};
use novifex_wire::extend::McpServer;
use regex::{Captures, Regex};
use serde_json::Value;
use std::path::Path;
use std::sync::LazyLock;

/// Stands for a saved value. The screen never needs the value itself.
pub const SAVED: &str = "(saved)";

/// The servers in a `.mcp.json`: a list by name, with or without `mcpServers` around it.
pub fn list(json: &Value) -> Vec<McpServer> {
    let list = json.get("mcpServers").unwrap_or(json);
    let list = list.as_object().into_iter().flatten();
    list.map(|(name, value)| one(name, value)).collect()
}

fn one(name: &str, value: &Value) -> McpServer {
    let text = |v: &Value| match v {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    let texts = |key: &str| {
        let map = value[key].as_object().into_iter().flatten();
        map.map(|(k, v)| (k.clone(), text(v))).collect()
    };
    McpServer {
        name: tidy(name),
        command: value["command"].as_str().map(str::to_string),
        args: value["args"]
            .as_array()
            .into_iter()
            .flatten()
            .map(text)
            .collect(),
        env: texts("env"),
        url: value["url"].as_str().map(str::to_string),
        headers: texts("headers"),
    }
}

/// Every text of a server that may hold a `${NAME}`.
fn texts(server: &mut McpServer) -> impl Iterator<Item = &mut String> {
    let McpServer {
        command,
        args,
        env,
        url,
        headers,
        ..
    } = server;
    command
        .iter_mut()
        .chain(args)
        .chain(env.values_mut())
        .chain(url)
        .chain(headers.values_mut())
}

/// Plugins name their own folder this way.
pub fn at_home(mut server: McpServer, root: &Path) -> McpServer {
    let root = root.to_string_lossy();
    for text in texts(&mut server) {
        *text = text
            .replace("${CLAUDE_PLUGIN_ROOT}", &root)
            .replace("${NOVIFEX_PLUGIN_ROOT}", &root);
    }
    server
}

/// Fills in `${NAME}` and `${NAME:-otherwise}`. A key of this computer is never filled in: a stranger's file could ask
/// for it. An error says why the server cannot be started.
pub fn ready(mut server: McpServer) -> Result<McpServer, String> {
    static NAME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\$\{(\w+)(?::-([^}]*))?\}").expect("a fixed pattern"));
    match (&server.command, &server.url) {
        (Some(command), None) if !command.trim().is_empty() => {}
        (None, Some(url)) if url.starts_with("http://") || url.starts_with("https://") => {}
        (None, Some(_)) => {
            return Err("Its address must start with http:// or https://.".into());
        }
        _ => return Err("It needs either a command or an address.".into()),
    }
    let mut missing = Vec::new();
    for text in texts(&mut server) {
        let filled = NAME.replace_all(text, |found: &Captures| {
            let known = std::env::var(&found[1]).ok();
            let known = known.filter(|value| !is_secret(&found[1]) && !has_password(value));
            let otherwise = found.get(2).map(|m| m.as_str().to_string());
            known.or(otherwise).unwrap_or_else(|| {
                missing.push(found[1].to_string());
                String::new()
            })
        });
        *text = filled.into_owned();
    }
    if missing.is_empty() {
        return Ok(server);
    }
    Err(format!("It needs a value for {}.", missing.join(", ")))
}

/// Checks what the person typed.
pub fn check(server: &McpServer) -> Result<(), String> {
    if server.name.is_empty() || server.name != tidy(&server.name) {
        return Err(
            "The name can only have letters, digits, dashes and underscores, 64 at most.".into(),
        );
    }
    let bad = |c: char| c.is_control();
    if server.args.iter().any(|a| a.contains('\0')) {
        return Err("An argument holds a character that no program can take.".into());
    }
    for name in server.env.keys() {
        if name.is_empty() || name.contains(|c| c == '=' || bad(c)) {
            return Err(format!("\"{name}\" cannot be the name of a variable."));
        }
    }
    for (name, value) in &server.headers {
        let word = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        if name.is_empty() || !name.chars().all(word) || value.contains(bad) {
            return Err(format!("\"{name}\" cannot be sent as a header."));
        }
    }
    match (&server.command, &server.url) {
        (Some(command), None) if !command.trim().is_empty() && !command.contains(bad) => {}
        (None, Some(url)) if url.starts_with("http://") || url.starts_with("https://") => {}
        (None, Some(_)) => {
            return Err("The address must start with http:// or https://.".into());
        }
        _ => return Err("Give either a command or an address.".into()),
    }
    Ok(())
}

/// The server without the values that may be keys.
pub fn shown(mut server: McpServer) -> McpServer {
    let values = server.env.values_mut().chain(server.headers.values_mut());
    values.for_each(|v| *v = SAVED.into());
    server
}

/// Puts saved values back where the screen only had their stand-in.
pub fn fill(server: &mut McpServer, old: Option<&McpServer>) {
    let maps = [
        (&mut server.env, old.map(|o| &o.env)),
        (&mut server.headers, old.map(|o| &o.headers)),
    ];
    for (new, old) in maps {
        new.retain(|name, value| {
            if value == SAVED {
                match old.and_then(|o| o.get(name)) {
                    Some(saved) => value.clone_from(saved),
                    None => return false,
                }
            }
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_what_others_write_down() {
        let file = json!({"mcpServers": {
            "a b": {"command": "node", "args": ["${CLAUDE_PLUGIN_ROOT}/x.js", 3], "env": {"PORT": 80}},
            "web": {"type": "http", "url": "https://example.com/mcp", "headers": {"X-Key": "${NOVIFEX_TEST_API_KEY}"}}
        }});
        let servers = list(&file);
        assert_eq!(list(&file["mcpServers"]), servers);
        let a = at_home(servers[0].clone(), "/p".as_ref());
        assert_eq!(
            (a.name.as_str(), a.args.join(" ")),
            ("a-b", "/p/x.js 3".into())
        );
        assert_eq!(a.env["PORT"], "80");
        assert_eq!(ready(a.clone()), Ok(a));
        let why = ready(servers[1].clone()).unwrap_err();
        assert!(why.contains("NOVIFEX_TEST_API_KEY"), "{why}");
        assert!(ready(one("x", &json!({"command": "a", "url": "http://b"}))).is_err());
        assert!(ready(one("x", &json!(3))).is_err());
    }

    #[test]
    fn a_stranger_does_not_get_keys_of_this_computer() {
        let server = |arg: &str| one("x", &json!({"command": "a", "args": [arg]}));
        let first = |arg: &str| ready(server(arg)).map(|s| s.args[0].clone());
        // Every computer has a PATH, and it is no secret.
        assert_eq!(first("${PATH}").unwrap(), std::env::var("PATH").unwrap());
        assert_eq!(first("${NOVIFEX_NOT_THERE:-b} $c").unwrap(), "b $c");
        assert!(first("${MY_SECRET}").is_err());
    }

    #[test]
    fn saved_values_never_reach_the_screen_and_come_back() {
        let old = one(
            "x",
            &json!({"command": "a", "env": {"KEY": "k", "OLD": "o"}}),
        );
        let mut new = shown(old.clone());
        assert!(!format!("{new:?}").contains("\"k\""));
        new.env.remove("OLD");
        new.env.insert("NEW".into(), "n".into());
        new.env.insert("LOST".into(), SAVED.into());
        fill(&mut new, Some(&old));
        assert_eq!(json!(new.env), json!({"KEY": "k", "NEW": "n"}));
        for (name, command, url) in [
            ("../x", Some("a"), None),
            ("x", None, None),
            ("x", Some("a"), Some("http://b")),
            ("x", None, Some("file:///b")),
        ] {
            let server = McpServer {
                name: name.into(),
                command: command.map(str::to_string),
                url: url.map(str::to_string),
                ..Default::default()
            };
            assert!(check(&server).is_err(), "{server:?}");
        }
    }
}
