//! Design systems to start from. Each has rules for the model, tokens for the page, and a page that shows them.

use super::files::write_new;
use crate::exec::Folder;
use novifex_wire::design::Template;

struct Ours {
    id: &'static str,
    title: &'static str,
    about: &'static str,
    design: &'static str,
    tokens: &'static str,
    page: &'static str,
}

macro_rules! ours {
    ($id:literal, $title:literal, $about:literal) => {
        Ours {
            id: $id,
            title: $title,
            about: $about,
            design: include_str!(concat!("templates/", $id, "/DESIGN.md")),
            tokens: include_str!(concat!("templates/", $id, "/tokens.css")),
            page: include_str!(concat!("templates/", $id, "/page.html")),
        }
    };
}

const ALL: [Ours; 4] = [
    ours!(
        "ledger",
        "Ledger",
        "Calm and dense, for tools with tables and forms"
    ),
    ours!("essay", "Essay", "Paper and ink, for pages people read"),
    ours!(
        "poster",
        "Poster",
        "Loud and simple, for announcing one thing"
    ),
    ours!(
        "pocket",
        "Pocket",
        "Soft and clear, for an app on the phone"
    ),
];

pub fn list() -> Vec<Template> {
    let template = |t: &Ours| Template {
        id: t.id.into(),
        title: t.title.into(),
        about: t.about.into(),
        page: t.page.replace("/* tokens.css */", t.tokens.trim_end()),
    };
    ALL.iter().map(template).collect()
}

/// Writes the rules and the tokens of a template. Never replaces a file.
pub fn apply(folder: &Folder, id: &str) -> Result<Vec<String>, String> {
    let template = ALL
        .iter()
        .find(|t| t.id == id)
        .ok_or("There is no such template.")?;
    let files = [
        ("DESIGN.md", template.design),
        ("tokens.css", template.tokens),
    ];
    let mut places = Vec::new();
    for (name, text) in files {
        places.push((folder.place(name)?, text));
    }
    let there = |name: &str| {
        format!(
            "{name} is there already, and it stays as it is. Move it away first if you want another design system."
        )
    };
    if let Some((place, _)) = places.iter().find(|(p, _)| !p.inside || p.full.exists()) {
        return Err(there(&place.shown));
    }
    for (n, (place, text)) in places.iter().enumerate() {
        let written = match write_new(place, text) {
            Ok(true) => continue,
            Ok(false) => Err(there(&place.shown)),
            Err(e) => Err(e),
        };
        // Half a design system is worse than none.
        places[..n]
            .iter()
            .for_each(|(p, _)| drop(std::fs::remove_file(&p.full)));
        return written;
    }
    Ok(places.iter().map(|(p, _)| p.shown.clone()).collect())
}
