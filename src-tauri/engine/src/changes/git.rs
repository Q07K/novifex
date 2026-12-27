//! Worktrees: a second copy of a repository in a folder of its own and on a branch of its own. The person's git makes them.

use crate::desk::Inner;
use crate::exec::Folder;
use crate::store::Lock;
use novifex_rules::record::About;
use novifex_wire::Event;
use novifex_wire::files::Mark;
use novifex_wire::work::{Answer, Incoming, IncomingFile, Worktree};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Nobody looks at more marks than this.
const MARKED: usize = 5000;

/// All worktrees of the app are here, each in a folder named after its repository and its chat.
fn all(desk: &Inner) -> PathBuf {
    desk.home.join("worktrees")
}

/// The last part of settings that name a program, or say that one must run.
const PROGRAMS: [&str; 22] = [
    "alternaterefscommand",
    "askpass",
    "clean",
    "cmd",
    "command",
    "difffilter",
    "driver",
    "editor",
    "external",
    "gitproxy",
    "helper",
    "pager",
    "process",
    "program",
    "receivepack",
    "required",
    "smudge",
    "sshcommand",
    "standalonetransferagent",
    "textconv",
    "uploadpack",
    "vcs",
];

/// Settings that take away every program which the repository itself names. What the person has set for the same name in
/// their own configuration, for example for large files, stays.
fn own_programs(desk: &Inner, folder: &Path) -> Result<Vec<String>, String> {
    let list = start(
        desk,
        folder,
        &[],
        &["config", "--list", "--show-scope", "-z"],
    )?;
    let (mut strange, mut person) = (BTreeSet::new(), Vec::new());
    let mut parts = list.split('\0');
    while let (Some(scope), Some(entry)) = (parts.next(), parts.next()) {
        let (key, value) = entry.split_once('\n').unwrap_or((entry, "true"));
        let last = key.rsplit('.').next().unwrap_or(key);
        let names_one = PROGRAMS.contains(&last)
            || key.starts_with("pager.")
            || key.starts_with("lfs.customtransfer.");
        match scope {
            _ if !names_one => {}
            "system" | "global" => person.push((key, value)),
            "command" => {}
            _ => drop(strange.insert(key)),
        }
    }
    let mut settings = Vec::new();
    for key in strange {
        // Git would take these for another name.
        if key.contains(['=', char::REPLACEMENT_CHARACTER]) {
            return Err(format!(
                "This repository names a program in a way that cannot be turned off, so git is not started: {key}"
            ));
        }
        match key
            .strip_prefix("hook.")
            .and_then(|k| k.strip_suffix(".command"))
        {
            Some(name) => settings.push(format!("hook.{name}.enabled=false")),
            // Without a value it also forgets the ones before, of which some settings have more than one.
            None if key.ends_with(".required") => settings.push(format!("{key}=false")),
            None => settings.push(format!("{key}=")),
        }
        let same = person.iter().filter(|(own, _)| *own == key);
        settings.extend(same.map(|(_, value)| format!("{key}={value}")));
    }
    Ok(settings)
}

/// The repository may come from anyone. What it wants to run does not run.
fn git<A: AsRef<OsStr>>(desk: &Inner, folder: &Path, arguments: &[A]) -> Result<String, String> {
    Git::open(desk, folder)?.run(arguments)
}

/// The same for several commands in one folder, without reading its settings before each of them.
struct Git<'a> {
    desk: &'a Inner,
    folder: PathBuf,
    settings: Vec<String>,
}

impl<'a> Git<'a> {
    fn open(desk: &'a Inner, folder: &Path) -> Result<Self, String> {
        Ok(Self {
            desk,
            folder: folder.into(),
            settings: own_programs(desk, folder)?,
        })
    }

    fn run<A: AsRef<OsStr>>(&self, arguments: &[A]) -> Result<String, String> {
        start(self.desk, &self.folder, &self.settings, arguments)
    }
}

