//! Design files of a project: checks of a page with its style sheets, its tokens, and saving into the folder.

use super::check::{Subject, check as check_text};
use super::color::Color;
use super::style::{Look, ready};
use super::{css, html};
use crate::exec::{Folder, Place, Text};
use crate::tools::walk;
use novifex_wire::design::Finding;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::sync::LazyLock;

/// Style sheets larger than this are made by a program, not by a person.
const LARGEST: u64 = 300 << 10;
const FILES: usize = 60;

pub fn is_known(path: &str) -> Result<(), String> {
    let known = [".html", ".htm", ".css", ".svg"];
    if known
        .iter()
        .any(|end| path.to_ascii_lowercase().ends_with(end))
    {
        Ok(())
    } else {
        Err("Only HTML, CSS and SVG files can be checked.".into())
    }
}

pub fn check(folder: &Folder, place: &Place) -> Result<Vec<Finding>, String> {
    is_known(&place.shown)?;
    let text = Text::read(&place.full)?.text;
    let css = place.shown.to_ascii_lowercase().ends_with(".css");
    let mut others = Vec::new();
    if css {
        // Names for colours are often in a file of their own.
        others.extend(
            styles(folder)
                .into_iter()
                .filter(|(path, text)| *path != place.shown && text.contains(":root"))
                .map(|(_, text)| names_only(&text)),
        );
    } else {
        for link in html::read(&text)
            .elements
            .iter()
            .filter(|e| e.name == "link")
        {
            let Some(path) = link
                .get("href")
                .filter(|_| link.get("rel").is_some_and(|r| r.contains("stylesheet")))
            else {
                continue;
            };
            others.extend(sheet(folder, &place.full, path, 0));
        }
    }
    Ok(check_text(&Subject {
        text: &text,
        css,
        others: &others,
        alone: false,
    }))
}

/// Only what sets custom properties, so that rules of another page do not count.
fn names_only(text: &str) -> String {
    let rules = css::read(text, 1).into_iter().filter(|r| {
        r.selectors
            .iter()
            .any(|s| s.contains(":root") || s == "html")
    });
    let mut out = String::new();
    for rule in rules {
        let names: String = rule
            .declarations
            .iter()
            .filter(|d| d.name.starts_with("--"))
            .map(|d| format!("{}:{};", d.name, d.value))
            .collect();
        let around: String = rule.around.iter().map(|a| format!("{a}{{")).collect();
        out.push_str(&format!(
            "{around}{}{{{names}}}{}\n",
            rule.selectors.join(","),
            "}".repeat(rule.around.len())
        ));
    }
    out
}

/// A linked style sheet with the ones it imports. Only files inside the folder.
fn sheet(folder: &Folder, from: &Path, link: &str, deep: u32) -> Vec<String> {
    let link = link.split(['?', '#']).next().unwrap_or("");
    if link.is_empty() || link.contains(':') || link.starts_with("//") || deep > 4 {
        return Vec::new();
    }
    let place = match link.strip_prefix('/') {
        Some(root) => folder.place(root),
        None => folder.place(&from.with_file_name("").join(link).to_string_lossy()),
    };
    let Some(place) = place.ok().filter(|p| p.inside) else {
        return Vec::new();
    };
    let Ok(file) = Text::read(&place.full) else {
        return Vec::new();
    };
    static IMPORT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"@import\s+(?:url\()?\s*["']?([^"')\s;]+)"#).expect("the pattern is right")
    });
    let mut all: Vec<String> = IMPORT
        .captures_iter(&file.text)
        .flat_map(|c| sheet(folder, &place.full, &c[1], deep + 1))
        .collect();
    all.push(file.text);
    all
}

/// The style sheets of the folder, with their paths.
fn styles(folder: &Folder) -> Vec<(String, String)> {
    let files = walk(folder, folder.root(), Some("*.css"))
        .into_iter()
        .flatten()
        .flatten();
    let small = files.filter(|f| f.metadata().is_ok_and(|m| m.is_file() && m.len() < LARGEST));
    let read = small.filter_map(|f| {
        let path = f.path().to_string_lossy();
        Some((folder.shown(&path), folder.text(&path).ok()?.text))
    });
    read.take(FILES).collect()
}

/// A page that ignores the design system of its folder.
pub fn unused_system(folder: &Folder, page: &str) -> Option<Finding> {
    let read = |name: &str| folder.text(name).ok().map(|f| f.text);
    let tokens = read("tokens.css")?;
    let mut names = tokens
        .split("--")
        .skip(1)
        .filter_map(|t| t.split(':').next());
    let used = names.any(|n| page.contains(&format!("var(--{}", n.trim())));
    (!used).then(|| Finding {
        level: "hint".into(),
        rule: "system".into(),
        line: 0,
        text: "This folder has a design system that the page does not use. Read DESIGN.md, copy tokens.css into the <style> and use its names.".into(),
    })
}

