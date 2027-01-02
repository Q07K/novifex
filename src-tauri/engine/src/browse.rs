//! Lets the person look at the files of a folder. Nothing outside is opened, whatever a link says, and nothing is written.

use crate::changes;
use crate::desk::Inner;
use crate::exec::{Folder, Place, with_slashes};
use novifex_model::base64;
use novifex_wire::Answer;
use novifex_wire::files::{
    Answer as Said, Command, Content, Entry, Hit, Known, Listing, Piece, What,
};
use std::fs::Metadata;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::{Duration, Instant, UNIX_EPOCH};

const ENTRIES: usize = 2000;
const FOUND: usize = 200;
const HITS: usize = 500;
const PATHS: usize = 300;
/// The beginning of a long text is enough to see what it is.
const TEXT: usize = 1 << 20;
pub const PICTURE: u64 = 32 << 20;
/// Of a film or a sound at once. Other answers wait behind it.
const PIECE: u64 = 4 << 20;
/// Larger files hold data, and nobody searches in those.
const SEARCHED: u64 = 2 << 20;
/// Characters of a line around a hit.
const AROUND: usize = 300;
/// The person waits for it.
const PATIENCE: Duration = Duration::from_secs(8);

pub fn order(desk: &Inner, command: Command) -> Result<Answer, String> {
    let open = |folder: &str| Folder::open(folder.as_ref());
    Ok(Answer::Files(match command {
        Command::List { folder, paths } => {
            let folder = open(&folder)?;
            let paths = paths.into_iter().take(PATHS);
            Said::Listed(paths.map(|path| list(&folder, path)).collect())
        }
        Command::Read { folder, path } => Said::Content(read(&open(&folder)?, &path)?),
        Command::Piece { folder, path, from } => Said::Piece(piece(&open(&folder)?, &path, from)?),
        Command::Find { folder, words } => Said::Found(find(&open(&folder)?, &words)),
        Command::Search { folder, text } => search(&open(&folder)?, &text)?,
        Command::Known { folder, paths } => {
            let folder = open(&folder)?;
            let paths = paths.iter().take(PATHS);
            Said::Known(paths.map(|path| known(&folder, path)).collect())
        }
        Command::Marks { folder } => {
            Said::Marks(changes::marks(desk, open(&folder)?.root()).unwrap_or_default())
        }
    }))
}

/// The place of a path that is in the folder. "" is the folder itself.
fn inside(folder: &Folder, path: &str) -> Result<Place, String> {
    let place = folder.place(path)?;
    if !place.inside {
        return Err(format!("{} is outside the folder.", place.shown));
    }
    Ok(place)
}

fn time(about: &Metadata) -> u64 {
    let since = about.modified().ok();
    let since = since.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |time| time.as_millis() as u64)
}

fn list(folder: &Folder, path: String) -> Listing {
    match entries(folder, &path) {
        Ok(mut entries) => {
            let more = entries.len() > ENTRIES;
            entries.truncate(ENTRIES);
            Listing {
                path,
                entries,
                more,
                why: String::new(),
            }
        }
        Err(why) => Listing {
            path,
            why,
            ..Listing::default()
        },
    }
}

fn entries(folder: &Folder, path: &str) -> Result<Vec<Entry>, String> {
    let place = inside(folder, path)?;
    let names = std::fs::read_dir(&place.full).map_err(|why| cannot(&place, &why))?;
    let seen = folder
        .walk(&place.full, |_| true)
        .max_depth(Some(1))
        .build();
    let seen: std::collections::HashSet<_> = seen
        .flatten()
        .map(|entry| entry.file_name().to_os_string())
        .collect();
    let mut entries: Vec<Entry> = names
        .flatten()
        .filter(|entry| entry.file_name() != ".git")
        .map(|entry| {
            // A link is only followed if it stays inside. Looking at one can already call another computer.
            let is_link = entry.file_type().is_ok_and(|kind| kind.is_symlink());
            let about = if is_link {
                let goal = inside(folder, &entry.path().to_string_lossy()).ok();
                goal.and_then(|goal| goal.full.metadata().ok())
            } else {
                entry.metadata().ok()
            };
            Entry {
                ignored: !seen.contains(&entry.file_name()),
                name: entry.file_name().to_string_lossy().into(),
                folder: about.as_ref().is_some_and(Metadata::is_dir),
                size: about.as_ref().map_or(0, Metadata::len),
                changed: about.as_ref().map_or(0, time),
            }
        })
        .collect();
    entries.sort_by_cached_key(|e| (!e.folder, e.name.to_lowercase(), e.name.clone()));
    Ok(entries)
}

