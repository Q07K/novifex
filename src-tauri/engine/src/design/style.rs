//! Works out what the style sheets of a page mean for each of its elements. Whatever this cannot be sure about is
//! `None`, and then the checks say nothing: a wrong finding costs more than a missing one.

use super::color::{BLACK, Color, WHITE};
use super::css::{self, Rule};
use super::html::{Element, Page};
use std::cell::Cell;
use std::collections::HashMap;

/// Work for one look. A page of 2000 elements and 2000 rules needs a quarter of it. Beyond it nothing is sure any more.
const STEPS: u32 = 16_000_000;
/// Values put into one value.
const FILLS: u32 = 100;
/// Letters of a value that is worth following.
const LONG: usize = 2000;

/// Properties the checks ask about. Custom properties are kept too.
const KNOWN: [&str; 25] = [
    "color",
    "background",
    "background-color",
    "background-image",
    "background-clip",
    "-webkit-background-clip",
    "-webkit-text-fill-color",
    "color-scheme",
    "display",
    "filter",
    "font",
    "font-size",
    "font-weight",
    "height",
    "line-height",
    "min-height",
    "mix-blend-mode",
    "opacity",
    "padding",
    "padding-block",
    "padding-bottom",
    "padding-top",
    "position",
    "visibility",
    "appearance",
];

#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Fit {
    No,
    Unsure,
    Yes,
}

enum Part {
    Name(String),
    Id(String),
    Class(String),
    Has(String, char, String),
    Root,
    /// One of these fits, or none of them for `:not`.
    Any(Vec<Selector>, bool),
    /// Something this does not follow, such as `:nth-child`.
    Unsure,
    /// Another state or a part that is no element, such as `:hover` or `::before`.
    Never,
}

/// Compounds from right to left, each with the sign that stands before it.
pub struct Selector {
    steps: Vec<(char, Vec<Part>)>,
    weight: [u16; 3],
}

impl Selector {
    pub fn read(text: &str) -> Self {
        Self::nested(text, 0)
    }

