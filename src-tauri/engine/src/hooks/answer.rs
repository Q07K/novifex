//! What a hook has answered.

use super::program::Ended;
use super::{Hook, Later, On};
use novifex_rules::context::weigh;
use serde_json::Value;

/// So many characters of one text reach the model, as in Claude Code.
pub const MOST: usize = 10_000;
const NO_REASON: &str = "No reason was given.";

/// Texts go with the name of the plugin they are from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
    /// For the model.
    pub told: Vec<(String, String)>,
    /// What was about to happen must not, for this reason.
    pub block: Option<(String, String)>,
    /// The person has to decide, even if they have allowed it before.
    pub ask: Option<(String, String)>,
    /// The work ends here, and this says why.
    pub end: Option<String>,
    /// The no also ends the work.
    pub interrupt: bool,
    /// For the person.
    pub notices: Vec<String>,
    /// The same, but for what would come again and again.
    pub once: Vec<String>,
}

impl Answer {
    /// Leaves out the middle of what the model gets until all of it weighs no more than `most`.
    pub fn shorten(&mut self, on: On, most: u32) {
        let mut left = most;
        let mut is_short = false;
        // Only the person reads why a message was blocked.
        let why = self
            .block
            .as_mut()
            .filter(|_| !super::OF_MESSAGES.contains(&on));
        for (_, text) in self.told.iter_mut().chain(why) {
            let mut size = text.chars().count();
            let mut short = text.clone();
            while weigh(&short) > left && size > 0 {
                size = (size * left as usize / weigh(&short) as usize).min(size - 1);
                short = cut(text, size);
            }
            if size == 0 {
                short.clear();
            }
            left -= weigh(&short);
            is_short |= short != *text;
            *text = short;
        }
        self.told.retain(|(_, text)| !text.is_empty());
        if is_short {
            self.once.push(format!(
                "The hooks for {} say more than there is room for. The model does not get all of it.",
                on.name()
            ));
        }
    }
}

/// What an answer that says "block" does.
enum Block {
    /// It stops what was about to happen.
    Stops,
    /// It is too late for that, but the model hears the reason.
    Tells,
    Nothing,
}

fn block(on: On) -> Block {
    match on {
        On::UserPromptSubmit | On::UserPromptExpansion | On::PreToolUse | On::Stop => Block::Stops,
        On::PostToolUse | On::PostToolUseFailure => Block::Tells,
        On::SessionStart | On::SubagentStart | On::PermissionRequest | On::StopFailure => {
            Block::Nothing
        }
    }
}

/// Puts an answer together for one hook.
struct Reader<'a> {
    hook: &'a Hook,
    answer: Answer,
}

pub fn read(hook: &Hook, ended: Result<Ended, String>) -> Answer {
    let mut reader = Reader {
        hook,
        answer: Answer::default(),
    };
    match outcome(hook, ended) {
        Outcome::Fine(out) => reader.output(&out),
        Outcome::No { err, .. } => match hook.on {
            On::SessionStart | On::SubagentStart => reader.say(&or(&err, NO_REASON)),
            _ => reader.block(&err),
        },
        Outcome::Failed(why) => {
            let stops = hook.on == On::PermissionRequest
                || (hook.on != On::Stop && !matches!(block(hook.on), Block::Nothing));
            if !hook.failure_blocks || !stops {
                reader.answer.once.push(why);
            } else if matches!(block(hook.on), Block::Tells) {
                reader.tell(&why);
            } else {
                reader.answer.block = Some(reader.named(&why));
            }
        }
        Outcome::Stopped => {}
    }
    reader.answer
}

/// What a hook has left that nobody waited for, and whether it wakes the chat. The work has gone on, so there is nothing to
/// forbid any more. Claude Code gives its words for the person to the model too.
pub fn later(hook: &Hook, ended: Result<Ended, String>) -> (Answer, bool) {
    let mut reader = Reader {
        hook,
        answer: Answer::default(),
    };
    let mut wakes = false;
    match outcome(hook, ended) {
        Outcome::Fine(out) => {
            let out = json(&out).unwrap_or_default();
            reader.tell(text(&out["systemMessage"]));
            reader.tell(text(&out["hookSpecificOutput"]["additionalContext"]));
        }
        Outcome::No { err, out } if hook.later == Later::Wake => {
            reader.tell(&or(&err, &out));
            wakes = !reader.answer.told.is_empty();
        }
        Outcome::No { .. } | Outcome::Stopped => {}
        Outcome::Failed(why) => reader.answer.once.push(why),
    }
    (reader.answer, wakes)
}

