//! Results that are kept beside a chat. Every version is a file of its own that is never written a second time.

use super::check::{Subject, check};
use crate::clock;
use crate::memory::file_name;
use novifex_wire::design::{Artifact, ArtifactCard, Finding, Version};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

pub const KINDS: [&str; 5] = ["html", "svg", "mermaid", "markdown", "code"];
const LARGEST: usize = 2 << 20;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum By {
    Model,
    Person,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    title: String,
    kind: String,
    by: String,
    at: u64,
    text: String,
}

/// The artifacts of one chat.
pub struct Shelf(PathBuf);

impl Shelf {
    pub fn of(home: &Path, chat: &str) -> Result<Self, String> {
        // The id comes from outside. It must not name another folder.
        if chat.is_empty() || !chat.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err("There is no such chat.".into());
        }
        Ok(Self(home.join("artifacts").join(chat)))
    }

    fn path(&self, name: &str, version: u32) -> PathBuf {
        self.0.join(format!("{name}@{version}.json"))
    }

    /// Version numbers of each name.
    fn names(&self) -> BTreeMap<String, Vec<u32>> {
        let mut names: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        for file in std::fs::read_dir(&self.0).into_iter().flatten().flatten() {
            let file = file.file_name().to_string_lossy().into_owned();
            let parts = file.strip_suffix(".json").and_then(|f| f.rsplit_once('@'));
            if let Some((name, version)) = parts.and_then(|(n, v)| Some((n, v.parse().ok()?))) {
                names.entry(name.into()).or_default().push(version);
            }
        }
        names
            .values_mut()
            .for_each(|versions| versions.sort_unstable());
        names
    }

    fn read(&self, name: &str, version: u32) -> Option<Kept> {
        serde_json::from_slice(&std::fs::read(self.path(name, version)).ok()?).ok()
    }

    pub fn has(&self, name: &str) -> bool {
        self.names().contains_key(&file_name(name))
    }

    /// Newest first.
    pub fn list(&self) -> Vec<ArtifactCard> {
        let card = |(name, versions): (String, Vec<u32>)| {
            let kept = self.read(&name, *versions.last()?)?;
            Some(card(name, &kept, versions.len()))
        };
        let mut all: Vec<ArtifactCard> = self.names().into_iter().filter_map(card).collect();
        all.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.name.cmp(&b.name)));
        all
    }

    pub fn open(&self, name: &str, version: Option<u32>) -> Result<Artifact, String> {
        let name = file_name(name);
        let mut names = self.names();
        let Some(versions) = names.remove(&name) else {
            let others: Vec<&str> = names.keys().map(String::as_str).collect();
            return Err(match others.as_slice() {
                [] => "There is no artifact yet.".into(),
                _ => format!(
                    "There is no artifact \"{name}\". There are: {}.",
                    others.join(", ")
                ),
            });
        };
        let newest = versions.last().copied().unwrap_or(0);
        let version = version.unwrap_or(newest);
        let gone = || format!("Version {version} of \"{name}\" cannot be read.");
        let kept = self.read(&name, version).ok_or_else(gone)?;
        let history = versions.iter().filter_map(|v| {
            let kept = self.read(&name, *v)?;
            Some(Version {
                version: *v,
                by: kept.by,
                at: kept.at,
            })
        });
        Ok(Artifact {
            history: history.collect(),
            version,
            findings: findings(&kept.kind, &kept.text),
            card: card(name, &kept, versions.len()),
            text: kept.text,
        })
    }

    /// Adds a version. Without a title or kind, those of the version before stay.
    pub fn save(
        &self,
        name: &str,
        title: Option<&str>,
        kind: Option<&str>,
        text: String,
        by: By,
    ) -> Result<Artifact, String> {
        let name = file_name(name);
        if name.is_empty() {
            return Err(
                "The artifact needs a name of letters and digits, such as \"order-list\".".into(),
            );
        }
        if text.trim().is_empty() {
            return Err("An artifact cannot be empty.".into());
        }
        if text.len() > LARGEST {
            return Err("An artifact can have at most 2 MB. Leave out large pictures.".into());
        }
        let versions = self.names().remove(&name).unwrap_or_default();
        let before = versions.last().and_then(|v| self.read(&name, *v));
        let given = |new: Option<&str>| {
            new.map(str::trim)
                .filter(|t| !t.is_empty())
                .map(|t| t.chars().take(80).collect::<String>())
        };
        let kept = Kept {
            title: given(title)
                .or(before.as_ref().map(|b| b.title.clone()))
                .unwrap_or(name.clone()),
            kind: given(kind)
                .or(before.as_ref().map(|b| b.kind.clone()))
                .unwrap_or("html".into()),
            by: if by == By::Person { "person" } else { "model" }.into(),
            at: clock::now(),
            text,
        };
        if before
            .is_some_and(|b| b.text == kept.text && b.title == kept.title && b.kind == kept.kind)
        {
            return self.open(&name, None);
        }
        let cannot = |e: std::io::Error| format!("The artifact could not be saved: {e}");
        std::fs::create_dir_all(&self.0).map_err(cannot)?;
        let mut version = versions.last().copied().unwrap_or(0) + 1;
        let mut file = loop {
            let path = self.path(&name, version);
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
            {
                Ok(file) => break file,
                // The person and the model saved at the same time.
                Err(e) if e.kind() == ErrorKind::AlreadyExists => version += 1,
                Err(e) => return Err(cannot(e)),
            }
        };
        let bytes = serde_json::to_vec(&kept).expect("text is always valid JSON");
        if let Err(e) = file.write_all(&bytes) {
            drop(file);
            let _ = std::fs::remove_file(self.path(&name, version));
            return Err(cannot(e));
        }
        self.open(&name, Some(version))
    }
}