fn cannot(place: &Place, why: &std::io::Error) -> String {
    match why.kind() {
        std::io::ErrorKind::NotFound => format!("There is no {} any more.", place.shown),
        _ => format!("Cannot open {}: {why}", place.shown),
    }
}

fn read(folder: &Folder, path: &str) -> Result<Content, String> {
    let place = inside(folder, path)?;
    let failed = |why: std::io::Error| cannot(&place, &why);
    let about = place.full.metadata().map_err(failed)?;
    if about.is_dir() {
        return Err(format!("{} is a folder.", place.shown));
    }
    let mut file = std::fs::File::open(&place.full).map_err(failed)?;
    let mut bytes = Vec::new();
    let mut start = file.by_ref().take(TEXT as u64 + 1);
    start.read_to_end(&mut bytes).map_err(failed)?;
    let what = match picture(&bytes, about.len()) {
        Some(_) if about.len() > PICTURE => What::Other,
        Some(kind) => {
            let mut rest = file.take(PICTURE);
            rest.read_to_end(&mut bytes).map_err(failed)?;
            What::Picture {
                base64: base64(&bytes),
                kind: kind.into(),
            }
        }
        None => match media(&bytes) {
            Some(kind) => What::Media { kind: kind.into() },
            None => text(bytes),
        },
    };
    Ok(Content {
        size: about.len(),
        changed: time(&about),
        path: place.shown,
        what,
    })
}

fn piece(folder: &Folder, path: &str, from: u64) -> Result<Piece, String> {
    let place = inside(folder, path)?;
    let failed = |why: std::io::Error| cannot(&place, &why);
    let mut file = std::fs::File::open(&place.full).map_err(failed)?;
    let about = file.metadata().map_err(failed)?;
    file.seek(SeekFrom::Start(from)).map_err(failed)?;
    let mut bytes = Vec::new();
    file.take(PIECE).read_to_end(&mut bytes).map_err(failed)?;
    Ok(Piece {
        base64: base64(&bytes),
        size: about.len(),
        changed: time(&about),
    })
}

/// The kind of the picture in this file, or None if it holds something else.
pub fn picture_in(path: &Path) -> Option<&'static str> {
    let file = std::fs::File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    let mut start = Vec::new();
    file.take(32).read_to_end(&mut start).ok()?;
    picture(&start, size)
}

/// The kind of a picture that a browser can show, by how the file begins.
fn picture(bytes: &[u8], size: u64) -> Option<&'static str> {
    let at = |from: usize, part: &[u8]| bytes.get(from..).is_some_and(|b| b.starts_with(part));
    // A text can begin with BM, too. A bitmap has its own size next.
    let is_bitmap = || {
        let own = bytes.get(2..6).and_then(|b| b.try_into().ok());
        own.is_some_and(|own| u64::from(u32::from_le_bytes(own)) == size)
    };
    Some(match () {
        () if at(0, b"\x89PNG\r\n\x1a\n") => "image/png",
        () if at(0, b"\xff\xd8\xff") => "image/jpeg",
        () if at(0, b"GIF87a") || at(0, b"GIF89a") => "image/gif",
        () if at(0, b"RIFF") && at(8, b"WEBP") => "image/webp",
        () if at(4, b"ftypavif") || at(4, b"ftypavis") => "image/avif",
        () if at(0, b"\0\0\x01\0") => "image/x-icon",
        () if at(0, b"BM") && is_bitmap() => "image/bmp",
        () => return None,
    })
}

