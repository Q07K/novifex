//! Design files, artifacts and checks that need no model.

mod artifacts;
mod check;
mod color;
mod css;
mod files;
mod html;
mod style;
mod templates;
#[cfg(test)]
mod tests;
mod tools;

pub use artifacts::copy;
pub use tools::tools;

use crate::changes::diff::diff;
use crate::desk::Inner;
use crate::exec::Folder;
use crate::files as canvas;
use artifacts::{By, Shelf};
use novifex_wire::design::{Answer as Said, Command};
use novifex_wire::{Answer, Event};
use std::sync::Arc;

pub fn order(desk: &Arc<Inner>, command: Command) -> Result<Answer, String> {
    let shelf = |chat: &str| Shelf::of(&desk.home, chat);
    let open = |folder: &str| Folder::open(folder.as_ref());
    Ok(Answer::Design(match command {
        Command::Artifacts { chat } => Said::Artifacts(shelf(&chat)?.list()),
        Command::Artifact {
            chat,
            name,
            version,
        } => Said::Artifact(shelf(&chat)?.open(&name, version)?),
        Command::Compare {
            chat,
            name,
            left,
            right,
        } => {
            let shelf = shelf(&chat)?;
            let text = |version| Ok::<_, String>(shelf.open(&name, Some(version))?.text);
            let found = diff(&text(left)?, &text(right)?);
            Said::Compared(
                found
                    .ok_or("These versions are too long to compare.")?
                    .hunks,
            )
        }
        Command::SaveArtifact { chat, name, text } => {
            let shelf = shelf(&chat)?;
            // Only the model makes new ones, so that its chat knows them.
            if !shelf.has(&name) {
                shelf.open(&name, None)?;
            }
            let saved = shelf.save(&name, None, None, text, By::Person)?;
            (desk.tell)(Event::Changed { chat });
            Said::Artifact(saved)
        }
        Command::Export {
            chat,
            name,
            version,
            path,
            replace,
        } => {
            let artifact = shelf(&chat)?.open(&name, version)?;
            let place = open(&desk.room(&chat)?.chat().about().folder)?.place(&path)?;
            let written = files::export(&place, &artifact.text, replace)?;
            if written {
                (desk.tell)(Event::Changed { chat });
            }
            Said::Applied(written.then_some(place.shown).into_iter().collect())
        }
        Command::Templates => Said::Templates(templates::list()),
        Command::Apply { folder, template } => {
            Said::Applied(templates::apply(&open(&folder)?, &template)?)
        }
        Command::Tokens { folder } => Said::Tokens(files::tokens(&open(&folder)?)),
        Command::Check { folder, path } => {
            let folder = open(&folder)?;
            let place = folder.place(&path)?;
            if !place.inside {
                return Err("This file is outside the folder.".into());
            }
            Said::Findings(files::check(&folder, &place)?)
        }
        Command::Files { folder, page } => return canvas::list(&folder, page.as_deref()),
        Command::ReadFile { folder, path } => return canvas::read(&folder, &path),
        Command::WriteFile {
            folder,
            path,
            base64,
        } => return canvas::write(&folder, &path, &base64),
    }))
}