/// One answer of all hooks that ran for the same thing, in the order of the settings.
pub fn together(all: Vec<Answer>) -> Answer {
    all.into_iter().fold(Answer::default(), |mut sum, one| {
        sum.told.extend(one.told);
        sum.notices.extend(one.notices);
        sum.once.extend(one.once);
        sum.block = sum.block.or(one.block);
        sum.ask = sum.ask.or(one.ask);
        sum.end = sum.end.or(one.end);
        sum.interrupt |= one.interrupt;
        sum
    })
}

enum Outcome {
    Fine(String),
    No {
        err: String,
        out: String,
    },
    Failed(String),
    /// By the person, who knows.
    Stopped,
}

fn outcome(hook: &Hook, ended: Result<Ended, String>) -> Outcome {
    let why = match ended {
        Ok(ended) => match ended.code {
            Some(0) => return Outcome::Fine(ended.out),
            Some(2) => {
                return Outcome::No {
                    err: ended.err,
                    out: ended.out,
                };
            }
            Some(code) => {
                let last = ended.err.lines().rfind(|line| !line.trim().is_empty());
                let last = last.map(|line| cut(line.trim(), 300));
                match last {
                    // Some programs say no more than their name.
                    Some(said) => format!("{said} (exit code {code})"),
                    None => format!("it ended with exit code {code}"),
                }
            }
            None if ended.late => {
                format!("it took longer than {} seconds", hook.limit.as_secs_f64())
            }
            None => return Outcome::Stopped,
        },
        Err(why) => why,
    };
    let (plugin, on) = (&hook.plugin, hook.on.name());
    Outcome::Failed(format!("The hook of {plugin} for {on} failed: {why}"))
}

impl Reader<'_> {
    fn output(&mut self, out: &str) {
        let on = self.hook.on;
        if on == On::StopFailure {
            return;
        }
        let Some(out) = json(out) else {
            if matches!(
                on,
                On::SessionStart | On::UserPromptSubmit | On::UserPromptExpansion
            ) {
                self.tell(out);
            }
            return;
        };
        let special = &out["hookSpecificOutput"];
        self.tell(text(&special["additionalContext"]));
        if out["decision"] == "block" {
            self.block(text(&out["reason"]));
        }
        if on == On::PreToolUse {
            let why = text(&special["permissionDecisionReason"]);
            match text(&special["permissionDecision"]) {
                "deny" => self.block(why),
                "ask" => self.answer.ask = Some(self.named(why)),
                // Only the person allows something here.
                _ => {}
            }
        }
        let decision = &special["decision"];
        if on == On::PermissionRequest && decision["behavior"] == "deny" {
            self.answer.block = Some(self.named(text(&decision["message"])));
            self.answer.interrupt = decision["interrupt"] == true;
        }
        let changed = [special, decision].map(|from| &from["updatedInput"]);
        if matches!(on, On::PreToolUse | On::PermissionRequest)
            && self.answer.block.is_none()
            && changed.iter().any(|input| !input.is_null())
        {
            // With the old input, just what the hook wanted to prevent could happen.
            let why = "The hook wants another input for this tool, but Novifex cannot change the input. So it did not run.";
            self.answer.block = Some(self.named(why));
        }
        let plugin = &self.hook.plugin;
        if !special["updatedToolOutput"].is_null() {
            self.answer.once.push(format!(
                "A hook of {plugin} wants to change the result of a tool, but Novifex cannot change the result. The model got it as it was."
            ));
        }
        if out["continue"] == false {
            let why = or(text(&out["stopReason"]), NO_REASON);
            let plugin = &self.hook.plugin;
            self.answer.end = Some(format!("Ended by the hook of {plugin}: {why}"));
        }
        let message = text(&out["systemMessage"]);
        if !message.is_empty() {
            self.say(message);
        }
    }

    fn block(&mut self, why: &str) {
        match block(self.hook.on) {
            Block::Stops => self.answer.block = Some(self.named(why)),
            Block::Tells => self.tell(&or(why, NO_REASON)),
            Block::Nothing => {}
        }
    }

    fn named(&self, why: &str) -> (String, String) {
        (self.hook.plugin.clone(), cut(&or(why, NO_REASON), MOST))
    }

    fn tell(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let (plugin, on) = (&self.hook.plugin, self.hook.on.name());
        let size = text.chars().count();
        if size > MOST {
            self.answer.once.push(format!(
                "Only {MOST} of the {size} characters from the hook of {plugin} for {on} go to the model."
            ));
        }
        self.answer.told.push((plugin.clone(), cut(text, MOST)));
    }

    /// To the person.
    fn say(&mut self, text: &str) {
        let text = format!("Hook of {}: {}", self.hook.plugin, cut(text.trim(), MOST));
        self.answer.notices.push(text);
    }
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default().trim()
}