    fn nested(text: &str, deep: u32) -> Self {
        let mut steps: Vec<(char, Vec<Part>)> = vec![(' ', Vec::new())];
        let mut weight = [0; 3];
        let mut rest = text.trim();
        let word = |text: &str| {
            text.find(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '\\' | '%')))
                .unwrap_or(text.len())
        };
        while let Some(first) = rest.chars().next() {
            let take = |rest: &mut &str, from: usize| {
                let end = from + word(&rest[from..]);
                let found = rest[from..end].replace('\\', "");
                *rest = &rest[end..];
                found
            };
            let last = steps.len() - 1;
            match first {
                '*' => rest = &rest[1..],
                '#' => {
                    weight[0] += 1;
                    steps[last].1.push(Part::Id(take(&mut rest, 1)));
                }
                '.' => {
                    weight[1] += 1;
                    steps[last].1.push(Part::Class(take(&mut rest, 1)));
                }
                '[' => {
                    weight[1] += 1;
                    let end = rest.find(']').unwrap_or(rest.len());
                    steps[last].1.push(attribute(&rest[1..end]));
                    rest = rest.get(end + 1..).unwrap_or("");
                }
                ':' => {
                    let colons = if rest.starts_with("::") { 2 } else { 1 };
                    let name = take(&mut rest, colons).to_ascii_lowercase();
                    let inside = rest.starts_with('(').then(|| {
                        let end = closing(rest);
                        let inside = &rest[1..end];
                        rest = &rest[(end + 1).min(rest.len())..];
                        inside
                    });
                    let any = || {
                        css::split(inside.unwrap_or(""), ',')
                            .iter()
                            .map(|s| Selector::nested(s, deep + 1))
                            .collect::<Vec<_>>()
                    };
                    let part = match (colons, name.as_str()) {
                        (1, "not" | "is" | "where" | "matches") if deep > 3 => Part::Unsure,
                        (1, "root") => Part::Root,
                        (1, "not") => Part::Any(any(), false),
                        (1, "is" | "where" | "matches") => Part::Any(any(), true),
                        (2, _)
                        | (
                            1,
                            "hover" | "focus" | "focus-visible" | "focus-within" | "active"
                            | "visited" | "target",
                        )
                        | (
                            1,
                            "disabled" | "checked" | "invalid" | "user-invalid" | "open"
                            | "popover-open" | "before" | "after",
                        )
                        | (1, "placeholder-shown" | "indeterminate" | "fullscreen" | "modal") => {
                            Part::Never
                        }
                        _ => Part::Unsure,
                    };
                    match &part {
                        Part::Any(list, _) if name != "where" => {
                            let most = list.iter().map(|s| s.weight).max().unwrap_or_default();
                            (0..3).for_each(|n| weight[n] += most[n]);
                        }
                        Part::Any(..) => {}
                        _ => weight[1] += 1,
                    }
                    steps[last].1.push(part);
                }
                c if c.is_whitespace() || matches!(c, '>' | '+' | '~') => {
                    let end = rest
                        .find(|c: char| !(c.is_whitespace() || matches!(c, '>' | '+' | '~')))
                        .unwrap_or(rest.len());
                    let sign = rest[..end].trim().chars().next().unwrap_or(' ');
                    rest = &rest[end..];
                    steps.push((sign, Vec::new()));
                }
                _ => {
                    let name = take(&mut rest, 0).to_ascii_lowercase();
                    if name.is_empty() {
                        rest = &rest[first.len_utf8()..];
                        steps[last].1.push(Part::Unsure);
                    } else {
                        weight[2] += 1;
                        steps[last].1.push(Part::Name(name));
                    }
                }
            }
        }
        steps.reverse();
        Self { steps, weight }
    }

    fn fits(&self, look: &Look, element: usize) -> Fit {
        self.from(look, element, 0)
    }

    /// `step` counts from the right. The sign before a compound says where the next one has to be.
    fn from(&self, look: &Look, element: usize, step: usize) -> Fit {
        let parts = &self.steps[step].1;
        if !look.goes_on(1 + parts.len() as u32) {
            return Fit::Unsure;
        }
        let here = parts
            .iter()
            .fold(Fit::Yes, |fit, part| least(fit, part.fits(look, element)));
        if here == Fit::No || step + 1 == self.steps.len() {
            return here;
        }
        let mut parent = look.page.elements[element].parent;
        match self.steps[step].0 {
            '>' => parent.map_or(Fit::No, |p| least(here, self.from(look, p, step + 1))),
            ' ' => {
                let mut best = Fit::No;
                while let Some(p) = parent.filter(|_| best != Fit::Yes) {
                    let fit = self.from(look, p, step + 1);
                    if fit > best {
                        best = fit;
                    }
                    parent = look.page.elements[p].parent;
                }
                least(here, best)
            }
            _ => Fit::Unsure,
        }
    }
}

fn least(a: Fit, b: Fit) -> Fit {
    if a < b { a } else { b }
}

fn closing(text: &str) -> usize {
    let mut deep = 0;
    for (n, c) in text.char_indices() {
        match c {
            '(' => deep += 1,
            ')' => deep -= 1,
            _ => {}
        }
        if deep == 0 {
            return n;
        }
    }
    text.len()
}

fn attribute(text: &str) -> Part {
    let clean = |t: &str| t.trim().trim_matches(['"', '\'']).to_string();
    match text.split_once('=') {
        None => Part::Has(clean(text).to_ascii_lowercase(), ' ', String::new()),
        Some((name, value)) => {
            let sign = name.chars().next_back().filter(|c| "~|^$*".contains(*c));
            let name = name.trim_end_matches(['~', '|', '^', '$', '*']);
            Part::Has(
                clean(name).to_ascii_lowercase(),
                sign.unwrap_or('='),
                clean(value),
            )
        }
    }
}

