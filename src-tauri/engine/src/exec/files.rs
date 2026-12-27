//! Reading and writing text files, and knowing which paths are inside the open folder.

use ignore::{DirEntry, WalkBuilder};
use novifex_rules::policy::Touch;
use std::ops::Range;
use std::path::{Component, Path, PathBuf, Prefix};

const LARGEST: u64 = 20 << 20;
/// More links than this in one path only lead in circles.
const LINKS: usize = 40;

/// The folder a chat works in.
#[derive(Clone, Debug)]
pub struct Folder {
    root: PathBuf,
    /// The data folder of the app.
    home: Option<PathBuf>,
}

/// A path the model named, resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub full: PathBuf,
    /// Relative to the folder and with `/`, or the full path if it is outside.
    pub shown: String,
    pub inside: bool,
    /// It belongs to the data of the app.
    pub own: bool,
}

/// A text file with `\n` line ends, and what it takes to write it back the way it was.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Text {
    pub text: String,
    crlf: bool,
    bom: bool,
    /// Whether each line of the file ended with `\r\n`. Lines without an entry end as `crlf` says.
    ends: Vec<bool>,
}

impl Place {
    pub fn read(&self) -> Touch {
        let (path, inside) = (self.shown.clone(), self.inside);
        if self.own {
            return Touch::Own { path, write: false };
        }
        Touch::Read { path, inside }
    }

    pub fn write(&self) -> Touch {
        let (path, inside) = (self.shown.clone(), self.inside);
        if self.own {
            return Touch::Own { path, write: true };
        }
        Touch::Write { path, inside }
    }
}

impl Folder {
    pub fn open(path: &Path) -> Result<Self, String> {
        let root =
            real(path).map_err(|e| format!("Cannot open the folder {}: {e}", path.display()))?;
        if !root.is_dir() {
            return Err(format!("{} is not a folder.", path.display()));
        }
        Ok(Self { root, home: None })
    }

