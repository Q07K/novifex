//! Runs one hook and hears what it says.

use super::{Hook, Run, data};
use crate::exec::{Job, Shell, decode, keep_secrets, with_slashes};
use novifex_model::Stop;
use serde_json::Value;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// So much of an output is kept. No hook has more to say.
const MOST: usize = 1 << 20;
/// Something that a hook left behind can keep its output open.
const PATIENCE: Duration = Duration::from_millis(500);

/// Where a hook runs.
pub struct Around<'a> {
    pub home: &'a Path,
    pub project: &'a Path,
    pub shell: &'a Shell,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    /// `None` if we ended it, because it took too long or the person wanted it.
    pub code: Option<i32>,
    pub out: String,
    pub err: String,
    pub late: bool,
}

pub enum Waited {
    Ended(Ended),
    /// It said in its first line that nobody has to wait for it.
    Later,
}

/// It ends with everything it has started when this is dropped.
pub struct Running {
    child: Child,
    job: Option<Job>,
    out: Output,
    err: Output,
    since: Instant,
    /// The first line was about waiting, and is no answer.
    turned: bool,
}

/// What one pipe brings.
struct Output {
    bytes: Arc<Mutex<Vec<u8>>>,
    reader: JoinHandle<()>,
}

impl Output {
    fn of(mut from: impl Read + Send + 'static) -> Self {
        let bytes = Arc::new(Mutex::new(Vec::new()));
        let filled = Arc::clone(&bytes);
        let reader = std::thread::spawn(move || {
            let mut some = [0; 16 << 10];
            // The rest is read as well, or the hook would stand still.
            while let Ok(n @ 1..) = from.read(&mut some) {
                let mut all = filled.lock().expect("nothing panics with it locked");
                let left = n.min(MOST - all.len());
                all.extend_from_slice(&some[..left]);
            }
        });
        Self { bytes, reader }
    }

    fn bytes(&self) -> Vec<u8> {
        let all = self.bytes.lock();
        all.expect("nothing panics with it locked").clone()
    }
}

/// Takes away what would tell a hook that it runs in another program, or that belongs to one.
fn hide(command: &mut Command, names: impl Iterator<Item = OsString>) {
    for name in names {
        let upper = name.to_string_lossy().to_ascii_uppercase();
        if upper.starts_with("CLAUDE") || ["PLUGIN_ROOT", "PLUGIN_DATA"].contains(&upper.as_str()) {
            command.env_remove(name);
        }
    }
}

