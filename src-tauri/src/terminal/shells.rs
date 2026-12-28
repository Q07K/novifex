//! The shells of this computer, and how each one is started. A page only names one of them, and never a program.

use super::Size;
use super::pty::{Output, Pty};
use std::fs::File;
use std::path::{Path, PathBuf};

pub const NONE: &str = "There is no shell on this computer.";

pub struct Shell {
    id: &'static str,
    program: PathBuf,
    arguments: &'static [&'static str],
    parts: u32,
}

/// Without this, Windows PowerShell reads and prints with the old code page of the system, and other programs in it, too.
const UTF8: &str =
    "[Console]::InputEncoding=[Console]::OutputEncoding=$OutputEncoding=[Text.UTF8Encoding]::new()";
const POWERSHELL: &[&str] = &["-NoLogo", "-NoExit", "-Command", UTF8];

impl Shell {
    /// "pwsh", "powershell", "bash" or "cmd". The names for people are in src/terminal/names.js.
    pub fn id(&self) -> &'static str {
        self.id
    }

    /// How many programs it is made of. The bash.exe of Git only starts another one.
    pub fn parts(&self) -> u32 {
        self.parts
    }

    /// See `Pty::start`.
    pub fn start(&self, folder: &str, size: Size) -> std::io::Result<(Pty, File, Output)> {
        let folder = folder.replace('/', "\\");
        Pty::start(&self.line(), &folder, &variables(), size)
    }

    fn line(&self) -> String {
        let program = format!("\"{}\"", self.program.display());
        [&[program.as_str()], self.arguments].concat().join(" ")
    }
}

/// Those that are there, the best one first.
pub fn all() -> Vec<Shell> {
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into()));
    let system = system.join("System32");
    let programs = PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_default());
    let found = [
        (
            "pwsh",
            in_path("pwsh.exe").or(Some(programs.join("PowerShell\\7\\pwsh.exe"))),
            POWERSHELL,
        ),
        (
            "powershell",
            Some(system.join("WindowsPowerShell\\v1.0\\powershell.exe")),
            POWERSHELL,
        ),
        (
            "bash",
            in_path("git.exe")
                .and_then(|git| bash_of(&git))
                .or(Some(programs.join("Git\\bin\\bash.exe"))),
            &["-i", "-l"],
        ),
        (
            "cmd",
            Some(system.join("cmd.exe")),
            &["/K", "chcp", "65001", ">nul"],
        ),
    ];
    let shell = |(id, program, arguments): (_, Option<PathBuf>, _)| {
        let program = program.filter(|program| is_there(program))?;
        // The bash.exe beside usr only starts the real one. MSYS2 and Cygwin have no such starter.
        let starter = program
            .ancestors()
            .nth(2)
            .is_some_and(|git| is_there(&git.join("usr\\bin\\bash.exe")));
        Some(Shell {
            id,
            program,
            arguments,
            parts: if id == "bash" && starter { 2 } else { 1 },
        })
    };
    found.into_iter().filter_map(shell).collect()
}

/// Programs from the Microsoft Store are links of a kind that cannot be followed, only seen.
fn is_there(program: &Path) -> bool {
    program.is_absolute()
        && program
            .symlink_metadata()
            .is_ok_and(|about| !about.is_dir())
}

fn in_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|folder| folder.join(name))
        .find(|program| is_there(program))
}

/// git.exe is in Git\cmd, Git\bin or Git\mingw64\bin, and bash.exe is in Git\bin.
fn bash_of(git: &Path) -> Option<PathBuf> {
    git.ancestors()
        .skip(2)
        .take(2)
        .map(|folder| folder.join("bin\\bash.exe"))
        .find(|bash| is_there(bash))
}

/// The environment of the app as Windows wants it for a new program, without what only means something to us.
fn variables() -> Vec<u16> {
    let all = std::env::vars_os().map(|(name, value)| {
        (
            name.to_string_lossy().into(),
            value.to_string_lossy().into(),
        )
    });
    block(all.collect())
}

fn block(mut all: Vec<(String, String)>) -> Vec<u16> {
    let ours = [
        // Otherwise the bash of MSYS2 and of Cygwin begins in the home folder.
        ("CHERE_INVOKING", "1"),
        ("TERM", "xterm-256color"),
        ("COLORTERM", "truecolor"),
        ("TERM_PROGRAM", "Novifex"),
    ];
    all.retain(|(name, _)| {
        let name = name.to_uppercase();
        let is_ours = ours.iter().any(|(other, _)| name == *other);
        !is_ours && !name.starts_with("NOVIFEX_") && !name.starts_with("WEBVIEW2_")
    });
    all.extend(ours.map(|(name, value)| (name.into(), value.into())));
    // Windows asks for this order.
    all.sort_by_key(|(name, _)| name.to_uppercase());
    let lines = all.iter().map(|(name, value)| format!("{name}={value}\0"));
    let text = lines.collect::<String>() + "\0";
    text.encode_utf16().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shell_is_a_program_that_is_there() {
        let all = all();
        let ids: Vec<_> = all.iter().map(|shell| shell.id).collect();
        assert!(
            ids.contains(&"powershell") && ids.ends_with(&["cmd"]),
            "{ids:?}"
        );
        for shell in &all {
            assert!(shell.program.is_absolute(), "{}", shell.line());
            assert!(shell.line().starts_with('"'));
        }
        assert!(
            all.last()
                .unwrap()
                .line()
                .ends_with(r#"\cmd.exe" /K chcp 65001 >nul"#)
        );
    }

    #[test]
    fn finds_bash_from_every_place_of_git() {
        let git = std::env::temp_dir().join(format!("novifex-git-{}", std::process::id()));
        for folder in ["bin", "cmd", "mingw64/bin"] {
            std::fs::create_dir_all(git.join(folder)).unwrap();
        }
        std::fs::write(git.join("bin/bash.exe"), "").unwrap();
        for place in ["bin", "cmd", "mingw64/bin"] {
            assert_eq!(
                bash_of(&git.join(place).join("git.exe")),
                Some(git.join("bin\\bash.exe")),
                "{place}"
            );
        }
        std::fs::remove_file(git.join("bin/bash.exe")).unwrap();
        assert_eq!(bash_of(&git.join("cmd/git.exe")), None);
        std::fs::remove_dir_all(&git).unwrap();
    }

    #[test]
    fn a_shell_gets_the_environment_without_ours() {
        let pair = |name: &str, value: &str| (name.to_string(), value.to_string());
        let made = block(vec![
            pair("Path", "C:\\a"),
            pair("NOVIFEX_HOME", "C:\\b"),
            pair("WebView2_Additional_Browser_Arguments", "--c"),
            pair("Term", "dumb"),
            pair("ALLUSERSPROFILE", "C:\\가"),
        ]);
        assert_eq!(
            String::from_utf16(&made).unwrap(),
            "ALLUSERSPROFILE=C:\\가\0CHERE_INVOKING=1\0COLORTERM=truecolor\0Path=C:\\a\0TERM=xterm-256color\0TERM_PROGRAM=Novifex\0\0"
        );
    }
}