impl Part {
    fn fits(&self, look: &Look, place: usize) -> Fit {
        let element = &look.page.elements[place];
        let yes = |b: bool| if b { Fit::Yes } else { Fit::No };
        let root = element.name == "html";
        match self {
            Part::Name(name) => yes(element.name == *name),
            Part::Id(id) => yes(element.get("id") == Some(id)),
            Part::Class(class) => yes(element
                .get("class")
                .is_some_and(|c| c.split_whitespace().any(|c| c == class))
                || (look.dark && root && class == "dark")),
            Part::Has(name, sign, value) => {
                let own = element.get(name);
                // The dark look is what a page shows once its own switch is pressed.
                let own = if look.dark
                    && root
                    && matches!(
                        name.as_str(),
                        "data-theme" | "data-mode" | "data-color-scheme"
                    ) {
                    Some("dark")
                } else {
                    own
                };
                let Some(own) = own else { return Fit::No };
                yes(match sign {
                    ' ' => true,
                    '=' => own == value,
                    '^' => own.starts_with(value.as_str()),
                    '$' => own.ends_with(value.as_str()),
                    '*' => own.contains(value.as_str()),
                    '~' => own.split_whitespace().any(|w| w == value),
                    _ => own == value || own.starts_with(&format!("{value}-")),
                })
            }
            Part::Root => yes(root),
            Part::Any(list, wanted) => {
                let best = list.iter().fold(Fit::No, |best, s| {
                    let fit = s.fits(look, place);
                    if fit > best { fit } else { best }
                });
                match (best, wanted) {
                    (Fit::Unsure, _) => Fit::Unsure,
                    (Fit::Yes, false) => Fit::No,
                    (Fit::No, false) => Fit::Yes,
                    (best, true) => best,
                }
            }
            Part::Unsure => Fit::Unsure,
            Part::Never => Fit::No,
        }
    }
}

type Rank = (bool, bool, [u16; 3], usize);

/// What a property is set to on one element, and where.
pub struct Value<'a> {
    /// `None` if a rule may or may not set it.
    text: Option<&'a str>,
    pub line: u32,
    /// The selector that won, for the message.
    pub by: &'a str,
    rank: Rank,
}

impl<'a> Value<'a> {
    pub fn text(&self) -> Option<&'a str> {
        self.text
    }
}

/// A page in its light or its dark look.
pub struct Look<'a> {
    pub page: &'a Page,
    pub dark: bool,
    values: Vec<HashMap<&'a str, Value<'a>>>,
    steps: Cell<u32>,
    /// Rules that fit at least one element.
    pub used: Vec<bool>,
}

/// A rule with its selectors read.
pub struct Ready {
    pub rule: Rule,
    selectors: Vec<Selector>,
}

pub fn ready(rules: Vec<Rule>) -> Vec<Ready> {
    let ready = |rule: Rule| Ready {
        selectors: rule.selectors.iter().map(|s| Selector::read(s)).collect(),
        rule,
    };
    rules.into_iter().map(ready).collect()
}

/// Whether the at-rules around a rule hold in this look. Sizes of the screen do not count: colours rarely depend on them.
pub fn holds(rule: &Rule, dark: bool) -> bool {
    rule.around.iter().all(|a| {
        let plain: String = a.chars().filter(|c| !c.is_whitespace()).collect();
        if plain.contains("prefers-color-scheme:dark") {
            dark
        } else if plain.contains("prefers-color-scheme:light") {
            !dark
        } else {
            [
                "@supports",
                "@layer",
                "@theme",
                "@scope",
                "@mediascreen",
                "@mediaall",
            ]
            .iter()
            .any(|k| plain == *k || plain.starts_with(k))
                && !plain.contains("width")
        }
    })
}

impl<'a> Look<'a> {
    pub fn new(
        page: &'a Page,
        rules: &'a [Ready],
        inline: &'a [Vec<css::Declaration>],
        dark: bool,
    ) -> Self {
        let mut look = Self {
            page,
            dark,
            values: Vec::new(),
            steps: Cell::new(STEPS),
            used: vec![false; rules.len()],
        };
        for (place, own_style) in inline.iter().enumerate() {
            let mut own: HashMap<&'a str, Value<'a>> = HashMap::new();
            for (order, ready) in rules.iter().enumerate() {
                let fits = ready.selectors.iter().zip(&ready.rule.selectors);
                let best = fits
                    .map(|(s, text)| (s.fits(&look, place), s.weight, text))
                    .filter(|(fit, ..)| *fit != Fit::No)
                    .max_by(|a, b| a.1.cmp(&b.1));
                let Some((fit, weight, by)) = best else {
                    continue;
                };
                look.used[order] = true;
                if !holds(&ready.rule, dark) {
                    continue;
                }
                for d in &ready.rule.declarations {
                    let text = (fit == Fit::Yes).then_some(d.value.as_str());
                    let rank = (d.important, false, weight, order);
                    put(
                        &mut own,
                        &d.name,
                        Value {
                            text,
                            line: d.line,
                            by,
                            rank,
                        },
                    );
                }
            }
            for d in own_style {
                let rank = (d.important, true, [0; 3], 0);
                let value = Value {
                    text: Some(&d.value),
                    line: d.line,
                    by: "",
                    rank,
                };
                put(&mut own, &d.name, value);
            }
            look.values.push(own);
        }
        look
    }

