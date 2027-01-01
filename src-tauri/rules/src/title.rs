//! A short title for a chat, made by a model while nobody waits for it.

use crate::context::{Message, Request, push_user, request};
use crate::record::{Chat, Kind, Line};

const ASK: &str = "Write a title for this chat: what the person wants, in at most eight words, in the language of the person. Answer with the title alone. Do not use any tool.";

/// Whether this chat should get one. A longer chat keeps its first words, because the person knows it by them.
pub fn is_missing(chat: &Chat) -> bool {
    let said = chat.live().filter(|(_, l)| matches!(l, Line::Said { .. }));
    let kind = chat.about().kind;
    chat.title().is_none() && matches!(kind, Kind::Main | Kind::Fork) && said.count() <= 2
}

/// For the model of the chat: the chat with one more message. A server that has just read it reads only the new part.
pub fn inside(chat: &Chat) -> Request {
    let mut request = request(chat);
    push_user(&mut request.messages, ASK);
    request
}

/// For another model: only the first message and the last reply.
pub fn apart(chat: &Chat) -> Request {
    let short = |text: &str, most: usize| text.chars().take(most).collect::<String>();
    let reply = chat.live().rev().find_map(|(_, line)| match line {
        Line::Replied { text, .. } if !text.trim().is_empty() => Some(short(text, 800)),
        _ => None,
    });
    let text = format!(
        "<message>\n{}\n</message>\n<reply>\n{}\n</reply>\n\n{ASK}",
        short(chat.first().as_str(), 2000),
        reply.unwrap_or_default()
    );
    Request {
        system: String::new(),
        tools: Vec::new(),
        messages: vec![Message::User(text)],
    }
}

/// Without what nobody sees. Marks that turn the direction of the text could make it look like something else.
pub(crate) fn visible(line: &str) -> String {
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    line.chars().filter(|c| !hidden(*c)).collect()
}

/// The title in the answer of a model, unless the answer is something else.
pub fn read(answer: &str) -> Option<String> {
    let line = visible(answer.lines().map(str::trim).find(|l| !l.is_empty())?);
    let frame: &[char] = &[
        '#', '*', '_', '`', '"', '\'', '“', '”', '‘', '’', '「', '」', ' ',
    ];
    let mut title = line.trim_matches(frame);
    for word in ["Title:", "title:", "제목:"] {
        title = title
            .strip_prefix(word)
            .unwrap_or(title)
            .trim_matches(frame);
    }
    let title = title.trim_end_matches(['.', '。']);
    (!title.is_empty() && title.chars().count() <= 80).then(|| title.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{About, Instruction, Why};

    /// A title can wait until the person has sent the next message and stopped the work on it at once.
    #[test]
    fn the_question_for_a_title_joins_a_message_that_has_no_answer() {
        let mut chat = Chat::new(Instruction::new("Hello.").unwrap(), About::default());
        for text in ["Hi.", ""] {
            chat.push(Line::Cut {
                text: text.into(),
                why: Why::Person,
            })
            .unwrap();
            chat.push(Line::said("More.")).unwrap();
        }
        let messages = inside(&chat).messages;
        assert_eq!(messages.len(), 3, "{messages:?}");
        assert!(matches!(&messages[2], Message::User(text) if text.ends_with(ASK)));
    }

    #[test]
    fn reads_only_titles() {
        let is = |answer: &str| read(answer);
        assert_eq!(is("Fix the login"), Some("Fix the login".into()));
        assert_eq!(
            is("\n**Title: \"Fix the login.\"**\nBecause"),
            Some("Fix the login".into())
        );
        assert_eq!(is("제목: 로그인 고치기"), Some("로그인 고치기".into()));
        assert_eq!(is("a\u{202e}b\u{7}c"), Some("abc".into()));
        assert_eq!(is(" \n\"\"\n"), None);
        assert_eq!(is(&"long ".repeat(40)), None);
    }
}