/// The kind of a film or a sound that a browser may be able to play, by how the file begins.
fn media(bytes: &[u8]) -> Option<&'static str> {
    let at = |from: usize, part: &[u8]| bytes.get(from..).is_some_and(|b| b.starts_with(part));
    // Pictures of the HEIF family begin like a film.
    let is_picture = || {
        let brands: [&[u8]; 6] = [b"heic", b"heix", b"heim", b"heis", b"mif1", b"msf1"];
        brands.iter().any(|brand| at(8, brand))
    };
    // A sound without a header starts with the first frame. What follows these bits must be a rate that there is.
    let frame =
        |mask: u8, sign: u8| at(0, b"\xff") && bytes.get(1).is_some_and(|b| b & mask == sign);
    let has_rate = || {
        bytes
            .get(2)
            .is_some_and(|b| !matches!(b >> 4, 0 | 15) && b & 0x0c != 0x0c)
    };
    Some(match () {
        () if at(4, b"ftypM4A") || at(4, b"ftypM4B") => "audio/mp4",
        () if at(0, b"\0") && at(4, b"ftyp") && !is_picture() => "video/mp4",
        // Matroska begins like this, too. The name of the kind stands near the start.
        () if at(0, b"\x1a\x45\xdf\xa3") => {
            let start = &bytes[..bytes.len().min(64)];
            if start.windows(4).any(|part| part == b"webm") {
                "video/webm"
            } else {
                "video/x-matroska"
            }
        }
        () if at(0, b"ID3") && bytes.get(3).is_some_and(|b| (2..=4).contains(b)) => "audio/mpeg",
        () if frame(0xe6, 0xe2) && has_rate() => "audio/mpeg",
        () if frame(0xf6, 0xf0) => "audio/aac",
        () if at(0, b"RIFF") && at(8, b"WAVE") => "audio/wav",
        () if at(0, b"OggS") => "audio/ogg",
        () if at(0, b"fLaC") => "audio/flac",
        () => return None,
    })
}

fn text(mut bytes: Vec<u8>) -> What {
    let cut = bytes.len() > TEXT;
    if bytes.starts_with(b"\xef\xbb\xbf") {
        bytes.drain(..3);
    }
    if bytes.contains(&0) {
        return What::Other;
    }
    if cut {
        let end = bytes.iter().rposition(|b| *b == b'\n').map(|n| n + 1);
        // One line without an end: a letter may be cut in two.
        let whole = || match std::str::from_utf8(&bytes) {
            Err(why) if why.error_len().is_none() => why.valid_up_to(),
            _ => bytes.len(),
        };
        let end = end.unwrap_or_else(whole);
        bytes.truncate(end);
    }
    match String::from_utf8(bytes) {
        Ok(text) => What::Text { text, cut },
        Err(_) => What::Other,
    }
}

/// The files that git does not ignore, with the paths as we show them.
fn files(folder: &Folder) -> impl Iterator<Item = (ignore::DirEntry, String)> {
    let mut walk = folder.walk(folder.root(), |entry| entry.file_name() != ".git");
    walk.sort_by_file_name(Ord::cmp);
    let root = folder.root().to_path_buf();
    let is_file = |entry: &ignore::DirEntry| entry.file_type().is_some_and(|kind| kind.is_file());
    walk.build().flatten().filter(is_file).map(move |entry| {
        let path = shown(entry.path(), &root);
        (entry, path)
    })
}

fn shown(path: &Path, root: &Path) -> String {
    with_slashes(path.strip_prefix(root).unwrap_or(path))
}

fn find(folder: &Folder, words: &str) -> Vec<String> {
    let words = words.replace('\\', "/").to_lowercase();
    let words: Vec<&str> = words.split_whitespace().collect();
    let Some(first) = words.first() else {
        return Vec::new();
    };
    let since = Instant::now();
    let mut found = Vec::new();
    for (_, path) in files(folder).take_while(|_| since.elapsed() < PATIENCE) {
        let low = path.to_lowercase();
        if !words.iter().all(|word| low.contains(word)) {
            continue;
        }
        let name = low.rsplit('/').next().unwrap_or(&low);
        let place = match () {
            () if name.starts_with(first) => 0,
            () if words.iter().all(|word| name.contains(word)) => 1,
            () => 2,
        };
        found.push((place, path.matches('/').count(), path));
    }
    found.sort();
    let paths = found.into_iter().map(|(_, _, path)| path);
    paths.take(FOUND).collect()
}

