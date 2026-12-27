//! Checkpoints and worktrees with real folders and, for the whole way, a prepared model.

use super::*;
use crate::desk::Desk;
use crate::testing::{FakeModel, Say, Temp, link};
use novifex_rules::policy::Mode;
use novifex_rules::record::{About, Chat, Instruction};
use novifex_wire::work::{Answer as A, Worktree};
use serde_json::json;
use std::sync::mpsc::{Receiver, channel};

/// A chat in a folder, without a model: the tests play its tools.
struct Try {
    desk: Desk,
    events: Receiver<Event>,
    work: Temp,
    home: Temp,
}

const CHAT: &str = "chat1";

impl Try {
    fn new(files: &[(&str, &str)]) -> Self {
        let (work, home) = (Temp::new(), Temp::new());
        files.iter().for_each(|(name, text)| work.write(name, text));
        let (send, events) = channel();
        let desk = Desk::open(home.path().into(), move |e| drop(send.send(e)));
        let t = Self {
            desk,
            events,
            work,
            home,
        };
        t.chat(CHAT, t.work.path());
        t
    }

    fn chat(&self, id: &str, folder: &std::path::Path) {
        let about = About {
            folder: folder.to_string_lossy().into(),
            ..About::default()
        };
        let chat = Chat::new(Instruction::new("Tidy up").unwrap(), about);
        self.desk
            .inner()
            .create(id.into(), chat, Mode::All, Vec::new())
            .unwrap();
    }

    /// Does something the way a command of the chat does, after message `line`.
    fn tool(&self, line: usize, work: impl FnOnce()) {
        self.command(CHAT, line, || Writes::during(work));
    }

    /// `work` returns when the command wrote something.
    fn command(&self, chat: &str, line: usize, work: impl FnOnce() -> Writes) {
        point(self.desk.inner(), chat, line, &[]).unwrap();
        settle(self.desk.inner(), chat, &By::Command(work())).unwrap();
    }

    fn order(&self, command: Command) -> Result<Answer, String> {
        self.desk.order(novifex_wire::Command::Work(command))
    }

    fn changes(&self) -> Vec<Change> {
        match self.order(Command::Changes { chat: CHAT.into() }) {
            Ok(Answer::Work(A::Changes(changes))) => changes,
            other => panic!("{other:?}"),
        }
    }

    /// Path, kind and note of every change.
    fn seen(&self) -> Vec<(String, String, Option<String>)> {
        let changes = self.changes().into_iter();
        changes.map(|c| (c.path, c.kind, c.note)).collect()
    }

    fn revert(&self, paths: &[&str], yours: Yours) -> Result<Answer, String> {
        self.order(Command::Revert {
            chat: CHAT.into(),
            paths: paths.iter().map(|p| p.to_string()).collect(),
            yours,
        })
    }

    fn points(&self) -> Vec<Point> {
        match self.order(Command::Points { chat: CHAT.into() }) {
            Ok(Answer::Work(A::Points(points))) => points,
            other => panic!("{other:?}"),
        }
    }

    fn restore(&self, point: &Point, yours: Yours) -> Result<Answer, String> {
        self.order(Command::Restore {
            chat: CHAT.into(),
            point: point.id.clone(),
            yours,
        })
    }

    fn notices(&self) -> Vec<String> {
        let events = self.events.try_iter();
        events
            .filter_map(|e| match e {
                Event::Notice { text } => Some(text),
                _ => None,
            })
            .collect()
    }

    fn bytes(&self, name: &str, bytes: &[u8]) {
        std::fs::write(self.work.path().join(name), bytes).unwrap();
    }

    fn has(&self, name: &str) -> bool {
        self.work.path().join(name).exists()
    }

    fn delete(&self, name: &str) {
        std::fs::remove_file(self.work.path().join(name)).unwrap();
    }
}

fn change(path: &str, kind: &str, note: Option<&str>) -> (String, String, Option<String>) {
    (path.into(), kind.into(), note.map(Into::into))
}

#[test]
fn shows_and_takes_back_whatever_a_tool_did() {
    let t = Try::new(&[("a.txt", "one\n"), ("d/b.txt", "two\n"), ("c.txt", "c\n")]);
    t.tool(1, || {
        t.work.write("a.txt", "ONE\n");
        t.delete("d/b.txt");
        std::fs::remove_dir(t.work.path().join("d")).unwrap();
        t.work.write("new/deep/n.txt", "n\n");
    });
    assert_eq!(
        t.seen(),
        [
            change("a.txt", "changed", None),
            change("d/b.txt", "removed", None),
            change("new/deep/n.txt", "added", None)
        ]
    );
    let counts: Vec<_> = t.changes().iter().map(|c| (c.added, c.removed)).collect();
    assert_eq!(counts, [(1, 1), (0, 1), (1, 0)]);
    t.revert(&["d/b.txt", "new/deep/n.txt"], Yours::Ask)
        .unwrap();
    assert_eq!(t.work.read("d/b.txt"), "two\n");
    assert!(!t.has("new"), "folders that are empty now go too");
    assert_eq!(t.seen(), [change("a.txt", "changed", None)]);
    // Taking back can be taken back.
    let undo = t.points().pop().unwrap();
    assert_eq!((undo.line, undo.title.as_str()), (1, ""));
    t.restore(&undo, Yours::Ask).unwrap();
    assert_eq!(t.work.read("new/deep/n.txt"), "n\n");
    assert!(!t.has("d/b.txt"));
}

#[test]
fn work_of_the_person_is_never_shown_or_overwritten_without_a_question() {
    let t = Try::new(&[("a.txt", "one\n"), ("mine.txt", "m\n"), ("late.txt", "l\n")]);
    t.tool(1, || t.work.write("a.txt", "agent\n"));
    t.work.write("mine.txt", "my own work\n");
    t.work.write("late.txt", "mine first\n");
    assert_eq!(t.seen(), [change("a.txt", "changed", None)]);
    // The agent changes a file that the person had changed: going back stops at the person's version.
    t.tool(2, || t.work.write("late.txt", "agent\n"));
    t.revert(&["late.txt"], Yours::Ask).unwrap();
    assert_eq!(t.work.read("late.txt"), "mine first\n");

    t.work.write("a.txt", "agent\nand me\n");
    assert!(t.changes()[0].yours);
    let asked = t.revert(&["a.txt"], Yours::Ask).unwrap();
    assert_eq!(asked, Answer::Work(A::Yours(vec!["a.txt".into()])));
    t.revert(&["a.txt"], Yours::Leave).unwrap();
    assert_eq!(t.work.read("a.txt"), "agent\nand me\n");
    // It is still known after another change by the agent.
    t.tool(3, || t.work.write("a.txt", "agent\nand me\nagent\n"));
    assert!(matches!(
        t.revert(&["a.txt"], Yours::Ask).unwrap(),
        Answer::Work(A::Yours(_))
    ));
    t.revert(&["a.txt"], Yours::Overwrite).unwrap();
    assert_eq!(t.work.read("a.txt"), "one\n");
    assert_eq!(t.work.read("mine.txt"), "my own work\n");
}

