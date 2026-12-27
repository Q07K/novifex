//! `novifex`, the engine for the terminal. The desktop app starts the same program with `serve`.

mod run;
mod serve;

use std::process::ExitCode;

const HELP: &str = "\
novifex - a coding agent for your own models

  novifex run [options] <task>   Work on one task in this folder
  novifex list                   Show the newest chats
  novifex serve                  Speak JSON lines with an app
  novifex --version

Options for run:
  --server <address>   Address of the model server, for example http://localhost:8080/v1
  --model <name>       Model on that server
  --folder <path>      Folder to work in, this one by default
  --chat <id>          Go on with an earlier chat. With --model, it goes on with that model
  --yes                Run everything without asking. Only for folders you can throw away
  --look               Look only, change nothing
  --json               Print every event as a line of JSON
";

fn main() -> ExitCode {
    novifex_engine::die_with_me();
    let mut arguments = std::env::args().skip(1);
    match arguments.next().as_deref() {
        Some("run") => run::run(arguments),
        Some("list") => run::list(),
        Some("serve") => serve::serve(),
        Some("--version" | "-V") => {
            println!("novifex {}", novifex_engine::version());
            ExitCode::SUCCESS
        }
        None | Some("--help" | "-h" | "help") => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("There is no command \"{other}\".\n\n{HELP}");
            ExitCode::from(2)
        }
    }
}
