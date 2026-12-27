//! Carries out what the app says. No order waits for another one that it has nothing to do with, and a mistake of ours in
//! one ends nothing else.

use super::Desk;
use crate::locked;
use novifex_wire::chat::{Answer as A, Command as C, Start};
use novifex_wire::design::Command as D;
use novifex_wire::evaluate::Command as V;
use novifex_wire::extend::Command as E;
use novifex_wire::model::Command as M;
use novifex_wire::settings::Command as S;
use novifex_wire::work::Command as W;
use novifex_wire::{Answer, Command, Event};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::Ordering;

enum Turn {
    /// At once, because it waits for nothing, not even for a chat. So nothing keeps the person from stopping the work.
    Now,
    /// After earlier orders of the same row, and beside all other rows. The end of the app waits a moment for them.
    After(String),
    /// Like `After`, but it changes files of the person. Cut off in the middle it would leave half of them changed, so the
    /// end of the app waits as long as it takes.
    Whole(String),
    /// Beside all others. The end of the app cuts it off.
    Beside,
}

/// Without a `_`, so that nobody forgets to say here what the end of the app does to a new command.
fn turn(id: u64, command: &Command) -> Turn {
    let alone = || id.to_string();
    let files = |chat: &str| format!("files-{chat}");
    match command {
        Command::Hello { .. } | Command::Ping | Command::Quit | Command::Chat(C::Stop { .. }) => {
            Turn::Now
        }
        Command::Chat(
            C::Send { chat, .. }
            | C::Unsend { chat, .. }
            | C::Continue { chat, .. }
            | C::Rename { chat, .. }
            | C::SetMode { chat, .. }
            | C::SetModel { chat, .. }
            | C::SetEffort { chat, .. }
            | C::Give { chat, .. },
        ) => Turn::After(chat.clone()),
        // They may wait for a server, for git or until a chat stops, so each one is a row of its own.
        Command::Chat(C::Start(Start { worktree: true, .. }))
        | Command::Chat(C::Resend { files: true, .. } | C::GoOn { .. }) => Turn::Whole(alone()),
        Command::Chat(
            C::Start(_)
            | C::Resend { .. }
            | C::Fork { .. }
            | C::Side { .. }
            | C::Help { .. }
            | C::Remove { .. }
            | C::Unremove { .. }
            | C::AddPicture { .. },
        ) => Turn::After(alone()),
        Command::Chat(C::Drafts | C::Keep { .. }) => Turn::After("drafts".into()),
        Command::Chat(
            C::List
            | C::Guests
            | C::Open { .. }
            | C::Follow { .. }
            | C::Picture { .. }
            | C::Context { .. }
            | C::Decide { .. }
            | C::ToolDone { .. },
        ) => Turn::Beside,
        Command::Work(
            W::Revert { chat, .. } | W::Restore { chat, .. } | W::Finish { chat, .. },
        ) => Turn::Whole(files(chat)),
        Command::Work(W::Keep { chat, .. } | W::Unkeep { chat, .. }) => Turn::After(files(chat)),
        Command::Work(W::BringBack { .. } | W::RemoveWorktree { .. }) => Turn::Whole(alone()),
        Command::Work(
            W::Changes { .. }
            | W::Besides { .. }
            | W::Check { .. }
            | W::StopCheck { .. }
            | W::Picture { .. }
            | W::Points { .. }
            | W::Sum { .. }
            | W::Branch { .. }
            | W::Worktrees { .. }
            | W::CanCopy { .. }
            | W::Incoming { .. },
        ) => Turn::Beside,
        Command::Design(D::Export { .. } | D::Apply { .. } | D::WriteFile { .. }) => {
            Turn::Whole(alone())
        }
        Command::Design(D::SaveArtifact { .. }) => Turn::After(alone()),
        Command::Design(
            D::Artifacts { .. }
            | D::Artifact { .. }
            | D::Compare { .. }
            | D::Templates
            | D::Tokens { .. }
            | D::Check { .. }
            | D::Files { .. }
            | D::ReadFile { .. },
        ) => Turn::Beside,
        Command::Extend(
            E::Turn { .. }
            | E::AddPlugin { .. }
            | E::RemovePlugin { .. }
            | E::SaveMcp(_)
            | E::RemoveMcp { .. },
        ) => Turn::After(alone()),
        Command::Extend(
            E::List { .. } | E::ReadSkill { .. } | E::EndMcp { .. } | E::TryMcp { .. },
        ) => Turn::Beside,
        Command::Settings(
            S::Read { .. } | S::Write { .. } | S::Memories { .. } | S::SaveMemory { .. },
        ) => Turn::After("settings".into()),
        Command::Model(M::Find | M::Models { .. } | M::Check { .. } | M::Stop { .. })
        | Command::Evaluate(
            V::Tasks | V::Run { .. } | V::Stop | V::Records | V::Used { .. } | V::Now,
        )
        | Command::Files(_)
        | Command::Finished => Turn::Beside,
    }
}

impl Desk {
    /// Carries out an order and tells the answer the same way as all events. Whoever reads the orders never waits here,
    /// except for `Quit`.
    pub fn take(&self, id: u64, command: Command) {
        let desk = self.clone();
        let turn = turn(id, &command);
        if matches!(turn, Turn::Whole(_)) {
            // Counted here and not when it begins, so that the end of the app cannot come in between.
            self.0.unfinished.fetch_add(1, Ordering::SeqCst);
        }
        match turn {
            Turn::Now => self.answer(id, command),
            Turn::Beside => drop(std::thread::spawn(move || desk.answer(id, command))),
            Turn::After(name) | Turn::Whole(name) => {
                let mut rows = locked(&self.0.rows);
                if let Some(row) = rows.get_mut(&name) {
                    return row.push_back((id, command));
                }
                rows.insert(name.clone(), VecDeque::new());
                std::thread::spawn(move || {
                    desk.answer(id, command);
                    while let Some((id, command)) = desk.next(&name) {
                        desk.answer(id, command);
                    }
                });
            }
        }
    }

    fn next(&self, name: &str) -> Option<(u64, Command)> {
        let mut rows = locked(&self.0.rows);
        let next = rows.get_mut(name)?.pop_front();
        if next.is_none() {
            rows.remove(name);
        }
        next
    }

    fn answer(&self, id: u64, command: Command) {
        let inner = &self.0;
        let is_list = command == Command::Chat(C::List);
        let is_whole = matches!(turn(id, &command), Turn::Whole(_));
        let done = |answer| Event::Done { id, answer };
        let told = caught(|| {
            if let Command::Chat(C::Open { chat }) = &command {
                // Under the lock of the chat, so that whatever happens next to it is told after this.
                let answer = |view| done(Answer::Chat(A::Chat(Box::new(view))));
                inner.fresh(chat)?.show(answer);
            } else {
                (inner.tell)(done(self.order(command)?));
            }
            Ok(())
        });
        if let Err(why) = told {
            (inner.tell)(Event::Refused { id, why });
        }
        if is_whole {
            inner.unfinished.fetch_sub(1, Ordering::SeqCst);
        }
        if is_list {
            // Chats may have gone on while the files were read, and what was told about that came before the list.
            inner.open().iter().for_each(|room| room.repeat_card());
        }
    }
}

/// Does a piece of work so that a mistake of ours in it ends nothing else.
pub fn caught<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|panic| {
        let e = match panic.downcast::<String>() {
            Ok(e) => *e,
            Err(panic) => panic.downcast::<&str>().map_or("?".into(), |e| (*e).into()),
        };
        Err(format!("Internal error: {e}."))
    })
}