#[test]
fn keeping_starts_afresh() {
    let t = Try::new(&[("a.txt", "one\n"), ("b.txt", "one\n")]);
    t.tool(1, || {
        t.work.write("a.txt", "two\n");
        t.work.write("b.txt", "two\n");
    });
    t.order(Command::Keep {
        chat: CHAT.into(),
        paths: vec!["a.txt".into(), "../b.txt".into()],
    })
    .unwrap();
    assert_eq!(t.seen(), [change("b.txt", "changed", None)]);
    // It can be taken back, and then the file goes back as if it had never been kept.
    for _ in 0..2 {
        t.order(Command::Unkeep { chat: CHAT.into() }).unwrap();
        let both = ["a.txt", "b.txt"].map(|path| change(path, "changed", None));
        assert_eq!(t.seen(), both);
    }
    t.revert(&["a.txt"], Yours::Ask).unwrap();
    assert_eq!(t.work.read("a.txt"), "one\n");
    let last = t.points().pop().unwrap();
    assert_eq!(last.files, ["a.txt"]);
    t.restore(&last, Yours::Ask).unwrap();
    t.order(Command::Keep {
        chat: CHAT.into(),
        paths: vec!["a.txt".into()],
    })
    .unwrap();
    t.tool(2, || t.work.write("a.txt", "three\n"));
    t.revert(&["a.txt"], Yours::Ask).unwrap();
    assert_eq!(t.work.read("a.txt"), "two\n");
    // An older checkpoint still leads back behind it.
    t.restore(&t.points()[0], Yours::Ask).unwrap();
    assert_eq!(t.work.read("a.txt"), "one\n");
}

#[test]
fn files_come_back_byte_for_byte() {
    let t = Try::new(&[]);
    let files: [(&str, &[u8]); 4] = [
        ("windows.txt", b"\xEF\xBB\xBFone\r\ntwo\r\nmixed\n"),
        ("korean.txt", b"\xB0\xA1\xB3\xAA\r\n"),
        ("empty.txt", b""),
        ("no-end.txt", b"last"),
    ];
    files.iter().for_each(|(name, bytes)| t.bytes(name, bytes));
    let locked = t.work.path().join("windows.txt");
    let mut rights = std::fs::metadata(&locked).unwrap().permissions();
    rights.set_readonly(true);
    std::fs::set_permissions(&locked, rights.clone()).unwrap();
    t.tool(1, || {
        #[allow(clippy::permissions_set_readonly_false)]
        rights.set_readonly(false);
        std::fs::set_permissions(&locked, rights).unwrap();
        files.iter().for_each(|(name, _)| t.work.write(name, "x\n"));
    });
    let names = files.map(|(name, _)| name);
    t.revert(&names, Yours::Ask).unwrap();
    for (name, bytes) in files {
        let path = t.work.path().join(name);
        assert_eq!(std::fs::read(path).unwrap(), bytes, "{name}");
    }
    assert!(std::fs::metadata(&locked).unwrap().permissions().readonly());
    assert_eq!(t.seen(), []);
    // Going forth again must get past the read-only file.
    t.restore(&t.points()[1], Yours::Ask).unwrap();
    assert_eq!(t.work.read("windows.txt"), "x\n");
}

#[test]
fn says_when_only_line_ends_differ() {
    let t = Try::new(&[("a.txt", "one\ntwo\n"), ("b.txt", "one\ntwo\n")]);
    t.tool(1, || {
        t.work.write("a.txt", "one\r\ntwo\r\n");
        t.work.write("b.txt", "one\r\n2\r\n");
    });
    let changes = t.changes();
    assert_eq!(changes[0].note.as_deref(), Some("ends"));
    assert!(changes[0].hunks.is_empty());
    assert_eq!(changes[1].note.as_deref(), Some("ends"));
    assert_eq!((changes[1].added, changes[1].removed), (1, 1));
}

#[test]
fn what_is_not_kept_is_said_and_never_destroyed() {
    let t = Try::new(&[(".gitignore", "out/\n"), ("node_modules/m.js", "m")]);
    let huge = |name: &str, more| {
        let file = std::fs::File::create(t.work.path().join(name)).unwrap();
        file.set_len(shelf::LARGEST + more).unwrap();
    };
    huge("film.mp4", 1);
    t.tool(1, || {
        huge("film.mp4", 2);
        huge("new.mp4", 1);
        t.work.write("out/o.txt", "ignored");
        t.work.write("node_modules/m.js", "changed");
    });
    assert_eq!(
        t.seen(),
        [
            change("film.mp4", "changed", Some("unkept")),
            change("new.mp4", "added", Some("unkept"))
        ]
    );
    t.notices();
    t.revert(&["film.mp4", "new.mp4"], Yours::Ask).unwrap();
    assert!(t.has("film.mp4") && t.has("new.mp4"));
    let notices = t.notices();
    assert!(
        notices[0].contains("film.mp4 (there is no copy of it)"),
        "{notices:?}"
    );
}

#[test]
fn a_change_of_the_ignore_rules_does_not_claim_old_files() {
    let t = Try::new(&[
        (".gitignore", ".env\n"),
        (".env", "KEY=1"),
        ("a.log", "log\n"),
    ]);
    t.tool(1, || t.work.write(".gitignore", "*.log\n"));
    assert_eq!(t.seen(), [change(".gitignore", "changed", None)]);
    // A file that is ignored only now still belongs to the chat.
    let t = Try::new(&[("a.log", "log\n")]);
    t.tool(1, || t.work.write("a.log", "changed\n"));
    t.tool(1, || t.work.write(".gitignore", "*.log\n"));
    t.revert(&["a.log"], Yours::Ask).unwrap();
    assert_eq!(t.work.read("a.log"), "log\n");
}

#[test]
fn one_point_for_each_message_and_files_are_read_once() {
    let t = Try::new(&[]);
    (0..50).for_each(|n| t.work.write(&format!("d{}/{n}.txt", n % 5), "text\n"));
    let old = std::time::SystemTime::now() - Duration::from_secs(60);
    for n in 0..50 {
        let file = t.work.path().join(format!("d{}/{n}.txt", n % 5));
        let file = std::fs::File::options().write(true).open(file).unwrap();
        file.set_modified(old).unwrap();
    }
    t.tool(1, || t.work.write("a.txt", "1\n"));
    t.tool(1, || t.work.write("a.txt", "2\n"));
    t.tool(4, || {});
    let points = t.points();
    assert_eq!(points.iter().map(|p| p.line).collect::<Vec<_>>(), [1, 4]);
    assert_eq!(
        (points[0].title.as_str(), points[1].title.as_str()),
        ("Tidy up", "?")
    );
    let shelf = Shelf::open(t.home.path()).unwrap();
    let folder = Folder::open(t.work.path()).unwrap();
    let list = shelf.look(&folder).unwrap();
    assert_eq!(list.files.len(), 51);
    // Only the file that was written a moment ago may have changed unnoticed.
    assert_eq!(shelf.read.into_inner(), 1);
}

