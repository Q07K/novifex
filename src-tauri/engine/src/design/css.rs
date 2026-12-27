//! Reads CSS into rules. Broken parts are skipped, as a browser does. The text comes from a model, and one that turns in
//! circles writes a thousand open brackets, so nothing here goes deeper or grows further than people write.

/// Blocks in blocks. What is deeper is left out.
const DEEP: usize = 16;
/// Selectors of one rule, after joining them with those around it.
const MANY: usize = 200;
/// Letters of one selector.
const LONG: usize = 1000;

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    /// Empty for blocks such as `@font-face`.
    pub selectors: Vec<String>,
    /// The at-rules around it, from the outside in, such as `@media (min-width: 40em)`.
    pub around: Vec<String>,
    pub declarations: Vec<Declaration>,
    pub line: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Declaration {
    /// Lower case, except for custom properties.
    pub name: String,
    pub value: String,
    pub important: bool,
    /// 0 if it comes from another file than the one that is checked.
    pub line: u32,
}

impl Rule {
    pub fn within(&self, word: &str) -> bool {
        self.around.iter().any(|a| a.contains(word))
    }

    pub fn get(&self, name: &str) -> Option<&Declaration> {
        self.declarations.iter().rev().find(|d| d.name == name)
    }
}

/// `line` is the number of the first line.
pub fn read(text: &str, line: u32) -> Vec<Rule> {
    let mut rules = Vec::new();
    let text = without_comments(text);
    Reader {
        text: &text,
        at: 0,
        line,
        deep: 0,
    }
    .block(&[], &[], &mut rules);
    rules
}

/// Declarations as in a `style` attribute.
pub fn inline(text: &str, line: u32) -> Vec<Declaration> {
    let text = format!("x{{{text}}}");
    let mut rules = read(&text, line);
    if rules.is_empty() {
        Vec::new()
    } else {
        rules.swap_remove(0).declarations
    }
}

/// Comments become spaces, so that every line keeps its number.
fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        let end = rest[start + 2..]
            .find("*/")
            .map_or(rest.len(), |n| start + n + 4);
        out.extend(rest[start..end].chars().filter(|c| *c == '\n'));
        out.push(' ');
        rest = &rest[end..];
    }
    out + rest
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    line: u32,
    deep: usize,
}

impl Reader<'_> {
    /// Reads until one of `;`, `{` or `}` that is not inside brackets or quotes. Returns the text before and the sign.
    fn part(&mut self) -> (String, u32, Option<u8>) {
        let bytes = self.text.as_bytes();
        while self.at < bytes.len() && bytes[self.at].is_ascii_whitespace() {
            self.line += u32::from(bytes[self.at] == b'\n');
            self.at += 1;
        }
        let (start, line) = (self.at, self.line);
        let (mut deep, mut quote) = (0u32, None);
        while self.at < bytes.len() {
            let b = bytes[self.at];
            self.line += u32::from(b == b'\n');
            self.at += 1;
            match (quote, b) {
                (_, b'\\') => self.at = (self.at + 1).min(bytes.len()),
                (Some(q), _) if b == q || b == b'\n' => quote = None,
                (Some(_), _) => {}
                (None, b'"' | b'\'') => quote = Some(b),
                (None, b'(' | b'[') => deep += 1,
                (None, b')' | b']') => deep = deep.saturating_sub(1),
                (None, b';' | b'{' | b'}') if deep == 0 => {
                    let text = self.text[start..self.at - 1].trim().to_string();
                    return (text, line, Some(b));
                }
                _ => {}
            }
        }
        let text = self.text.get(start..).unwrap_or("").trim().to_string();
        (text, line, None)
    }

    /// Goes past the end of the block that has just begun.
    fn skip(&mut self) {
        let mut open = 1;
        while open > 0 {
            match self.part().2 {
                Some(b'{') => open += 1,
                Some(b'}') => open -= 1,
                Some(_) => {}
                None => break,
            }
        }
    }

    fn block(&mut self, parents: &[String], around: &[String], rules: &mut Vec<Rule>) {
        let mut declarations = Vec::new();
        let first = self.line;
        // The rule itself comes before the ones nested in it.
        let place = rules.len();
        loop {
            let (text, line, sign) = self.part();
            if sign == Some(b'{') && self.deep == DEEP {
                self.skip();
                continue;
            }
            if sign == Some(b'{') {
                self.deep += 1;
                if text.starts_with('@') {
                    let theme = text.starts_with("@theme");
                    let mut deeper = around.to_vec();
                    deeper.push(text.to_ascii_lowercase());
                    let root = [":root".to_string()];
                    self.block(if theme { &root } else { parents }, &deeper, rules);
                } else {
                    self.block(&selectors(&text, parents), around, rules);
                }
                self.deep -= 1;
                continue;
            }
            if let Some((name, value)) = text.split_once(':')
                && !text.starts_with('@')
            {
                let (value, important) = match value.trim().rsplit_once('!') {
                    Some((v, word)) if word.trim().eq_ignore_ascii_case("important") => (v, true),
                    _ => (value, false),
                };
                let name = name.trim();
                declarations.push(Declaration {
                    name: if name.starts_with("--") {
                        name.into()
                    } else {
                        name.to_ascii_lowercase()
                    },
                    value: value.split_whitespace().collect::<Vec<_>>().join(" "),
                    important,
                    line,
                });
            }
            if sign != Some(b';') {
                break;
            }
        }
        if !declarations.is_empty() {
            let rule = Rule {
                selectors: parents.to_vec(),
                around: around.to_vec(),
                declarations,
                line: first,
            };
            rules.insert(place, rule);
        }
    }
}

