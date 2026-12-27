//! Artifacts, design files and the checks that need no model.

use crate::work::Hunk;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    Artifacts {
        chat: String,
    },
    /// Without a version, the newest one.
    Artifact {
        chat: String,
        name: String,
        #[serde(default)]
        version: Option<u32>,
    },
    /// The lines that differ between two versions.
    Compare {
        chat: String,
        name: String,
        left: u32,
        right: u32,
    },
    /// The person's own edit becomes a new version.
    SaveArtifact {
        chat: String,
        name: String,
        text: String,
    },
    /// Writes an artifact into the folder of its chat. The answer has no path if the file is there already and
    /// `replace` was not set.
    Export {
        chat: String,
        name: String,
        #[serde(default)]
        version: Option<u32>,
        path: String,
        #[serde(default)]
        replace: bool,
    },
    Templates,
    /// Writes `DESIGN.md` and `tokens.css` from a template. Never replaces a file.
    Apply {
        folder: String,
        template: String,
    },
    /// Colours, sizes and fonts of the folder.
    Tokens {
        folder: String,
    },
    /// Contrast, spacing, sizes and the like in one HTML or CSS file.
    Check {
        folder: String,
        path: String,
    },
    /// Paths of the design files for the canvas.
    Files {
        folder: String,
        /// Lists the pages for the preview instead, whose path has all of these words in it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page: Option<String>,
    },
    /// A design file, or a file of a page for its preview, as base64. Only inside the folder.
    ReadFile {
        folder: String,
        path: String,
    },
    WriteFile {
        folder: String,
        path: String,
        base64: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Artifacts(Vec<ArtifactCard>),
    Artifact(Artifact),
    Compared(Vec<Hunk>),
    Templates(Vec<Template>),
    /// Paths of the written files.
    Applied(Vec<String>),
    /// `{"files", "design", "colors", "sizes", "spaces", "radii", "fonts"}`: `files` are the paths they come from and
    /// `design` says whether there is a `DESIGN.md`. A colour is `{"name", "light", "dark"}`, the others are
    /// `{"name", "value"}`. A name with `--` in front can be used with `var()`.
    Tokens(Value),
    Findings(Vec<Finding>),
    Files(Vec<String>),
    File {
        base64: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtifactCard {
    pub name: String,
    pub title: String,
    /// `html`, `svg`, `mermaid`, `markdown` or `code`.
    pub kind: String,
    pub versions: u32,
    pub at: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Artifact {
    pub card: ArtifactCard,
    pub version: u32,
    pub text: String,
    /// All versions, oldest first.
    #[serde(default)]
    pub history: Vec<Version>,
    /// What the checks say about this version.
    #[serde(default)]
    pub findings: Vec<Finding>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Version {
    pub version: u32,
    /// `model` or `person`.
    pub by: String,
    pub at: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Template {
    pub id: String,
    pub title: String,
    pub about: String,
    /// A page that shows it. `{{English|Korean}}` stands where the text depends on the language.
    #[serde(default)]
    pub page: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    /// `error` or `hint`.
    pub level: String,
    pub rule: String,
    pub line: u32,
    pub text: String,
}