    /// Knows from now on which folder holds the data of the app, so that tools stay away from it.
    pub fn keep_off(mut self, home: &Path) -> Self {
        self.home = Some(real(home).unwrap_or_else(|_| home.into()));
        self
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Decides by the text of the path first, because opening something outside can already send the login of the person
    /// to another computer. Links are only followed inside the folder, so that none leads out unnoticed.
    pub fn place(&self, path: &str) -> Result<Place, String> {
        let typed = typed(path)?;
        let mut full = tidy(&self.root.join(&typed));
        // `nul` is a device in every folder. For older versions of Windows `aux.c` is one too.
        if cfg!(windows) && std::path::absolute(&full).is_ok_and(|made| made != full) {
            return Err(not_kept(&typed));
        }
        for _ in 0..LINKS {
            let Some(inner) = below(&full, &self.root) else {
                return Ok(self.at(full));
            };
            let (mut there, mut rest) = (self.root.clone(), inner.components());
            let link = loop {
                let Some(part) = rest.clone().next() else {
                    break None;
                };
                let next = there.join(part);
                let Ok(about) = next.symlink_metadata() else {
                    break None;
                };
                rest.next();
                if about.is_symlink() {
                    break Some(next);
                }
                there = next;
            };
            let Some(link) = link else {
                // Only now, because this would follow a link. It finds the real names: `GIT~1` is `.git`.
                let there = real(&there).unwrap_or(there);
                return Ok(self.at(tidy(&there.join(rest.as_path()))));
            };
            let to = link
                .read_link()
                .map_err(|e| format!("The link {} cannot be followed: {e}", link.display()))?;
            there.push(plain(to));
            full = tidy(&there.join(rest.as_path()));
        }
        Err(format!("{path} has too many links in it."))
    }

    /// Walks the files below `from` the way git sees them, without what it ignores. What it ignores is written in files that
    /// are read on the way, and nobody was asked. A part where these lie on another computer is left out, and so is the
    /// data of the app.
    pub fn walk(
        &self,
        from: &Path,
        wanted: impl Fn(&DirEntry) -> bool + Send + Sync + 'static,
    ) -> WalkBuilder {
        let here = from.ancestors().all(|dir| self.is_ruled_here(dir));
        let folder = self.clone();
        let mut walk = WalkBuilder::new(from);
        walk.hidden(false)
            .require_git(false)
            .ignore(here)
            .git_ignore(here)
            .git_exclude(here)
            .filter_entry(move |e| {
                let is_dir = e.file_type().is_some_and(|t| t.is_dir());
                let fine = || folder.is_ruled_here(e.path()) && !folder.is_home(e.path());
                wanted(e) && (!is_dir || fine())
            });
        walk
    }

    /// Whether the files that tell what git ignores in `dir` are on this computer.
    pub fn is_ruled_here(&self, dir: &Path) -> bool {
        if is_far(&self.root) {
            return true;
        }
        let far = |path: &Path| {
            let place = self.place(&path.to_string_lossy());
            is_far(path) || !place.is_ok_and(|at| !is_far(&at.full))
        };
        let mut git = dir.join(".git");
        let files = [&git, &dir.join(".gitignore"), &dir.join(".ignore")];
        if files.into_iter().any(|path| path.is_symlink() && far(path)) {
            return false;
        }
        if !git.exists() {
            return true;
        }
        if git.is_file() {
            // In a worktree this file names a folder, and a file there names the one of the repository.
            let line = |path: &Path| {
                let text = std::fs::read(path).unwrap_or_default();
                let text = String::from_utf8_lossy(&text);
                text.lines().next().unwrap_or_default().to_string()
            };
            let named = line(&git);
            let Some(named) = named.strip_prefix("gitdir:").map(str::trim) else {
                return true;
            };
            let common = Path::new(named).join("commondir");
            if far(&common) {
                return false;
            }
            git = Path::new(named).join(line(&common).trim());
        }
        !far(&git.join("info/exclude"))
    }

    /// How a path is shown to the person.
    pub fn shown(&self, path: &str) -> String {
        self.place(path).map_or_else(|_| path.into(), |p| p.shown)
    }

    /// A text file of the folder. Nothing outside is opened, whatever a link says.
    pub fn text(&self, path: &str) -> Result<Text, String> {
        let place = self.place(path)?;
        if !place.inside {
            return Err(format!("{} is outside the folder.", place.shown));
        }
        Text::read(&place.full)
    }

    /// The same for after the yes: a path outside is opened too, to find out where it really leads.
    pub fn reach(&self, path: &str) -> Result<Place, String> {
        let place = self.place(path)?;
        if place.inside {
            return Ok(place);
        }
        let mut full = place.full;
        let known = full
            .ancestors()
            .find_map(|up| Some(real(up).ok()?.join(full.strip_prefix(up).ok()?)));
        if let Some(known) = known {
            full = tidy(&known);
        }
        let own = self.home.as_ref().and_then(|home| {
            let up = full.ancestors().find(|up| self.is_home(up))?;
            Some(tidy(&home.join(full.strip_prefix(up).ok()?)))
        });
        Ok(self.at(own.unwrap_or(full)))
    }

    /// Whether this is the data folder of the app, also by another name such as `\\localhost\C$\…`. The time it was made
    /// is the same.
    fn is_home(&self, path: &Path) -> bool {
        let born = |p: &Path| p.metadata().and_then(|about| about.created()).ok();
        self.home.as_ref().is_some_and(|home| {
            path.file_name() == home.file_name()
                && born(path).is_some_and(|day| born(home) == Some(day))
        })
    }

    /// What this touches behind links and other names, if that is something else than it seems.
    pub fn behind(&self, touch: &Touch) -> Option<Touch> {
        let real = match touch {
            Touch::Read { path, .. } => self.reach(path).ok()?.read(),
            Touch::Write { path, .. } => self.reach(path).ok()?.write(),
            _ => return None,
        };
        (real.path().to_lowercase() != touch.path().to_lowercase()).then_some(real)
    }

    /// A path without links in it.
    fn at(&self, full: PathBuf) -> Place {
        let inner = below(&full, &self.root);
        let shown = with_slashes(inner.unwrap_or(&full));
        Place {
            shown: if shown.is_empty() { ".".into() } else { shown },
            inside: inner.is_some(),
            own: self.is_own(&full),
            full,
        }
    }

    /// Whether it belongs to the data of the app. The worktrees lie there too, but they are folders to work in.
    fn is_own(&self, full: &Path) -> bool {
        let inner = self.home.as_ref().and_then(|home| below(full, home));
        inner.is_some_and(|i| !i.starts_with("worktrees") || i.components().count() == 1)
    }
}

/// The path as we show it, and as models write it. Elsewhere than on Windows a name can have a `\` in it.
pub fn with_slashes(path: &Path) -> String {
    let path = path.to_string_lossy();
    if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path.into_owned()
    }
}