fn start<A: AsRef<OsStr>>(
    desk: &Inner,
    folder: &Path,
    settings: &[String],
    arguments: &[A],
) -> Result<String, String> {
    let mut hooks = std::ffi::OsString::from("core.hooksPath=");
    hooks.push(desk.home.join("no-hooks"));
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(folder)
        .args(settings.iter().flat_map(|one| ["-c", one]))
        .arg("-c")
        .arg(hooks)
        .args(["-c", "core.fsmonitor=false", "-c", "core.longpaths=true"])
        .args(arguments)
        // Looking must not write anything into the repository either.
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        // Nothing here needs another computer.
        .env("GIT_ALLOW_PROTOCOL", "none")
        .env("LC_ALL", "C")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .stdin(Stdio::null());
    #[cfg(test)]
    command
        .env("GIT_CONFIG_GLOBAL", desk.home.join("none"))
        .env("GIT_CONFIG_NOSYSTEM", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window may pop up when the app has none.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let ran = command.output().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => {
            "Git is not installed, and copies are made by it.".to_string()
        }
        _ => format!("Git cannot be started: {e}"),
    })?;
    if ran.status.success() {
        return Ok(String::from_utf8_lossy(&ran.stdout).into_owned());
    }
    let why = String::from_utf8_lossy(&ran.stderr);
    if why.contains("not a git repository") {
        return Err(
            "This folder is not in a git repository, so there can be no copies of it.".into(),
        );
    }
    Err(format!("Git says: {}", why.trim()))
}

/// The branch that the folder is on, also before its first commit.
pub fn branch(desk: &Inner, folder: &Path) -> Option<String> {
    // The short form of git says more than the name if a tag is called the same.
    let head = git(desk, folder, &["symbolic-ref", "HEAD"]).ok()?;
    let head = head.trim();
    Some(head.strip_prefix("refs/heads/").unwrap_or(head).into())
}

/// The folder of the repository that `folder` is in, and the way from there, if the last commit has it.
fn committed(desk: &Inner, folder: &Path) -> Result<(PathBuf, String), String> {
    let places = git(
        desk,
        folder,
        &["rev-parse", "--show-toplevel", "--show-prefix"],
    )?;
    let (top, inner) = places.split_once('\n').unwrap_or((&places, ""));
    git(desk, folder, &["rev-parse", "--verify", "HEAD:./"])
        .map_err(|_| "This folder is not in any commit yet, and a copy starts from the last commit. Commit first.")?;
    Ok((top.into(), inner.trim_end().into()))
}

/// Whether `new_worktree` would work, and what would not be in it.
pub fn can_copy(desk: &Inner, folder: &Path) -> Result<Vec<String>, String> {
    let (top, _) = committed(desk, folder)?;
    let (mut open, _) = loose(desk, &top)?;
    if open.is_empty() && is_changed(desk, &top) {
        // It is in a submodule, or git cannot tell.
        open.push(format!(
            "{}/",
            top.file_name().unwrap_or_default().display()
        ));
    }
    Ok(open)
}

/// Makes a worktree with the files of the last commit and returns the place in it that belongs to `folder`.
pub fn new_worktree(desk: &Inner, folder: &Path, chat: &str) -> Result<PathBuf, String> {
    let (top, inner) = committed(desk, folder)?;
    let name = top.file_name().unwrap_or_default();
    let name: String = name.to_string_lossy().chars().take(30).collect();
    let path = all(desk).join(format!("{name}-{chat}"));
    std::fs::create_dir_all(all(desk)).map_err(|e| format!("Cannot make a copy: {e}"))?;
    let branch = format!("novifex/{chat}");
    // A copy that was removed leaves its branch if there are commits on it.
    let old = git(desk, folder, &["rev-parse", "--verify", &branch]).is_ok();
    if !old {
        git(desk, folder, &["branch", "--no-track", &branch, "HEAD"])?;
        // Without it, the work goes back to whatever branch is there then.
        if let Some(base) = self::branch(desk, folder) {
            git(desk, folder, &["config", &came_from(&branch), &base])?;
        }
    }
    let arguments: [&OsStr; 6] = [
        "worktree".as_ref(),
        "add".as_ref(),
        "--no-checkout".as_ref(),
        // The person may have deleted the folder without telling git.
        "--force".as_ref(),
        path.as_ref(),
        branch.as_ref(),
    ];
    // A second step, because the configuration can say something else for the new folder and the new branch.
    let fill = ["reset", "--hard", "--quiet", "--no-recurse-submodules"];
    let filled = git(desk, folder, &arguments).and_then(|_| git(desk, &path, &fill));
    if let Err(why) = filled {
        let _ = std::fs::remove_dir_all(&path);
        let _ = git(desk, folder, &["worktree", "prune"]);
        if !old {
            let _ = git(desk, folder, &["branch", "-D", &branch]);
        }
        return Err(why);
    }
    Ok(path.join(inner))
}

