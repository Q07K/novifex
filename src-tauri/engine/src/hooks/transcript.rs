//! A copy of the chat in the form in which Claude Code keeps its own. Hooks read it to know what was said and done.

use super::input::{self, Who};
use crate::clock;
use crate::exec::{Folder, Shell};
use novifex_rules::context::from_hook;
use novifex_rules::record::{Chat, Line, Nudge};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

fn all(home: &Path) -> PathBuf {
    home.join("hooks/transcripts")
}

fn of_helper(id: &str) -> String {
    format!("subagents/agent-{id}.jsonl")
}

pub fn place(home: &Path, who: &Who) -> PathBuf {
    match &who.agent {
        Some((id, _)) => all(home).join(&who.session).join(of_helper(id)),
        None => all(home).join(format!("{}.jsonl", who.session)),
    }
}

/// Forgets what there is about a chat and its helpers, or about one helper.
pub fn remove(home: &Path, chat: &str) {
    let all = all(home);
    // Most chats never had any of it.
    let _ = std::fs::remove_file(all.join(format!("{chat}.jsonl")));
    let _ = std::fs::remove_dir_all(all.join(chat));
    for of_chat in std::fs::read_dir(&all).into_iter().flatten().flatten() {
        let _ = std::fs::remove_file(of_chat.path().join(of_helper(chat)));
    }
}

/// It only ever grows.
pub struct Transcript {
    path: PathBuf,
    who: Who,
    /// The names of the rows in it. None as long as nobody has looked.
    known: Option<HashSet<String>>,
}