    /// Whether there is work left. Selectors such as `a b c d` can take turns without end in a deep page.
    fn goes_on(&self, steps: u32) -> bool {
        let left = self.steps.get().saturating_sub(steps);
        self.steps.set(left);
        left > 0
    }

    pub fn own(&self, element: usize, name: &str) -> Option<&Value<'a>> {
        self.values.get(element)?.get(name)
    }

    /// The element and everything around it, from the inside out.
    pub fn up(&self, element: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(element), |e| self.page.elements[*e].parent)
    }

    /// The value with every `var()` filled in. `None` if one of them is not known.
    pub fn filled(&self, element: usize, text: &str) -> Option<String> {
        self.fill(element, text, 0, &mut 0)
    }

    fn fill(&self, element: usize, text: &str, deep: u32, fills: &mut u32) -> Option<String> {
        *fills += 1;
        if deep > 12 || *fills > FILLS || text.len() > LONG {
            return None;
        }
        let mut text = text.to_string();
        while let Some(start) = text.find("var(") {
            let inside = &text[start + 3..];
            let end = closing(inside);
            let (name, fallback) = match inside[1..end].split_once(',') {
                Some((name, fallback)) => (name.trim(), Some(fallback)),
                None => (inside[1..end].trim(), None),
            };
            let found = self.up(element).find_map(|e| Some((e, self.own(e, name)?)));
            let value = match found {
                Some((at, value)) => self.fill(at, value.text?, deep + 1, fills)?,
                None => self.fill(element, fallback?, deep + 1, fills)?,
            };
            text.replace_range(start..(start + 3 + end + 1).min(text.len()), &value);
            if text.len() > LONG {
                return None;
            }
        }
        while let Some(start) = text.find("light-dark(") {
            *fills += 1;
            if *fills > FILLS {
                return None;
            }
            let inside = &text[start + 10..];
            let end = closing(inside);
            let pair = css::split(&inside[1..end], ',');
            let one = pair.get(usize::from(self.shows_dark(element)))?.clone();
            text.replace_range(start..(start + 10 + end + 1).min(text.len()), &one);
        }
        Some(text)
    }

    /// Whether the browser itself paints dark here.
    fn shows_dark(&self, element: usize) -> bool {
        let set = self
            .up(element)
            .find_map(|e| self.own(e, "color-scheme")?.text);
        let meta = || {
            let metas = self.page.elements.iter();
            metas
                .filter(|e| e.get("name") == Some("color-scheme"))
                .find_map(|e| e.get("content"))
        };
        let scheme = set.or_else(meta).unwrap_or("");
        scheme.contains("dark") && (self.dark || !scheme.contains("light"))
    }

    fn color_of(&self, element: usize, text: &str) -> Option<Color> {
        Color::read(&self.filled(element, text)?)
    }

    /// The colour of the text, and where it was set.
    pub fn color(&self, element: usize) -> Option<(Color, Option<&Value<'a>>)> {
        for e in self.up(element) {
            if let Some(value) = self.own(e, "color") {
                let text = self.filled(e, value.text?)?;
                match text.as_str() {
                    "inherit" | "unset" | "currentColor" | "currentcolor" => continue,
                    text => return Some((Color::read(text)?, Some(value))),
                }
            }
            let dark = self.shows_dark(e);
            let name = self.page.elements[e].name.as_str();
            if matches!(name, "button" | "input" | "select" | "textarea") {
                return Some((if dark { WHITE } else { BLACK }, None));
            }
            if name == "a" && self.page.elements[e].get("href").is_some() {
                return Some((Color::read(if dark { "#9e9eff" } else { "#0000ee" })?, None));
            }
        }
        Some((
            if self.shows_dark(element) {
                WHITE
            } else {
                BLACK
            },
            None,
        ))
    }

    /// What is behind the text of an element: one colour, or the colours of a gradient. `None` if it cannot be known,
    /// for example because there is a picture. The second value is how much opacity is left for the text.
    pub fn behind(&self, element: usize) -> Option<(Vec<Color>, f64)> {
        let mut layers: Vec<Vec<Color>> = Vec::new();
        let mut opacity = 1.0;
        let solid = |c: &Color| c.0[3] > 0.995;
        for e in self.up(element) {
            for name in [
                "filter",
                "mix-blend-mode",
                "background-clip",
                "-webkit-background-clip",
                "-webkit-text-fill-color",
            ] {
                if self.own(e, name).is_some() {
                    return None;
                }
            }
            let own = self.background(e)?;
            let done = own.iter().all(solid);
            let see_through = match self.own(e, "opacity") {
                Some(value) => self.filled(e, value.text?)?.parse::<f64>().ok()?,
                None => 1.0,
            };
            if own.iter().any(|c| c.0[3] > 0.0) {
                layers.push(own);
            }
            if done {
                if see_through < 1.0 {
                    return None;
                }
                return Some((paint(layers)?, opacity));
            }
            opacity *= see_through;
            // A layer of its own may lie on top of anything.
            if self
                .own(e, "position")
                .is_some_and(|p| !matches!(p.text, Some("relative" | "static" | "sticky")))
            {
                return None;
            }
        }
        layers.push(vec![if self.shows_dark(element) {
            Color::read("#121212")?
        } else {
            WHITE
        }]);
        Some((paint(layers)?, opacity))
    }

    /// The background an element paints itself. Transparent if it has none.
    fn background(&self, element: usize) -> Option<Vec<Color>> {
        let nothing = Color([0.0; 4]);
        let both = self.own(element, "background");
        let newer = |name: &str| {
            let one = self.own(element, name);
            match (one, both) {
                (Some(a), Some(b)) => Some(if a.rank > b.rank { a } else { b }),
                (a, b) => a.or(b),
            }
        };
        if let Some(image) = newer("background-image") {
            let text = self.filled(element, image.text?)?;
            if ["url(", "image-set(", "paint(", "element("]
                .iter()
                .any(|w| text.contains(w))
            {
                return None;
            }
            if text.contains("gradient(") {
                return stops(&text);
            }
        }
        let Some(plain) = newer("background-color") else {
            let dark = self.shows_dark(element);
            let bare = self.own(element, "appearance").is_some();
            let paint = match self.page.elements[element].name.as_str() {
                "button" if !bare => {
                    if dark {
                        "#6b6b6b"
                    } else {
                        "#efefef"
                    }
                }
                "input" | "select" | "textarea" if !bare => {
                    if dark {
                        "#3b3b3b"
                    } else {
                        "#ffffff"
                    }
                }
                _ => return Some(vec![nothing]),
            };
            return Some(vec![Color::read(paint)?]);
        };
        let text = self.filled(element, plain.text?)?;
        if matches!(
            text.as_str(),
            "none" | "initial" | "unset" | "revert" | "0" | "0 0"
        ) {
            return Some(vec![nothing]);
        }
        let found = css::split(&text, ' ').iter().find_map(|w| Color::read(w));
        found.or_else(|| Color::read(&text)).map(|c| vec![c])
    }

    pub fn font_size(&self, element: usize) -> Option<f64> {
        let name = self.page.elements[element].name.as_str();
        let parent = self.page.elements[element].parent;
        let (size, font) = (self.own(element, "font-size"), self.own(element, "font"));
        let value = match (size, font) {
            (Some(a), Some(b)) if a.rank < b.rank => Some(b),
            (Some(a), _) => Some(a),
            (_, b) => b,
        };
        if let Some(value) = value {
            let text = self.filled(element, value.text?)?;
            let around = || parent.map_or(Some(16.0), |p| self.font_size(p));
            // In the shorthand, the size is the word before the slash or the first with a unit.
            let word = css::split(text.split('/').next()?, ' ')
                .into_iter()
                .find(|w| {
                    w.starts_with("clamp(")
                        || (w.starts_with(|c: char| c.is_ascii_digit() || c == '.')
                            && w.parse::<f64>().is_err())
                });
            return match (word, text.as_str()) {
                (Some(word), _) => self.length(&word, around()?),
                (None, "inherit") => around(),
                (None, _) => None,
            };
        }
        let own = match name {
            "h1" => 32.0,
            "h2" => 24.0,
            "h3" => 18.72,
            "small" | "button" | "input" | "select" | "textarea" => 13.33,
            _ => return parent.map_or(Some(16.0), |p| self.font_size(p)),
        };
        Some(own)
    }

    /// A length in pixels. The smallest one of a `clamp()`.
    pub fn length(&self, text: &str, em: f64) -> Option<f64> {
        let text = text
            .strip_prefix("clamp(")
            .and_then(|t| t.split(',').next())
            .unwrap_or(text)
            .trim();
        let end = text.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+')))?;
        let number: f64 = text[..end].parse().ok()?;
        Some(match &text[end..] {
            "px" => number,
            "rem" => number * self.rem()?,
            "em" => number * em,
            "%" => number / 100.0 * em,
            _ => return None,
        })
    }

    fn rem(&self) -> Option<f64> {
        let root = self
            .root()
            .and_then(|r| Some((r, self.own(r, "font-size")?)));
        let Some((root, size)) = root else {
            return Some(16.0);
        };
        let size = self.filled(root, size.text?)?;
        match size.strip_suffix('%') {
            Some(share) => Some(share.trim().parse::<f64>().ok()? * 0.16),
            None => size.strip_suffix("px")?.trim().parse().ok(),
        }
    }

    pub fn root(&self) -> Option<usize> {
        self.page.elements.iter().position(|e| e.name == "html")
    }

    pub fn bold(&self, element: usize) -> bool {
        for e in self.up(element) {
            if let Some(value) = self.own(e, "font-weight").and_then(|v| v.text) {
                let value = self.filled(e, value).unwrap_or_default();
                return value == "bold" || value.parse::<f64>().is_ok_and(|w| w >= 700.0);
            }
            if matches!(
                self.page.elements[e].name.as_str(),
                "h1" | "h2" | "h3" | "h4" | "strong" | "b" | "th"
            ) {
                return true;
            }
        }
        false
    }

    /// Text that a person can see and that is not switched off.
    pub fn is_shown(&self, element: usize) -> bool {
        self.up(element).all(|e| {
            let own: &Element = &self.page.elements[e];
            let is = |name: &str, wrong: &[&str]| {
                self.own(e, name)
                    .is_some_and(|v| v.text.is_none_or(|t| wrong.contains(&t)))
            };
            own.get("hidden").is_none()
                && own.get("disabled").is_none()
                && !matches!(own.get("aria-disabled"), Some("true"))
                && !matches!(own.get("aria-hidden"), Some("true"))
                && !is("display", &["none"])
                && !is("visibility", &["hidden", "collapse"])
                && !is("opacity", &["0", "0%"])
        })
    }

    /// A colour as a rule on its own would show it, with the custom properties of the root.
    pub fn at_root(&self, text: &str) -> Option<Color> {
        self.color_of(self.root()?, text)
    }
}