fn search(folder: &Folder, text: &str) -> Result<Said, String> {
    let (mut hits, mut more) = (Vec::new(), false);
    if text.trim().is_empty() {
        return Ok(Said::Hits { hits, more });
    }
    let pattern = regex::RegexBuilder::new(&regex::escape(text))
        .case_insensitive(true)
        .build()
        .map_err(|_| "This text is too long to search for.")?;
    let since = Instant::now();
    'all: for (entry, path) in files(folder) {
        if since.elapsed() > PATIENCE {
            more = true;
            break;
        }
        if entry.metadata().is_ok_and(|about| about.len() > SEARCHED) {
            continue;
        }
        let bytes = std::fs::read(entry.path()).unwrap_or_default();
        let Ok(file) = std::str::from_utf8(&bytes) else {
            continue;
        };
        if file.contains('\0') || !pattern.is_match(file) {
            continue;
        }
        for (n, line) in file.lines().enumerate() {
            let Some(at) = pattern.find(line) else {
                continue;
            };
            if hits.len() == HITS {
                more = true;
                break 'all;
            }
            hits.push(hit(path.clone(), n + 1, line, at.range()));
        }
    }
    Ok(Said::Hits { hits, more })
}

fn hit(path: String, line: usize, whole: &str, at: std::ops::Range<usize>) -> Hit {
    let mut start = 0;
    if whole.len() > AROUND {
        start = whole.floor_char_boundary(at.start.saturating_sub(AROUND / 4));
    }
    let end = whole.floor_char_boundary((start + AROUND).max(at.end));
    let units = |to: usize| whole[start..to].encode_utf16().count();
    Hit {
        path,
        line,
        text: whole[start..end].into(),
        from: units(at.start),
        to: units(at.end),
    }
}

