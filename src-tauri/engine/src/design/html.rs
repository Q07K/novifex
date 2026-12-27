//! Reads HTML into elements: enough for the checks, and never an error.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub line: u32,
    pub parent: Option<usize>,
    /// Only what stands directly in it, not in its children.
    pub text: String,
}

impl Element {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// Whether the attribute is there and says something.
    pub fn says(&self, name: &str) -> bool {
        self.get(name).is_some_and(|v| !v.trim().is_empty())
    }
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    /// In the order of the text. A parent always comes before its children.
    pub elements: Vec<Element>,
    /// Whether it is a whole document and not only a part of one.
    pub whole: bool,
}

const EMPTY: [&str; 13] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];
/// Elements in elements. Deeper ones stand next to each other, as in a browser.
const DEEP: usize = 256;
/// What is inside of these is never an element.
const RAW: [&str; 4] = ["script", "style", "textarea", "title"];
/// Starting one of these ends an open paragraph.
const BLOCKS: [&str; 24] = [
    "address",
    "article",
    "aside",
    "blockquote",
    "div",
    "dl",
    "fieldset",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "main",
    "nav",
    "ol",
    "p",
    "section",
    "table",
    "ul",
];

/// Whether `new` ends an open `open` without an end tag.
fn ends(open: &str, new: &str) -> bool {
    match open {
        "p" => BLOCKS.contains(&new),
        "li" => new == "li",
        "dt" | "dd" => matches!(new, "dt" | "dd"),
        "td" | "th" => matches!(new, "td" | "th" | "tr" | "tbody" | "tfoot"),
        "tr" => matches!(new, "tr" | "tbody" | "tfoot"),
        "option" => matches!(new, "option" | "optgroup"),
        _ => false,
    }
}

pub fn read(text: &str) -> Page {
    let mut page = Page::default();
    let mut open: Vec<usize> = Vec::new();
    let mut at = 0;
    let mut line = 1;
    let count = |part: &str| part.matches('\n').count() as u32;
    while at < text.len() {
        let rest = &text[at..];
        let Some(start) = rest.find('<') else {
            add_text(&mut page, &open, rest);
            break;
        };
        add_text(&mut page, &open, &rest[..start]);
        line += count(&rest[..start]);
        let tag = &rest[start..];
        let next = tag[1..].chars().next().unwrap_or(' ');
        let length = if let Some(comment) = tag.strip_prefix("<!--") {
            comment.find("-->").map_or(tag.len(), |n| n + 7)
        } else if next == '!' || next == '?' {
            page.whole |= tag
                .get(..9)
                .is_some_and(|t| t.eq_ignore_ascii_case("<!doctype"));
            tag.find('>').map_or(tag.len(), |n| n + 1)
        } else if next == '/' {
            let end = tag.find('>').map_or(tag.len(), |n| n + 1);
            let name = tag[2..end]
                .trim_end_matches('>')
                .trim()
                .to_ascii_lowercase();
            if let Some(place) = open.iter().rposition(|e| page.elements[*e].name == name) {
                open.truncate(place);
            }
            end
        } else if next.is_ascii_alphabetic() {
            let (mut element, mut end, closed) = start_tag(tag, line);
            while let Some(last) = open.last()
                && ends(&page.elements[*last].name, &element.name)
            {
                open.pop();
            }
            page.whole |= element.name == "html";
            element.parent = open.last().copied();
            let name = element.name.clone();
            let place = page.elements.len();
            if RAW.contains(&name.as_str()) {
                let inside = &tag[end..];
                let is_end = |at: &usize| {
                    let after = inside.get(at + 2..at + 2 + name.len());
                    after.is_some_and(|word| word.eq_ignore_ascii_case(&name))
                };
                let mut ends = inside.match_indices("</").map(|(at, _)| at);
                let stop = ends.find(is_end).unwrap_or(inside.len());
                element.text = inside[..stop].to_string();
                end += stop;
                end += tag[end..].find('>').map_or(tag.len() - end, |n| n + 1);
            } else if !closed && !EMPTY.contains(&name.as_str()) && open.len() < DEEP {
                open.push(place);
            }
            page.elements.push(element);
            end
        } else {
            add_text(&mut page, &open, "<");
            1
        };
        line += count(&tag[..length]);
        at += start + length;
    }
    page
}