/// Makes the folder of a chat again whose worktree was removed.
pub fn renew_worktree(desk: &Inner, about: &About) -> Result<(), String> {
    let folder = Path::new(&about.folder);
    let all = Folder::open(&all(desk))?;
    let name = folder.strip_prefix(all.root()).ok();
    let name = name.and_then(|n| n.components().next()?.as_os_str().to_str());
    let chat = name.and_then(|n| Some(n.rsplit_once('-')?.1));
    let (Some(from), Some(chat), false) = (&about.copy_of, chat, folder.exists()) else {
        return Err("This chat has no copy that was removed.".into());
    };
    new_worktree(desk, from.as_ref(), chat)?;
    // For a new chat, the screen says so before it starts.
    if can_copy(desk, from.as_ref()).is_ok_and(|left| !left.is_empty()) {
        let text = format!(
            "This chat works in a copy of the last commit. What is not committed in {} is not in it.",
            Path::new(from).display()
        );
        (desk.tell)(Event::Notice { text });
    }
    Ok(())
}

/// The setting that says from which branch the branch of a worktree came. Git forgets it together with the branch.
fn came_from(branch: &str) -> String {
    format!("branch.{branch}.novifex-from")
}

/// Whether something is not committed, or may be because git cannot tell. Git would look into submodules by itself, but
/// with the programs that they name.
fn is_changed(desk: &Inner, top: &Path) -> bool {
    let status = [
        "status",
        "--porcelain",
        "--untracked-files=normal",
        "--ignore-submodules=dirty",
    ];
    let files = git(desk, top, &["ls-files", "--stage", "-z"]);
    let (Ok(status), Ok(files)) = (git(desk, top, &status), files) else {
        return true;
    };
    let modules = files.split('\0').filter(|f| f.starts_with("160000 "));
    let mut modules = modules.filter_map(|f| Some(top.join(f.split_once('\t')?.1)));
    !status.is_empty() || modules.any(|m| m.join(".git").exists() && is_changed(desk, &m))
}

/// The worktrees that the app made for this repository.
pub fn worktrees(desk: &Inner, folder: &Path) -> Result<Vec<Worktree>, String> {
    let list = git(desk, folder, &["worktree", "list", "--porcelain"])?;
    let mut found = Vec::new();
    for block in list.split("\n\n") {
        let value = |key: &str| block.lines().find_map(|line| line.strip_prefix(key));
        let Some((path, chat)) = value("worktree ").and_then(|p| ours(desk, p.as_ref())) else {
            continue;
        };
        let branch = value("branch ").map_or("", |b| b.trim_start_matches("refs/heads/"));
        let (open, ignored) = loose(desk, &path)?;
        found.push(Worktree {
            changed: is_changed(desk, &path),
            open,
            ignored,
            path: path.to_string_lossy().into(),
            branch: branch.into(),
            chat: desk.store.exists(&chat).then_some(chat),
        });
    }
    Ok(found)
}

