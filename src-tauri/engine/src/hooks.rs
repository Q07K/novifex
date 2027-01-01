//! Runs the hooks of plugins: programs that Claude Code would start at set times. They follow its rules, so that a
//! plugin made for it works here as it is.

mod answer;
mod config;
mod input;
mod program;

use std::path::{Path, PathBuf};

/// Where the hooks of a plugin keep what they want to find again.
pub fn data(home: &Path, plugin: &str) -> PathBuf {
    home.join("hooks/data").join(plugin)
}

pub use config::{Found, Hook, Later, On, Run, Unused, Why, read};