#[test]
fn a_chat_goes_back_to_a_message_with_its_files() {
    let t = Try::new(&[("a.txt", "0\n"), ("mine.txt", "0\n"), ("both.txt", "0\n")]);
    t.tool(5, || t.work.write("a.txt", "5\n"));
    t.tool(9, || {
        t.work.write("a.txt", "9\n");
        t.work.write("both.txt", "9\n");
    });
    t.work.write("mine.txt", "me\n");
    t.work.write("both.txt", "me\n");
    let inner = t.desk.inner();
    restore_before(inner, CHAT, 12).unwrap();
    assert_eq!(
        t.work.read("a.txt"),
        "9\n",
        "nothing was changed since then"
    );
    // Message 7 changed nothing, so the files before it are those before message 9.
    restore_before(inner, CHAT, 7).unwrap();
    assert_eq!(t.work.read("a.txt"), "5\n");
    assert_eq!(
        (t.work.read("mine.txt"), t.work.read("both.txt")),
        ("me\n".into(), "me\n".into())
    );
    assert!(t.notices()[0].ends_with("too: both.txt"));
    restore_before(inner, CHAT, 1).unwrap();
    assert_eq!(t.work.read("a.txt"), "0\n");
}

#[test]
fn a_crash_in_the_middle_of_a_tool_loses_nothing() {
    let t = Try::new(&[("a.txt", "one\n")]);
    point(t.desk.inner(), CHAT, 1, &[]).unwrap();
    t.work.write("a.txt", "two\n");
    // The program ended here. Nobody knows who wrote what, so there is a question before it goes.
    let changes = t.changes();
    assert_eq!(
        (changes[0].path.as_str(), changes[0].yours),
        ("a.txt", true)
    );
    // While the chat works, the tool may still be running.
    let _lock = t.desk.inner().store.lock(CHAT).unwrap().unwrap();
    point(t.desk.inner(), CHAT, 1, &[]).unwrap();
    t.work.write("b.txt", "b\n");
    assert_eq!(t.changes().len(), 1);
    let busy = t.revert(&["a.txt"], Yours::Overwrite).unwrap_err();
    assert!(busy.contains("still at work"), "{busy}");
}

#[test]
fn a_link_does_not_lead_outside() {
    let t = Try::new(&[("d/a.txt", "one\n")]);
    let outside = Temp::new();
    outside.write("a.txt", "precious\n");
    t.tool(1, || t.work.write("d/a.txt", "two\n"));
    std::fs::remove_dir_all(t.work.path().join("d")).unwrap();
    if !link(outside.path(), &t.work.path().join("d")) {
        return;
    }
    t.revert(&["d/a.txt"], Yours::Overwrite).unwrap();
    assert_eq!(outside.read("a.txt"), "precious\n");
    assert!(t.notices()[0].contains("a link is in the way"));
}

#[test]
fn old_checkpoints_are_swept_away() {
    let t = Try::new(&[("a.txt", "one\n")]);
    t.tool(1, || t.work.write("a.txt", "two\n"));
    t.tool(1, || t.work.write("a.txt", "three\n"));
    let points = t.home.path().join("points");
    let count = || {
        let dirs = std::fs::read_dir(points.join("files")).unwrap().flatten();
        dirs.flat_map(|d| std::fs::read_dir(d.path()).unwrap())
            .count()
    };
    let long_ago = |path: &str, days: u64| {
        let file = std::fs::File::options().write(true).open(points.join(path));
        let at = std::time::SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60);
        file.unwrap().set_modified(at).unwrap();
    };
    assert_eq!(count(), 3);
    let sweep = || Shelf::open(t.home.path()).unwrap().sweep(&[]);
    long_ago("swept", 2);
    sweep();
    assert_eq!(count(), 2, "nothing names the second text any more");
    long_ago("swept", 2);
    long_ago("chats/chat1/book.json", 31);
    sweep();
    assert_eq!(
        count(),
        1,
        "only the newest text, for the next look at the folder"
    );
    assert!(t.points().is_empty());
}

#[test]
fn a_whole_run_leaves_changes_and_tells_of_them() {
    let work = Temp::new();
    work.write("a.txt", "one\n");
    let home = Temp::new();
    let model = FakeModel::new(
        32768,
        vec![
            Say::Calls(vec![
                ("edit", json!({"path": "a.txt", "old": "one", "new": "two"})),
                ("run", json!({"command": "echo hi > b.txt"})),
            ]),
            Say::Text("Done."),
        ],
    );
    let (send, events) = channel();
    let desk = Desk::open(home.path().into(), move |e| drop(send.send(e)));
    let start = novifex_wire::chat::Start {
        folder: work.path().to_string_lossy().into(),
        text: "Change it".into(),
        server: Some(model.address.clone()),
        mode: Some(novifex_wire::chat::Mode::All),
        ..Default::default()
    };
    let answer = desk.order(novifex_wire::Command::Chat(
        novifex_wire::chat::Command::Start(start),
    ));
    let Ok(Answer::Chat(novifex_wire::chat::Answer::Started { chat })) = answer else {
        panic!("{answer:?}")
    };
    let mut told = 0;
    loop {
        match events.recv_timeout(Duration::from_secs(20)).unwrap() {
            Event::Changed { chat: c } if c == chat => told += 1,
            Event::Chat(novifex_wire::chat::Event::Card(card))
                if card.state == novifex_wire::chat::State::Idle =>
            {
                break;
            }
            _ => {}
        }
    }
    assert_eq!(told, 2);
    let order = |command| desk.order(novifex_wire::Command::Work(command));
    let Ok(Answer::Work(A::Changes(changes))) = order(Command::Changes { chat: chat.clone() })
    else {
        panic!()
    };
    // Nobody else was there, so there is nothing to ask about.
    let seen = changes
        .iter()
        .map(|c| (c.path.as_str(), c.yours, c.command));
    let wanted = [("a.txt", false, false), ("b.txt", false, true)];
    assert_eq!(seen.collect::<Vec<_>>(), wanted);
    let checked = order(Command::Check {
        chat: chat.clone(),
        command: Some("cat a.txt; exit 3".into()),
    });
    let wanted = A::Checked {
        command: "cat a.txt; exit 3".into(),
        ok: false,
        output: "two\n\n[exit code 3]".into(),
    };
    assert_eq!(checked, Ok(Answer::Work(wanted)));
    // The chat remembers it, and that does not change how it stands.
    let room = desk.inner().room(&chat).unwrap();
    let noted = Line::Checked {
        command: "cat a.txt; exit 3".into(),
        ok: false,
    };
    assert_eq!(room.chat().lines().last(), Some(&noted));
    assert_eq!(room.card().state, novifex_wire::chat::State::Idle);
}

#[test]
fn a_check_can_be_stopped() {
    let t = Try::new(&[]);
    let stop = || {
        // It has to be running first.
        while checks().get(CHAT).is_none() {
            std::thread::sleep(Duration::from_millis(10));
        }
        t.order(Command::StopCheck { chat: CHAT.into() }).unwrap();
    };
    let checked = std::thread::scope(|threads| {
        let check = threads.spawn(|| {
            order(
                t.desk.inner(),
                Command::Check {
                    chat: CHAT.into(),
                    command: Some("sleep 60".into()),
                },
            )
        });
        stop();
        check.join().unwrap()
    });
    let Ok(Answer::Work(A::Checked { ok, output, .. })) = checked else {
        panic!("{checked:?}")
    };
    assert_eq!((ok, output.as_str()), (false, "[stopped]"));
    // That says nothing about the work.
    let chat = t.desk.inner().room(CHAT).unwrap().chat();
    assert!(!matches!(chat.lines().last(), Some(Line::Checked { .. })));
    assert!(
        t.order(Command::Check {
            chat: CHAT.into(),
            command: None
        })
        .unwrap_err()
        .contains("no command")
    );
}