fn or(text: &str, other: &str) -> String {
    let text = text.trim();
    if text.is_empty() { other.trim() } else { text }.into()
}

fn json(out: &str) -> Option<Value> {
    let out = out.trim_start_matches('\u{feff}').trim();
    let value: Option<Value> = serde_json::from_str(out).ok();
    value.filter(Value::is_object)
}

/// Leaves out the middle of what has more characters than `most`.
pub fn cut(text: &str, most: usize) -> String {
    const MARK: &str = "\n[…]\n";
    let size = text.chars().count();
    if size <= most {
        return text.into();
    }
    let keep = most.saturating_sub(MARK.chars().count());
    let head: String = text.chars().take(keep / 2).collect();
    let tail: String = text.chars().skip(size - (keep - keep / 2)).collect();
    format!("{head}{MARK}{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::{Later, Run};
    use serde_json::json;
    use std::time::Duration;

    fn hook(on: On) -> Hook {
        Hook {
            plugin: "p".into(),
            root: "/p".into(),
            on,
            matcher: String::new(),
            only_if: None,
            run: Run::Line {
                command: "x".into(),
                shell: None,
            },
            limit: Duration::from_secs(5),
            later: Later::No,
            failure_blocks: false,
        }
    }

    fn ended(code: i32, out: &str, err: &str) -> Result<Ended, String> {
        Ok(Ended {
            code: Some(code),
            out: out.into(),
            err: err.into(),
            late: false,
        })
    }

    fn says(on: On, out: &Value) -> Answer {
        read(&hook(on), ended(0, &out.to_string(), ""))
    }

    fn of_p(text: &str) -> (String, String) {
        ("p".into(), text.into())
    }

    fn told(text: &str) -> Answer {
        Answer {
            told: vec![of_p(text)],
            ..Answer::default()
        }
    }

    fn blocked(why: &str) -> Answer {
        Answer {
            block: Some(of_p(why)),
            ..Answer::default()
        }
    }

    fn notice(text: &str) -> Answer {
        Answer {
            notices: vec![text.into()],
            ..Answer::default()
        }
    }

    fn once(text: &str) -> Answer {
        Answer {
            once: vec![text.into()],
            ..Answer::default()
        }
    }

    #[test]
    fn many_words_do_not_fill_the_context() {
        let long = |c: &str| ("p".to_string(), c.repeat(4000));
        let mut all = Answer {
            told: vec![long("a"), long("\u{ac00}"), long("b")],
            ..Answer::default()
        };
        let mut few = all.clone();
        few.shorten(On::SessionStart, 9000);
        assert_eq!(few, all, "1000 and 4000 and 1000");
        all.shorten(On::SessionStart, 3000);
        let weights: Vec<u32> = all.told.iter().map(|(_, text)| weigh(text)).collect();
        assert!(
            weights[0] == 1000 && (1800..=2000).contains(&weights[1]),
            "{weights:?}"
        );
        assert!(weights.iter().sum::<u32>() <= 3000);
        assert!(all.told[1].1.contains("[\u{2026}]"));
        assert_eq!(all.once.len(), 1);

        let no = |on| {
            let mut no = Answer {
                block: Some(long("a")),
                ..Answer::default()
            };
            no.shorten(on, 100);
            weigh(&no.block.unwrap().1)
        };
        assert!(no(On::PreToolUse) <= 100 && no(On::UserPromptSubmit) == 1000);
    }

    const EVERY: [On; 10] = On::ALL;

    #[test]
    fn exit_codes() {
        for on in EVERY {
            let two = read(&hook(on), ended(2, "out", " no \n"));
            let expected = match on {
                On::UserPromptSubmit | On::UserPromptExpansion | On::PreToolUse | On::Stop => {
                    blocked("no")
                }
                On::PostToolUse | On::PostToolUseFailure => told("no"),
                On::PermissionRequest | On::StopFailure => Answer::default(),
                On::SessionStart | On::SubagentStart => notice("Hook of p: no"),
            };
            assert_eq!(two, expected, "{on:?}");

            let plain = read(&hook(on), ended(0, "a word\n", "ignored"));
            let heard = [
                On::SessionStart,
                On::UserPromptSubmit,
                On::UserPromptExpansion,
            ];
            let expected = if heard.contains(&on) {
                told("a word")
            } else {
                Answer::default()
            };
            assert_eq!(plain, expected, "{on:?}");
        }
        let silent = read(&hook(On::PreToolUse), ended(2, "", ""));
        assert_eq!(silent, blocked("No reason was given."));
    }

    #[test]
    fn a_hook_that_fails_changes_nothing() {
        let late = || {
            Ok(Ended {
                code: None,
                out: String::new(),
                err: String::new(),
                late: true,
            })
        };
        let fails = [
            (
                ended(1, "", "a\nlast line\n"),
                "The hook of p for PreToolUse failed: last line (exit code 1)",
            ),
            (
                ended(127, "", ""),
                "The hook of p for PreToolUse failed: it ended with exit code 127",
            ),
            (
                late(),
                "The hook of p for PreToolUse failed: it took longer than 5 seconds",
            ),
            (
                Err("cannot start".into()),
                "The hook of p for PreToolUse failed: cannot start",
            ),
        ];
        for (ended, text) in fails {
            assert_eq!(read(&hook(On::PreToolUse), ended), once(text));
        }
        // Someone pressed stop. Nobody has to be told.
        let stopped = Ok(Ended {
            code: None,
            out: String::new(),
            err: String::new(),
            late: false,
        });
        assert_eq!(read(&hook(On::PreToolUse), stopped), Answer::default());
        assert_eq!(
            read(&hook(On::StopFailure), ended(0, "{\"continue\":false}", "")),
            Answer::default()
        );
    }

    #[test]
    fn a_failure_can_count_as_a_no() {
        for on in EVERY {
            let guard = Hook {
                failure_blocks: true,
                ..hook(on)
            };
            let got = read(&guard, ended(1, "", "broken"));
            let why = format!(
                "The hook of p for {} failed: broken (exit code 1)",
                on.name()
            );
            let expected = match on {
                On::UserPromptSubmit
                | On::UserPromptExpansion
                | On::PreToolUse
                | On::PermissionRequest => blocked(&why),
                On::PostToolUse | On::PostToolUseFailure => told(&why),
                _ => once(&why),
            };
            assert_eq!(got, expected, "{on:?}");
        }
    }

    #[test]
    fn every_field() {
        let special = |on: On, mut field: Value| {
            field["hookEventName"] = on.name().into();
            says(on, &json!({"hookSpecificOutput": field}))
        };
        for on in [
            On::SessionStart,
            On::UserPromptSubmit,
            On::PreToolUse,
            On::PostToolUse,
            On::SubagentStart,
            On::Stop,
        ] {
            assert_eq!(
                special(on, json!({"additionalContext": "text"})),
                told("text")
            );
        }
        let permission = |what: &str| {
            let field = json!({"permissionDecision": what, "permissionDecisionReason": "why"});
            special(On::PreToolUse, field)
        };
        assert_eq!(permission("deny"), blocked("why"));
        assert_eq!(
            permission("ask"),
            Answer {
                ask: Some(of_p("why")),
                ..Answer::default()
            }
        );
        assert_eq!(permission("allow"), Answer::default());
        assert_eq!(permission("defer"), Answer::default());

        let decision = |field: Value| special(On::PermissionRequest, json!({"decision": field}));
        assert_eq!(
            decision(json!({"behavior": "deny", "message": "why"})),
            blocked("why")
        );
        let all = decision(json!({"behavior": "deny", "message": "why", "interrupt": true}));
        assert_eq!(
            all,
            Answer {
                interrupt: true,
                ..blocked("why")
            }
        );
        assert_eq!(decision(json!({"behavior": "allow"})), Answer::default());

        for on in [
            On::UserPromptSubmit,
            On::UserPromptExpansion,
            On::Stop,
            On::PreToolUse,
        ] {
            assert_eq!(
                says(on, &json!({"decision": "block", "reason": "why"})),
                blocked("why")
            );
            assert_eq!(
                says(on, &json!({"decision": "block"})),
                blocked("No reason was given.")
            );
            assert_eq!(says(on, &json!({"decision": "approve"})), Answer::default());
        }
        for on in [On::PostToolUse, On::PostToolUseFailure] {
            assert_eq!(
                says(on, &json!({"decision": "block", "reason": "why"})),
                told("why")
            );
        }
        let end = says(
            On::Stop,
            &json!({"continue": false, "stopReason": "enough"}),
        );
        assert_eq!(
            end,
            Answer {
                end: Some("Ended by the hook of p: enough".into()),
                ..Answer::default()
            }
        );
        assert_eq!(
            says(On::Stop, &json!({"systemMessage": "a"})),
            notice("Hook of p: a")
        );
        assert_eq!(
            says(On::Stop, &json!({"metrics": 1, "suppressOutput": true})),
            Answer::default()
        );

        for on in [On::PreToolUse, On::PermissionRequest] {
            let changed = match on {
                On::PreToolUse => special(
                    on,
                    json!({"permissionDecision": "allow", "updatedInput": {}}),
                ),
                _ => special(
                    on,
                    json!({"decision": {"behavior": "allow", "updatedInput": {}}}),
                ),
            };
            let (_, why) = changed.block.unwrap();
            assert!(why.contains("cannot change the input"), "{why}");
        }
        let output = special(On::PostToolUse, json!({"updatedToolOutput": "x"}));
        assert!(output.once[0].contains("cannot change the result"));
    }

    #[test]
    fn output_in_odd_shapes() {
        let bom = "\u{feff}{\"systemMessage\":\"a\"}\r\n";
        assert_eq!(
            read(&hook(On::Stop), ended(0, bom, "")),
            notice("Hook of p: a")
        );
        let broken = "{ not json";
        assert_eq!(
            read(&hook(On::SessionStart), ended(0, broken, "")),
            told(broken)
        );
        assert_eq!(
            read(&hook(On::SessionStart), ended(0, "[1]", "")),
            told("[1]")
        );
        assert_eq!(
            read(&hook(On::SessionStart), ended(0, " \n", "")),
            Answer::default()
        );
    }

    #[test]
    fn a_long_text_loses_its_middle() {
        let long = format!("a{}z", "\u{ac00}".repeat(20_000));
        let got = read(&hook(On::SessionStart), ended(0, &long, ""));
        let text = &got.told[0].1;
        assert!(text.chars().count() <= 10_000, "{}", text.chars().count());
        assert!(text.starts_with('a') && text.ends_with('z'));
        assert_eq!(
            got.once,
            [
                "Only 10000 of the 20002 characters from the hook of p for SessionStart go to the model."
            ]
        );
        let fits = "x".repeat(10_000);
        assert_eq!(
            read(&hook(On::SessionStart), ended(0, &fits, "")),
            told(&fits)
        );
    }

    #[test]
    fn together_the_strictest_wins() {
        let ask = Answer {
            ask: Some(of_p("ask")),
            ..Answer::default()
        };
        let end = Answer {
            end: Some("end".into()),
            ..Answer::default()
        };
        let all = together(vec![
            told("1"),
            ask,
            blocked("2"),
            blocked("3"),
            notice("n"),
            told("4"),
            end,
        ]);
        let expected = Answer {
            told: vec![of_p("1"), of_p("4")],
            block: Some(of_p("2")),
            ask: Some(of_p("ask")),
            end: Some("end".into()),
            interrupt: false,
            notices: vec!["n".into()],
            once: Vec::new(),
        };
        assert_eq!(all, expected);
        // One that interrupts counts also if it is not the first that says no.
        let stop = Answer {
            interrupt: true,
            ..blocked("2")
        };
        assert!(together(vec![blocked("1"), stop]).interrupt);
    }

    #[test]
    fn a_hook_behind_only_tells_the_model() {
        let of = |kind, ended| {
            later(
                &Hook {
                    later: kind,
                    ..hook(On::PostToolUse)
                },
                ended,
            )
        };
        let out = json!({
            "systemMessage": "a",
            "decision": "block",
            "reason": "no",
            "continue": false,
            "hookSpecificOutput": {"additionalContext": "b", "permissionDecision": "deny"}
        });
        let both = Answer {
            told: vec![of_p("a"), of_p("b")],
            ..Answer::default()
        };
        assert_eq!(
            of(Later::Async, ended(0, &out.to_string(), "")),
            (both, false)
        );
        assert_eq!(
            of(Later::Async, ended(0, "words", "")),
            (Answer::default(), false)
        );
        assert_eq!(of(Later::Wake, ended(2, "out", "err")), (told("err"), true));
        assert_eq!(of(Later::Wake, ended(2, "out", "")), (told("out"), true));
        assert_eq!(
            of(Later::Wake, ended(2, "", "")),
            (Answer::default(), false)
        );
        assert_eq!(
            of(Later::Async, ended(2, "", "err")),
            (Answer::default(), false)
        );
        let (failed, wakes) = of(Later::Wake, ended(1, "", "broken"));
        assert_eq!((failed.once.len(), wakes), (1, false));
    }
}