pub fn tokens(folder: &Folder) -> Value {
    let mut from = BTreeSet::new();
    let mut found = Found::default();
    let sheets = styles(folder);
    let mut rules = Vec::new();
    for (path, text) in &sheets {
        let own = css::read(&names_only(text), 1);
        if own.iter().any(|r| !r.declarations.is_empty()) {
            from.insert(path.clone());
            rules.extend(own);
        }
    }
    let names: Vec<String> = {
        let mut seen = BTreeSet::new();
        let all = rules
            .iter()
            .flat_map(|r| &r.declarations)
            .map(|d| d.name.clone());
        all.filter(|n| seen.insert(n.clone())).collect()
    };
    let page = html::read("<html></html>");
    let (rules, inline) = (ready(rules), vec![Vec::new()]);
    let (light, dark) = (
        Look::new(&page, &rules, &inline, false),
        Look::new(&page, &rules, &inline, true),
    );
    for name in names {
        let value = |look: &Look| look.filled(0, &format!("var({name})"));
        if let Some(value_light) = value(&light) {
            found.add(&name, &value_light, value(&dark).as_deref());
        }
    }
    let text = folder.text("DESIGN.md").ok().map(|f| f.text);
    if let Some(text) = &text
        && found.front_matter(text)
    {
        from.insert("DESIGN.md".into());
    }
    for end in ["js", "ts", "cjs", "mjs"] {
        let name = format!("tailwind.config.{end}");
        if let Ok(file) = folder.text(&name)
            && found.tailwind(&file.text)
        {
            from.insert(name);
        }
    }
    json!({
        "files": from, "design": text.is_some(), "colors": found.colors, "sizes": found.sizes,
        "spaces": found.spaces, "radii": found.radii, "fonts": found.fonts
    })
}

#[derive(Default)]
struct Found {
    colors: Vec<Value>,
    sizes: Vec<Value>,
    spaces: Vec<Value>,
    radii: Vec<Value>,
    fonts: Vec<Value>,
}

impl Found {
    fn add(&mut self, name: &str, value: &str, dark: Option<&str>) {
        let value = value.trim().trim_matches(['"', '\'']);
        if let Some(color) = Color::read(value) {
            let dark = dark.and_then(Color::read).unwrap_or(color);
            self.colors
                .push(json!({"name": name, "light": color.to_string(), "dark": dark.to_string()}));
            return;
        }
        let has = |words: &[&str]| words.iter().any(|w| name.to_ascii_lowercase().contains(w));
        let number = value.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
        let is_length =
            value.starts_with("clamp(") || (number != value && number.parse::<f64>().is_ok());
        let list = if is_length && has(&["radius", "round"]) {
            &mut self.radii
        } else if is_length && has(&["space", "spacing", "gap", "inset"]) {
            &mut self.spaces
        } else if is_length && has(&["text", "font", "size"]) && !has(&["width", "height"]) {
            &mut self.sizes
        } else if !is_length
            && has(&["font", "family"])
            && !has(&["weight", "size"])
            && value.chars().any(char::is_alphabetic)
        {
            &mut self.fonts
        } else {
            return;
        };
        list.push(json!({"name": name, "value": value}));
    }

    /// `colors:` and other groups at the top of DESIGN.md, two levels deep.
    fn front_matter(&mut self, text: &str) -> bool {
        let Some((front, _)) = text
            .strip_prefix("---\n")
            .and_then(|t| t.split_once("\n---"))
        else {
            return false;
        };
        let mut group = "";
        let before = self.count();
        for line in front.lines() {
            let Some((name, value)) = line.split_once(':') else {
                continue;
            };
            let value = value.split(" #").next().unwrap_or("").trim();
            if !line.starts_with([' ', '\t']) {
                group = name.trim();
            }
            if !value.is_empty() {
                let name = name.trim().trim_matches(['"', '\'']);
                let name = if group == name || matches!(group, "colors" | "color") {
                    name.to_string()
                } else {
                    format!("{group}-{name}")
                };
                self.add(&name, value, None);
            }
        }
        self.count() > before
    }

    /// Plain colours of a theme. A theme that is computed is not followed.
    fn tailwind(&mut self, text: &str) -> bool {
        static PAIR: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r#"["']?([\w-]+)["']?\s*:\s*["'](#[0-9a-fA-F]{3,8}|(?:rgb|hsl|oklch)a?\([^"']*\))["']"#).expect("the pattern is right")
        });
        let before = self.count();
        for pair in PAIR.captures_iter(text) {
            self.add(&pair[1], &pair[2], None);
        }
        self.count() > before
    }

    fn count(&self) -> usize {
        self.colors.len()
            + self.sizes.len()
            + self.spaces.len()
            + self.radii.len()
            + self.fonts.len()
    }
}

/// Writes a new file. `Ok(false)` if there is one already.
pub fn write_new(place: &Place, text: &str) -> Result<bool, String> {
    let cannot = |e: std::io::Error| format!("Cannot write {}: {e}", place.shown);
    if let Some(parent) = place.full.parent() {
        std::fs::create_dir_all(parent).map_err(cannot)?;
    }
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&place.full)
    {
        Ok(mut file) => file
            .write_all(text.as_bytes())
            .map_err(cannot)
            .map(|()| true),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(cannot(e)),
    }
}

/// Saves an artifact into the folder. `Ok(false)` if the file is there and must not be replaced.
pub fn export(place: &Place, text: &str, replace: bool) -> Result<bool, String> {
    let inner = place
        .shown
        .split('/')
        .any(|part| part.eq_ignore_ascii_case(".git"));
    if !place.inside || inner {
        return Err("Choose a place inside the folder of this chat.".into());
    }
    if place.shown == "." || place.full.is_dir() {
        return Err(format!("{} is a folder. Name a file.", place.shown));
    }
    if !replace {
        return write_new(place, text);
    }
    let before = Text::read(&place.full).unwrap_or_default();
    Text::new(text, Some(&before))
        .write(&place.full)
        .map(|()| true)
}