/// What is in no commit there: what is open, and what git ignores. Single files come first, because folders are mostly made
/// by programs that can make them again.
fn loose(desk: &Inner, top: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    let status = [
        "status",
        "--porcelain",
        "--untracked-files=normal",
        "--ignored",
        "--no-renames",
        "-z",
    ];
    let list = git(
        desk,
        top,
        &[&status[..], &["--ignore-submodules=all"]].concat(),
    )?;
    let paths = lines(&list).filter_map(|line| Some((line.starts_with("!!"), line.get(3..)?)));
    let mut paths: Vec<(bool, String)> = paths.map(|(is, path)| (is, path.into())).collect();
    paths.sort_by_key(|(_, path)| path.ends_with('/'));
    let (ignored, open): (Vec<_>, Vec<_>) = paths.into_iter().partition(|(is, _)| *is);
    let names = |paths: Vec<(bool, String)>| paths.into_iter().map(|(_, path)| path).collect();
    Ok((names(open), names(ignored)))
}

/// The real path of a worktree of the app and the id of its chat.
fn ours(desk: &Inner, path: &Path) -> Option<(PathBuf, String)> {
    let (all, path) = (Folder::open(&all(desk)).ok()?, Folder::open(path).ok()?);
    let name = path.root().strip_prefix(all.root()).ok()?.to_str()?;
    let (_, chat) = name.rsplit_once('-')?;
    let direct = !name.contains(['/', '\\']);
    direct.then(|| (path.root().into(), chat.into()))
}

/// Removes the folder of a worktree. The branch stays if it has commits that are nowhere else.
pub fn remove_worktree(desk: &Inner, path: &Path, force: bool) -> Result<(), String> {
    let (path, chats) = at_rest(desk, path)?;
    if !force && (is_changed(desk, &path) || !loose(desk, &path)?.1.is_empty()) {
        return Err("This copy has files that are not committed.".into());
    }
    let common = git(desk, &path, &["rev-parse", "--git-common-dir"]);
    let common = common.map(|dir| path.join(dir.trim_end()));
    let branch = git(desk, &path, &["branch", "--show-current"]).unwrap_or_default();
    // Another name first: that fails while a program uses something in the folder, and then nothing is lost.
    let gone = path.with_extension("gone");
    std::fs::rename(&path, &gone).map_err(|e| {
        format!("The folder cannot be removed. Another program may be using something in it. ({e})")
    })?;
    // This deletes links but never what they lead to, which `git worktree remove` has got wrong on Windows.
    std::fs::remove_dir_all(&gone).map_err(|e| {
        format!(
            "Not everything could be deleted. Delete {} yourself. ({e})",
            gone.display()
        )
    })?;
    if let Ok(common) = common {
        let arguments: [&OsStr; 4] = [
            "worktree".as_ref(),
            "remove".as_ref(),
            "--force".as_ref(),
            path.as_ref(),
        ];
        git(desk, &common, &arguments)?;
        // Refuses if commits would be lost, which is right.
        let _ = git(desk, &common, &["branch", "-d", branch.trim()]);
    }
    for (chat, _lock) in chats {
        if let Ok(room) = desk.room(&chat) {
            room.repeat_card();
        }
    }
    Ok(())
}

/// The chats of a worktree, held so that they stay at rest.
type Resting = Vec<(String, Lock)>;

/// The real path of a worktree of the app, if none of its chats works.
fn at_rest(desk: &Inner, path: &Path) -> Result<(PathBuf, Resting), String> {
    let (path, _) = ours(desk, path).ok_or("This is not a copy that the app made.")?;
    let mut chats = Vec::new();
    for row in desk.store.list() {
        if Path::new(&row.about.folder).starts_with(&path) {
            let lock = desk.store.lock(&row.id)?;
            let lock = lock.ok_or("A chat in this copy is still at work. Stop it first.")?;
            chats.push((row.id, lock));
        }
    }
    Ok((path, chats))
}