/// Gives a chat that goes on from another one the artifacts that were there at that time.
pub fn copy(home: &Path, from: &str, to: &str, until: u64) {
    let (Ok(from), Ok(to)) = (Shelf::of(home, from), Shelf::of(home, to)) else {
        return;
    };
    for (name, versions) in from.names() {
        for version in versions {
            if from.read(&name, version).is_some_and(|k| k.at <= until) {
                let _ = std::fs::create_dir_all(&to.0).and_then(|()| {
                    std::fs::copy(from.path(&name, version), to.path(&name, version))
                });
            }
        }
    }
}

fn card(name: String, kept: &Kept, versions: usize) -> ArtifactCard {
    ArtifactCard {
        name,
        title: kept.title.clone(),
        kind: kept.kind.clone(),
        versions: versions as u32,
        at: kept.at,
    }
}

pub fn findings(kind: &str, text: &str) -> Vec<Finding> {
    if !matches!(kind, "html" | "svg") {
        return Vec::new();
    }
    check(&Subject {
        text,
        css: false,
        others: &[],
        alone: true,
    })
}

/// What the kind most likely is, if the model did not say it.
pub fn kind_of(text: &str) -> &'static str {
    let start = text.trim_start();
    let first = start.split([' ', '\n', '\t']).next().unwrap_or("");
    if start.starts_with("<svg") || (start.starts_with("<?xml") && start.contains("<svg")) {
        "svg"
    } else if start.starts_with('<') {
        "html"
    } else if first.ends_with("Diagram")
        || [
            "graph",
            "flowchart",
            "stateDiagram-v2",
            "gantt",
            "pie",
            "mindmap",
            "timeline",
            "journey",
            "gitGraph",
        ]
        .contains(&first)
    {
        "mermaid"
    } else if start.starts_with('#')
        || start.contains("\n# ")
        || start.contains("\n## ")
        || start.contains("\n- ")
    {
        "markdown"
    } else {
        "code"
    }
}
