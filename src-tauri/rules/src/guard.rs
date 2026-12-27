//! The one place where a request can be checked before it leaves and a tool result before the model sees it.

/// Longest run of characters that is looked at as one word.
const LONG: usize = 200;

/// Hides values that look like keys and passwords. Returns the text and how many it hid.
pub fn mask(text: &str) -> (String, usize) {
    let mut hidden = 0;
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(|c: char| is_key_char(c)) {
        let word_end = rest[start..]
            .find(|c: char| !is_key_char(c))
            .map_or(rest.len(), |n| start + n);
        let word = &rest[start..word_end];
        out.push_str(&rest[..start]);
        if is_secret(word) {
            hidden += 1;
            out.push_str(&word[..4]);
            out.push_str("…[hidden]");
        } else {
            out.push_str(word);
        }
        rest = &rest[word_end..];
    }
    out.push_str(rest);
    (out, hidden)
}

fn is_key_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// Known prefixes only. Guessing by randomness would also hide hashes and ids that the work needs.
fn is_secret(word: &str) -> bool {
    const KEYS: [(&str, usize); 11] = [
        ("sk-", 24),
        ("ghp_", 36),
        ("gho_", 36),
        ("ghs_", 36),
        ("github_pat_", 40),
        ("glpat-", 24),
        ("xoxb-", 24),
        ("xoxp-", 24),
        ("AKIA", 20),
        ("AIza", 35),
        ("npm_", 36),
    ];
    word.len() <= LONG
        && KEYS
            .iter()
            .any(|(start, least)| word.starts_with(start) && word.len() >= *least)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_keys_and_leaves_the_rest() {
        let key = format!("ghp_{}", "a1".repeat(18));
        assert_eq!(
            mask(&format!("token={key};\n한글")),
            ("token=ghp_…[hidden];\n한글".to_string(), 1)
        );
        for plain in [
            "",
            "sk-short",
            "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
            "ask-me-anything-you-want",
        ] {
            assert_eq!(mask(plain), (plain.to_string(), 0));
        }
    }
}
