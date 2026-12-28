//! The start of every request: the system prompt and the tools. Written once for a chat and never changed, so that the
//! server can reuse what it has already read.

use crate::clock;
use crate::exec::{Folder, Shell};
use novifex_rules::context::Limits;
use novifex_rules::record::{Line, Tool};

/// Rules of the project beyond this would crowd out the work. A larger context has room for more: an eighth of it, at
/// four letters for a token.
const PROJECT_RULES: usize = 8000;
const CUT: &str = "[AGENTS.md goes on. Of its ";

/// The message comes first and the work second. It once began with "Do the whole task", and models answered a greeting in
/// an empty folder with a page that nobody wanted, because there had to be a task to finish.
/// Later they still took an empty folder, or its name, for a wish.
const HOW: &str = "\
How to work:
- The user's message decides what there is to do. Do all that it asks for, and nothing that it does not ask for. When it asks for no work, answer in words, without tools, and leave the folder as it is. An empty folder or the name of a folder is not a request.
- Once you work on something, go on until every part of it is finished, and do not stop to ask whether to continue.
- If the task has more than three parts, put all of them on your list with todo first, and mark them done as you go.
- Read a file before you change it. Keep to the style that is there.
- Space is limited: results of older tool calls are removed as the conversation grows. Write what you find out into files \
as you go, instead of collecting it in your head. Do not read again what you still see.
- Call several tools in one reply when they do not depend on each other.
- The user sees pictures right in your answer. If you made one, also an SVG, show it there: ![name](path in the folder).
- After a change, check it: run the tests or look at the result.
- If a tool fails, read the message and try another way. Never repeat the same call.
- At the end, answer in a few lines. After work, say what you did and what is left. Use the user's language.";

/// For chats with the tools of the canvas. Without it, models write a design as code, or take the file apart. Most chats
/// have these tools and never draw, so how to draw comes with the first look at the canvas, see `tools/canvas.rs`.
const CANVAS: &str = "\
Design: there is also a design canvas, for .fig files. Draw there with the canvas tools, instead of writing code, when \
the user wants something to look at before it is built: a design, a draft, a mockup, options to choose from, a design \
system, or a change in a .fig file. \"Make a page, a screen, an app\" asks for working code, also in an empty folder, and \
is not drawn first. What exists is changed where it exists, in the code or in the design. An empty canvas that is open is \
no order to draw. A place or a format that the user or a skill names always wins.";
/// The same if the user has switched on results, see `design/tools.rs`. They chose that, so drafts go there.
const CANVAS_BESIDE_RESULTS: &str = "\
Design: there is also a design canvas, for .fig files. Draw there with the canvas tools only when the user names the \
canvas or a .fig file, or points at a layer. Everything else to look at before it is built is made with artifact: a \
draft, options, a design system. A place or a format that the user or a skill names always wins.";
/// For both.
const BEGIN: &str = "\
- Begin with canvas_look: without a path it shows the design that is open now and what the user has selected. If none is \
open, canvas_open shows one of the folder or starts a new one.";
/// For a chat that can only look.
const CANVAS_LOOK: &str = "\
Design: canvas_look without a path shows the design that is open now and what the user has selected.";
/// For all of them.
const LAYERS: &str = "\
- Only the canvas tools can read a .fig file.
- [layer | name | file] in a message is a layer that the user points at, with its id. The comment below it is about that \
layer in that file, unless it asks for code. Do nothing beyond the comment.";

fn who(folder: &Folder) -> String {
    let folder = folder.root().display();
    format!("You are Novifex, a coding agent. You work in the folder {folder} by calling tools.\n")
}

/// Whether this system prompt was written for a chat in this folder.
pub fn is_for(system: &str, folder: &Folder) -> bool {
    system.starts_with(&who(folder))
}

pub fn head(
    folder: &Folder,
    shell: &Shell,
    tools: Vec<Tool>,
    notes: &str,
    limits: &Limits,
) -> Line {
    let mut system = format!(
        "{}\n{HOW}\n\nSystem: {}. Shell: {}. Date: {}.",
        who(folder),
        std::env::consts::OS,
        shell.name(),
        clock::today(),
    );
    let has = |name: &str| tools.iter().any(|t| t.name == name);
    if has("canvas_look") {
        let how = match (has("canvas_change"), has("artifact")) {
            (true, false) => format!("{CANVAS}\n{BEGIN}"),
            (true, true) => format!("{CANVAS_BESIDE_RESULTS}\n{BEGIN}"),
            (false, _) => CANVAS_LOOK.to_string(),
        };
        system.push_str(&format!("\n\n{how}\n{LAYERS}"));
    }
    if let Some(rules) = project_rules(folder, limits) {
        system.push_str(&format!("\n\nRules of this project (AGENTS.md):\n{rules}"));
    }
    if !notes.is_empty() {
        system.push_str(&format!(
            "\n\nNotes from earlier chats in this folder:\n{notes}"
        ));
    }
    Line::Head { system, tools }
}

