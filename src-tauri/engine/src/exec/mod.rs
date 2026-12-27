//! The only place where tools touch files and processes. Whatever holds an agent back belongs here.

mod files;
mod job;
mod program;
mod shell;
mod writes;

pub use files::{Folder, Place, Text, is_far, is_same, one_name, with_slashes};
pub use job::{Job, die_with_me, keep_pipes_private};
pub use program::Program;
pub use shell::{Shell, decode, has_password, is_secret, keep_secrets, run};
pub use writes::Writes;