impl Transcript {
    pub fn open(home: &Path, who: &Who) -> Self {
        Self {
            path: place(home, who),
            who: who.clone(),
            known: None,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Adds what is new in the chat. The messages in `waits` are left out, because no hook has seen them yet. `at` are
    /// the times of the lines.
    pub fn catch_up(
        &mut self,
        chat: &Chat,
        at: &[u64],
        waits: &[usize],
        shell: &Shell,
        folder: &Folder,
    ) -> Result<(), String> {
        let cannot = |e: std::io::Error| {
            format!("The chat could not be written down for hooks, so they may miss something: {e}")
        };
        let known = match &mut self.known {
            Some(known) => known,
            none => none.insert(read(&self.path).map_err(cannot)?),
        };
        let mut new = String::new();
        let mut names = Vec::new();
        for (name, row) in rows(chat, at, waits, &self.who, shell, folder) {
            if !known.contains(&name) {
                new.push_str(&format!("{row}\n"));
                names.push(name);
            }
        }
        if new.is_empty() && self.path.exists() {
            return Ok(());
        }
        let parent = self.path.parent().unwrap_or(&self.path);
        std::fs::create_dir_all(parent).map_err(cannot)?;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(cannot)?;
        if let Err(why) = file.write_all(new.as_bytes()) {
            // Half a row may be in it.
            self.known = None;
            return Err(cannot(why));
        }
        known.extend(names);
        Ok(())
    }
}

/// The names of the rows in the file. Takes away half a row at its end.
fn read(path: &Path) -> std::io::Result<HashSet<String>> {
    let bytes = match std::fs::read(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(HashSet::new()),
        bytes => bytes?,
    };
    let whole = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |n| n + 1);
    if whole < bytes.len() {
        let file = OpenOptions::new().write(true).open(path)?;
        file.set_len(whole as u64)?;
    }
    let name = |row: &[u8]| {
        let row: Value = serde_json::from_slice(row).ok()?;
        Some(row["uuid"].as_str()?.to_string())
    };
    Ok(bytes[..whole]
        .split(|b| *b == b'\n')
        .filter_map(name)
        .collect())
}

/// Every row that the chat should have, with its name.
fn rows(
    chat: &Chat,
    at: &[u64],
    waits: &[usize],
    who: &Who,
    shell: &Shell,
    folder: &Folder,
) -> Vec<(String, Value)> {
    let own = who.own();
    let model = chat.about().model;
    let mut left_out = chat.barred();
    left_out.extend(chat.with_skills(waits.iter().copied().collect()));
    let mut prompt = 1;
    let mut began = HashSet::new();
    let mut rows = Vec::new();
    let spoken: Vec<(usize, &Line)> = chat.live().filter(|(_, l)| !l.is_aside()).collect();
    let is_skill = |line: &Line| {
        matches!(
            line,
            Line::Nudged {
                why: Nudge::Skill,
                ..
            }
        )
    };
    let pairs = spoken.windows(2).filter(|two| is_skill(two[1].1));
    let named: HashSet<usize> = pairs.map(|two| two[0].0).collect();
    let user = |content: Value| json!({"role": "user", "content": content});
    for (n, line) in chat.live().filter(|(n, _)| !left_out.contains(n)) {
        let said = |text: &str| {
            let name = text
                .split_whitespace()
                .next()
                .filter(|_| named.contains(&n));
            vec![user(name.map_or(text.into(), |name| {
                format!("<command-name>{name}</command-name>\n{text}").into()
            }))]
        };
        let (messages, mark) = match line {
            Line::Opened { first, .. } => (said(first.as_str()), None),
            Line::Said { text, .. } => {
                prompt = n;
                (said(text), None)
            }
            Line::Nudged { text, .. } => (
                vec![user(text.as_str().into())],
                Some(("isMeta", json!(true))),
            ),
            Line::Hooked { event, from, text } => {
                let text = from_hook(event, from, text);
                (vec![user(text.into())], Some(("isMeta", json!(true))))
            }
            Line::Summed { text, .. } => {
                let mark = ("isCompactSummary", json!(true));
                (vec![user(text.as_str().into())], Some(mark))
            }
            Line::Replied {
                text, calls, usage, ..
            } => {
                let says = Some(json!({"type": "text", "text": text}));
                let blocks = says.filter(|_| !text.is_empty()).into_iter();
                let blocks = blocks.chain(calls.iter().map(|call| {
                    let arguments = serde_json::from_str(&call.arguments).unwrap_or(Value::Null);
                    let (name, input) = input::tool(&call.tool, &arguments, folder, shell);
                    json!({
                        "type": "tool_use", "id": input::call_id(own, call.id),
                        "name": name, "input": input
                    })
                }));
                let usage = usage.unwrap_or_default();
                let usage = json!({
                    "input_tokens": usage.prompt.saturating_sub(usage.cached),
                    "cache_read_input_tokens": usage.cached,
                    "output_tokens": usage.reply
                });
                let message = |block: Value| {
                    json!({
                        "id": format!("msg_{own}_{n}"), "role": "assistant", "model": model,
                        "content": [block], "usage": usage
                    })
                };
                (blocks.map(message).collect(), None)
            }
            Line::Started { call } => {
                began.insert(*call);
                continue;
            }
            Line::Answered { call, ok, text, .. } => {
                let block = json!({
                    "type": "tool_result", "tool_use_id": input::call_id(own, *call),
                    "content": text, "is_error": !ok
                });
                let refused = ("toolDenialKind", json!("user-rejected"));
                let refused = (!began.contains(call)).then_some(refused);
                (vec![user(json!([block]))], refused)
            }
            _ => continue,
        };
        let time = clock::iso(at.get(n).copied().unwrap_or_default());
        for (k, message) in messages.into_iter().enumerate() {
            let name = format!("{own}-{n}-{k}");
            let mut row = json!({
                "type": message["role"], "uuid": name, "timestamp": time, "sessionId": who.session,
                "cwd": folder.root().to_string_lossy(), "isSidechain": who.agent.is_some(),
                "promptId": who.prompt_id(prompt), "message": message
            });
            if let Some((key, value)) = &mark {
                row[*key] = value.clone();
            }
            rows.push((name, row));
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Temp;
    use novifex_rules::record::{About, Call, Instruction, Nudge, Usage};
    use serde_json::json;

    struct Try {
        home: Temp,
        work: Temp,
        chat: Chat,
        who: Who,
    }

    impl Try {
        fn new(first: &str) -> Self {
            let about = About {
                model: "m".into(),
                ..About::default()
            };
            Self {
                home: Temp::new(),
                work: Temp::new(),
                chat: Chat::new(Instruction::new(first).unwrap(), about),
                who: Who::main("c1"),
            }
        }

        fn add(&mut self, line: Line) -> usize {
            self.chat.push(line).unwrap();
            self.chat.lines().len() - 1
        }

        fn reply(&mut self, text: &str, calls: &[(&str, Value)]) -> usize {
            let first = self.chat.next_id();
            let call = |(id, (tool, arguments)): (u32, &(&str, Value))| Call {
                id,
                tool: (*tool).into(),
                arguments: arguments.to_string(),
            };
            let usage = Usage {
                prompt: 100,
                cached: 60,
                reply: 7,
                ..Usage::default()
            };
            self.add(Line::Replied {
                text: text.into(),
                thinking: "hm".into(),
                calls: (first..).zip(calls).map(call).collect(),
                usage: Some(usage),
            })
        }

        fn answer(&mut self, call: u32, ok: bool, text: &str) -> usize {
            self.add(Line::Answered {
                call,
                ok,
                text: text.into(),
                pictures: Vec::new(),
            })
        }

        fn write(&self, to: &mut Transcript, waits: &[usize]) {
            let folder = Folder::open(self.work.path()).unwrap();
            let at: Vec<u64> = (0..self.chat.lines().len() as u64).collect();
            let bash = Shell::Bash("bash".into());
            to.catch_up(&self.chat, &at, waits, &bash, &folder).unwrap();
        }

        fn open(&self) -> Transcript {
            Transcript::open(self.home.path(), &self.who)
        }

        fn text(&self) -> String {
            std::fs::read_to_string(place(self.home.path(), &self.who)).unwrap()
        }

        fn rows(&self) -> Vec<Value> {
            let text = self.text();
            let rows = text.lines().map(|l| serde_json::from_str(l).unwrap());
            rows.collect()
        }

        /// What was said, in the order of the file.
        fn said(&self) -> Vec<String> {
            let text = |row: &Value| match &row["message"]["content"] {
                Value::String(text) => text.clone(),
                blocks => {
                    let block = &blocks[0];
                    let text = ["text", "name", "content"].map(|key| block[key].as_str());
                    text.into_iter().flatten().next().unwrap().into()
                }
            };
            self.rows().iter().map(text).collect()
        }
    }

    #[test]
    fn the_shape_that_plugins_read() {
        let mut t = Try::new("/p:s do it");
        t.add(Line::Titled { title: "t".into() });
        t.add(Line::Nudged {
            why: Nudge::Skill,
            text: "The steps.".into(),
        });
        let run = json!({"command": "ls"});
        let first = t.reply("Look.", &[("run", run.clone()), ("run", run.clone())]);
        t.add(Line::Started { call: 1 });
        t.answer(1, true, "a.txt");
        t.answer(2, false, "[The user did not allow this.]");
        t.add(Line::Hooked {
            event: "Stop".into(),
            from: "p".into(),
            text: "x".into(),
        });
        let second = t.add(Line::said("More."));
        t.add(Line::Summed {
            upto: second,
            text: "notes".into(),
        });
        t.write(&mut t.open(), &[]);

        let text = t.text();
        assert!(text.contains(r#""role":"assistant""#) && text.ends_with("}\n"));
        let rows = t.rows();
        for (n, row) in rows.iter().enumerate() {
            let all = ["sessionId", "cwd", "isSidechain"].map(|key| row[key].clone());
            let cwd = t.work.path().to_string_lossy();
            assert_eq!(all, [json!("c1"), json!(cwd), json!(false)], "{n}");
            assert_eq!(row["type"], row["message"]["role"]);
        }
        let user = |n: usize| {
            let row = &rows[n];
            assert_eq!(row["type"], "user");
            (&row["message"]["content"], &row["isMeta"], &row["promptId"])
        };
        let says = "<command-name>/p:s</command-name>\n/p:s do it";
        assert_eq!(user(0), (&json!(says), &Value::Null, &json!("c1-1")));
        assert_eq!(rows[0]["timestamp"], "1970-01-01T00:00:00.001Z");
        assert_eq!(user(1).0, "The steps.");
        assert_eq!(user(1).1, true);

        let blocks = [
            json!({"type": "text", "text": "Look."}),
            json!({"type": "tool_use", "id": "toolu_c1_1", "name": "Bash", "input": run}),
            json!({"type": "tool_use", "id": "toolu_c1_2", "name": "Bash", "input": run}),
        ];
        let id = format!("msg_c1_{first}");
        for (row, block) in rows[2..5].iter().zip(&blocks) {
            assert_eq!(row["type"], "assistant");
            let usage = json!({
                "input_tokens": 40, "cache_read_input_tokens": 60, "output_tokens": 7
            });
            assert_eq!(
                row["message"],
                json!({"id": id, "role": "assistant", "model": "m", "content": [block], "usage": usage})
            );
        }
        let result = |n: usize, call: &str, text: &str, failed: bool| {
            let block = json!({
                "type": "tool_result", "tool_use_id": call, "content": text, "is_error": failed
            });
            assert_eq!(rows[n]["message"]["content"], json!([block]));
        };
        result(5, "toolu_c1_1", "a.txt", false);
        result(6, "toolu_c1_2", "[The user did not allow this.]", true);
        assert_eq!(rows[5]["toolDenialKind"], Value::Null);
        assert_eq!(rows[6]["toolDenialKind"], "user-rejected");
        let hook = "[Hook of the plugin p, Stop]\nx\n[end of the hook]";
        assert_eq!(user(7), (&json!(hook), &json!(true), &json!("c1-1")));
        let prompt = format!("c1-{second}");
        assert_eq!(user(8), (&json!("More."), &Value::Null, &json!(prompt)));
        assert_eq!(user(9).0, "notes");
        assert_eq!(rows[9]["isCompactSummary"], true);
        assert_eq!(rows.len(), 10);
    }

    #[test]
    fn a_helper_has_a_file_of_its_own() {
        let mut t = Try::new("Look.");
        t.who = Who {
            session: "c1".into(),
            agent: Some(("h2".into(), "Explore")),
            prompt: Some(7),
        };
        t.reply("", &[("list", json!({}))]);
        t.write(&mut t.open(), &[]);
        let path = place(t.home.path(), &t.who);
        assert!(path.ends_with("hooks/transcripts/c1/subagents/agent-h2.jsonl"));
        for row in t.rows() {
            let all = ["sessionId", "promptId", "isSidechain"].map(|key| row[key].clone());
            assert_eq!(all, [json!("c1"), json!("c1-7"), json!(true)]);
        }
        let call = &t.rows()[1]["message"]["content"][0];
        assert_eq!(call["id"], "toolu_h2_1", "no two calls have the same name");

        let main = Who::main("c1");
        std::fs::write(place(t.home.path(), &main), "").unwrap();
        remove(t.home.path(), "h2");
        assert!(!path.exists() && place(t.home.path(), &main).exists());
        std::fs::write(&path, "").unwrap();
        remove(t.home.path(), "c1");
        assert!(!path.exists() && !place(t.home.path(), &main).exists());
    }

    #[test]
    fn goes_on_where_it_stopped() {
        let mut t = Try::new("one");
        let first = t.reply("two", &[]);
        let mut file = t.open();
        t.write(&mut file, &[]);
        t.write(&mut file, &[]);
        assert_eq!(t.said(), ["one", "two"]);
        t.add(Line::said("three"));
        t.write(&mut t.open(), &[]);
        assert_eq!(t.said(), ["one", "two", "three"]);

        // The program died while it wrote.
        let path = place(t.home.path(), &t.who);
        let whole = t.text();
        std::fs::write(&path, &whole[..whole.len() - 9]).unwrap();
        t.write(&mut t.open(), &[]);
        assert_eq!(t.text(), whole);

        t.add(Line::Rewound { to: first });
        t.add(Line::said("three, but better"));
        t.write(&mut t.open(), &[]);
        assert_eq!(t.said(), ["one", "two", "three", "three, but better"]);
        let rows = t.rows();
        let mut ids: Vec<&str> = rows.iter().map(|r| r["uuid"].as_str().unwrap()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 4);
    }

    #[test]
    fn waits_with_a_message_but_not_with_results() {
        let mut t = Try::new("one");
        t.reply("two", &[("list", json!({}))]);
        let said = t.add(Line::said("/a three"));
        t.add(Line::Nudged {
            why: Nudge::Skill,
            text: "steps".into(),
        });
        t.add(Line::Started { call: 1 });
        t.answer(1, true, "result");
        let mut file = t.open();
        t.write(&mut file, &[said]);
        assert_eq!(t.said(), ["one", "two", "Glob", "result"]);
        t.add(Line::Passed { line: said });
        t.write(&mut file, &[]);
        let whole = "<command-name>/a</command-name>\n/a three";
        assert_eq!(t.said()[4..], [whole, "steps"]);

        let secret = t.add(Line::said("swordfish"));
        t.write(&mut file, &[secret]);
        t.add(Line::Barred {
            line: secret,
            reason: "no".into(),
        });
        t.write(&mut file, &[]);
        t.write(&mut t.open(), &[]);
        assert!(!t.text().contains("swordfish"));
    }
}
