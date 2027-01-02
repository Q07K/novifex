//! What the person may want to say next, guessed by a model while nobody waits for it. It stands in the empty box and is
//! never sent by itself.

use crate::context::{Request, push_user, request};
use crate::record::Chat;
use crate::title::visible;

const ASK: &str = "Guess the next message of the person in this chat: what they would most likely write now, after your last reply. Write it as the person would, in their language and in their style, on one line of at most fifteen words. It has to be a next step that follows from this chat, not thanks, not a question to the person and not what you would say. If no next step is clear, answer with the word NONE. Answer with the message alone. Do not use any tool.";

/// Longer than this, it is no message that somebody was about to type.
const LONGEST: usize = 120;

/// Answers that mean that there is nothing to suggest.
const NOTHING: &[&str] = &[
    "none",
    "nothing",
    "no suggestion",
    "n/a",
    "done",
    "없음",
    "없습니다",
];

/// The chat with one more message. A server that has just read it reads only the new part.
pub fn inside(chat: &Chat) -> Request {
    let mut request = request(chat);
    push_user(&mut request.messages, ASK);
    request
}

/// The message in the answer of a model, unless the answer is something else.
pub fn read(answer: &str) -> Option<String> {
    let mut lines = answer.lines().map(str::trim).filter(|l| !l.is_empty());
    let line = visible(lines.next()?);
    // More than one line is a reply to the person, not a message by them.
    if lines.next().is_some() {
        return None;
    }
    let frame: &[char] = &['*', '"', '“', '”', '「', '」', ' '];
    let text = line.trim_matches(frame);
    let plain = text
        .trim_matches(|c: char| c.is_ascii_punctuation() && c != '/')
        .to_lowercase();
    let is_message =
        !plain.is_empty() && !NOTHING.contains(&plain.as_str()) && text.chars().count() <= LONGEST;
    is_message.then(|| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::Message;
    use crate::record::{About, Instruction};

    #[test]
    fn the_question_comes_after_the_chat_as_it_is() {
        let chat = Chat::new(Instruction::new("Hello.").unwrap(), About::default());
        let (asked, plain) = (inside(&chat), request(&chat));
        assert_eq!(asked.system, plain.system);
        let last = asked.messages.last();
        assert!(matches!(last, Some(Message::User(text)) if text.ends_with(ASK)));
    }

    #[test]
    fn reads_only_messages_that_a_person_would_type() {
        let is = |answer: &str| read(answer);
        assert_eq!(is("\n\"Run the tests\"\n"), Some("Run the tests".into()));
        assert_eq!(is("테스트도 돌려 줘."), Some("테스트도 돌려 줘.".into()));
        assert_eq!(is("왜 그런 거야?"), Some("왜 그런 거야?".into()));
        assert_eq!(is("a\u{202e}b\u{7}c"), Some("abc".into()));
        for nothing in [
            "",
            " \n",
            "NONE",
            "**None.**",
            "[none]",
            "없음",
            "\"\"",
            "...",
        ] {
            assert_eq!(is(nothing), None, "{nothing:?}");
        }
        assert_eq!(is("Here is what I found.\n\nThe cause is this."), None);
        assert_eq!(is(&"long ".repeat(40)), None);
    }
}