pub fn start(hook: &Hook, input: &Value, around: &Around) -> Result<Running, String> {
    let config = around.home.join("hooks/config");
    let data = data(around.home, &hook.plugin);
    for folder in [&config, &data] {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    let project = with_slashes(around.project);
    let places = [
        ("CLAUDE_PLUGIN_ROOT", with_slashes(&hook.root)),
        ("CLAUDE_PLUGIN_DATA", with_slashes(&data)),
    ];
    let fill = |text: &str| {
        places.iter().fold(text.to_string(), |text, (name, value)| {
            text.replace(&format!("${{{name}}}"), value)
        })
    };
    let mut command = match &hook.run {
        Run::Program { command, args } => {
            let fill = |text: &str| fill(text).replace("${CLAUDE_PROJECT_DIR}", &project);
            let mut program = Command::new(fill(command));
            program.args(args.iter().map(|arg| fill(arg)));
            program
        }
        Run::Line { command, shell } => {
            let shell = match (shell.as_deref(), around.shell) {
                (Some("powershell"), _) => &Shell::PowerShell,
                (Some("bash"), Shell::PowerShell) => {
                    return Err("It needs bash, and there is none on this computer.".into());
                }
                _ => around.shell,
            };
            // Anyone can name a project folder, also so that its name would be a command. So only the shell puts it in.
            let line = match shell {
                Shell::PowerShell => {
                    fill(command).replace("${CLAUDE_PROJECT_DIR}", "${env:CLAUDE_PROJECT_DIR}")
                }
                Shell::Bash(_) => fill(command),
            };
            shell.command(&line)
        }
    };
    keep_secrets(&mut command);
    hide(&mut command, std::env::vars_os().map(|(name, _)| name));
    command
        .current_dir(around.project)
        .envs(places)
        .env("CLAUDE_PROJECT_DIR", &project)
        .env("CLAUDE_CONFIG_DIR", with_slashes(&config))
        .envs([("PYTHONUTF8", "1"), ("NOVIFEX_INSIDE", "1")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (mut child, job) = Job::start_apart(&mut command).map_err(|e| e.to_string())?;
    let mut stdin = child.stdin.take().ok_or("no input")?;
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let line = format!("{input}\n");
    // A thread of its own, because a hook that does not read would hold us up. One that ends without reading is fine.
    std::thread::spawn(move || drop(stdin.write_all(line.as_bytes())));
    Ok(Running {
        child,
        job,
        out: Output::of(out.ok_or("no output")?),
        err: Output::of(err.ok_or("no errors")?),
        since: Instant::now(),
        turned: false,
    })
}

impl Running {
    /// Waits until it ends, but no longer than `limit` since its start. What it has started ends with it, unless it
    /// came to its own end. `may_turn` says that it may ask not to be waited for.
    pub fn wait(&mut self, limit: Duration, stop: &Stop, may_turn: bool) -> Waited {
        let mut late = false;
        let code = loop {
            match self.child.try_wait() {
                // One that was killed has no code of its own. It has failed.
                Ok(Some(status)) => break status.code().or(Some(-1)),
                Ok(None) => {}
                Err(_) => break None,
            }
            if may_turn && !self.turned && is_later(&self.out.bytes()) {
                self.turned = true;
                return Waited::Later;
            }
            late = self.since.elapsed() > limit;
            if late || stop.pressed() {
                break None;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        if code.is_none() {
            if let Some(job) = &self.job {
                job.end();
            }
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        let since = Instant::now();
        let open = |this: &Self| !this.out.reader.is_finished() || !this.err.reader.is_finished();
        while open(self) && since.elapsed() < PATIENCE {
            std::thread::sleep(Duration::from_millis(5));
        }
        if code.is_some()
            && let Some(job) = self.job.take()
        {
            job.let_go();
        }
        let text = |output: &Output| decode(&output.bytes()).replace("\r\n", "\n");
        let mut out = text(&self.out);
        if is_later(out.as_bytes()) {
            out = out.split_once('\n').map_or("", |(_, rest)| rest).into();
        }
        Waited::Ended(Ended {
            code,
            out,
            err: text(&self.err),
            late,
        })
    }
}

/// Whether the first line says `{"async": true}`.
fn is_later(out: &[u8]) -> bool {
    let first = out.split(|b| *b == b'\n').next().unwrap_or_default();
    first.first() == Some(&b'{')
        && serde_json::from_slice::<Value>(first).is_ok_and(|line| line["async"] == true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::{Later, On};
    use crate::testing::Temp;
    use serde_json::json;
    use std::ffi::OsStr;
    use std::path::PathBuf;

    struct Try {
        home: Temp,
        work: Temp,
        root: PathBuf,
        shell: Shell,
    }

    impl Try {
        fn new() -> Self {
            let (home, work) = (Temp::new(), Temp::new());
            let root = home
                .path()
                .join("plugins/\u{b0b4} \u{d50c}\u{b7ec}\u{adf8}\u{c778} a");
            std::fs::create_dir_all(&root).unwrap();
            let shell = Shell::find();
            Self {
                home,
                work,
                root,
                shell,
            }
        }

        fn script(&self, name: &str, text: &str) {
            std::fs::write(self.root.join(name), text).unwrap();
        }

        fn start(&self, run: Run, input: &Value) -> Result<Running, String> {
            let hook = Hook {
                plugin: "p".into(),
                root: self.root.clone(),
                on: On::Stop,
                matcher: String::new(),
                only_if: None,
                run,
                limit: Duration::from_secs(20),
                later: Later::No,
                failure_blocks: false,
            };
            let around = Around {
                home: self.home.path(),
                project: self.work.path(),
                shell: &self.shell,
            };
            start(&hook, input, &around)
        }

        fn go(&self, run: Run) -> Ended {
            let mut running = self.start(run, &json!({})).unwrap();
            ended(running.wait(Duration::from_secs(20), &Stop::default(), false))
        }
    }

    fn ended(waited: Waited) -> Ended {
        match waited {
            Waited::Ended(ended) => ended,
            Waited::Later => panic!("it goes on"),
        }
    }

    fn line(command: &str) -> Run {
        Run::Line {
            command: command.into(),
            shell: None,
        }
    }

    fn node(script: &str, more: &[&str]) -> Run {
        let args = ["-e", script].into_iter().chain(more.iter().copied());
        Run::Program {
            command: "node".into(),
            args: args.map(|a| a.to_string()).collect(),
        }
    }

    #[test]
    fn gets_the_input_and_the_variables() {
        let t = Try::new();
        t.script(
            "h.mjs",
            "import { readFileSync } from 'node:fs'\n\
             console.log(JSON.stringify({ input: JSON.parse(readFileSync(0, 'utf8')), at: process.cwd(), env: process.env }))",
        );
        let input = json!({"hook_event_name": "Stop", "text": "\u{d55c}\u{ae00} \"a\"\n"});
        let hook = line("node \"${CLAUDE_PLUGIN_ROOT}/h.mjs\"");
        let mut running = t.start(hook, &input).unwrap();
        let ended = ended(running.wait(Duration::from_secs(20), &Stop::default(), false));
        assert_eq!((ended.code, ended.err.as_str()), (Some(0), ""));
        let got: Value = serde_json::from_str(&ended.out).unwrap();
        assert_eq!(got["input"], input);
        assert_eq!(Path::new(got["at"].as_str().unwrap()), t.work.path());
        let home = with_slashes(t.home.path());
        let env = &got["env"];
        assert_eq!(env["CLAUDE_PLUGIN_ROOT"], with_slashes(&t.root));
        assert_eq!(env["CLAUDE_PLUGIN_DATA"], format!("{home}/hooks/data/p"));
        assert_eq!(env["CLAUDE_CONFIG_DIR"], format!("{home}/hooks/config"));
        assert_eq!(env["CLAUDE_PROJECT_DIR"], with_slashes(t.work.path()));
        assert_eq!(
            (&env["PYTHONUTF8"], &env["NOVIFEX_INSIDE"]),
            (&json!("1"), &json!("1"))
        );
        assert!(t.home.path().join("hooks/data/p").is_dir());
        assert!(t.home.path().join("hooks/config").is_dir());
    }

    #[test]
    fn hides_what_would_mislead_a_hook() {
        let names = |all: &[&str]| -> Vec<OsString> { all.iter().map(OsString::from).collect() };
        let mut command = Command::new("x");
        let known = names(&[
            "CLAUDECODE",
            "CLAUDE_CODE_ENTRYPOINT",
            "PLUGIN_ROOT",
            "PLUGIN_DATA",
            "PATH",
            "VIEWER_AUTOSTART_DRY",
        ]);
        hide(&mut command, known.into_iter());
        let gone: Vec<&OsStr> = command
            .get_envs()
            .filter(|(_, v)| v.is_none())
            .map(|(n, _)| n)
            .collect();
        assert_eq!(
            gone,
            [
                "CLAUDECODE",
                "CLAUDE_CODE_ENTRYPOINT",
                "PLUGIN_DATA",
                "PLUGIN_ROOT"
            ]
        );
    }

    #[test]
    fn keeps_output_and_errors_apart() {
        let ended = Try::new().go(line("echo one; echo two 1>&2; exit 3"));
        let parts = (ended.code, ended.out.trim(), ended.err.trim(), ended.late);
        assert_eq!(parts, (Some(3), "one", "two", false));
    }

    #[test]
    fn a_program_with_arguments_needs_no_shell() {
        let t = Try::new();
        let hook = node(
            "console.log(JSON.stringify(process.argv.slice(1)))",
            &["a b", "$X", "\u{d55c}\u{ae00}", "${CLAUDE_PROJECT_DIR}/x"],
        );
        let got: Vec<String> = serde_json::from_str(&t.go(hook).out).unwrap();
        let project = format!("{}/x", with_slashes(t.work.path()));
        assert_eq!(got, ["a b", "$X", "\u{d55c}\u{ae00}", &project]);
    }

    #[test]
    fn a_program_that_is_not_there_says_so() {
        let run = Run::Program {
            command: "no-such-program".into(),
            args: vec![],
        };
        assert!(Try::new().start(run, &json!({})).is_err());
        let ended = Try::new().go(line("no-such-program"));
        assert!(
            ended.code.is_some_and(|code| code != 0 && code != 2),
            "{ended:?}"
        );
    }

    #[test]
    fn does_not_wait_for_a_hook_that_reads_nothing() {
        let t = Try::new();
        let input = json!({"text": "x".repeat(1 << 20)});
        let since = Instant::now();
        let mut running = t.start(line("exit 0"), &input).unwrap();
        let ended = ended(running.wait(Duration::from_secs(20), &Stop::default(), false));
        assert_eq!(ended.code, Some(0));
        assert!(since.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn keeps_only_the_start_of_an_endless_output() {
        let hook = node(
            "process.stdout.write('x'.repeat(3 << 20), () => process.exit(0))",
            &[],
        );
        let ended = Try::new().go(hook);
        assert_eq!((ended.code, ended.out.len()), (Some(0), 1 << 20));
    }

    /// A program of its own that goes on writing into a file, until there is a file `stop`.
    const LEAVES: &str = "const child = require('child_process').spawn(process.execPath, ['-e', \
        \"const fs = require('fs'); setInterval(() => { if (fs.existsSync('stop')) process.exit(); fs.appendFileSync('beat', 'x') }, 30)\"], \
        { detached: true, stdio: process.argv[1] });\
        child.unref();\
        setInterval(() => { if (process.argv[2] === 'end' && require('fs').existsSync('beat')) process.exit(0) }, 10)";

    fn beats(t: &Try) -> bool {
        let size = || t.work.read("beat").len();
        std::thread::sleep(Duration::from_millis(100));
        let before = size();
        std::thread::sleep(Duration::from_millis(400));
        size() > before
    }

    #[test]
    fn what_a_finished_hook_leaves_behind_lives_on() {
        for output in ["ignore", "inherit"] {
            let t = Try::new();
            let mut running = t.start(node(LEAVES, &[output, "end"]), &json!({})).unwrap();
            let stop = Stop::default();
            let since = Instant::now();
            let ended = ended(running.wait(Duration::from_secs(20), &stop, false));
            let took = since.elapsed();
            drop(running);
            let beats = beats(&t);
            t.work.write("stop", "");
            assert_eq!(ended.code, Some(0), "{ended:?}");
            assert!(beats, "{output}");
            assert!(took < Duration::from_secs(5), "{output} {took:?}");
        }
    }

    #[test]
    fn ends_late_and_stopped_hooks_with_their_children() {
        let pressed = Stop::default();
        pressed.press();
        for (limit, stop) in [(1500, Stop::default()), (20_000, pressed)] {
            let t = Try::new();
            let mut running = t
                .start(node(LEAVES, &["ignore", "stay"]), &json!({}))
                .unwrap();
            let since = Instant::now();
            while !t.work.path().join("beat").exists() && !stop.pressed() {
                assert!(since.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(10));
            }
            let late = !stop.pressed();
            let ended = ended(running.wait(Duration::from_millis(limit), &stop, false));
            assert_eq!((ended.code, ended.late), (None, late));
            assert!(since.elapsed() < Duration::from_secs(10));
            assert!(!t.work.path().join("beat").exists() || !beats(&t));
        }
    }

    #[test]
    fn turns_into_a_later_one() {
        let t = Try::new();
        let script =
            "console.log('{\"async\":true}'); setTimeout(() => console.log('later'), 1500)";
        let mut running = t.start(node(script, &[]), &json!({})).unwrap();
        let stop = Stop::default();
        let limit = Duration::from_secs(20);
        assert!(matches!(running.wait(limit, &stop, true), Waited::Later));
        let ended = ended(running.wait(limit, &stop, false));
        assert_eq!((ended.code, ended.out.as_str()), (Some(0), "later\n"));
    }
}
