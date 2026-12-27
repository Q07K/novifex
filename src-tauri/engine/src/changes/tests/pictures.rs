//! Files that are not text, large ones, and those that git ignores.

use super::*;
use novifex_wire::chat::{self, Command as C, State, Verdict};

const OLD: &[u8] = &[137, b'P', b'N', b'G', 0, 1];
const NEW: &[u8] = &[137, b'P', b'N', b'G', 0, 2, 2];

impl Try {
    fn is(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.work.path().join(name)).unwrap()
    }

    /// Lets a prepared model call these tools and answers every question with yes. Returns the chat and the questions.
    fn run(&self, calls: Vec<(&'static str, serde_json::Value)>) -> (String, Vec<chat::Ask>) {
        let model = FakeModel::new(32768, vec![Say::Calls(calls), Say::Text("Done.")]);
        let start = chat::Start {
            folder: self.work.path().to_string_lossy().into(),
            text: "Go".into(),
            server: Some(model.address.clone()),
            ..Default::default()
        };
        let order = |command| self.desk.order(novifex_wire::Command::Chat(command));
        let Ok(Answer::Chat(chat::Answer::Started { chat })) = order(C::Start(start)) else {
            panic!()
        };
        let mut asked = Vec::new();
        loop {
            match self.events.recv_timeout(Duration::from_secs(20)).unwrap() {
                Event::Chat(chat::Event::Ask(ask)) => {
                    let (verdict, note) = (Verdict::Once, String::new());
                    let id = ask.id.clone();
                    asked.push(ask);
                    let decide = C::Decide {
                        ask: id,
                        verdict,
                        note,
                    };
                    order(decide).unwrap();
                }
                Event::Chat(chat::Event::Card(card)) if card.state == State::Idle => {
                    return (chat, asked);
                }
                _ => {}
            }
        }
    }

    fn undo(&self, chat: &str, path: &str) {
        let revert = Command::Revert {
            chat: chat.into(),
            paths: vec![path.into()],
            yours: Yours::Ask,
        };
        assert_eq!(self.order(revert), Ok(Answer::Nothing));
    }
}

#[test]
fn a_picture_comes_back_like_text() {
    let t = Try::new(&[]);
    t.bytes("a.png", OLD);
    t.bytes("gone.png", OLD);
    t.tool(1, || {
        t.bytes("a.png", NEW);
        t.delete("gone.png");
        t.bytes("new.png", NEW);
    });
    let seen = [
        change("a.png", "changed", Some("binary")),
        change("gone.png", "removed", Some("binary")),
        change("new.png", "added", Some("binary")),
    ];
    assert_eq!(t.seen(), seen);
    t.revert(&["a.png", "gone.png", "new.png"], Yours::Ask)
        .unwrap();
    assert_eq!((t.is("a.png"), t.is("gone.png")), (OLD.into(), OLD.into()));
    assert!(!t.has("new.png"));
    t.restore(&t.points()[1], Yours::Ask).unwrap();
    assert_eq!((t.is("a.png"), t.is("new.png")), (NEW.into(), NEW.into()));
    assert_eq!(t.notices(), [""; 0]);
}

/// The tools name the file, so a copy is kept also where a look at the folder would leave it out.
#[test]
fn a_tool_can_be_taken_back_whatever_it_wrote_over() {
    let t = Try::new(&[(".gitignore", "out/\n"), ("out/a.txt", "old\n")]);
    t.bytes("a.png", OLD);
    let (chat, asked) = t.run(vec![
        ("write", json!({"path": "a.png", "content": "new"})),
        ("write", json!({"path": "out/a.txt", "content": "new"})),
        ("write", json!({"path": "out/b.txt", "content": "new"})),
    ]);
    assert_eq!(asked, []);
    assert_eq!(t.is("a.png"), b"new");
    for path in ["a.png", "out/a.txt", "out/b.txt"] {
        t.undo(&chat, path);
    }
    assert_eq!(t.is("a.png"), OLD);
    assert_eq!(t.work.read("out/a.txt"), "old\n");
    assert!(!t.has("out/b.txt"));
}

#[test]
fn a_file_that_is_too_large_to_keep_is_asked_about() {
    let t = Try::new(&[]);
    let huge = std::fs::File::create(t.work.path().join("a.bin")).unwrap();
    huge.set_len(shelf::LARGEST + 1).unwrap();
    drop(huge);
    let (_, asked) = t.run(vec![
        ("write", json!({"path": "b.txt", "content": "new"})),
        ("write", json!({"path": "a.bin", "content": "new"})),
    ]);
    assert_eq!(asked.len(), 1);
    assert!(asked[0].why.contains("too large"), "{}", asked[0].why);
}

#[test]
fn a_file_that_is_ignored_later_is_not_deleted_by_an_older_checkpoint() {
    let t = Try::new(&[("a.log", "log\n"), ("b.txt", "one\n")]);
    t.tool(1, || t.work.write("a.log", "changed\n"));
    t.tool(1, || t.work.write(".gitignore", "*.log\n"));
    t.tool(4, || t.work.write("b.txt", "two\n"));
    t.restore(&t.points()[1], Yours::Ask).unwrap();
    assert_eq!(t.work.read("b.txt"), "one\n");
    assert_eq!(t.work.read("a.log"), "changed\n");
}

