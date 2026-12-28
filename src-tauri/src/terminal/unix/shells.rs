//! The shells of this computer, and how each one is started. A page only names one of them, and never a program.

use super::super::Size;
use super::pty::{Output, Pty};
use std::ffi::OsString;
use std::fs::File;
use std::path::{Path, PathBuf};

pub const NONE: &str = "There is no shell on this computer.";

/// Those that somebody would work in. A system names more, such as one for scripts and one that may do less.
const KNOWN: [&str; 6] = ["bash", "zsh", "fish", "nu", "pwsh", "ksh"];
/// Every system has this one.
const LAST: &str = "sh";

pub struct Shell {
    id: &'static str,
    program: PathBuf,
}

impl Shell {
    /// One of `KNOWN`, or `LAST`. The names for people are in src/terminal/names.js.
    pub fn id(&self) -> &'static str {
        self.id
    }

    /// How many programs it is made of.
    pub fn parts(&self) -> u32 {
        1
    }

    /// See `Pty::start`.
    pub fn start(&self, folder: &str, size: Size) -> std::io::Result<(Pty, File, Output)> {
        // On macOS, only this one reads where the programs of the person are. Every terminal there does the same.
        let arguments: &[&str] = if cfg!(target_os = "macos") {
            &["-l"]
        } else {
            &[]
        };
        let variables = variables(std::env::vars_os(), folder);
        Pty::start(&self.program, arguments, folder, &variables, size)
    }
}

/// Those that are there. The one that the person has chosen for this computer comes first.
pub fn all() -> Vec<Shell> {
    let list = std::fs::read_to_string("/etc/shells").unwrap_or_default();
    found(std::env::var_os("SHELL"), &list)
}

/// `list`: /etc/shells, a path in each line. The same shell may be there twice.
fn found(own: Option<OsString>, list: &str) -> Vec<Shell> {
    let lines = list.lines().map(|line| PathBuf::from(line.trim()));
    let mut all: Vec<Shell> = Vec::new();
    for program in own.map(PathBuf::from).into_iter().chain(lines) {
        let name = program.file_name().unwrap_or_default();
        let Some(id) = KNOWN.into_iter().find(|id| name == *id) else {
            continue;
        };
        if is_there(&program) && !all.iter().any(|shell| shell.id == id) {
            all.push(Shell { id, program });
        }
    }
    let last = Path::new("/bin").join(LAST);
    if all.is_empty() && is_there(&last) {
        all.push(Shell {
            id: LAST,
            program: last,
        });
    }
    all
}

fn is_there(program: &Path) -> bool {
    program.is_absolute() && program.is_file()
}

/// The environment of the app for a new shell in `folder`, without what only means something to us.
fn variables(
    all: impl Iterator<Item = (OsString, OsString)>,
    folder: &str,
) -> Vec<(OsString, OsString)> {
    let mut ours = vec![
        ("TERM", "xterm-256color"),
        ("COLORTERM", "truecolor"),
        ("TERM_PROGRAM", "Novifex"),
        // The folder can have another name, too, when there is a link in its path. The shell shows this one.
        ("PWD", folder),
    ];
    let mut all: Vec<_> = all
        .filter(|(name, _)| !name.as_encoded_bytes().starts_with(b"NOVIFEX_"))
        .collect();
    // An app that was not started from a shell may know no language, and without one, shells take a Korean letter for three.
    let is_set = |name: &str| {
        all.iter()
            .any(|(other, value)| other == name && !value.is_empty())
    };
    if !["LC_ALL", "LC_CTYPE", "LANG"].into_iter().any(is_set) {
        let letters = if cfg!(target_os = "macos") {
            "UTF-8"
        } else {
            "C.UTF-8"
        };
        ours.push(("LC_CTYPE", letters));
    }
    all.retain(|(name, _)| !ours.iter().any(|(other, _)| name == other));
    all.extend(
        ours.into_iter()
            .map(|(name, value)| (name.into(), value.into())),
    );
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_of_the_person_comes_first_and_none_twice() {
        let folder = std::env::temp_dir().join(format!("novifex-shells-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("other")).unwrap();
        for name in ["bash", "zsh", "rbash", "dash", "other/bash"] {
            std::fs::write(folder.join(name), "").unwrap();
        }
        let at = |name: &str| folder.join(name).display().to_string();
        let list = ["bash", "rbash", "dash", "other/bash", "zsh", "fish"].map(at);
        let list = format!("# A list\n{}\nzsh\n", list.join("\n"));
        let ids = |own: Option<&str>| {
            let own = own.map(|own| at(own).into());
            let all = found(own, &list);
            assert!(all.iter().all(|shell| shell.program.starts_with(&folder)));
            all.iter().map(|shell| shell.id).collect::<Vec<_>>()
        };
        assert_eq!(ids(None), ["bash", "zsh"]);
        assert_eq!(ids(Some("zsh")), ["zsh", "bash"]);
        // One that is gone, and one that nobody works in.
        assert_eq!(ids(Some("fish")), ["bash", "zsh"]);
        assert_eq!(ids(Some("dash")), ["bash", "zsh"]);
        std::fs::remove_dir_all(&folder).unwrap();
        let ids = |list| {
            found(None, list)
                .iter()
                .map(|shell| shell.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids("bash\n./zsh\n"), ["sh"]);
    }

    #[test]
    fn a_shell_gets_the_environment_without_ours() {
        let made = |all: &[(&str, &str)]| {
            let all = all.iter().map(|(name, value)| (name.into(), value.into()));
            let made = variables(all, "/work");
            let line = |(name, value): &(OsString, OsString)| {
                format!("{}={}", name.display(), value.display())
            };
            made.iter().map(line).collect::<Vec<_>>().join(" ")
        };
        let ours = "TERM=xterm-256color COLORTERM=truecolor TERM_PROGRAM=Novifex PWD=/work";
        let all = [
            ("PATH", "/bin"),
            ("NOVIFEX_HOME", "/b"),
            ("TERM", "dumb"),
            ("PWD", "/"),
            ("LANG", "ko_KR.UTF-8"),
        ];
        assert_eq!(made(&all), format!("PATH=/bin LANG=ko_KR.UTF-8 {ours}"));
        let unknown = made(&[("LANG", "")]);
        assert!(
            unknown.starts_with(&format!("LANG= {ours} LC_CTYPE=")),
            "{unknown}"
        );
        assert!(unknown.ends_with("UTF-8"));
    }
}