fn put<'a>(own: &mut HashMap<&'a str, Value<'a>>, name: &'a str, value: Value<'a>) {
    if !name.starts_with("--") && !KNOWN.contains(&name) {
        return;
    }
    match own.get(name) {
        Some(old) if old.rank > value.rank => {}
        _ => drop(own.insert(name, value)),
    }
}

/// Paints the layers on each other. The last one is at the bottom. `None` if gradients on gradients give too many colours.
fn paint(layers: Vec<Vec<Color>>) -> Option<Vec<Color>> {
    let mut layers = layers.into_iter().rev();
    let mut below = layers.next().unwrap_or_default();
    for layer in layers {
        if layer.len() * below.len() > 200 {
            return None;
        }
        below = layer
            .iter()
            .flat_map(|top| below.iter().map(|b| top.over(*b)))
            .collect();
    }
    Some(below)
}

/// The colours of a gradient.
fn stops(text: &str) -> Option<Vec<Color>> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("gradient(") {
        let inside = &rest[start + 8..];
        let end = closing(inside);
        for part in css::split(&inside[1..end], ',') {
            let first = css::split(&part, ' ').into_iter().next()?;
            match Color::read(&first) {
                Some(color) => found.push(color),
                None if part.contains("deg")
                    || part.starts_with("to ")
                    || part.contains(" at ")
                    || part.contains("circle") => {}
                None => return None,
            }
        }
        rest = &inside[end..];
    }
    // Two gradients on each other, or one that fades out, are more than this follows.
    (text.matches("gradient(").count() == 1).then_some(found)
}