fn known(folder: &Folder, path: &str) -> Known {
    let about = |place: Place| {
        let about = place.full.metadata().ok()?;
        Some(Known {
            path: place.shown,
            folder: about.is_dir(),
            size: about.len(),
            changed: time(&about),
        })
    };
    let place = inside(folder, path).ok();
    place.and_then(about).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Temp, link};

    fn open(temp: &Temp) -> Folder {
        Folder::open(temp.path()).unwrap()
    }

    fn names(listing: &Listing) -> Vec<&str> {
        listing.entries.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn a_folder_shows_folders_first_and_says_what_git_ignores() {
        let temp = Temp::new();
        temp.write(".gitignore", "dist/\n*.log\n");
        temp.write("b.txt", "1234");
        temp.write("A.txt", "");
        temp.write("run.log", "");
        temp.write("src/main.rs", "");
        temp.write("dist/app.js", "");
        temp.write(".git/config", "");
        let all = list(&open(&temp), String::new());
        assert_eq!(
            names(&all),
            ["dist", "src", ".gitignore", "A.txt", "b.txt", "run.log"]
        );
        let ignored = all.entries.iter().filter(|e| e.ignored);
        let ignored: Vec<_> = ignored.map(|e| e.name.as_str()).collect();
        assert_eq!(ignored, ["dist", "run.log"]);
        let text = &all.entries[4];
        assert!(text.size == 4 && text.changed > 1_600_000_000_000 && !text.folder);
        assert!(!all.more && all.why.is_empty());
        assert_eq!(names(&list(&open(&temp), "src".into())), ["main.rs"]);
        let gone = list(&open(&temp), "nothing".into());
        assert!(gone.entries.is_empty() && gone.why.contains("no nothing"));
    }

    #[test]
    fn nothing_outside_is_opened() {
        let (temp, other) = (Temp::new(), Temp::new());
        other.write("secret.txt", "secret");
        temp.write("a.txt", "a");
        let folder = open(&temp);
        let outside = other.path().join("secret.txt").display().to_string();
        assert!(read(&folder, &outside).unwrap_err().contains("outside"));
        assert!(read(&folder, "../x").unwrap_err().contains("outside"));
        assert!(list(&folder, "..".into()).why.contains("outside"));
        assert_eq!(known(&folder, &outside), Known::default());
        if link(other.path(), &temp.path().join("way")) {
            assert!(read(&folder, "way/secret.txt").is_err());
            assert!(!list(&folder, "way".into()).why.is_empty());
            assert_eq!(known(&folder, "way/secret.txt"), Known::default());
            let all = list(&folder, String::new());
            let way = all.entries.iter().find(|e| e.name == "way").unwrap();
            assert!(!way.folder && way.size == 0);
            assert!(find(&folder, "secret").is_empty());
        }
    }

    #[test]
    fn text_comes_as_text_and_pictures_as_pictures() {
        let temp = Temp::new();
        let folder = open(&temp);
        let what = |name: &str, bytes: &[u8]| {
            std::fs::write(temp.path().join(name), bytes).unwrap();
            read(&folder, name).unwrap().what
        };
        let is = |text: &str, cut| What::Text {
            text: text.into(),
            cut,
        };
        assert_eq!(
            what("a.txt", "\u{feff}가\r\n".as_bytes()),
            is("가\r\n", false)
        );
        assert_eq!(what("a.svg", b"<svg/>"), is("<svg/>", false));
        assert_eq!(
            what("BMW.txt", b"BMW is a name"),
            is("BMW is a name", false)
        );
        assert_eq!(what("empty", b""), is("", false));
        assert_eq!(what("a.bin", b"a\0b"), What::Other);
        // Not UTF-8.
        assert_eq!(what("old.txt", b"\xb0\xa1"), What::Other);
        let png = b"\x89PNG\r\n\x1a\nrest";
        let kind = "image/png".into();
        let base64 = base64(png);
        assert_eq!(what("a.txt", png), What::Picture { base64, kind });
        let mut bitmap = b"BM\x0a\0\0\0\0\0\0\0".to_vec();
        assert!(matches!(what("a.bmp", &bitmap), What::Picture { .. }));
        bitmap.push(0);
        assert_eq!(what("a.bmp", &bitmap), What::Other);
        let large = [png.to_vec(), vec![7; TEXT * 2]].concat();
        let What::Picture { base64, .. } = what("large.png", &large) else {
            panic!("a picture is not cut");
        };
        assert_eq!(base64.len(), large.len().div_ceil(3) * 4);
    }

    #[test]
    fn a_film_and_a_sound_are_told_by_their_first_bytes() {
        let ogg = b"OggS\0\x02";
        for (start, kind) in [
            (&b"\0\0\0\x20ftypisom\0\0\x02\0"[..], "video/mp4"),
            (b"\0\0\0\x14ftypqt  \0\0\0\0", "video/mp4"),
            (b"\0\0\0\x20ftypM4A \0\0\0\0", "audio/mp4"),
            (b"\x1a\x45\xdf\xa3\x9f\x42\x82\x84webm", "video/webm"),
            (b"\x1a\x45\xdf\xa3\x42\x82\x88matroska", "video/x-matroska"),
            (b"ID3\x04\0\0", "audio/mpeg"),
            (b"\xff\xfb\x90\x64", "audio/mpeg"),
            (b"\xff\xf1\x50\x80", "audio/aac"),
            (b"RIFF\x24\0\0\0WAVEfmt ", "audio/wav"),
            (ogg, "audio/ogg"),
            (b"fLaC\0\0", "audio/flac"),
        ] {
            assert_eq!(media(start), Some(kind), "{start:?}");
        }
        // A picture, a text about tags, UTF-16, a frame with a rate that there is not, and AVI, which nothing plays.
        for start in [
            &b"\0\0\0\x18ftypheic"[..],
            b"ID3 tags are old",
            b"\xff\xfea\0",
            b"\xff\xfb\xf0\x64",
            b"RIFF\x24\0\0\0AVI ",
            b"\xff",
            b"",
        ] {
            assert_eq!(media(start), None, "{start:?}");
        }
        let temp = Temp::new();
        std::fs::write(temp.path().join("a.txt"), ogg).unwrap();
        let kind = "audio/ogg".into();
        assert_eq!(
            read(&open(&temp), "a.txt").unwrap().what,
            What::Media { kind }
        );
    }

    #[test]
    fn a_long_file_comes_in_pieces_and_none_from_outside() {
        let (temp, other) = (Temp::new(), Temp::new());
        let whole: Vec<u8> = (0..PIECE as usize + 5).map(|n| (n % 251) as u8).collect();
        std::fs::write(temp.path().join("a.mp4"), &whole).unwrap();
        let folder = open(&temp);
        let get = |from| piece(&folder, "a.mp4", from).unwrap();
        let (first, cut) = (get(0), PIECE as usize);
        assert_eq!(first.size, whole.len() as u64);
        assert_eq!(first.base64, base64(&whole[..cut]));
        assert_eq!(get(PIECE).base64, base64(&whole[cut..]));
        assert_eq!(
            get(first.size),
            Piece {
                base64: String::new(),
                ..first
            }
        );
        other.write("secret.mp4", "secret");
        let outside = other.path().join("secret.mp4").display().to_string();
        assert!(piece(&folder, &outside, 0).unwrap_err().contains("outside"));
        assert!(
            piece(&folder, "no.mp4", 0)
                .unwrap_err()
                .contains("no no.mp4")
        );
    }

    #[test]
    fn a_long_text_ends_with_a_whole_line_or_letter() {
        let temp = Temp::new();
        temp.write("lines.txt", &"가나다\n".repeat(TEXT / 8));
        temp.write("one.txt", &"가".repeat(TEXT / 2));
        for (name, end) in [("lines.txt", "가나다\n"), ("one.txt", "가")] {
            let What::Text { text, cut } = read(&open(&temp), name).unwrap().what else {
                panic!("{name} is a text");
            };
            assert!(cut && text.len() <= TEXT && text.ends_with(end), "{name}");
        }
    }

    #[test]
    fn names_are_found_by_words_and_the_nearest_come_first() {
        let temp = Temp::new();
        temp.write(".gitignore", "node_modules/\n");
        for path in [
            "src/button/index.js",
            "src/ui/Button.vue",
            "src/ui/IconButton.vue",
            "node_modules/button.js",
            "readme.md",
        ] {
            temp.write(path, "");
        }
        let folder = open(&temp);
        assert_eq!(
            find(&folder, "button"),
            [
                "src/ui/Button.vue",
                "src/ui/IconButton.vue",
                "src/button/index.js"
            ]
        );
        assert_eq!(find(&folder, "BUTTON index"), ["src/button/index.js"]);
        assert_eq!(find(&folder, r"ui\icon"), ["src/ui/IconButton.vue"]);
        assert!(find(&folder, "  ").is_empty());
    }

    #[test]
    fn a_text_is_found_in_files_with_its_place() {
        let temp = Temp::new();
        temp.write(".gitignore", "out/\n");
        temp.write("a.txt", "one\n🙂 가격 Price(1)\n");
        temp.write("out/a.txt", "price(1)");
        temp.write(
            "b.txt",
            &format!("{}price(1){}", "가".repeat(400), "b".repeat(900)),
        );
        std::fs::write(temp.path().join("c.bin"), b"price(1)\0").unwrap();
        let Said::Hits { hits, more } = search(&open(&temp), "price(1)").unwrap() else {
            panic!("hits");
        };
        assert!(!more);
        assert_eq!(hits.len(), 2);
        assert_eq!((hits[0].path.as_str(), hits[0].line), ("a.txt", 2));
        assert_eq!(hits[0].text, "🙂 가격 Price(1)");
        for hit in &hits {
            let units: Vec<u16> = hit.text.encode_utf16().collect();
            let part = String::from_utf16(&units[hit.from..hit.to]).unwrap();
            assert_eq!(part.to_lowercase(), "price(1)");
            assert!(hit.text.len() <= AROUND);
        }
        let none = search(&open(&temp), " ").unwrap();
        assert!(matches!(none, Said::Hits { hits, more: false } if hits.is_empty()));
    }

    #[test]
    fn paths_that_a_model_writes_are_known_or_not() {
        let temp = Temp::new();
        temp.write("src/a.js", "12345");
        let folder = open(&temp);
        let full = temp.path().join("src").join("a.js").display().to_string();
        let typed = if cfg!(windows) {
            r"src\a.js"
        } else {
            "src//a.js"
        };
        for path in ["src/a.js", "./src/a.js", typed, "src/../src/a.js", &full] {
            let found = known(&folder, path);
            assert_eq!((found.path.as_str(), found.size), ("src/a.js", 5), "{path}");
        }
        assert!(known(&folder, "src/").folder);
        assert_eq!(known(&folder, ".").path, ".");
        for path in [
            "npm run dev",
            "https://a.b/c",
            "a\nb",
            "src/b.js",
            "NUL",
            r"\\host\a",
        ] {
            assert_eq!(known(&folder, path), Known::default(), "{path}");
        }
    }
}
