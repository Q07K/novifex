//! Reads the arguments of a call while the model writes them, only to show how far it is. Each piece is read once and
//! nothing but the path is kept, so a long file costs no more than its length.

use crate::show::visible;

/// Longer than any path. What a model writes may go round in circles.
const LONGEST: usize = 1000;

#[derive(Default)]
pub struct Reading {
    /// The file, once its name is complete.
    pub path: String,
    /// The lines of the text for the file that are complete.
    pub lines: usize,
    /// How many brackets are open.
    depth: usize,
    /// Behind the colon, where a value stands.
    is_value: bool,
    in_text: bool,
    /// A backslash came last.
    escaped: bool,
    key: String,
    /// The name or the path that is just being read, as it stands in the JSON.
    text: String,
}

impl Reading {
    pub fn read(&mut self, more: &str) {
        for c in more.chars() {
            if self.in_text {
                self.read_text(c);
                continue;
            }
            match c {
                '"' => self.in_text = true,
                '{' | '[' => self.depth += 1,
                '}' | ']' => self.depth = self.depth.saturating_sub(1),
                ':' if self.depth == 1 => self.is_value = true,
                ',' if self.depth == 1 => self.is_value = false,
                _ => {}
            }
        }
    }

    fn read_text(&mut self, c: char) {
        let escaped = std::mem::take(&mut self.escaped);
        if c == '"' && !escaped {
            self.in_text = false;
            let text = std::mem::take(&mut self.text);
            if self.depth == 1 {
                let text = serde_json::from_str(&format!("\"{text}\"")).unwrap_or_default();
                match (self.is_value, self.key.as_str()) {
                    (false, _) => self.key = text,
                    (true, "path") => self.path = visible(&text),
                    _ => {}
                }
            }
            return;
        }
        self.escaped = c == '\\' && !escaped;
        if self.depth != 1 {
            return;
        }
        // `write` calls its text "content", and `edit` calls the new one "new".
        if self.is_value && matches!(self.key.as_str(), "content" | "new") {
            // Some models write the line break itself, which is no JSON.
            self.lines += usize::from(c == '\n' || c == 'n' && escaped);
        } else if (!self.is_value || self.key == "path") && self.text.len() < LONGEST {
            self.text.push(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(pieces: impl IntoIterator<Item = String>) -> (String, usize) {
        let mut reading = Reading::default();
        pieces.into_iter().for_each(|piece| reading.read(&piece));
        (reading.path, reading.lines)
    }

    #[test]
    fn a_call_in_any_pieces_gives_the_path_and_the_lines() {
        let content = "a \\n \"b\"\n{\"path\": \"no\"}\n\\\n끝";
        for (call, lines) in [
            (json!({"path": "src/가 \"나\".js", "content": content}), 3),
            (json!({"content": content, "path": "src/가 \"나\".js"}), 3),
            (
                json!({"more": [{"path": "no", "content": "\n"}], "path": "src/가 \"나\".js", "old": "1\n2\n", "new": "1\n"}),
                1,
            ),
        ] {
            let text = call.to_string();
            let whole = ("src/가 \"나\".js".to_string(), lines);
            assert_eq!(read([text.clone()]), whole, "{text}");
            assert_eq!(read(text.chars().map(String::from)), whole, "{text}");
        }
        assert_eq!(read([r#"{"path": "\uac00.js", "#.into()]).0, "가.js");
        // Nobody can hide how a file really ends.
        assert_eq!(
            read([r#"{"path": "a\u202esj.exe""#.into()]).0,
            "a[U+202E]sj.exe"
        );
    }

    #[test]
    fn a_path_is_told_only_when_it_is_whole() {
        assert_eq!(read([r#"{"path": "src/a"#.into()]).0, "");
        assert_eq!(read([r#"{"path": "src/a.js""#.into()]).0, "src/a.js");
        let endless = format!(r#"{{"path": "{}", "content": "\n""#, "a/".repeat(9000));
        assert_eq!(read([endless]).0.len(), LONGEST);
        assert_eq!(read(["no JSON at all }}]]\"".into()]), Default::default());
    }
}