/// The selectors of a rule, joined with those of the rule around it.
fn selectors(text: &str, parents: &[String]) -> Vec<String> {
    // The checks do not follow it, so they are silent about whatever it styles.
    let unknown = || ":unknown".to_string();
    let mut own = split(text, ',');
    own.truncate(MANY);
    for s in own.iter_mut().filter(|s| s.len() > LONG) {
        *s = unknown();
    }
    if parents.is_empty() {
        return own;
    }
    let join = |parent: &String| {
        own.iter()
            .map(|s| {
                if s.len() + (s.matches('&').count() + 1) * parent.len() > LONG {
                    unknown()
                } else if s.contains('&') {
                    s.replace('&', parent)
                } else {
                    format!("{parent} {s}")
                }
            })
            .collect::<Vec<_>>()
    };
    parents.iter().flat_map(join).take(MANY).collect()
}

/// Splits at a sign that is not inside brackets or quotes.
pub fn split(text: &str, sign: char) -> Vec<String> {
    let (mut parts, mut deep, mut quote) = (vec![String::new()], 0i32, None);
    for c in text.chars() {
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[') => deep += 1,
            (None, ')' | ']') => deep -= 1,
            _ => {}
        }
        if c == sign && deep <= 0 && quote.is_none() {
            parts.push(String::new());
        } else if let Some(last) = parts.last_mut() {
            last.push(c);
        }
    }
    parts
        .into_iter()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_lines_nesting_and_strange_values() {
        let text = "/* a\n b */\n:root { --A: 1px;\n --icon: url(\"data:a;b}\"); }\n@media (min-width: 40em) {\n .a, .b { color: RED !important; &:hover { color: blue } p { margin: 0 }\n }\n}\n@import url(x);\n.c{gap:4px";
        let rules = read(text, 1);
        let show: Vec<String> = rules
            .iter()
            .map(|r| {
                let d: Vec<String> = r
                    .declarations
                    .iter()
                    .map(|d| format!("{}={}@{}", d.name, d.value, d.line))
                    .collect();
                format!("{} {}", r.selectors.join(","), d.join(" "))
            })
            .collect();
        assert_eq!(
            show,
            [
                ":root --A=1px@3 --icon=url(\"data:a;b}\")@4",
                ".a,.b color=RED@6",
                ".a:hover,.b:hover color=blue@6",
                ".a p,.b p margin=0@6",
                ".c gap=4px@10"
            ]
        );
        assert!(rules[1].declarations[0].important && rules[1].within("min-width"));
        assert_eq!(
            inline("color: red; padding: 1px 2px", 7)[1].value,
            "1px 2px"
        );
        assert!(read("} } .a { color", 1).is_empty());
    }
}