/// If the project rules in this system prompt were cut: how many characters are there, and how many the file has.
pub fn cut(system: &str) -> Option<(usize, usize)> {
    let (_, told) = system.rsplit_once(CUT)?;
    let mut numbers = told.split(' ').filter_map(|word| word.parse().ok());
    let all = numbers.next()?;
    Some((numbers.next()?, all))
}

fn project_rules(folder: &Folder, limits: &Limits) -> Option<String> {
    let text = folder.text("AGENTS.md").ok()?.text;
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let short = crate::tools::fit(text, PROJECT_RULES.max(limits.compact as usize / 2));
    Some(if short.len() < text.len() {
        let count = |text: &str| text.chars().count();
        format!(
            "{short}{CUT}{} characters, only the first {} are above. Read the rest if you need it.]",
            count(text),
            count(short)
        )
    } else {
        short.to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Temp;
    use novifex_rules::context::weigh;

    #[test]
    fn the_opening_is_small_and_holds_the_project_rules() {
        let temp = Temp::new();
        temp.write("AGENTS.md", "Use tabs.\n");
        let folder = Folder::open(temp.path()).unwrap();
        let Line::Head { system, tools } = head(
            &folder,
            &Shell::PowerShell,
            crate::tools::basic().iter().map(|t| t.tool()).collect(),
            "",
            &Limits::new(8192),
        ) else {
            panic!()
        };
        assert_eq!(cut(&system), None);
        assert!(system.ends_with("(AGENTS.md):\nUse tabs."));
        let tools_size: u32 = tools
            .iter()
            .map(|t| weigh(&serde_json::to_string(t).unwrap()))
            .sum();
        assert!(
            weigh(&system) < 450 && tools_size < 900,
            "{} + {tools_size} tokens",
            weigh(&system)
        );
    }

    #[test]
    fn a_chat_with_the_canvas_hears_what_belongs_there() {
        let temp = Temp::new();
        let folder = Folder::open(temp.path()).unwrap();
        let of = |usable: fn(&str) -> bool| {
            let results = crate::design::tools(temp.path());
            let all = crate::tools::canvas::tools().into_iter().chain(results);
            let tools = all.map(|t| t.tool()).filter(|t| usable(&t.name)).collect();
            let limits = Limits::new(8192);
            let Line::Head { system, .. } = head(&folder, &Shell::PowerShell, tools, "", &limits)
            else {
                panic!()
            };
            system
        };
        let (none, looks, draws, both) = (
            of(|_| false),
            of(|name| name.starts_with("canvas_") && name != "canvas_change"),
            of(|name| name.starts_with("canvas_")),
            of(|_| true),
        );
        assert!(!none.contains("canvas") && !none.contains(".fig"));
        assert!(looks.contains("canvas_look") && !looks.contains("Draw there"));
        assert!(draws.contains("a draft, a mockup") && !draws.contains("artifact"));
        // Whoever has switched on results wants the drafts there.
        assert!(both.contains("made with artifact") && !both.contains("a draft, a mockup"));
        // Every chat pays for this.
        for text in [draws, both] {
            let more = weigh(&text) - weigh(&none);
            assert!(more < 260, "{more} tokens");
        }
    }

    #[test]
    fn says_how_much_of_long_rules_arrived() {
        let temp = Temp::new();
        temp.write("AGENTS.md", &"규칙을 지키세요. Keep it.\n".repeat(2000));
        let folder = Folder::open(temp.path()).unwrap();
        let arrived = |window| {
            let limits = Limits::new(window);
            let Line::Head { system, .. } =
                head(&folder, &Shell::PowerShell, vec![], "a note", &limits)
            else {
                panic!()
            };
            cut(&system)
        };
        let (small, all) = arrived(8192).unwrap();
        assert_eq!(all, 2000 * 19 - 1);
        assert!((4000..8000).contains(&small), "{small}");
        let (more, _) = arrived(65_536).unwrap();
        assert!(more > 3 * small, "{more}");
        assert_eq!(arrived(262_144), None);
    }
}