fn add_text(page: &mut Page, open: &[usize], text: &str) {
    if let Some(last) = open.last()
        && !text.trim().is_empty()
    {
        let own = &mut page.elements[*last].text;
        own.push(' ');
        own.push_str(text.trim());
    }
}

/// The element, the length of its tag and whether it ends with `/>`.
fn start_tag(tag: &str, line: u32) -> (Element, usize, bool) {
    let bytes = tag.as_bytes();
    let mut at = 1;
    let until = |at: &mut usize, stop: &dyn Fn(u8) -> bool| {
        let start = *at;
        while *at < bytes.len() && !stop(bytes[*at]) {
            *at += 1;
        }
        // Every stop sign is ASCII, so this never cuts a letter in two.
        tag[start..*at].to_string()
    };
    let name = until(&mut at, &|b| {
        b.is_ascii_whitespace() || b == b'>' || b == b'/'
    })
    .to_ascii_lowercase();
    let mut element = Element {
        name,
        line,
        ..Element::default()
    };
    let mut closed = false;
    loop {
        until(&mut at, &|b| !b.is_ascii_whitespace());
        match bytes.get(at) {
            None => break,
            Some(b'>') => {
                at += 1;
                break;
            }
            Some(b'/') => {
                closed = bytes.get(at + 1) == Some(&b'>');
                at += 1;
                continue;
            }
            Some(b'=') => {
                at += 1;
                continue;
            }
            _ => {}
        }
        let name = until(&mut at, &|b| {
            b.is_ascii_whitespace() || matches!(b, b'=' | b'>' | b'/')
        })
        .to_ascii_lowercase();
        until(&mut at, &|b| !b.is_ascii_whitespace());
        let mut value = String::new();
        if bytes.get(at) == Some(&b'=') {
            at += 1;
            until(&mut at, &|b| !b.is_ascii_whitespace());
            value = match bytes.get(at) {
                Some(&quote @ (b'"' | b'\'')) => {
                    at += 1;
                    let value = until(&mut at, &|b| b == quote);
                    at = (at + 1).min(bytes.len());
                    value
                }
                _ => until(&mut at, &|b| b.is_ascii_whitespace() || b == b'>'),
            };
        }
        element.attributes.push((name, value));
    }
    (element, at, closed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_the_tree_a_browser_would() {
        let text = "<!doctype html>\n<html lang=ko><body class=\"a b\">\n<!-- <p>no</p> -->\n<ul><li>one<li>둘 <b>B</b></ul><p>x<div>y</div>\n<script>if (a<b) '</p>'</script><img src=a alt><br/>\n<input disabled value='>'>5 < 6</body></html>";
        let page = read(text);
        let show: Vec<String> = page
            .elements
            .iter()
            .map(|e| {
                let parent = e.parent.map_or("-", |p| page.elements[p].name.as_str());
                format!("{}@{}<{parent}:{}", e.name, e.line, e.text.trim())
            })
            .collect();
        assert_eq!(
            show,
            [
                "html@2<-:",
                "body@2<html:5 < 6",
                "ul@4<body:",
                "li@4<ul:one",
                "li@4<ul:둘",
                "b@4<li:B",
                "p@4<body:x",
                "div@4<body:y",
                "script@5<body:if (a<b) '</p>'",
                "img@5<body:",
                "br@5<body:",
                "input@6<body:"
            ]
        );
        assert!(page.whole);
        assert_eq!(page.elements[1].get("class"), Some("a b"));
        assert_eq!(page.elements[9].get("alt"), Some(""));
        assert_eq!(page.elements[11].get("value"), Some(">"));
        assert!(!read("<p>part").whole);
        for broken in ["<", "<a", "<a b='", "<!--", "</", "<script>", "한<é"] {
            read(broken);
        }
    }
}