/// What is not committed in this folder, by the path from there. Nothing if git does not know the folder.
pub fn marks(desk: &Inner, folder: &Path) -> Result<BTreeMap<String, Mark>, String> {
    let Ok(inner) = git(desk, folder, &["rev-parse", "--show-prefix"]) else {
        return Ok(BTreeMap::new());
    };
    let status = [
        "status",
        "--porcelain",
        "--untracked-files=normal",
        "--ignore-submodules=dirty",
        "-z",
        "--",
        ".",
    ];
    let list = git(desk, folder, &status)?;
    let mut found = BTreeMap::new();
    let mut fields = lines(&list);
    while let Some(field) = fields.next().filter(|_| found.len() < MARKED) {
        let (Some(sign), Some(path)) = (field.get(..2), field.get(3..)) else {
            continue;
        };
        if sign.contains(['R', 'C']) {
            // The next field is where it was before.
            fields.next();
        }
        let mark = match sign {
            "??" => Mark::New,
            "DD" | "AA" => Mark::Clash,
            _ if sign.contains('U') => Mark::Clash,
            _ if sign.contains('D') => Mark::Removed,
            _ if sign.contains(['R', 'C']) => Mark::Moved,
            _ if sign.starts_with('A') => Mark::New,
            _ => Mark::Changed,
        };
        if let Some(path) = path.strip_prefix(inner.trim_end()) {
            found.insert(path.trim_end_matches('/').into(), mark);
        }
    }
    Ok(found)
}

fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split('\0').filter(|line| !line.is_empty())
}

/// What is in a worktree and not yet on the branch it came from.
pub fn incoming(desk: &Inner, path: &Path) -> Result<Incoming, String> {
    let (path, _) = ours(desk, path).ok_or("This is not a copy that the app made.")?;
    let copy = Git::open(desk, &path)?;
    let branch = copy.run(&["branch", "--show-current"])?;
    let branch = branch.trim();
    let from = copy.run(&["config", &came_from(branch)]);
    // An older version did not note it. The first folder in the list is the repository itself.
    let list = copy.run(&["worktree", "list", "--porcelain"])?;
    let value = |block: &str, key: &str| {
        let line = block.lines().find_map(|line| line.strip_prefix(key))?;
        Some(line.trim_start_matches("refs/heads/").to_string())
    };
    let mut blocks = list.split("\n\n");
    let from = from.ok().map(|b| b.trim().to_string());
    let from = from.or_else(|| {
        let head = value(blocks.clone().next()?, "branch ");
        head.filter(|b| b != branch)
    });
    let into = from.ok_or("The original folder is on no branch. Switch to one there first.")?;
    let folder = blocks
        .find(|block| value(block, "branch ").as_ref() == Some(&into))
        .and_then(|block| value(block, "worktree "))
        .ok_or_else(|| {
            format!(
                "The branch {into} is open in no folder. Switch to it in the original folder first."
            )
        })?;

    let base = copy
        // A tag can have the same name, and git would take that.
        .run(&["merge-base", &format!("refs/heads/{into}"), "HEAD"])
        .map_err(|_| format!("The copy has no commit in common with {into}."))?;
    let changed = copy.run(&[
        "diff",
        "--numstat",
        "--no-renames",
        "--no-ext-diff",
        "--no-textconv",
        "--ignore-submodules=dirty",
        "-z",
        base.trim(),
    ])?;
    let mut files: Vec<IncomingFile> = lines(&changed)
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            // Files that are not text have no numbers.
            let mut count = || parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
            let (added, removed) = (count(), count());
            let path = parts.next()?.into();
            Some(IncomingFile {
                path,
                added,
                removed,
            })
        })
        .collect();
    let new = copy.run(&["ls-files", "--others", "--exclude-standard", "-z"])?;
    files.extend(lines(&new).map(|name| {
        let text = std::fs::read(path.join(name)).unwrap_or_default();
        IncomingFile {
            path: name.into(),
            added: text.split_inclusive(|b| *b == b'\n').count() as u32,
            removed: 0,
        }
    }));
    files.sort_by(|a, b| a.path.cmp(&b.path));

    let original = Git::open(desk, folder.as_ref())?;
    let known = original.run(&["ls-files", "-z"])?;
    let known: BTreeSet<&str> = lines(&known).collect();
    let open = |against: &str| {
        let found = original.run(&[
            "diff",
            "--name-only",
            "--no-renames",
            "--no-ext-diff",
            "--ignore-submodules=dirty",
            "-z",
            against,
        ])?;
        Ok::<_, String>(lines(&found).map(str::to_string).collect::<BTreeSet<_>>())
    };
    let changed = open("HEAD")?;
    // Also one that git does not know there, or ignores.
    let unknown =
        |p: &str| !known.contains(p) && original.folder.join(p).symlink_metadata().is_ok();
    let paths = files.iter().map(|file| &file.path);
    let blocked = paths.filter(|p| changed.contains(*p) || unknown(p));
    let blocked: Vec<String> = blocked.cloned().collect();
    let mut staged = Vec::new();
    if original.run(&["rev-parse", "HEAD"])? != base && !files.is_empty() {
        staged = open("--cached")?.into_iter().collect();
        staged.retain(|path| !blocked.contains(path));
    }
    Ok(Incoming {
        into,
        folder,
        files,
        open: is_changed(desk, &path),
        blocked,
        staged,
    })
}