/// One name for a folder, however it was typed.
pub fn one_name(folder: &Path) -> String {
    let name = with_slashes(folder);
    if cfg!(windows) {
        name.to_lowercase()
    } else {
        name
    }
}

/// Whether two paths lead to the same file. Only Windows does not tell `a` from `A`.
pub fn is_same(a: &str, b: &str) -> bool {
    a == b || (cfg!(windows) && a.eq_ignore_ascii_case(b))
}

/// Whether a path names another computer or a device. Opening one can send the login of the person there.
pub fn is_far(path: &Path) -> bool {
    let path = path.to_string_lossy().replace('\\', "/");
    path.starts_with("//") || path.starts_with("/??/")
}

/// `canonicalize` without the `\\?\` that many Windows programs cannot read.
fn real(path: &Path) -> std::io::Result<PathBuf> {
    path.canonicalize().map(plain)
}

/// Two paths to the same place should look the same.
fn plain(path: PathBuf) -> PathBuf {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return path;
    };
    let start = match prefix.kind() {
        Prefix::VerbatimDisk(disk) => format!(r"{}:\", disk as char),
        Prefix::VerbatimUNC(server, share) => {
            format!(r"\\{}\{}\", server.display(), share.display())
        }
        _ => return path,
    };
    let rest = parts.filter(|part| *part != Component::RootDir);
    PathBuf::from(start).join(rest.collect::<PathBuf>())
}

/// What is left of a path below a folder. Windows does not tell `a` from `A`.
fn below<'a>(path: &'a Path, folder: &Path) -> Option<&'a Path> {
    let same = |a: Component, b: Component| {
        let low = |part: Component| part.as_os_str().to_string_lossy().to_lowercase();
        a == b || (cfg!(windows) && low(a) == low(b))
    };
    let mut rest = path.components();
    let mut above = folder.components();
    above
        .all(|part| rest.next().is_some_and(|own| same(own, part)))
        .then_some(rest.as_path())
}