/// Runs git without the settings of the person.
fn git(folder: &std::path::Path, line: &str) -> String {
    let ran = std::process::Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(line.split(' '))
        .current_dir(folder)
        .env("GIT_CONFIG_GLOBAL", folder.join("none"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(
        ran.status.success(),
        "{line}: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    String::from_utf8(ran.stdout).unwrap()
}

fn repository(t: &Try) {
    git(t.work.path(), "init -q -b main");
    git(t.work.path(), "add .");
    git(t.work.path(), "commit -q -m first");
}

fn worktrees(t: &Try) -> Result<Vec<Worktree>, String> {
    let folder = t.work.path().to_string_lossy().into();
    match t.order(Command::Worktrees { folder })? {
        Answer::Work(A::Worktrees(list)) => Ok(list),
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_is_not_committed_is_marked_by_its_path_in_the_folder() {
    let names = [
        "app/a.txt",
        "app/b.txt",
        "app/old.txt",
        "app/same.txt",
        "top.txt",
    ];
    let t = Try::new(&names.map(|name| (name, name)));
    let marks = |folder: &std::path::Path| super::marks(t.desk.inner(), folder).unwrap();
    assert!(marks(t.work.path()).is_empty());
    repository(&t);
    t.work.write("app/a.txt", "changed");
    t.work.write("app/new/가.txt", "new");
    t.work.write("top.txt", "changed");
    std::fs::remove_file(t.work.path().join("app/b.txt")).unwrap();
    git(t.work.path(), "mv app/old.txt app/moved.txt");
    let list = |folder: &std::path::Path| {
        let all = marks(folder).into_iter();
        all.map(|(path, mark)| format!("{path} {mark:?}"))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        list(&t.work.path().join("app")),
        [
            "a.txt Changed",
            "b.txt Removed",
            "moved.txt Moved",
            "new New"
        ]
    );
    assert!(list(t.work.path()).contains(&"top.txt Changed".into()));
}

/// What a new copy would not have.
fn left_out(t: &Try, folder: &std::path::Path) -> Vec<String> {
    let folder = folder.to_string_lossy().into();
    match t.order(Command::CanCopy { folder }) {
        Ok(Answer::Work(A::Left(paths))) => paths,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_folder_says_its_branch_and_a_chat_how_much_it_changed() {
    let t = Try::new(&[("a.txt", "one\ntwo\n"), ("b.txt", "one\n")]);
    let branch = || {
        let folder = t.work.path().to_string_lossy().into();
        match t.order(Command::Branch { folder }) {
            Ok(Answer::Work(A::Branch(name))) => name,
            other => panic!("{other:?}"),
        }
    };
    let sum = || match t.order(Command::Sum { chat: CHAT.into() }) {
        Ok(Answer::Work(A::Sum {
            files,
            added,
            removed,
        })) => (files, added, removed),
        other => panic!("{other:?}"),
    };
    assert_eq!((branch(), sum()), (None, (0, 0, 0)));
    git(t.work.path(), "init -q -b feat/새-이름");
    assert_eq!(branch().unwrap(), "feat/새-이름");
    git(t.work.path(), "add .");
    git(t.work.path(), "commit -q -m first");
    git(t.work.path(), "tag feat/새-이름");
    assert_eq!(branch().unwrap(), "feat/새-이름");
    git(t.work.path(), "checkout -q --detach");
    assert_eq!(branch(), None);
    t.tool(1, || {
        t.work.write("a.txt", "one\nthree\nfour\n");
        t.delete("b.txt");
    });
    assert_eq!(sum(), (2, 2, 2));
}

#[test]
fn a_repository_is_never_touched_by_checkpoints() {
    let t = Try::new(&[("a.txt", "one\n"), ("b.txt", "one\n")]);
    repository(&t);
    t.work.write("b.txt", "staged\n");
    git(t.work.path(), "add b.txt");
    let state = || {
        let index = std::fs::read(t.work.path().join(".git/index")).unwrap();
        let refs = git(t.work.path(), "for-each-ref");
        (index, refs, git(t.work.path(), "stash list"))
    };
    let before = state();
    t.tool(1, || t.work.write("a.txt", "two\n"));
    t.revert(&["a.txt"], Yours::Ask).unwrap();
    assert!(before == state());
}

#[test]
fn a_worktree_starts_from_the_last_commit_and_goes_only_when_empty() {
    let t = Try::new(&[("a.txt", "one\n"), ("sub/b.txt", "b\n")]);
    assert!(
        worktrees(&t)
            .unwrap_err()
            .contains("not in a git repository")
    );
    repository(&t);
    // A hook of the repository would leave a trace.
    let hook = t.work.path().join(".git/hooks/post-checkout");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(&hook, "#!/bin/sh\ntouch hooked.txt\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, PermissionsExt::from_mode(0o755)).unwrap();
    }
    t.work.write("a.txt", "not committed\n");
    let sub = t.work.path().join("sub");
    let inner = new_worktree(t.desk.inner(), &sub, CHAT).unwrap();
    assert_eq!(
        std::fs::read_to_string(inner.join("b.txt")).unwrap().trim(),
        "b"
    );
    assert_eq!(left_out(&t, &sub), ["a.txt"]);
    let list = worktrees(&t).unwrap();
    let [tree] = &list[..] else {
        panic!("{list:?}")
    };
    assert_eq!(
        (tree.branch.as_str(), tree.changed, tree.chat.as_deref()),
        ("novifex/chat1", false, Some(CHAT))
    );
    let path = std::path::Path::new(&tree.path);
    assert_eq!(
        std::fs::read_to_string(path.join("a.txt")).unwrap().trim(),
        "one"
    );
    assert!(!path.join("hooked.txt").exists() && !t.has("hooked.txt"));

    let remove = |path: &str, force| {
        t.order(Command::RemoveWorktree {
            path: path.into(),
            force,
        })
    };
    std::fs::write(path.join("new.txt"), "work").unwrap();
    let now = worktrees(&t).unwrap().remove(0);
    assert!(now.changed && now.open == ["new.txt"]);
    assert!(
        remove(&tree.path, false)
            .unwrap_err()
            .contains("not committed")
    );
    assert!(remove(&t.work.path().to_string_lossy(), true).is_err());
    assert!(remove(&t.home.path().join("worktrees").to_string_lossy(), true).is_err());
    // What a link in the worktree leads to must stay.
    let outside = Temp::new();
    outside.write("precious.txt", "p");
    link(outside.path(), &path.join("link"));
    remove(&tree.path, true).unwrap();
    assert_eq!(outside.read("precious.txt"), "p");
    assert!(!path.exists() && worktrees(&t).unwrap().is_empty());
    assert_eq!(git(t.work.path(), "branch --list novifex/*"), "");
}

#[test]
fn commits_in_a_worktree_outlive_it() {
    let t = Try::new(&[("a.txt", "one\n")]);
    assert!(new_worktree(t.desk.inner(), t.work.path(), CHAT).is_err());
    git(t.work.path(), "init -q -b main");
    let no_commit = new_worktree(t.desk.inner(), t.work.path(), CHAT).unwrap_err();
    assert!(no_commit.contains("Commit first"), "{no_commit}");
    repository(&t);
    let path = new_worktree(t.desk.inner(), t.work.path(), CHAT).unwrap();
    std::fs::write(path.join("a.txt"), "two\n").unwrap();
    git(&path, "commit -q -a -m second");
    let tree = worktrees(&t).unwrap().remove(0);
    assert!(!tree.changed);
    t.order(Command::RemoveWorktree {
        path: tree.path,
        force: false,
    })
    .unwrap();
    let branches = git(t.work.path(), "branch --list novifex/*");
    assert_eq!(branches.trim(), "novifex/chat1");
}

/// A command that leaves a trace, as git runs it.
fn tracing(t: &Try, word: &str) -> String {
    let trace = t.home.path().join("trace.txt");
    format!("echo {word} >> '{}'; cat", trace.display()).replace('\\', "/")
}

fn set(t: &Try, key: &str, value: &str) {
    let ran = std::process::Command::new("git")
        .args(["config", key, value])
        .current_dir(t.work.path())
        .output()
        .unwrap();
    assert!(ran.status.success());
}

#[test]
fn a_strange_repository_runs_nothing_of_its_own() {
    let t = Try::new(&[
        ("a.txt", "one\n"),
        ("b.txt", "one\n"),
        (".gitattributes", "* filter=x diff=x\nb.txt filter=한글\n"),
    ]);
    repository(&t);
    set(&t, "filter.한글.smudge", &tracing(&t, "smudge"));
    set(&t, "filter.x.clean", &tracing(&t, "clean"));
    set(&t, "filter.x.required", "true");
    set(&t, "core.fsmonitor", &tracing(&t, "fsmonitor"));
    set(&t, "core.pager", &tracing(&t, "pager"));
    set(&t, "diff.x.textconv", &tracing(&t, "textconv"));
    // This one is only read in the new folder.
    let more = t.home.path().join("more");
    let smudge = format!(
        "[filter \"x\"]\n\tsmudge = \"{0}\"\n\tprocess = \"{0}\"\n",
        tracing(&t, "smudge")
    );
    std::fs::write(&more, smudge).unwrap();
    let more = more.to_string_lossy().replace('\\', "/");
    set(&t, "includeIf.onbranch:novifex/**.path", &more);
    // The same size and another time: git has to look into the file, through the filter.
    t.work.write("a.txt", "two\n");
    let path = new_worktree(t.desk.inner(), t.work.path(), CHAT).unwrap();
    assert!(path.join("a.txt").exists());
    std::fs::write(path.join("a.txt"), "two\n").unwrap();
    assert!(worktrees(&t).unwrap()[0].changed);
    let trace = std::fs::read_to_string(t.home.path().join("trace.txt"));
    assert_eq!(trace.unwrap_or_default(), "");
}

#[test]
fn a_program_that_cannot_be_turned_off_stops_everything() {
    let t = Try::new(&[("a.txt", "one\n"), (".gitattributes", "* filter=a=b\n")]);
    repository(&t);
    set(&t, "filter.a=b.smudge", &tracing(&t, "smudge"));
    let why = new_worktree(t.desk.inner(), t.work.path(), CHAT).unwrap_err();
    assert!(why.contains("filter.a=b.smudge"), "{why}");
}

/// Large files come through a filter that the person has set up for all repositories.
#[test]
fn a_filter_of_the_person_works_in_a_worktree() {
    let t = Try::new(&[("a.txt", "one\n"), (".gitattributes", "* filter=x\n")]);
    repository(&t);
    // The desk takes this for the configuration of the person.
    t.home
        .write("none", "[filter \"x\"]\n\tsmudge = \"sed s/one/large/\"\n");
    set(&t, "filter.x.smudge", &tracing(&t, "smudge"));
    let path = new_worktree(t.desk.inner(), t.work.path(), CHAT).unwrap();
    let text = std::fs::read_to_string(path.join("a.txt")).unwrap();
    assert_eq!(text.trim(), "large");
    assert!(!t.home.path().join("trace.txt").exists());
}

#[test]
fn work_in_a_submodule_is_noticed_without_its_programs() {
    let t = Try::new(&[("a.txt", "one\n"), ("m/b.txt", "one\n")]);
    let module = t.work.path().join("m");
    std::fs::write(module.join(".gitattributes"), "* filter=x\n").unwrap();
    git(&module, "init -q -b main");
    git(&module, "add .");
    git(&module, "commit -q -m first");
    repository(&t);
    let path = new_worktree(t.desk.inner(), t.work.path(), CHAT).unwrap();
    assert!(!worktrees(&t).unwrap()[0].changed);
    // As `git submodule update` fills it.
    let inner = path.join("m");
    git(
        &path,
        &format!("clone -q {} m", module.to_string_lossy().replace('\\', "/")),
    );
    assert!(!worktrees(&t).unwrap()[0].changed);
    git(
        &inner,
        &format!(
            "config --file .git/config include.path {}/more",
            t.home.path().to_string_lossy().replace('\\', "/")
        ),
    );
    t.home.write(
        "more",
        &format!("[filter \"x\"]\n\tclean = \"{}\"\n", tracing(&t, "clean")),
    );
    std::fs::write(inner.join("b.txt"), "two\n").unwrap();
    assert!(worktrees(&t).unwrap()[0].changed);
    assert!(!t.home.path().join("trace.txt").exists());
}

/// Many people have this setting. Git would look for the repository of the submodule in the new folder, where none is.
#[test]
fn submodules_do_not_stop_a_worktree() {
    let t = Try::new(&[("a.txt", "one\n"), ("m/b.txt", "one\n")]);
    let module = t.work.path().join("m");
    git(&module, "init -q -b main");
    git(&module, "add .");
    git(&module, "commit -q -m first");
    git(t.work.path(), "init -q -b main");
    git(t.work.path(), "add a.txt");
    git(t.work.path(), "submodule add ./m m");
    git(t.work.path(), "submodule absorbgitdirs");
    git(t.work.path(), "commit -q -m first");
    set(&t, "submodule.recurse", "true");
    let path = new_worktree(t.desk.inner(), t.work.path(), CHAT).unwrap();
    assert!(path.join(".gitmodules").exists());
    assert_eq!(left_out(&t, t.work.path()), [""; 0]);
    // Nobody can tell what is in a broken one. That is no reason to fail, or to call it clean.
    std::fs::write(module.join(".git"), "gitdir: ../nowhere\n").unwrap();
    new_worktree(t.desk.inner(), t.work.path(), "chat2").unwrap();
    assert_eq!(left_out(&t, t.work.path()).len(), 1);
}

#[test]
fn a_repository_cannot_hide_new_files_from_the_question() {
    let t = Try::new(&[("a.txt", "one\n")]);
    repository(&t);
    set(&t, "status.showUntrackedFiles", "no");
    let path = new_worktree(t.desk.inner(), t.work.path(), CHAT).unwrap();
    std::fs::write(path.join("new.txt"), "a day of work").unwrap();
    assert!(worktrees(&t).unwrap()[0].changed);
    assert!(git::remove_worktree(t.desk.inner(), &path, false).is_err());
}

#[test]
fn looking_while_the_chat_works_loses_no_change() {
    let t = Try::new(&[]);
    // A chat holds this from its first to its last tool. Without it, a look takes the tool for one that crashed.
    let _lock = t.desk.inner().store.lock(CHAT).unwrap().unwrap();
    let done = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|threads| {
        // The review pane does this after every change.
        threads.spawn(|| {
            while !done.load(std::sync::atomic::Ordering::Relaxed) {
                let looked = order(t.desk.inner(), Command::Changes { chat: CHAT.into() });
                assert!(looked.is_ok(), "{looked:?}");
            }
        });
        for n in 0..20 {
            t.tool(n, || t.work.write(&format!("{n}.txt"), "text\n"));
        }
        done.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    let changes = t.changes();
    assert_eq!(changes.len(), 20);
    assert!(changes.iter().all(|c| !c.yours));
}

/// Longer than the times of a file and of a write may be apart.
fn a_moment() {
    std::thread::sleep(Duration::from_millis(80));
}

#[test]
fn what_others_wrote_while_a_command_ran_is_marked() {
    let t = Try::new(&[
        ("both.txt", "0\n"),
        ("mine.txt", "0\n"),
        ("gone.txt", "text of a moved file\n"),
    ]);
    t.command(CHAT, 1, || {
        t.work.write("mine.txt", "saved before it began\n");
        a_moment();
        let writes = Writes::during(|| {
            t.work.write("both.txt", "agent\n");
            t.work.write("own.txt", "agent\n");
            // Moving keeps the time.
            let at = |name: &str| t.work.path().join(name);
            std::fs::rename(at("gone.txt"), at("moved.txt")).unwrap();
        });
        a_moment();
        t.work.write("both.txt", "agent\nand me\n");
        writes
    });
    let changes = t.changes();
    let marks: Vec<_> = changes.iter().map(|c| (c.path.as_str(), c.yours)).collect();
    let wanted = [
        ("both.txt", true),
        ("gone.txt", false),
        ("mine.txt", true),
        ("moved.txt", false),
        ("own.txt", false),
    ];
    assert_eq!(marks, wanted);
    assert!(changes.iter().all(|c| c.command));
    let paths = wanted.map(|(path, _)| path);
    let asked = t.revert(&paths, Yours::Ask).unwrap();
    let both = vec!["both.txt".into(), "mine.txt".into()];
    assert_eq!(asked, Answer::Work(A::Yours(both)));
    t.revert(&paths, Yours::Leave).unwrap();
    assert_eq!(t.work.read("both.txt"), "agent\nand me\n");
    assert!(!t.has("own.txt") && t.has("gone.txt"));
}

#[test]
fn a_tool_for_one_file_claims_no_other() {
    let t = Try::new(&[("a.txt", "0\n"), ("mine.txt", "0\n")]);
    point(t.desk.inner(), CHAT, 1, &[]).unwrap();
    t.work.write("a.txt", "agent\n");
    t.work.write("mine.txt", "me\n");
    settle(t.desk.inner(), CHAT, &By::Tool(vec!["a.txt".into()])).unwrap();
    assert_eq!(t.seen(), [change("a.txt", "changed", None)]);
    assert!(!t.changes()[0].yours && !t.changes()[0].command);
}

#[test]
fn chats_in_one_folder_do_not_claim_the_work_of_each_other() {
    let t = Try::new(&[("d/a.txt", "0\n"), ("d/b.txt", "0\n"), ("d/c.txt", "0\n")]);
    t.chat("chat2", &t.work.path().join("d"));
    t.command(CHAT, 1, || {
        // The other chat has a tool of its own meanwhile, and the command does nothing.
        t.command("chat2", 1, || {
            Writes::during(|| t.work.write("d/a.txt", "2\n"))
        });
        a_moment();
        // Now both write at once.
        Writes::during(|| {
            t.command("chat2", 1, || {
                Writes::during(|| t.work.write("d/b.txt", "2\n"))
            });
            t.work.write("d/c.txt", "1\n");
        })
    });
    let marks = |changes: Vec<Change>| -> Vec<_> {
        changes.into_iter().map(|c| (c.path, c.yours)).collect()
    };
    let wanted = [
        ("d/b.txt".to_string(), true),
        ("d/c.txt".to_string(), false),
    ];
    assert_eq!(marks(t.changes()), wanted);
    let second = Command::Changes {
        chat: "chat2".into(),
    };
    let Ok(Answer::Work(A::Changes(second))) = t.order(second) else {
        panic!()
    };
    let wanted = ["a.txt", "b.txt"].map(|p| (p.to_string(), false));
    assert_eq!(marks(second), wanted);

    // While a command of another chat is still running, nobody knows whose the changes are.
    let _lock = t.desk.inner().store.lock("chat2").unwrap().unwrap();
    point(t.desk.inner(), "chat2", 2, &[]).unwrap();
    t.tool(2, || t.work.write("d/c.txt", "2\n"));
    assert!(t.changes().iter().all(|c| c.yours));
}

#[test]
fn work_of_the_person_keeps_its_mark_when_it_comes_back() {
    let t = Try::new(&[("a.txt", "one\n")]);
    t.tool(1, || t.work.write("a.txt", "agent\n"));
    t.work.write("a.txt", "agent\nand me\n");
    t.revert(&["a.txt"], Yours::Overwrite).unwrap();
    assert_eq!(t.work.read("a.txt"), "one\n");
    let undo = t.points().pop().unwrap();
    assert_eq!(t.restore(&undo, Yours::Ask), Ok(Answer::Nothing));
    assert_eq!(t.work.read("a.txt"), "agent\nand me\n");
    assert!(t.changes()[0].yours);
    let asked = t.revert(&["a.txt"], Yours::Ask).unwrap();
    assert_eq!(asked, Answer::Work(A::Yours(vec!["a.txt".into()])));
    // Without the lines of the person, there is nothing to ask about.
    t.revert(&["a.txt"], Yours::Overwrite).unwrap();
    t.tool(2, || t.work.write("a.txt", "agent again\n"));
    assert!(!t.changes()[0].yours);
    t.revert(&["a.txt"], Yours::Ask).unwrap();
    assert_eq!(t.work.read("a.txt"), "one\n");
}

#[test]
fn an_old_checkpoint_does_not_take_what_the_person_did_before_the_chat() {
    let t = Try::new(&[("a.txt", "one\n"), ("b.txt", "one\n")]);
    t.tool(1, || t.work.write("b.txt", "agent\n"));
    t.work.write("a.txt", "me\n");
    t.tool(4, || t.work.write("b.txt", "agent 2\n"));
    t.tool(4, || t.work.write("a.txt", "me\nagent\n"));
    let first = t.points().remove(0);
    let asked = t.restore(&first, Yours::Ask).unwrap();
    assert_eq!(asked, Answer::Work(A::Yours(vec!["a.txt".into()])));
}

/// A copy for the chat, in a repository where commits have an author.
fn copy(t: &Try) -> std::path::PathBuf {
    repository(t);
    set(t, "user.name", "T");
    set(t, "user.email", "t@example.com");
    new_worktree(t.desk.inner(), t.work.path(), CHAT).unwrap()
}

fn bring_back(t: &Try, path: &std::path::Path) -> Result<Answer, String> {
    t.order(Command::BringBack {
        path: path.to_string_lossy().into(),
        message: "Tidy up".into(),
    })
}

fn incoming(t: &Try, path: &std::path::Path) -> novifex_wire::work::Incoming {
    let path = path.to_string_lossy().into();
    match t.order(Command::Incoming { path }) {
        Ok(Answer::Work(A::Incoming(incoming))) => incoming,
        other => panic!("{other:?}"),
    }
}

/// Everything in the original folder that a merge could touch.
fn state(t: &Try) -> (String, String, Vec<(String, Vec<u8>)>) {
    let mut files: Vec<_> = std::fs::read_dir(t.work.path())
        .unwrap()
        .flatten()
        .filter(|f| f.path().is_file())
        .map(|f| (f.file_name().display().to_string(), std::fs::read(f.path())))
        .map(|(name, bytes)| (name, bytes.unwrap_or_default()))
        .collect();
    files.sort();
    let head = git(t.work.path(), "rev-parse HEAD");
    (head, git(t.work.path(), "status --porcelain"), files)
}

#[test]
fn work_comes_back_from_a_copy_with_and_without_a_commit() {
    let t = Try::new(&[
        ("a.txt", "one\ntwo\nthree\n"),
        ("b.txt", "b\n"),
        ("c.txt", "c\n"),
    ]);
    let path = copy(&t);
    assert_eq!(incoming(&t, &path).files, []);
    let write = |name: &str, text: &str| std::fs::write(path.join(name), text).unwrap();
    write("a.txt", "one\ntwo\n3\n");
    git(&path, "commit -q -a -m second");
    write("new.txt", "1\n2\n");
    std::fs::remove_file(path.join("b.txt")).unwrap();
    // The person went on too, and has open changes in another file.
    t.work.write("a.txt", "1\ntwo\nthree\n");
    git(t.work.path(), "commit -q -a -m mine");
    t.work.write("c.txt", "mine\n");

    let look = incoming(&t, &path);
    let files: Vec<_> = look
        .files
        .iter()
        .map(|f| (&*f.path, f.added, f.removed))
        .collect();
    assert_eq!(files, [("a.txt", 1, 1), ("b.txt", 0, 1), ("new.txt", 2, 0)]);
    assert_eq!((look.into.as_str(), look.open), ("main", true));
    assert!(look.blocked.is_empty(), "{:?}", look.blocked);
    assert_eq!(bring_back(&t, &path), Ok(Answer::Nothing));
    assert_eq!(t.work.read("a.txt").replace('\r', ""), "1\ntwo\n3\n");
    assert!(t.has("new.txt") && !t.has("b.txt"));
    assert_eq!(git(t.work.path(), "status --porcelain"), " M c.txt\n");
    assert_eq!(incoming(&t, &path).files, []);
    let log = git(&path, "log -1 --format=%s");
    assert_eq!(log.trim(), "Tidy up");
}

#[test]
fn a_conflict_leaves_the_original_folder_as_it_was() {
    let t = Try::new(&[("a.txt", "one\n"), ("b.txt", "b\n")]);
    let path = copy(&t);
    std::fs::write(path.join("a.txt"), "copy\n").unwrap();
    std::fs::write(path.join("new.txt"), "new\n").unwrap();
    t.work.write("a.txt", "mine\n");
    git(t.work.path(), "commit -q -a -m mine");
    t.work.write("b.txt", "not committed\n");
    t.work.write("other.txt", "unknown to git\n");
    let before = state(&t);
    let both = Answer::Work(A::InTheWay(vec!["a.txt".into()]));
    assert_eq!(bring_back(&t, &path), Ok(both));
    assert_eq!(state(&t), before);
    // A merge of the person is not ours to end.
    git(t.work.path(), "stash -q");
    let merge = std::process::Command::new("git")
        .args(["merge", "-q", "novifex/chat1"])
        .current_dir(t.work.path())
        .output();
    assert!(!merge.unwrap().status.success());
    let before = state(&t);
    let refused = bring_back(&t, &path).unwrap_err();
    assert!(refused.contains("Another merge"), "{refused}");
    assert_eq!(state(&t), before);
}

#[test]
fn open_changes_in_the_same_files_are_never_merged_over() {
    let t = Try::new(&[("a.txt", "one\n"), (".gitignore", "*.log\n")]);
    let path = copy(&t);
    let write = |name: &str| std::fs::write(path.join(name), "copy\n").unwrap();
    ["a.txt", "new.txt", "x.log"].iter().for_each(|n| write(n));
    git(&path, "add -f x.log");
    t.work.write("a.txt", "not committed\n");
    t.work.write("new.txt", "mine\n");
    // Git itself would write over an ignored file.
    t.work.write("x.log", "mine\n");
    let before = state(&t);
    let blocked: Vec<String> = ["a.txt", "new.txt", "x.log"].map(Into::into).into();
    let look = incoming(&t, &path);
    assert_eq!((look.blocked, look.staged), (blocked.clone(), vec![]));
    assert_eq!(
        bring_back(&t, &path),
        Ok(Answer::Work(A::InTheWay(blocked)))
    );
    assert_eq!(state(&t), before);
    assert!(
        incoming(&t, &path).open,
        "nothing was committed for nothing"
    );
}

#[test]
fn a_tag_with_the_name_of_the_branch_does_not_mislead() {
    let t = Try::new(&[("a.txt", "one\n")]);
    repository(&t);
    git(t.work.path(), "tag main");
    t.work.write("later.txt", "later\n");
    git(t.work.path(), "add .");
    git(t.work.path(), "commit -q -m second");
    let path = new_worktree(t.desk.inner(), t.work.path(), CHAT).unwrap();
    std::fs::write(path.join("new.txt"), "copy\n").unwrap();
    let look = incoming(&t, &path);
    let files: Vec<_> = look.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!((look.into.as_str(), files), ("main", vec!["new.txt"]));
}

/// Git stops half-way then, with some files already written.
#[cfg(windows)]
#[test]
fn a_file_that_a_program_holds_does_not_leave_half_a_merge() {
    use std::os::windows::fs::OpenOptionsExt;
    let t = Try::new(&[("a.txt", "one\n"), ("m.txt", "one\n"), ("z.txt", "one\n")]);
    let path = copy(&t);
    let write = |name: &str| std::fs::write(path.join(name), "copy\n").unwrap();
    let names = ["a.txt", "extra.txt", "m.txt", "z.txt"];
    names.iter().for_each(|n| write(n));
    for own_commit in [false, true] {
        if own_commit {
            t.work.write("mine.txt", "mine\n");
            git(t.work.path(), "add .");
            git(t.work.path(), "commit -q -m mine");
        }
        let before = state(&t);
        let held = std::fs::File::options()
            .read(true)
            .share_mode(1)
            .open(t.work.path().join("m.txt"))
            .unwrap();
        let why = bring_back(&t, &path).unwrap_err();
        assert!(why.starts_with("Git says"), "{why}");
        drop(held);
        assert_eq!(state(&t), before);
    }
    assert_eq!(bring_back(&t, &path), Ok(Answer::Nothing));
    assert_eq!(t.work.read("m.txt").trim(), "copy");
}

#[test]
fn ignored_files_are_named_before_they_go() {
    let t = Try::new(&[("a.txt", "one\n"), (".gitignore", ".env\nout/\n")]);
    let path = copy(&t);
    std::fs::create_dir(path.join("out")).unwrap();
    std::fs::write(path.join("out/o.txt"), "o").unwrap();
    std::fs::write(path.join(".env"), "KEY=1").unwrap();
    let tree = worktrees(&t).unwrap().remove(0);
    assert_eq!(
        (tree.changed, tree.ignored),
        (false, vec![".env".into(), "out/".into()])
    );
    let remove = |force| {
        t.order(Command::RemoveWorktree {
            path: path.to_string_lossy().into(),
            force,
        })
    };
    assert!(remove(false).unwrap_err().contains("not committed"));
    assert!(path.join(".env").exists());
    remove(true).unwrap();
    assert!(!path.exists());
}

mod pictures;

fn besides(t: &Try) -> (usize, Vec<String>) {
    match t.order(Command::Besides { chat: CHAT.into() }) {
        Ok(Answer::Work(A::Besides { rest, aside })) => (rest, aside),
        other => panic!("{other:?}"),
    }
}

#[test]
fn small_files_that_git_ignores_come_back_and_folders_of_them_are_named() {
    let t = Try::new(&[
        (".gitignore", ".env\n*.db\ndist/\n"),
        (".env", "KEY=mine\n"),
        ("api/.env", "KEY=api\n"),
        ("dist/out.js", "old\n"),
        ("node_modules/x/index.js", "old\n"),
    ]);
    let large = vec![0; (1 << 20) + 1];
    t.bytes("large.db", &large);
    a_moment();
    t.tool(1, || {
        t.work.write(".env", "KEY=other\n");
        t.delete("api/.env");
        t.bytes("large.db", &large[1..]);
        t.work.write("dist/out.js", "new\n");
        t.work.write("node_modules/x/index.js", "new\n");
    });
    assert_eq!(
        t.seen(),
        [
            change(".env", "changed", None),
            change("api/.env", "removed", None),
            change("large.db", "changed", Some("unkept")),
        ]
    );
    assert_eq!(besides(&t), (0, vec!["dist".into(), "node_modules".into()]));
    t.revert(&[".env", "api/.env", "large.db"], Yours::Ask)
        .unwrap();
    assert_eq!(t.work.read(".env"), "KEY=mine\n");
    assert_eq!(t.work.read("api/.env"), "KEY=api\n");
    assert_eq!(t.seen(), [change("large.db", "changed", Some("unkept"))]);
}

#[test]
fn a_checkpoint_that_knows_nothing_of_ignored_files_deletes_none() {
    let t = Try::new(&[(".gitignore", ".env\n"), (".env", "KEY=mine\n")]);
    t.tool(1, || t.work.write("a.txt", "a\n"));
    let point = t.points().remove(0);
    // As it was written before the app looked at them.
    let shelf = Shelf::open(t.home.path()).unwrap();
    let mut list = shelf.list(CHAT, &point.id).unwrap();
    assert!(list.files.remove(".env").is_some() && list.all);
    list.all = false;
    shelf.save_list(CHAT, &point.id, &list).unwrap();
    drop(shelf);
    t.tool(3, || t.work.write(".env", "KEY=other\n"));
    let said = t.restore(&point, Yours::Ask).unwrap();
    assert!(!t.has("a.txt"), "{said:?}");
    assert_eq!(t.work.read(".env"), "KEY=mine\n");
}

#[test]
fn files_that_a_crash_kept_from_coming_back_are_counted_and_come_back_later() {
    let t = Try::new(&[("a.txt", "a\n"), ("b.txt", "b\n"), ("c.txt", "c\n")]);
    t.tool(1, || {
        for name in ["a.txt", "b.txt", "c.txt"] {
            t.work.write(name, "new\n");
        }
    });
    // The program ended after the first file, in the middle of the second one.
    let shelf = Shelf::open(t.home.path()).unwrap();
    let mut book = shelf.book(CHAT).unwrap();
    let files = book.files.iter();
    let files = files.map(|(path, track)| (path.clone(), track.was.clone(), u64::MAX));
    let files = files.collect();
    book.rest = Some(Rest { by: 1234, files });
    shelf.save(CHAT, &book).unwrap();
    drop(shelf);
    t.work.write("a.txt", "a\n");
    t.work.write("b.txt.1234.tmp", "");

    assert_eq!(besides(&t).0, 2);
    assert!(!t.has("b.txt.1234.tmp"));
    let left = [
        change("b.txt", "changed", None),
        change("c.txt", "changed", None),
    ];
    assert_eq!(t.seen(), left);
    // Whoever brings one back in another way is not told that it is missing.
    t.work.write("c.txt", "c\n");
    assert_eq!(besides(&t).0, 1);
    t.work.write("c.txt", "new\n");
    // Whatever the person decides about a file counts.
    let paths = vec!["b.txt".into()];
    t.order(Command::Keep {
        chat: CHAT.into(),
        paths,
    })
    .unwrap();
    assert_eq!(besides(&t).0, 1);
    let finish = Command::Finish {
        chat: CHAT.into(),
        yours: Yours::Ask,
    };
    assert_eq!(t.order(finish).unwrap(), Answer::Nothing);
    assert_eq!((t.seen(), besides(&t).0), (vec![], 0));
    assert_eq!(t.work.read("b.txt"), "new\n");
    assert_eq!(t.work.read("c.txt"), "c\n");
}

#[test]
fn a_file_that_was_only_not_looked_at_before_is_not_new() {
    let t = Try::new(&[
        (".gitignore", ".env\n*.log\nold/\n"),
        (".env", "KEY=mine\n"),
        ("old/a.txt", "mine\n"),
    ]);
    let logs: Vec<String> = (0..=MOST).map(|n| format!("logs/{n}.log")).collect();
    logs.iter().for_each(|name| t.work.write(name, ""));
    a_moment();
    // Too many files that git ignores, so nobody can tell how `.env` was. The person hears where that is so.
    t.tool(1, || t.work.write(".env", "KEY=other\n"));
    assert_eq!(t.seen(), []);
    let aside = [".", "logs", "old"].map(String::from);
    assert_eq!(besides(&t), (0, aside.into()));
    t.tool(3, || {
        std::fs::remove_dir_all(t.work.path().join("logs")).unwrap();
        t.work.write(".env", "KEY=third\n");
    });
    assert_eq!(t.seen(), []);
    // The same for a folder that git no longer ignores.
    a_moment();
    t.tool(5, || {
        t.work.write(".gitignore", ".env\n");
        t.work.write("old/a.txt", "other\n");
        t.work.write("old/b.txt", "new\n");
    });
    assert_eq!(
        t.seen(),
        [
            change(".gitignore", "changed", None),
            change("old/b.txt", "added", None),
        ]
    );
}

#[test]
fn the_screens_hear_of_a_folder_that_nobody_looked_into() {
    let t = Try::new(&[(".gitignore", "dist/\n")]);
    let told = || {
        let mut events = t.events.try_iter();
        events.any(|e| matches!(e, Event::Changed { .. }))
    };
    t.tool(1, || t.work.write("dist/out.js", "new\n"));
    assert!(told());
    assert_eq!(besides(&t).1, ["dist"]);
    t.tool(3, || t.work.write("dist/out.js", "newer\n"));
    assert!(!told());
}