/// Commits what is open in a worktree and merges its branch into the one it came from. Nothing is pushed. If it does not
/// work, the folder there is as before.
pub fn bring_back(desk: &Inner, path: &Path, message: &str) -> Result<Option<Answer>, String> {
    let (path, _locks) = at_rest(desk, path)?;
    let incoming = incoming(desk, &path)?;
    let copy = Git::open(desk, &path)?;
    let original = Git::open(desk, incoming.folder.as_ref())?;
    let merging = || {
        original
            .run(&["rev-parse", "--verify", "MERGE_HEAD"])
            .is_ok()
    };
    if merging() {
        return Err("Another merge is open in the original folder. Finish it first.".into());
    }
    if !incoming.blocked.is_empty() || !incoming.staged.is_empty() {
        let all = [incoming.blocked, incoming.staged].concat();
        return Ok(Some(Answer::InTheWay(all)));
    }
    if incoming.open {
        if message.trim().is_empty() {
            return Err("The commit needs a message.".into());
        }
        copy.run(&["add", "--all"])?;
        copy.run(&["commit", "--quiet", "-m", message.trim()])?;
    }
    let state = || {
        let status = original.run(&["status", "--porcelain", "-z"])?;
        Ok::<_, String>((original.run(&["rev-parse", "HEAD"])?, status))
    };
    let before = state()?;
    let branch = copy.run(&["branch", "--show-current"])?;
    let branch = branch.trim();
    let merge = ["merge", "--no-edit", "--no-autostash", "--quiet", branch];
    let Err(why) = original.run(&merge) else {
        return Ok(None);
    };
    let both = original.run(&["diff", "--name-only", "--diff-filter=U", "-z"])?;
    if merging() {
        original.run(&["merge", "--abort"])?;
    }
    if state()? != before {
        // Git gives up half-way if another program holds a file, and then there is nothing to abort.
        clear_up(&original, branch, &incoming.files);
        if state()? != before {
            return Err(format!(
                "The merge failed, and not everything in the original folder is as before. Look at it with git status. ({why})"
            ));
        }
    }
    if both.is_empty() {
        return Err(why);
    }
    let both = lines(&both).map(Into::into).collect();
    Ok(Some(Answer::InTheWay(both)))
}

/// Puts files back that a merge has already written. None of them had open changes before.
fn clear_up(original: &Git, branch: &str, files: &[IncomingFile]) {
    let old = original.run(&["ls-tree", "-r", "-z", "--name-only", "HEAD"]);
    let old = old.unwrap_or_default();
    let old: BTreeSet<&str> = lines(&old).collect();
    let (old, new): (Vec<&str>, Vec<&str>) = files
        .iter()
        .map(|file| file.path.as_str())
        .partition(|path| old.contains(path));
    // A command has only so much room.
    for some in old.chunks(100) {
        let _ = original.run(&[&["checkout", "HEAD", "--"], some].concat());
    }
    for path in new {
        // It only goes if it is exactly what the merge has put there.
        let of_branch = original.run(&["rev-parse", &format!("{branch}:{path}")]);
        if of_branch.is_ok() && original.run(&["hash-object", "--", path]) == of_branch {
            let _ = std::fs::remove_file(original.folder.join(path));
        }
    }
}
