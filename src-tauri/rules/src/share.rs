//! What a request is made of, share by share, and how the guess for each is fitted to what the server counted.

use crate::context::{
    CLEARED, CUT, GO_ON, Sent, TAKEN, UNSEEN, cleared, from_hook, look, scale, weigh, weigh_call,
    weigh_tool,
};
use crate::record::{Call, Chat, Line, Nudge, Picture, Tool, Usage, Why};
use std::collections::{HashMap, HashSet};

/// Where the parts of a system prompt begin. `opening.rs` of the engine writes them in this order.
const NOTES: &str = "\n\nNotes from earlier chats in this folder:\n";
const RULES: &str = "\n\nRules of this project (AGENTS.md):\n";
const CANVAS: &str = "\n\nDesign: ";

/// The guess may be wrong by this much. Beyond that, it explains nothing or not all.
const OFF: (u64, u64) = (2, 3);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What<'a> {
    /// The parts of the system prompt: how to work, how to use the canvas, the rules of the project and the notes.
    Guide,
    Canvas,
    Rules,
    Notes,
    Tool(&'a Tool),
    Said(&'a str),
    Picture(&'a Picture),
    /// Stands for pictures that are not sent.
    Unseen,
    Reply(&'a str),
    Thinking(&'a str),
    /// A call, or the result of this call.
    Call(&'a Call),
    Nudge(Nudge, &'a str),
    Hook(&'a str),
    GoOn,
    Summary(&'a str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share<'a> {
    pub what: What<'a>,
    /// The line of the record that it comes from. The system prompt and the tools have no place in the chat.
    pub line: Option<usize>,
    /// In tokens. The sum is the guess for the request.
    pub guess: u32,
    /// So many letters of it are not ASCII.
    wide: u32,
}

impl Share<'_> {
    /// The guess takes every letter of Korean for a token, so that the context never overflows. We assume that models
    /// need fewer, about 0.6. Without that, Korean would look too large beside English and code.
    pub fn weight(&self) -> u32 {
        self.guess - self.wide * 2 / 5
    }
}

/// What the last message is, because what follows a message of the same side is joined to it.
#[derive(Default)]
enum Last {
    #[default]
    None,
    /// With its ASCII letters and its other ones.
    User(usize, usize),
    Model,
    Result,
}

#[derive(Default)]
struct Shares<'a> {
    all: Vec<Share<'a>>,
    last: Last,
}

impl<'a> Shares<'a> {
    /// `texts` are what the guess was made of.
    fn add(&mut self, what: What<'a>, line: Option<usize>, guess: u32, texts: &[&str]) {
        let wide = wide(texts);
        self.all.push(Share {
            what,
            line,
            guess,
            wide,
        });
    }

    fn system(&mut self, system: &str) {
        let (rest, notes) = system.split_at(system.rfind(NOTES).unwrap_or(system.len()));
        let (rest, rules) = rest.split_at(rest.find(RULES).unwrap_or(rest.len()));
        let (guide, canvas) = rest.split_at(rest.find(CANVAS).unwrap_or(rest.len()));
        let mut end = 0;
        for (what, text) in [
            (What::Guide, guide),
            (What::Canvas, canvas),
            (What::Rules, rules),
            (What::Notes, notes),
        ] {
            let before = weigh(&system[..end]);
            end += text.len();
            if !text.is_empty() {
                self.add(what, None, weigh(&system[..end]) - before, &[text]);
            }
        }
    }

    /// A text on the side of the person.
    fn user(&mut self, what: What<'a>, line: usize, text: &str) {
        let (plain, other) = count(text);
        let (before, now) = match self.last {
            Last::User(p, o) => (tokens(p, o), (p + 2 + plain, o + other)),
            _ => (0, (plain, other)),
        };
        let start = if before == 0 { 4 } else { 0 };
        self.last = Last::User(now.0, now.1);
        let guess = tokens(now.0, now.1) - before + start;
        self.add(what, Some(line), guess, &[text]);
    }

    fn said(&mut self, line: usize, text: &'a str, pictures: &'a [Picture], seen: bool) {
        if !pictures.is_empty() {
            if seen {
                for one in pictures {
                    self.add(
                        What::Picture(one),
                        Some(line),
                        look(std::slice::from_ref(one)),
                        &[],
                    );
                }
                self.last = Last::None;
            } else {
                self.user(What::Unseen, line, UNSEEN);
            }
        }
        self.user(What::Said(text), line, text);
    }

    fn reply(&mut self, line: usize, text: &'a str, calls: &'a [Call]) {
        // Without words, the message itself belongs to its first call.
        let mut rest = weigh(text) + 4;
        if !text.is_empty() || calls.is_empty() {
            let guess = std::mem::take(&mut rest);
            self.add(What::Reply(text), Some(line), guess, &[text]);
        }
        for call in calls {
            let guess = weigh_call(call) + std::mem::take(&mut rest);
            self.add(What::Call(call), Some(line), guess, &[&call.arguments]);
        }
        self.last = Last::Model;
    }
}

fn count(text: &str) -> (usize, usize) {
    let plain = text.bytes().filter(u8::is_ascii).count();
    (plain, text.chars().filter(|c| !c.is_ascii()).count())
}

fn wide(texts: &[&str]) -> u32 {
    texts.iter().map(|text| count(text).1 as u32).sum()
}

fn tokens(plain: usize, other: usize) -> u32 {
    (plain.div_ceil(4) + other) as u32
}

/// Everything in the request for this chat as it is now, in the order of `context::request`, whose guess is the sum.
pub fn shares(chat: &Chat) -> Vec<Share<'_>> {
    let mut all = Shares::default();
    if let Some((system, tools)) = chat.head() {
        all.system(system);
        for tool in tools {
            all.add(
                What::Tool(tool),
                None,
                weigh_tool(tool),
                &[&tool.description],
            );
        }
    }
    let hidden = chat.live().any(|(_, line)| matches!(line, Line::Hidden));
    let Sent {
        gone,
        shown,
        taken,
        barred,
    } = Sent::of(chat);
    let pictures = if barred.contains(&1) {
        &[]
    } else {
        chat.pictures()
    };
    all.said(1, chat.opening(), pictures, !hidden);
    let notes = summed(chat);
    if let Some((line, _, text)) = notes {
        all.user(What::Summary(text), line, text);
    }
    let from = notes.map_or(2, |(_, upto, _)| upto);
    let mut calls: HashMap<u32, &Call> = HashMap::new();
    let mut open: HashSet<u32> = HashSet::new();
    // Messages that were typed while tools ran belong after their answers.
    let mut held: Vec<(usize, &Line)> = Vec::new();
    // The pictures that tools took come after all answers, too.
    let mut looks: Vec<(usize, &Call, u32)> = Vec::new();
    let sent = chat
        .live()
        .filter(|(n, _)| *n >= from && !barred.contains(n));
    for (n, line) in sent {
        match line {
            Line::Said { .. } | Line::Nudged { .. } | Line::Hooked { .. } => held.push((n, line)),
            Line::Replied {
                text, calls: new, ..
            } => {
                open = new.iter().map(|c| c.id).collect();
                calls.extend(new.iter().map(|c| (c.id, c)));
                all.reply(n, text, new);
            }
            Line::Cut { text, why } if !text.trim().is_empty() => {
                all.reply(n, kept(text, *why), &[]);
            }
            Line::Continued if matches!(all.last, Last::Model) => all.user(What::GoOn, n, GO_ON),
            Line::Answered {
                call,
                text,
                pictures,
                ..
            } => {
                let text = if gone.contains(call) { CLEARED } else { text };
                if let Some(of) = calls.get(call) {
                    if taken.contains(call) {
                        looks.push((n, *of, look(pictures)));
                    }
                    all.add(What::Call(of), Some(n), weigh(text) + 8, &[text]);
                    all.last = Last::Result;
                }
                open.remove(call);
            }
            _ => {}
        }
        if open.is_empty() {
            // The words after the pictures belong to the last of them.
            let last = looks.last().map(|(n, of, _)| (*n, *of));
            for (n, of, guess) in looks.drain(..) {
                all.add(What::Call(of), Some(n), guess, &[]);
                all.last = Last::None;
            }
            if let Some((n, of)) = last {
                all.user(What::Call(of), n, TAKEN);
            }
            for (n, line) in held.drain(..) {
                match line {
                    Line::Said { text, pictures } => all.said(n, text, pictures, n > shown),
                    Line::Nudged { why, text } => all.user(What::Nudge(*why, text), n, text),
                    Line::Hooked { event, from, text } => {
                        all.user(What::Hook(text), n, &from_hook(event, from, text));
                    }
                    _ => {}
                }
            }
        }
    }
    all.all
}

/// What the model still sees of a reply that broke off.
fn kept(text: &str, why: Why) -> &str {
    let text = text.trim();
    let start = match why {
        Why::Server => text.chars().count().saturating_sub(CUT),
        _ => 0,
    };
    let at = |n| text.char_indices().nth(n).map_or(text.len(), |(i, _)| i);
    &text[at(start)..at(start + CUT)]
}

fn summed(chat: &Chat) -> Option<(usize, usize, &str)> {
    chat.live().rev().find_map(|(n, line)| match line {
        Line::Summed { upto, text } => Some((n, *upto, text.as_str())),
        _ => None,
    })
}

/// The newest reply whose request the server counted.
#[derive(Clone, Copy, Debug)]
pub struct Counted<'a> {
    pub usage: Usage,
    /// The request was made from what stood before this line…
    pub before: usize,
    /// …and this one holds the reply.
    pub line: usize,
    reply: &'a Line,
}

pub fn counted(chat: &Chat) -> Option<Counted<'_>> {
    let mut later = None;
    chat.live().rev().find_map(|(n, line)| {
        let found = match (line, later) {
            (Line::Replied { usage, .. }, _) => usage.map(|usage| (usage, n, line)),
            // A reply that became too long is counted in a line of its own.
            (Line::Spent { usage }, Some((at, reply))) => Some((*usage, at, reply)),
            _ => None,
        };
        later = Some((n, line)).filter(|(_, line)| {
            matches!(
                line,
                Line::Cut {
                    why: Why::Length,
                    ..
                }
            )
        });
        let (usage, line, reply) = found.filter(|(usage, ..)| usage.prompt > 0)?;
        Some(Counted {
            usage,
            before: n,
            line,
            reply,
        })
    })
}

impl<'a> Counted<'a> {
    /// What the model wrote. The thinking of older replies is not sent again, so only here it takes room.
    pub fn reply(&self) -> Vec<Share<'a>> {
        let (text, thinking, calls): (&str, &str, &[Call]) = match self.reply {
            Line::Replied {
                text,
                thinking,
                calls,
                ..
            } => (text, thinking, calls),
            Line::Cut { text, .. } => (text, "", &[]),
            _ => ("", "", &[]),
        };
        let mut all = Shares::default();
        let line = Some(self.line);
        for (what, text) in [
            (What::Thinking(thinking), thinking),
            (What::Reply(text), text),
        ] {
            if !text.is_empty() {
                all.add(what, line, weigh(text), &[text]);
            }
        }
        for call in calls {
            let guess = weigh(&call.arguments) + weigh(&call.tool);
            all.add(What::Call(call), line, guess, &[&call.arguments]);
        }
        all.all
    }

    /// The chat as it stood when the request went out, and the chat as it is now, both as this model gets them: the
    /// record does not say that a model sees no pictures, but the guess of that time tells.
    pub fn then_and_now(&self, chat: &Chat) -> (Chat, Chat) {
        let mut then = chat.clone();
        if self.before < then.lines().len() {
            let _ = then.push(Line::Rewound {
                to: self.before - 1,
            });
        }
        let is_it = |chat: &Chat| sum(&shares(chat)) == self.usage.guess;
        if !is_it(&then) {
            let mut blind = then.clone();
            if blind.push(Line::Hidden).is_ok() && is_it(&blind) {
                let mut now = chat.clone();
                let _ = now.push(Line::Hidden);
                return (blind, now);
            }
        }
        (then, chat.clone())
    }
}

pub fn sum(shares: &[Share]) -> u32 {
    shares.iter().map(|s| s.guess).sum()
}

/// Makes guesses add up to what the server counted, and says what is left over. A guess that is off by too much is not
/// stretched any further, and one that is far too large explains nothing at all.
pub fn fit(guesses: &[u32], counted: u32) -> (Vec<u32>, u32) {
    let all: u64 = guesses.iter().map(|g| u64::from(*g)).sum();
    let counted = u64::from(counted);
    if counted == 0 || all > counted * OFF.0 {
        return (vec![0; guesses.len()], counted as u32);
    }
    let explained = counted.min(all * OFF.1);
    let mut fitted = Vec::with_capacity(guesses.len());
    // Rounding each end instead of each length keeps the sum exact.
    let (mut guessed, mut end) = (0, 0);
    for guess in guesses {
        guessed += u64::from(*guess);
        let next = (guessed * explained + all / 2) / all.max(1);
        fitted.push((next - end) as u32);
        end = next;
    }
    (fitted, (counted - end) as u32)
}

/// Turns our guess for this chat into tokens of its model.
pub fn scaled(chat: &Chat, guess: u32) -> u32 {
    (f64::from(guess) * scale(chat)).ceil() as u32
}

/// How many results are left out by now, and the guess for what that saves.
pub fn left_out(chat: &Chat) -> (usize, u32) {
    let gone = cleared(chat);
    let saved = chat.live().filter_map(|(_, line)| match line {
        Line::Answered { call, text, .. } if gone.contains(call) => {
            Some(weigh(text).saturating_sub(weigh(CLEARED)))
        }
        _ => None,
    });
    (gone.len(), saved.sum())
}

/// How many messages the summary stands for, and the guess for what that saves on top of the results that were left out.
pub fn summed_up(chat: &Chat) -> (usize, u32) {
    let Some((_, upto, notes)) = summed(chat) else {
        return (0, 0);
    };
    let sent = Sent::of(chat);
    let older = || chat.live().filter(|(n, _)| (2..upto).contains(n));
    let is_message = |line: &Line| {
        matches!(
            line,
            Line::Said { .. } | Line::Replied { .. } | Line::Cut { .. }
        )
    };
    let before: u32 = older().map(|(n, line)| sent.weight(n, line)).sum();
    (
        older()
            .filter(|(n, line)| is_message(line) && !sent.barred.contains(n))
            .count(),
        before.saturating_sub(weigh(notes)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{guess, request};
    use crate::record::{About, Instruction};

    fn chat() -> Chat {
        let mut chat = Chat::new(
            Instruction::new("Move all files.").unwrap(),
            About::default(),
        );
        add(
            &mut chat,
            Line::Head {
                system: format!(
                    "You are a test.{CANVAS}draw.{RULES}Use tabs. 규칙{NOTES}- build: npm run build"
                ),
                tools: vec![Tool {
                    name: "read".into(),
                    description: "Reads a file.".into(),
                    parameters: serde_json::json!({"path": "text"}),
                }],
            },
        );
        chat
    }

    fn add(chat: &mut Chat, line: Line) -> usize {
        chat.push(line).unwrap();
        chat.lines().len() - 1
    }

    fn usage(prompt: u32, reply: u32) -> Usage {
        Usage {
            prompt,
            reply,
            window: 32768,
            compact: 0,
            ..Usage::default()
        }
    }

    /// With calls of `read`, and as if the server had counted.
    fn reply(chat: &mut Chat, text: &str, calls: usize, counted: Option<(u32, u32)>) -> usize {
        let id = chat.next_id();
        let guess = guess(&request(chat));
        let calls = (id..).take(calls).map(|id| Call {
            id,
            tool: "read".into(),
            arguments: format!("{{\"path\":\"{id}.txt\"}}"),
        });
        let line = Line::Replied {
            text: text.into(),
            thinking: "Hmm.".into(),
            calls: calls.collect(),
            usage: counted.map(|(prompt, reply)| Usage {
                guess,
                ..usage(prompt, reply)
            }),
        };
        add(chat, line)
    }

    fn answer(chat: &mut Chat, call: u32, text: &str) -> usize {
        let text = text.into();
        add(
            chat,
            Line::Answered {
                call,
                ok: true,
                text,
                pictures: Vec::new(),
            },
        )
    }

    /// As if the tool had also taken a picture.
    fn look_at(chat: &mut Chat, call: u32) -> usize {
        let picture = Picture {
            name: "b.jpg".into(),
            width: 1280,
            height: 800,
        };
        add(
            chat,
            Line::Answered {
                call,
                ok: true,
                text: "a page".into(),
                pictures: vec![picture],
            },
        )
    }

    fn show(chat: &mut Chat, text: &str) -> usize {
        let line = Line::Said {
            text: text.into(),
            pictures: vec![Picture {
                name: "a.png".into(),
                width: 1600,
                height: 980,
            }],
        };
        add(chat, line)
    }

    fn cut(chat: &mut Chat, text: &str, why: Why) -> usize {
        let text = text.into();
        add(chat, Line::Cut { text, why })
    }

    fn nudge(chat: &mut Chat, why: Nudge) -> usize {
        let text = "[Go on.]".into();
        add(chat, Line::Nudged { why, text })
    }

    /// Something of everything that can stand in a record.
    fn long() -> Chat {
        let mut c = chat();
        reply(&mut c, "Let me look.", 2, Some((400, 20)));
        answer(&mut c, 1, &"Long. ".repeat(300));
        add(&mut c, Line::said("그리고 b도"));
        nudge(&mut c, Nudge::Skill);
        answer(&mut c, 2, "short");
        reply(&mut c, "", 1, None);
        answer(&mut c, 3, "x");
        show(&mut c, "see this");
        add(&mut c, Line::said("and that"));
        cut(&mut c, &"가나다 ".repeat(1500), Why::Server);
        let failed = "gone".into();
        add(&mut c, Line::Failed { reason: failed });
        add(&mut c, Line::Continued);
        reply(&mut c, "", 0, None);
        nudge(&mut c, Nudge::Empty);
        cut(&mut c, &"round and round ".repeat(400), Why::Length);
        nudge(&mut c, Nudge::Length);
        cut(&mut c, "  ", Why::Person);
        add(&mut c, Line::Continued);
        let to = reply(&mut c, "I was wrong.", 0, None);
        add(&mut c, Line::Rewound { to: to - 1 });
        add(&mut c, Line::Cleared { calls: vec![1, 3] });
        reply(&mut c, "Better.", 0, None);
        show(&mut c, "and this");
        reply(&mut c, "Nice.", 1, None);
        answer(&mut c, 4, "y");
        reply(&mut c, "Look.", 2, None);
        look_at(&mut c, 5);
        add(&mut c, Line::said("wait"));
        look_at(&mut c, 6);
        add(&mut c, Line::Cleared { calls: vec![5] });
        reply(&mut c, "Again.", 1, None);
        look_at(&mut c, 7);
        reply(&mut c, "Fine.", 0, None);
        c
    }

    #[test]
    fn the_shares_are_the_request() {
        // After every single line, so that no kind of line can be forgotten.
        let all = long();
        for end in 1..all.lines().len() {
            let mut then = all.clone();
            if end + 1 < all.lines().len() {
                then.push(Line::Rewound { to: end }).unwrap();
            }
            for more in [None, Some(Line::Hidden)] {
                if let Some(line) = more {
                    then.push(line).unwrap();
                }
                assert_eq!(sum(&shares(&then)), guess(&request(&then)), "line {end}");
            }
        }
        for upto in [3, all.lines().len()] {
            let mut short = all.clone();
            let text = "What was done.".into();
            add(&mut short, Line::Summed { upto, text });
            add(&mut short, Line::said("Go on."));
            let found = shares(&short);
            assert_eq!(sum(&found), guess(&request(&short)));
            assert!(
                found
                    .iter()
                    .any(|s| matches!(s.what, What::Summary("What was done.")))
            );
        }
    }

    #[test]
    fn every_share_knows_its_place() {
        let mut c = chat();
        let asks = reply(&mut c, "", 1, None);
        let answers = answer(&mut c, 1, "x");
        let shown = show(&mut c, "see");
        let all = shares(&c);
        let lines = |wanted: fn(&What) -> bool| -> Vec<_> {
            let found = all.iter().filter(|s| wanted(&s.what));
            found.map(|s| s.line).collect()
        };
        assert_eq!(
            lines(|w| matches!(w, What::Call(_))),
            [Some(asks), Some(answers)]
        );
        assert_eq!(lines(|w| matches!(w, What::Picture(_))), [Some(shown)]);
        assert_eq!(
            lines(|w| matches!(w, What::Said(_))),
            [Some(1), Some(shown)]
        );
        assert_eq!(lines(|w| matches!(w, What::Tool(_))), [None]);
        // Nobody wrote a word there.
        assert!(lines(|w| matches!(w, What::Reply(_))).is_empty());
        let start: Vec<_> = all.iter().take(4).map(|s| s.what).collect();
        assert_eq!(start, [What::Guide, What::Canvas, What::Rules, What::Notes]);
    }

    #[test]
    fn finds_what_the_server_counted_last() {
        let mut c = chat();
        assert!(counted(&c).is_none());
        let first = reply(&mut c, "One.", 0, Some((400, 20)));
        add(&mut c, Line::said("More."));
        // Not every server counts.
        reply(&mut c, "Two.", 0, None);
        add(&mut c, Line::said("More."));
        // A title or a summary is no reply.
        let usage = usage(90, 9);
        add(&mut c, Line::Spent { usage });
        cut(&mut c, "stopped", Why::Person);
        let found = counted(&c).unwrap();
        assert_eq!(
            (found.before, found.line, found.usage.prompt),
            (first, first, 400)
        );

        let before = add(&mut c, Line::Spent { usage });
        let line = cut(&mut c, "too long", Why::Length);
        let found = counted(&c).unwrap();
        assert_eq!(
            (found.before, found.line, found.usage.prompt),
            (before, line, 90)
        );
        assert_eq!(found.reply()[0].what, What::Reply("too long"));
    }

    #[test]
    fn goes_back_to_the_request_that_was_counted() {
        let mut c = chat();
        show(&mut c, "see");
        let asked = guess(&request(&c));
        reply(&mut c, "Seen.", 1, Some((900, 20)));
        answer(&mut c, 1, "later");
        let (then, now) = counted(&c).unwrap().then_and_now(&c);
        assert_eq!(sum(&shares(&then)), asked);
        assert_eq!(sum(&shares(&now)), guess(&request(&c)));

        // A model without eyes got words instead of the picture, and only the guess of that time tells.
        let mut c = chat();
        show(&mut c, "see");
        let mut blind = c.clone();
        add(&mut blind, Line::Hidden);
        let usage = Some(Usage {
            guess: guess(&request(&blind)),
            ..usage(200, 9)
        });
        let seen = "What is it?".into();
        add(
            &mut c,
            Line::Replied {
                text: seen,
                thinking: String::new(),
                calls: vec![],
                usage,
            },
        );
        let (then, now) = counted(&c).unwrap().then_and_now(&c);
        for chat in [&then, &now] {
            let all = shares(chat);
            assert!(!all.iter().any(|s| matches!(s.what, What::Picture(_))));
            assert!(all.iter().any(|s| s.what == What::Unseen));
        }
    }

    #[test]
    fn guesses_are_fitted_but_not_bent() {
        for (guesses, counted, fitted, rest) in [
            (vec![10, 20, 30], 60, vec![10, 20, 30], 0),
            (vec![10, 20, 30], 90, vec![15, 30, 45], 0),
            (vec![1, 1, 1], 5, vec![2, 1, 2], 0),
            // Three times is the most, and what is left over is said.
            (vec![10, 20], 100, vec![30, 60], 10),
            // Half is the least. The same guesses for less than that say nothing.
            (vec![10, 20], 15, vec![5, 10], 0),
            (vec![10, 20], 14, vec![0, 0], 14),
            (vec![], 7, vec![], 7),
            (vec![0], 7, vec![0], 7),
            (vec![10], 0, vec![0], 0),
        ] {
            assert_eq!(fit(&guesses, counted), (fitted, rest), "{guesses:?}");
        }
        for counted in 0..400 {
            let guesses = [7, 0, 1, 33, 90, 2, 2, 2];
            let (fitted, rest) = fit(&guesses, counted);
            assert_eq!(fitted.iter().sum::<u32>() + rest, counted);
        }
    }

    #[test]
    fn says_what_was_saved() {
        let mut c = chat();
        assert_eq!((left_out(&c), summed_up(&c)), ((0, 0), (0, 0)));
        for id in [1, 2] {
            reply(&mut c, "", 1, None);
            answer(&mut c, id, &"x".repeat(4000));
        }
        let upto = reply(&mut c, "Both read.", 0, None);
        let full = guess(&request(&c));
        add(&mut c, Line::Cleared { calls: vec![1] });
        add(&mut c, Line::Cleared { calls: vec![1] });
        let (count, saved) = left_out(&c);
        let less = guess(&request(&c));
        assert_eq!((count, saved), (1, full - less));

        let text = "Two files were read.".into();
        add(&mut c, Line::Summed { upto, text });
        let (count, saved) = summed_up(&c);
        assert_eq!(count, 2);
        let now = guess(&request(&c));
        assert!(saved.abs_diff(less - now) < 4, "{saved}, {}", less - now);
        assert_eq!(left_out(&c).0, 1);
    }
}