/// The path as the model meant it. Models that work in a Unix shell write `/c/work` for `C:\work`.
fn typed(path: &str) -> Result<PathBuf, String> {
    let path = path.trim().trim_matches('"');
    if !cfg!(windows) {
        return Ok(PathBuf::from(if path.is_empty() { "." } else { path }));
    }
    let b = path.as_bytes();
    let from_unix = b.len() >= 2
        && b[0] == b'/'
        && b[1].is_ascii_alphabetic()
        && (b.len() == 2 || b[2] == b'/');
    let path = if from_unix {
        format!("{}:/{}", b[1] as char, path.get(3..).unwrap_or(""))
    } else {
        path.to_string()
    };
    let path = plain(PathBuf::from(path.replace('/', r"\")));
    let mut parts = path.components();
    // `C:a.txt` is a file in whichever folder of C: was used last.
    let half = matches!(parts.next(), Some(Component::Prefix(_))) && !path.has_root();
    let names = path.components().filter_map(|part| match part {
        Component::Normal(name) => Some(name.to_string_lossy()),
        _ => None,
    });
    // Windows would make or open something else than these say. The rules judge names, so they must be real.
    let becomes_another = |name: std::borrow::Cow<str>| {
        name.ends_with(['.', ' ']) || name.contains(|c: char| c == ':' || c.is_control())
    };
    if half || names.into_iter().any(becomes_another) {
        return Err(not_kept(&path));
    }
    Ok(path)
}

fn not_kept(path: &Path) -> String {
    let name = path.to_string_lossy().replace('\\', "/");
    // Some models send the content in place of the path.
    let name: String = name.chars().take(200).collect();
    format!(
        "Windows does not keep the name {} as it is: a part of it ends with a dot or a space, has a colon or a sign that \
         nobody can see in it, or is the name of a device such as NUL. Use another name.",
        name.escape_debug()
    )
}

/// Removes `.` and `..` without asking the disk, for parts that do not exist yet.
fn tidy(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

fn lines(text: &str) -> usize {
    text.matches('\n').count()
}

impl Text {
    /// A new text for a file, written the way the one before was.
    pub fn new(text: &str, before: Option<&Text>) -> Self {
        Self {
            crlf: before.map_or(text.contains("\r\n"), |b| b.crlf),
            bom: before.is_some_and(|b| b.bom),
            ends: Vec::new(),
            text: text.replace("\r\n", "\n"),
        }
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let about = std::fs::metadata(path).map_err(|e| missing(path, &e))?;
        if about.is_dir() {
            return Err("This is a folder. Use list to see what is in it.".into());
        }
        if about.len() > LARGEST {
            return Err(format!(
                "The file is too large ({} MB). Use run to look at parts of it.",
                about.len() >> 20
            ));
        }
        Self::from_bytes(std::fs::read(path).map_err(|e| missing(path, &e))?)
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, String> {
        let bom = bytes.starts_with(&[0xEF, 0xBB, 0xBF]);
        let body = if bom { bytes[3..].to_vec() } else { bytes };
        if body.iter().take(8000).any(|b| *b == 0) {
            return Err("This is not a text file.".into());
        }
        let text = String::from_utf8(body)
            .map_err(|_| "This file is not UTF-8 text, so it cannot be read or changed safely.")?;
        let ends: Vec<bool> = text
            .match_indices('\n')
            .map(|(n, _)| text[..n].ends_with('\r'))
            .collect();
        Ok(Self {
            crlf: ends.first().is_some_and(|crlf| *crlf),
            text: if text.contains('\r') {
                text.replace("\r\n", "\n")
            } else {
                text
            },
            bom,
            ends,
        })
    }

    /// Puts `new` in these places, which follow each other. Every other line keeps the end it has.
    pub fn replace(&mut self, places: &[Range<usize>], new: &str) {
        let (mut text, mut ends) = (String::new(), Vec::new());
        // How much of the old text and of its lines is done.
        let (mut at, mut line) = (0, 0);
        for place in places {
            let before = &self.text[at..place.start];
            let first = line + lines(before);
            let last = first + lines(&self.text[place.clone()]);
            ends.extend_from_slice(&self.ends[line..first]);
            // A line more ends like the one it stands in.
            let like = self.ends.get(last).or(self.ends.last());
            let like = like.copied().unwrap_or(self.crlf);
            let own = self.ends[first..last].iter().copied();
            ends.extend(own.chain(std::iter::repeat(like)).take(lines(new)));
            text.push_str(before);
            text.push_str(new);
            (at, line) = (place.end, last);
        }
        text.push_str(&self.text[at..]);
        ends.extend_from_slice(&self.ends[line..]);
        (self.text, self.ends) = (text, ends);
    }

    /// Writes next to the file first, so that a crash never leaves half a file.
    pub fn write(&self, path: &Path) -> Result<(), String> {
        let mut out = if self.bom {
            "\u{feff}".to_string()
        } else {
            String::new()
        };
        let mut ends = self.ends.iter();
        for line in self.text.split_inclusive('\n') {
            match line.strip_suffix('\n') {
                Some(line) if *ends.next().unwrap_or(&self.crlf) => {
                    out.push_str(line);
                    out.push_str("\r\n");
                }
                _ => out.push_str(line),
            }
        }
        let fail = |e: std::io::Error| format!("Cannot write {}: {e}", path.display());
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(fail)?;
        }
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{}.tmp", std::process::id()));
        let beside = path.with_file_name(name);
        std::fs::write(&beside, &out).map_err(fail)?;
        if let Ok(about) = std::fs::metadata(path) {
            let _ = std::fs::set_permissions(&beside, about.permissions());
        }
        std::fs::rename(&beside, path)
            // Another program may hold the file open in a way that forbids replacing but allows writing.
            .or_else(|_| std::fs::write(path, &out))
            .map_err(fail)
            .inspect_err(|_| drop(std::fs::remove_file(&beside)))?;
        let _ = std::fs::remove_file(&beside);
        Ok(())
    }
}

fn missing(path: &Path, e: &std::io::Error) -> String {
    if e.kind() != std::io::ErrorKind::NotFound {
        return format!("Cannot read the file: {e}");
    }
    let mut text = String::from("There is no such file.");
    let near = nearby(path);
    if !near.is_empty() {
        text.push_str(&format!(" Files with a similar name: {}", near.join(", ")));
    }
    text
}

/// A wrong extension or a different case is the usual reason why a file is not found.
fn nearby(path: &Path) -> Vec<String> {
    let stem = |p: &Path| {
        p.file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    let wanted = stem(path);
    let Some(entries) = path.parent().and_then(|p| std::fs::read_dir(p).ok()) else {
        return Vec::new();
    };
    let names = entries.flatten().map(|e| e.path()).filter(|p| {
        let have = stem(p);
        have == wanted
            || (have.len() >= 3
                && wanted.len() >= 3
                && (have.contains(&wanted) || wanted.contains(&have)))
    });
    names
        .take(5)
        .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Temp, link};

    #[test]
    fn knows_inside_from_outside() {
        let temp = Temp::new();
        std::fs::create_dir(temp.path().join("sub")).unwrap();
        let folder = Folder::open(temp.path()).unwrap();
        for (path, shown) in [
            ("a.txt", "a.txt"),
            ("./sub/new/b.txt", "sub/new/b.txt"),
            ("sub/../c", "c"),
            ("", "."),
            ("\"q\"", "q"),
        ] {
            let place = folder.place(path).unwrap();
            assert_eq!(
                (place.shown.as_str(), place.inside),
                (shown, true),
                "{path}"
            );
        }
        let full = folder.root().join("x").to_string_lossy().to_string();
        assert!(folder.place(&full).unwrap().inside);
        for path in ["../a.txt", "sub/../../a", "/c/Windows/win.ini"] {
            assert!(!folder.place(path).unwrap().inside, "{path}");
        }
        // Elsewhere this is a name like any other, and so is one with a `\` in it.
        let odd = ["C:/Windows/win.ini", r"..\a.txt"].map(|path| folder.place(path).unwrap());
        assert_eq!(odd.each_ref().map(|at| at.inside), [!cfg!(windows); 2]);
        if !cfg!(windows) {
            assert_eq!(odd[1].shown, r"..\a.txt");
        }
    }

    /// What the person allowed in one folder does not count for another one.
    #[test]
    fn names_are_one_where_the_system_says_so() {
        let (a, b) = (Path::new("/work/Shop"), Path::new("/work/shop"));
        assert_eq!(one_name(a) == one_name(b), cfg!(windows));
        assert_eq!(is_same("Shop", "shop"), cfg!(windows));
        assert!(is_same("shop", "shop") && !is_same("shop", "shops"));
    }

    #[cfg(windows)]
    #[test]
    fn a_name_is_what_windows_makes_of_it() {
        let temp = Temp::new();
        let folder = Folder::open(temp.path()).unwrap();
        for odd in [
            ".git./config",
            ".git /config",
            "a/.env.",
            "a.txt::$DATA",
            "a:b",
            "C:a.txt",
            "a\u{1}b",
            "nul",
            "a/NUL",
            "../b./c",
            "//server/share/a.",
        ] {
            let why = folder.place(odd).unwrap_err();
            assert!(why.contains("Use another name."), "{odd}");
        }
        let why = folder.place(r"docs\nul").unwrap_err();
        assert!(why.contains("the name docs/nul as"), "{why}");
        for fine in [
            "com",
            "com10",
            "nulls.txt",
            "aux/a.c",
            "a b/.c",
            "console.log",
            "…",
            "a..b",
        ] {
            assert_eq!(folder.place(fine).unwrap().shown, fine);
        }
        // Other ways to write the same folder.
        let root = folder.root().to_string_lossy().to_string();
        for same in [
            root.to_uppercase(),
            format!(r"\\?\{root}"),
            format!("//?/{root}"),
        ] {
            let place = folder.place(&format!("{same}/a.txt")).unwrap();
            assert_eq!((place.shown.as_str(), place.inside), ("a.txt", true));
        }
        temp.write(".git/config", "");
        let long = folder.place(".GIT/new").unwrap();
        assert_eq!(long.shown, ".git/new");
    }

    #[test]
    fn a_link_does_not_lead_out_unnoticed() {
        let (temp, other) = (Temp::new(), Temp::new());
        other.write("a.txt", "x");
        temp.write("real/a.txt", "x");
        let folder = Folder::open(temp.path()).unwrap();
        let at = |name: &str| folder.root().join(name);
        if !link(other.path(), &at("out")) || !link(&at("real"), &at("in")) {
            return;
        }
        // One that leads to the other.
        link(&at("out"), &at("twice"));
        for path in ["out/a.txt", "out/new/b.txt", "twice/a.txt", "real/../out/a"] {
            assert!(!folder.place(path).unwrap().inside, "{path}");
        }
        assert_eq!(folder.place("in/a.txt").unwrap().shown, "real/a.txt");
        assert!(folder.text("out/a.txt").unwrap_err().contains("outside"));
        // Two that lead to each other.
        if link(&at("circle"), &at("round")) && link(&at("round"), &at("circle")) {
            assert!(folder.place("round/a.txt").is_err());
        }
    }

    #[test]
    fn the_data_of_the_app_is_known_by_every_name() {
        let (temp, outside) = (Temp::new(), Temp::new());
        temp.write("app/settings.json", "{}");
        temp.write("app/worktrees/one/a.txt", "x");
        let folder = Folder::open(temp.path()).unwrap();
        let folder = folder.keep_off(&temp.path().join("app"));
        for (path, own) in [
            ("app/settings.json", true),
            ("App/new/a.json", true),
            ("app", true),
            ("app/worktrees", true),
            ("app/worktrees/one/a.txt", false),
            ("app/worktrees/../settings.json", true),
            ("application/a", false),
        ] {
            let place = folder.place(path).unwrap();
            assert_eq!(
                place.own,
                own && (cfg!(windows) || !path.starts_with('A')),
                "{path}"
            );
        }
        let copy = Folder::open(&temp.path().join("app/worktrees/one")).unwrap();
        let copy = copy.keep_off(&temp.path().join("app"));
        assert!(!copy.place("a.txt").unwrap().own);
        assert!(copy.place("../../settings.json").unwrap().own);

        // Seen from another folder, through a link that is outside too.
        let (work, home) = (Temp::new(), temp.path().join("app"));
        let work = Folder::open(work.path()).unwrap().keep_off(&home);
        let hidden = outside.path().join("l");
        if link(&home, &hidden) {
            let path = hidden.join("settings.json");
            let place = work.place(&path.to_string_lossy()).unwrap();
            assert!(!place.own && !place.inside);
            let real = work.behind(&place.write()).unwrap();
            assert!(matches!(real, Touch::Own { write: true, .. }), "{real:?}");
        }
        // The same folder under a name that no link explains, as `\\\\localhost\\C$\\…` would be.
        let second = outside.path().join("app");
        if link(&home, &second) {
            let far = Folder {
                root: work.root.clone(),
                home: Some(second),
            };
            let path = Folder::open(&home).unwrap().root().join("new.json");
            let place = far.place(&path.to_string_lossy()).unwrap();
            assert!(!place.own);
            let real = far.behind(&place.read()).unwrap();
            assert!(matches!(real, Touch::Own { .. }), "{real:?}");
        }
        outside.write("plain.txt", "x");
        let plain = Folder::open(outside.path())
            .unwrap()
            .root()
            .join("plain.txt");
        let plain = work.place(&plain.to_string_lossy()).unwrap();
        assert_eq!(work.behind(&plain.read()), None);
    }

    #[test]
    fn a_change_leaves_the_other_line_ends_alone() {
        let temp = Temp::new();
        let path = temp.path().join("a.txt");
        let after = |before: &str, old: &str, new: &str| {
            let mut text = Text::from_bytes(before.into()).unwrap();
            let at = text.text.find(old).unwrap();
            text.replace(std::slice::from_ref(&(at..at + old.len())), new);
            text.write(&path).unwrap();
            std::fs::read_to_string(&path).unwrap()
        };
        let mixed = "1\r\n2\n3\r\n4\n5";
        assert_eq!(after(mixed, "2\n", ""), "1\r\n3\r\n4\n5");
        assert_eq!(after(mixed, "2", "a\nb"), "1\r\na\nb\n3\r\n4\n5");
        assert_eq!(after(mixed, "3", "a\nb"), "1\r\n2\na\r\nb\r\n4\n5");
        assert_eq!(after(mixed, "1\n2\n3", "x"), "x\r\n4\n5");
        assert_eq!(after(mixed, "5", "5\n6\n"), "1\r\n2\n3\r\n4\n5\n6\n");
        assert_eq!(after("one", "one", "a\nb"), "a\nb");
    }

    #[test]
    fn a_file_keeps_its_line_ends_and_its_mark() {
        let temp = Temp::new();
        let path = temp.path().join("deep/a.txt");
        let bytes = b"\xEF\xBB\xBFone\r\ntwo\r\n".to_vec();
        let text = Text::from_bytes(bytes.clone()).unwrap();
        assert_eq!(
            (text.text.as_str(), text.crlf, text.bom),
            ("one\ntwo\n", true, true)
        );
        text.write(&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        Text::new("three\n", Some(&text)).write(&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"\xEF\xBB\xBFthree\r\n");
        assert_eq!(
            std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
            1
        );
        assert!(Text::from_bytes(vec![1, 0, 2]).is_err());
        assert!(
            Text::from_bytes(vec![0xB0, 0xA1])
                .unwrap_err()
                .contains("UTF-8")
        );
        assert!(
            Text::read(&temp.path().join("deep/a.md"))
                .unwrap_err()
                .contains("a.txt")
        );
    }
}