#[test]
fn the_oldest_copies_go_when_all_take_too_much_room() {
    let t = Try::new(&[("a.txt", "0\n")]);
    for n in 1..=4 {
        t.tool(n, || {
            t.bytes("a.png", &[0, n as u8, 0, 0, 0, 0, 0, 0, 0, 0]);
            t.work.write("a.txt", &format!("{n}\n"));
        });
    }
    let points = t.points();
    for (days, point) in points.iter().rev().enumerate() {
        let name = format!("points/chats/{CHAT}/{}.list", point.id);
        let list = t.home.path().join(name);
        let list = std::fs::File::options().write(true).open(list).unwrap();
        let day = Duration::from_secs(24 * 60 * 60);
        let at = std::time::SystemTime::now() - day * (days as u32 + 1);
        list.set_modified(at).unwrap();
    }
    let mut shelf = Shelf::open(t.home.path()).unwrap();
    shelf.most = 39;
    shelf.fresh = 1.into();
    shelf.sweep(&[]);
    drop(shelf);
    // Three quarters are two pictures: the one that is there now, and the one before message 4.
    let kept = std::fs::read_dir(t.home.path().join("points/data")).unwrap();
    let kept = kept.flat_map(|dir| std::fs::read_dir(dir.unwrap().path()).unwrap());
    assert_eq!(kept.count(), 2);
    t.restore(&points[3], Yours::Ask).unwrap();
    assert_eq!(t.is("a.png")[1], 3);
    // An older one is gone, but the texts are all there. The picture stays as it is.
    t.restore(&points[1], Yours::Ask).unwrap();
    assert_eq!((t.is("a.png")[1], t.work.read("a.txt")), (3, "1\n".into()));
    let said = t.notices().concat();
    assert!(said.contains("a.png (there is no copy of it)"), "{said}");
}

/// Nobody was asked about that file, because there is a copy of it.
#[test]
fn the_copy_of_the_file_that_a_tool_writes_next_stays() {
    let t = Try::new(&[]);
    for name in ["a.png", "b.png", "c.png"] {
        t.bytes(name, format!("\0{name}").as_bytes());
    }
    let mut shelf = Shelf::open(t.home.path()).unwrap();
    let list = shelf.look(&Folder::open(t.work.path()).unwrap()).unwrap();
    shelf.most = 10;
    let next = &list.files["c.png"];
    shelf.sweep(&[next.hash.unwrap()]);
    assert_eq!(shelf.content(next).unwrap(), b"\0c.png");
    assert_eq!(shelf.content(&list.files["b.png"]), None);
}

/// Nobody looks at all files then, but a tool says which one it writes.
#[test]
fn a_tool_can_be_taken_back_where_there_are_too_many_files() {
    let t = Try::new(&[("b.txt", "b\n"), ("c.txt", "c\n")]);
    t.bytes("a.png", OLD);
    (0..shelf::MOST).for_each(|n| t.work.write(&format!("many/{n}"), ""));
    let begin = |line, name: &str| {
        point(t.desk.inner(), CHAT, line, &[name.into()]).unwrap();
        t.work.write(name, "new\n");
    };
    let write = |line, name: &str| {
        begin(line, name);
        settle(t.desk.inner(), CHAT, &By::Tool(vec![name.into()])).unwrap();
    };
    write(1, "a.png");
    write(2, "new.txt");
    write(3, "b.txt");
    let all = ["a.png", "b.txt", "new.txt"];
    let paths = || t.seen().into_iter().map(|(path, ..)| path);
    assert!(paths().eq(all), "{:?}", t.seen());
    t.revert(&all, Yours::Ask).unwrap();
    assert_eq!((t.is("a.png"), t.is("b.txt")), (OLD.into(), b"b\n".into()));
    assert!(!t.has("new.txt"));
    // Reading all of them before every change would take minutes.
    let shelf = Shelf::open(t.home.path()).unwrap();
    let folder = Folder::open(t.work.path()).unwrap();
    assert!(shelf.look(&folder).unwrap().part);
    assert_eq!(shelf.read.load(std::sync::atomic::Ordering::Relaxed), 0);
    drop(shelf);
    // What a command changes would go unnoticed, so the person has to hear that there is no checkpoint.
    let why = point(t.desk.inner(), CHAT, 4, &[]).unwrap_err();
    assert!(why.contains("more than"), "{why}");

    write(5, "b.txt");
    // The program ended in the middle of this, and then the folder became smaller. The files that are seen only now are
    // neither new nor were they missing before.
    begin(6, "a.png");
    std::fs::remove_dir_all(t.work.path().join("many")).unwrap();
    assert!(paths().eq(["a.png", "b.txt"]), "{:?}", t.seen());
    t.restore(&t.points()[0], Yours::Overwrite).unwrap();
    assert_eq!((t.is("a.png"), t.is("b.txt")), (OLD.into(), b"b\n".into()));
}
