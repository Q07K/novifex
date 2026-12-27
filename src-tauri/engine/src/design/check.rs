//! Finds what makes a page hard to read or to use, without a model. Better silent than wrong: a model that is told to
//! repair something that is fine makes the page worse.

use super::color::Color;
use super::css::{self, Declaration, Rule};
use super::html::{self, Element, Page};
use super::style::{Look, Ready, holds, ready};
use novifex_wire::design::Finding;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::LazyLock;

/// More elements than this take too long, and the first ones show the same mistakes.
const MOST: usize = 2000;
/// More rules than people write. With only some of them, wrong things would be said.
const RULES: usize = 6000;
/// Contrast findings. The worst come first.
const PAIRS: usize = 6;

pub struct Subject<'a> {
    pub text: &'a str,
    pub css: bool,
    /// Style sheets that belong to it but are in files of their own. Nothing is said about them.
    pub others: &'a [String],
    /// It is shown on its own, so nothing next to it and nothing on the web can be loaded.
    pub alone: bool,
}

struct Work<'a> {
    page: &'a Page,
    rules: &'a [Ready],
    inline: &'a [Vec<Declaration>],
    light: &'a Look<'a>,
    found: Vec<Finding>,
}

pub fn check(subject: &Subject) -> Vec<Finding> {
    let mut page = if subject.css {
        // Something for `:root` to fit on.
        html::read("<html></html>")
    } else {
        html::read(subject.text)
    };
    page.elements.truncate(MOST);
    // Without its own `<html>`, a part of a page still has one around it when it is shown.
    if !page.elements.iter().any(|e| e.name == "html") {
        for element in &mut page.elements {
            element.parent = Some(element.parent.map_or(0, |p| p + 1));
        }
        let root = Element {
            name: "html".into(),
            ..Element::default()
        };
        page.elements.insert(0, root);
    }
    let mut rules: Vec<Rule> = subject
        .others
        .iter()
        .flat_map(|text| css::read(text, 1))
        .collect();
    for rule in &mut rules {
        rule.line = 0;
        rule.declarations.iter_mut().for_each(|d| d.line = 0);
    }
    if subject.css {
        rules.extend(css::read(subject.text, 1));
    }
    for style in page.elements.iter().filter(|e| e.name == "style") {
        rules.extend(css::read(&style.text, style.line));
    }
    if rules.iter().map(|r| r.selectors.len()).sum::<usize>() > RULES {
        return Vec::new();
    }
    let rules = ready(rules);
    let inline: Vec<Vec<Declaration>> = page
        .elements
        .iter()
        .map(|e| {
            e.get("style")
                .map_or(Vec::new(), |s| css::inline(s, e.line))
        })
        .collect();
    let light = Look::new(&page, &rules, &inline, false);
    let mut work = Work {
        page: &page,
        rules: &rules,
        inline: &inline,
        light: &light,
        found: Vec::new(),
    };
    work.contrast(&light);
    if work.has_dark() {
        work.contrast(&Look::new(&page, &rules, &inline, true));
    }
    work.names();
    work.touch();
    work.widths();
    work.focus();
    work.sizes();
    work.grid();
    work.tokens();
    work.hues();
    if !subject.css {
        work.document();
        work.filler();
        work.outside(subject);
    }
    let mut found = work.found;
    found.sort_by_key(|f| (f.level != "error", f.line));
    found
}

fn list(items: impl IntoIterator<Item = String>, most: usize) -> String {
    let items: Vec<String> = items.into_iter().collect();
    let more = items.len().saturating_sub(most);
    let mut text = items.into_iter().take(most).collect::<Vec<_>>().join(", ");
    if more > 0 {
        text.push_str(&format!(" and {more} more"));
    }
    text
}

/// Short enough for a message.
fn brief(text: &str) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.chars().count() > 48 {
        words.chars().take(47).chain(['…']).collect()
    } else {
        words
    }
}

fn number(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    format!("{rounded}")
}

fn is_width(rule: &Rule) -> bool {
    rule.around
        .iter()
        .any(|a| a.contains("width") || a.contains("inline-size"))
}

/// Blocks that no element ever shows as they are.
fn is_other(rule: &Rule) -> bool {
    [
        "@keyframes",
        "@-webkit-keyframes",
        "@font-face",
        "@page",
        "print",
        "@property",
        "forced-colors",
    ]
    .iter()
    .any(|word| rule.within(word))
}

impl<'a> Work<'a> {
    fn say(&mut self, level: &str, rule: &str, line: u32, text: String) {
        self.found.push(Finding {
            level: level.into(),
            rule: rule.into(),
            line,
            text,
        });
    }

    /// Declarations of this file that style something, with their rule.
    fn declarations(&self) -> impl Iterator<Item = (Option<&'a Rule>, &'a Declaration)> + use<'a> {
        let rules = self.rules.iter().map(|r| &r.rule).filter(|r| !is_other(r));
        let styled = rules.flat_map(|r| r.declarations.iter().map(move |d| (Some(r), d)));
        styled
            .chain(self.inline.iter().flatten().map(|d| (None, d)))
            .filter(|(_, d)| d.line > 0)
    }

    fn has_dark(&self) -> bool {
        let rules = self.rules.iter().map(|r| &r.rule);
        let mut all = rules.flat_map(|r| {
            let own = r
                .selectors
                .iter()
                .any(|s| s.contains(".dark") || s.contains("dark\"]") || s.contains("=dark]"));
            let values = r.declarations.iter().any(|d| {
                d.value.contains("light-dark(")
                    || (d.name == "color-scheme" && d.value.contains("dark"))
            });
            [own, values, r.within("prefers-color-scheme")]
        });
        all.any(|yes| yes)
            || self.page.elements.iter().any(|e| {
                e.get("name") == Some("color-scheme")
                    && e.get("content").is_some_and(|c| c.contains("dark"))
            })
    }

    fn contrast(&mut self, look: &Look) {
        const NOT_TEXT: [&str; 13] = [
            "head", "title", "script", "style", "template", "noscript", "svg", "option", "canvas",
            "video", "audio", "textarea", "iframe",
        ];
        struct Bad {
            ratio: f64,
            text: String,
            line: u32,
            places: usize,
        }
        let mut bad: BTreeMap<String, Bad> = BTreeMap::new();
        for (place, element) in look.page.elements.iter().enumerate() {
            let silent = !element.text.chars().any(char::is_alphanumeric)
                || look
                    .up(place)
                    .any(|e| NOT_TEXT.contains(&look.page.elements[e].name.as_str()));
            if silent || !look.is_shown(place) {
                continue;
            }
            let (Some((color, from)), Some((behind, opacity))) =
                (look.color(place), look.behind(place))
            else {
                continue;
            };
            let size = look.font_size(place);
            // A size that is not known counts as large, so that nothing wrong is said.
            let large = size.is_none_or(|s| s >= 24.0 || (s >= 18.66 && look.bold(place)));
            let needed = if large { 3.0 } else { 4.5 };
            let seen = Color([color.0[0], color.0[1], color.0[2], color.0[3] * opacity]);
            // On a gradient, the best part counts: it fails only if no part of it works.
            let best = behind
                .iter()
                .map(|b| (seen.over(*b).contrast(*b), *b))
                .max_by(|a, b| a.0.total_cmp(&b.0));
            let Some((ratio, below)) = best.filter(|(ratio, _)| *ratio < needed - 0.02) else {
                continue;
            };
            let what = match from {
                Some(value) if !value.by.is_empty() => brief(value.by),
                _ => format!("<{}>", element.name),
            };
            let line = from
                .map(|v| v.line)
                .filter(|l| *l > 0)
                .unwrap_or(element.line);
            let key = format!("{what}{}{below}", seen.over(below));
            let entry = bad.entry(key).or_insert_with(|| {
                let faint = if opacity < 1.0 { ", because of its opacity," } else { "" };
                let text = format!(
                    "{what}: text {}{faint} on {below} has a contrast of {}, but needs {needed}. Use {}{}.",
                    seen.over(below),
                    number(ratio),
                    seen.over(below).readable_on(below, needed + 0.05),
                    if faint.is_empty() { "" } else { " without opacity" }
                );
                Bad { ratio, text, line, places: 0 }
            });
            entry.places += 1;
        }
        // Rules for a moment (such as :hover), for elements a script makes, or in a file without a page.
        for (ready, used) in look_rules(self.rules, look) {
            let rule = &ready.rule;
            let state = rule
                .selectors
                .iter()
                .any(|s| s.contains(":hover") || s.contains(":focus") || s.contains(":active"));
            if (used && !state)
                || is_other(rule)
                || !(holds(rule, look.dark) || is_width(rule))
                || rule.line == 0
            {
                continue;
            }
            let color = rule.get("color");
            let below = rule
                .get("background-color")
                .or_else(|| rule.get("background"));
            let (Some(color), Some(below)) = (color, below) else {
                continue;
            };
            let line = color.line;
            let (Some(color), Some(below)) =
                (look.at_root(&color.value), look.at_root(&below.value))
            else {
                continue;
            };
            if color.0[3] < 1.0 || below.0[3] < 1.0 || line == 0 {
                continue;
            }
            let ratio = color.contrast(below);
            // Without an element, the size of the text is not known. 3 is wrong for every size.
            if ratio < 2.98 {
                let what = brief(&rule.selectors.join(", "));
                let text = format!(
                    "{what}: text {color} on {below} has a contrast of {}, but needs 4.5. Use {}.",
                    number(ratio),
                    color.readable_on(below, 4.55)
                );
                bad.insert(
                    what,
                    Bad {
                        ratio,
                        text,
                        line,
                        places: 1,
                    },
                );
            }
        }
        let mut bad: Vec<Bad> = bad.into_values().collect();
        bad.sort_by(|a, b| a.ratio.total_cmp(&b.ratio));
        for one in bad.into_iter().take(PAIRS) {
            let mut text = one.text;
            if one.places > 1 {
                text.push_str(&format!(" It is in {} places.", one.places));
            }
            if look.dark {
                text = format!("Dark theme: {text}");
                // The same colour in both themes is one mistake.
                if self.found.iter().any(|f| text.ends_with(&f.text)) {
                    continue;
                }
            }
            self.say("error", "contrast", one.line, text);
        }
    }

    /// The text of an element and everything in it, as a screen reader would say it.
    fn spoken(&self, place: usize) -> String {
        let mut inside: BTreeSet<usize> = BTreeSet::from([place]);
        let mut text = String::new();
        for (n, e) in self.page.elements.iter().enumerate().skip(place) {
            if n != place && !e.parent.is_some_and(|p| inside.contains(&p)) {
                continue;
            }
            inside.insert(n);
            if e.name != "style" && e.name != "script" {
                text.push_str(&e.text);
            }
            for name in ["aria-label", "aria-labelledby", "title", "alt"] {
                text.push_str(e.get(name).unwrap_or(""));
            }
        }
        text.trim().to_string()
    }

    /// A script may fill in what is missing here.
    fn is_scripted(&self, element: &Element) -> bool {
        let names = element
            .get("id")
            .into_iter()
            .chain(element.get("class").unwrap_or("").split_whitespace());
        let names: Vec<&str> = names.filter(|n| n.len() > 1).collect();
        let mut scripts = self.page.elements.iter().filter(|e| e.name == "script");
        scripts.any(|s| names.iter().any(|n| s.text.contains(n)))
    }

    /// Names for pictures, fields and buttons.
    fn names(&mut self) {
        let mut said = Vec::new();
        for (place, e) in self.page.elements.iter().enumerate() {
            let hidden = self.light.up(place).any(|p| {
                let e = &self.page.elements[p];
                e.get("aria-hidden") == Some("true")
                    || e.get("hidden").is_some()
                    || e.name == "template"
            });
            if hidden {
                continue;
            }
            match e.name.as_str() {
                "img" if e.get("alt").is_none() && !e.says("aria-label") => {
                    said.push(("alt", e.line, "The picture has no alt text. Say in a few words what it shows, or write alt=\"\" if it is only decoration.".into()));
                }
                "input" | "select" | "textarea" => {
                    let kind = e.get("type").unwrap_or("text").to_ascii_lowercase();
                    let named = e.says("aria-label")
                        || e.says("aria-labelledby")
                        || e.says("title")
                        || self
                            .light
                            .up(place)
                            .any(|p| self.page.elements[p].name == "label")
                        || e.get("id").is_some_and(|id| {
                            self.page
                                .elements
                                .iter()
                                .any(|l| l.name == "label" && l.get("for") == Some(id))
                        });
                    if named || matches!(kind.as_str(), "hidden" | "submit" | "button" | "reset") {
                        continue;
                    }
                    let place = if e.says("placeholder") {
                        " A placeholder is no label: it goes away while typing."
                    } else {
                        ""
                    };
                    let text = format!(
                        "The {} has no label. Give it an id and write <label for=\"that id\">.{place}",
                        if e.name == "input" {
                            format!("{kind} field")
                        } else {
                            e.name.clone()
                        }
                    );
                    said.push(("label", e.line, text));
                }
                "button" | "a"
                    if (e.name == "button" || e.says("href"))
                        && self.spoken(place).is_empty()
                        && !self.is_scripted(e) =>
                {
                    let what = if e.name == "a" { "link" } else { "button" };
                    said.push((
                        "label",
                        e.line,
                        format!("The {what} has no name. Add aria-label with what it does."),
                    ));
                }
                _ => {}
            }
        }
        for (rule, line, text) in said.into_iter().take(8) {
            self.say("error", rule, line, text);
        }
    }

    /// Buttons that are too small to hit.
    fn touch(&mut self) {
        let look = self.light;
        let mut small: BTreeMap<String, (u32, f64, bool)> = BTreeMap::new();
        for (place, e) in self.page.elements.iter().enumerate() {
            let class = e.get("class").unwrap_or("").to_ascii_lowercase();
            let is_button = matches!(e.name.as_str(), "button" | "select")
                || e.get("role") == Some("button")
                || (e.name == "a" && (class.contains("btn") || class.contains("button")))
                || (e.name == "input"
                    && !matches!(
                        e.get("type"),
                        Some(
                            "checkbox" | "radio" | "hidden" | "range" | "color" | "file" | "image"
                        )
                    ));
            if !is_button || !look.is_shown(place) {
                continue;
            }
            let Some(font) = look.font_size(place) else {
                continue;
            };
            let px = |name: &str| {
                let value = look.own(place, name)?;
                Some((
                    look.length(&look.filled(place, value.text()?)?, font)?,
                    value.line,
                ))
            };
            let set = px("height").or_else(|| px("min-height"));
            let (height, line, sure) = match set {
                Some((height, line)) => (height, line, true),
                None if look.own(place, "height").is_some()
                    || look.own(place, "min-height").is_some() =>
                {
                    continue;
                }
                None => {
                    // Pictures inside can make it higher.
                    let only_text = !self.page.elements.iter().any(|c| c.parent == Some(place));
                    let styled = ["padding", "padding-block", "padding-top"]
                        .iter()
                        .find_map(|n| look.own(place, n));
                    let (Some(padding), true) = (styled, only_text) else {
                        continue;
                    };
                    let Some(text) = padding.text().and_then(|t| look.filled(place, t)) else {
                        continue;
                    };
                    let first = css::split(&text, ' ')
                        .into_iter()
                        .next()
                        .unwrap_or_default();
                    let Some(above) = (if first == "0" {
                        Some(0.0)
                    } else {
                        look.length(&first, font)
                    }) else {
                        continue;
                    };
                    let row = look
                        .up(place)
                        .find_map(|e| look.own(e, "line-height")?.text()?.parse::<f64>().ok())
                        .unwrap_or(1.2);
                    (font * row + 2.0 * above, padding.line, false)
                }
            };
            if height < 24.0 && height > 0.0 {
                let what = if class.is_empty() {
                    format!("<{}>", e.name)
                } else {
                    format!(".{}", class.split_whitespace().next().unwrap_or(""))
                };
                small
                    .entry(what)
                    .or_insert((if line > 0 { line } else { e.line }, height, sure));
            }
        }
        for (what, (line, height, sure)) in small.into_iter().take(4) {
            let text = format!(
                "{what} is only {}px high, which is hard to hit. Make it at least 32px, and 44px on a phone.",
                height.round()
            );
            self.say(if sure { "error" } else { "hint" }, "touch", line, text);
        }
    }

    /// What does not fit on a phone.
    fn widths(&mut self) {
        let rules = || self.rules.iter().map(|r| &r.rule).filter(|r| !is_other(r));
        let on_phones = |rule: &Rule, names: &[&str]| {
            rules().any(|other| {
                is_width(other)
                    && other.selectors.iter().any(|s| rule.selectors.contains(s))
                    && names.iter().any(|n| other.get(n).is_some())
            })
        };
        let scrolls = rules().any(|r| {
            ["overflow", "overflow-x"].iter().any(|n| {
                r.get(n)
                    .is_some_and(|d| d.value.contains("auto") || d.value.contains("scroll"))
            })
        });
        let filled = |text: &str| self.light.root().and_then(|r| self.light.filled(r, text));
        let mut said = Vec::new();
        for rule in rules().filter(|r| !is_width(r) && r.line > 0) {
            let what = brief(&rule.selectors.join(", "));
            for name in ["width", "min-width"] {
                let Some(d) = rule.get(name).filter(|d| d.line > 0) else {
                    continue;
                };
                let Some(px) = filled(&d.value).and_then(|v| self.light.length(&v, 16.0)) else {
                    continue;
                };
                let fine = d.value.contains('%')
                    || px < 400.0
                    || (name == "width" && rule.get("max-width").is_some())
                    || (name == "min-width" && scrolls)
                    || on_phones(rule, &["width", "min-width", "max-width", "display"]);
                if !fine {
                    let better = if name == "width" {
                        format!("width: 100%; max-width: {}", d.value)
                    } else {
                        "min-width: 0".into()
                    };
                    said.push((
                        "error",
                        d.line,
                        format!(
                            "{what} is always {} wide, wider than a phone. Use {better}.",
                            d.value
                        ),
                    ));
                }
            }
            let Some(d) = rule.get("grid-template-columns").filter(|d| d.line > 0) else {
                continue;
            };
            if d.value.contains("auto-fit")
                || d.value.contains("auto-fill")
                || on_phones(
                    rule,
                    &[
                        "grid-template-columns",
                        "display",
                        "grid-template-areas",
                        "grid-template",
                    ],
                )
            {
                continue;
            }
            let Some(value) = filled(&d.value) else {
                continue;
            };
            let tracks = css::split(&value, ' ');
            let fixed: f64 = tracks
                .iter()
                .filter_map(|t| self.light.length(t, 16.0))
                .sum();
            let repeated = value
                .strip_prefix("repeat(")
                .and_then(|r| r.split(',').next()?.trim().parse::<u32>().ok());
            if tracks.len() > 1 && fixed >= 200.0 {
                said.push(("error", d.line, format!("{what} keeps its columns ({}) on a phone, where they do not fit. Add @media (max-width: 720px) {{ {what} {{ grid-template-columns: 1fr }} }}.", brief(&d.value))));
            } else if repeated.is_some_and(|n| (3..=6).contains(&n)) {
                said.push(("hint", d.line, format!("{what} has {} columns also on a phone. Use repeat(auto-fit, minmax(240px, 1fr)).", repeated.unwrap_or(0))));
            }
        }
        for (level, line, text) in said.into_iter().take(5) {
            self.say(level, "width", line, text);
        }
    }

    /// States: hover, and a focus ring that can be seen.
    fn focus(&mut self) {
        let has = |state: &str| {
            self.rules
                .iter()
                .any(|r| r.rule.selectors.iter().any(|s| s.contains(state)))
        };
        let gone = |d: &Declaration| {
            d.name == "outline" && matches!(d.value.as_str(), "none" | "0" | "0px")
                || (d.name == "outline-style" && d.value == "none")
        };
        let ring = self.rules.iter().any(|r| {
            let r = &r.rule;
            r.selectors.iter().any(|s| s.contains(":focus"))
                && r.declarations.iter().any(|d| {
                    !gone(d)
                        && (d.name.starts_with("outline") && d.name != "outline-offset"
                            || d.name == "box-shadow"
                            || d.name.starts_with("border")
                            || d.name.starts_with("background"))
                })
        });
        let removed = self
            .declarations()
            .find(|(_, d)| gone(d))
            .map(|(_, d)| d.line);
        if let Some(line) = removed.filter(|_| !ring) {
            self.say("error", "focus", line, "The focus ring is taken away, so people who use the keyboard are lost. Add :focus-visible { outline: 2px solid; outline-offset: 2px }.".into());
        }
        let styled = self.page.elements.iter().enumerate().find(|(place, e)| {
            matches!(e.name.as_str(), "button" | "a")
                && ["background", "background-color"]
                    .iter()
                    .any(|n| self.light.own(*place, n).is_some())
        });
        if let Some((_, e)) = styled
            && !has(":hover")
        {
            let line = e.line;
            self.say("hint", "states", line, "Buttons and links do not change under the mouse. Add a :hover style, and :disabled where a button can be off.".into());
        }
    }

    fn sizes(&mut self) {
        let mut sizes: BTreeMap<u32, u32> = BTreeMap::new();
        for (_, d) in self.declarations() {
            if d.name != "font-size"
                && !(d.name.starts_with("--")
                    && (d.name.contains("font-size") || d.name.contains("text-")))
            {
                continue;
            }
            let value = self
                .light
                .root()
                .and_then(|r| self.light.filled(r, &d.value));
            // em and % depend on where they are used.
            let Some(value) = value.filter(|v| v.ends_with("px") || v.ends_with("rem")) else {
                continue;
            };
            if let Some(px) = self.light.length(&value, 16.0) {
                sizes.entry((px * 10.0).round() as u32).or_insert(d.line);
            }
        }
        if let Some((size, line)) = sizes
            .iter()
            .next()
            .filter(|(size, _)| **size < 120 && **size > 0)
        {
            let text = format!(
                "{}px text is too small to read. Use 12px or more, and 16px for reading.",
                number(f64::from(*size) / 10.0)
            );
            self.say("hint", "small", *line, text);
        }
        if sizes.len() > 7 {
            let all = list(sizes.keys().map(|s| number(f64::from(*s) / 10.0)), 12);
            let line = sizes.values().copied().max().unwrap_or(0);
            self.say("hint", "sizes", line, format!("There are {} font sizes ({all}). Keep four to six with clear steps, such as 14, 16, 20, 28 and 40.", sizes.len()));
        }
    }

    /// Spacing that is not on the 4 px grid.
    fn grid(&mut self) {
        let mut odd: BTreeMap<u32, u32> = BTreeMap::new();
        for (_, d) in self.declarations() {
            let spacing = ["padding", "margin", "gap", "row-gap", "column-gap"]
                .iter()
                .any(|n| {
                    d.name == *n || (d.name.starts_with(n) && d.name[n.len()..].starts_with('-'))
                });
            if !spacing || d.value.contains('(') {
                continue;
            }
            for word in d.value.split(' ') {
                let Some(px) = self.light.length(word.trim_start_matches('-'), f64::NAN) else {
                    continue;
                };
                // Up to 3 px are borders and small corrections.
                if px.is_finite()
                    && px > 3.0
                    && (px / 2.0).fract() > 0.01
                    && (px / 4.0).fract() > 0.01
                {
                    odd.entry((px * 10.0).round() as u32).or_insert(d.line);
                }
            }
        }
        if odd.len() > 1 {
            let show = |(size, line): (&u32, &u32)| {
                let px = f64::from(*size) / 10.0;
                format!(
                    "{}px in line {line} → {}px",
                    number(px),
                    (px / 4.0).round() * 4.0
                )
            };
            let line = odd.values().copied().min().unwrap_or(0);
            let text = format!(
                "Some spacing is off the 4 px grid: {}.",
                list(odd.iter().map(show), 5)
            );
            self.say("hint", "grid", line, text);
        }
    }

    /// Raw colours next to named ones.
    fn tokens(&mut self) {
        let mut named: HashMap<String, &str> = HashMap::new();
        for ready in self.rules {
            for d in ready
                .rule
                .declarations
                .iter()
                .filter(|d| d.name.starts_with("--"))
            {
                if let Some(color) = self.light.at_root(&d.value) {
                    named.entry(color.to_string()).or_insert(&d.name);
                }
            }
        }
        if named.len() < 4 {
            return;
        }
        static RAW: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"#[0-9a-fA-F]{3,8}\b|\b(?:rgb|hsl|oklch)a?\([^()]*\)")
                .expect("the pattern is right")
        });
        let mut raw: HashMap<String, (u32, String)> = HashMap::new();
        for (_, d) in self
            .declarations()
            .filter(|(_, d)| !d.name.starts_with("--") && !d.name.contains("shadow"))
        {
            for found in RAW.find_iter(&d.value) {
                let Some(color) = Color::read(found.as_str()) else {
                    continue;
                };
                if color.0[3] < 1.0 || matches!(color.to_string().as_str(), "#ffffff" | "#000000") {
                    continue;
                }
                let better = named
                    .get(&color.to_string())
                    .map_or(String::new(), |name| format!(" is var({name})"));
                let text = format!("{} in line {}{better}", found.as_str(), d.line);
                raw.entry(color.to_string()).or_insert((d.line, text));
            }
        }
        let mut raw: Vec<(u32, String)> = raw.into_values().collect();
        raw.sort();
        // One or two colours that appear nowhere else need no name.
        if raw.len() > 2 {
            let text = format!(
                "Colours are written out although the page has names for its colours: {}. Use var(--name) instead.",
                list(raw.iter().map(|(_, text)| text.clone()), 4)
            );
            self.say("hint", "tokens", raw[0].0, text);
        }
    }

    /// Too many kinds of colour.
    fn hues(&mut self) {
        let mut hues: BTreeMap<u32, String> = BTreeMap::new();
        for (_, d) in self
            .declarations()
            .filter(|(r, _)| r.is_none_or(|r| holds(r, false)))
        {
            let whole = Color::read(&d.value);
            for word in css::split(&d.value.replace(',', " "), ' ') {
                let color = Color::read(&word).or(whole);
                if let Some((hue, color)) = color
                    .filter(|c| c.0[3] > 0.3)
                    .and_then(|c| Some((c.hue()?, c)))
                {
                    hues.entry((hue / 30.0).round() as u32 % 12)
                        .or_insert(color.to_string());
                }
            }
        }
        if hues.len() > 6 {
            let text = format!(
                "The page uses {} kinds of colour ({}). Keep one accent and greys, and add red, amber and green only where they mean something.",
                hues.len(),
                list(hues.into_values(), 8)
            );
            self.say("hint", "colours", 0, text);
        }
    }

    fn document(&mut self) {
        let words: String = self
            .page
            .elements
            .iter()
            .filter(|e| !matches!(e.name.as_str(), "script" | "style"))
            .map(|e| e.text.as_str())
            .collect();
        let korean = words.chars().filter(|c| ('가'..='힣').contains(c)).count();
        let latin = words.chars().filter(char::is_ascii_alphabetic).count();
        let other = words
            .chars()
            .filter(|c| c.is_alphabetic() && !c.is_ascii() && !('가'..='힣').contains(c))
            .count();
        // Korean pages are full of English names, but hardly the other way round.
        let is_korean = korean > 20 && korean * 3 > latin;
        let right = if is_korean {
            Some("ko")
        } else if latin > 60 && korean == 0 && other * 20 < latin {
            Some("en")
        } else {
            None
        };
        if self.page.whole {
            let root = self.page.elements.iter().find(|e| e.name == "html");
            let (line, lang) = root.map_or((1, None), |e| (e.line.max(1), e.get("lang")));
            let lang = lang.unwrap_or("").to_ascii_lowercase();
            match right {
                Some(right) if lang.is_empty() => self.say(
                    "error",
                    "lang",
                    line,
                    format!("The page does not say its language. Write <html lang=\"{right}\">."),
                ),
                Some("ko") if !lang.starts_with("ko") => self.say(
                    "error",
                    "lang",
                    line,
                    format!(
                        "The text is Korean, but lang is \"{lang}\". Write <html lang=\"ko\">."
                    ),
                ),
                Some("en") if lang.starts_with("ko") => self.say(
                    "error",
                    "lang",
                    line,
                    "The text is English, but lang is \"ko\". Write <html lang=\"en\">.".into(),
                ),
                None if lang.is_empty() => self.say(
                    "error",
                    "lang",
                    line,
                    "The page does not say its language. Add lang to <html>.".into(),
                ),
                _ => {}
            }
            if !self
                .page
                .elements
                .iter()
                .any(|e| e.name == "meta" && e.get("name") == Some("viewport"))
            {
                self.say("error", "viewport", line, "On a phone the page is shown tiny. Add <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">.".into());
            }
        }
        let keeps = self.rules.iter().any(|r| {
            r.rule
                .get("word-break")
                .is_some_and(|d| d.value == "keep-all")
        });
        if is_korean && !keeps {
            let body = self
                .page
                .elements
                .iter()
                .find(|e| e.name == "body")
                .map_or(1, |e| e.line);
            self.say("hint", "korean", body, "Korean words break in the middle at the end of a line. Add word-break: keep-all to body.".into());
        }
    }

    fn filler(&mut self) {
        static FILLER: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)lorem ipsum|dolor sit amet|\byour (?:text|title|content|headline|description|copy) (?:goes )?here\b|\[(?:your|insert|company|product)[^\]]{0,40}\]|\bplaceholder text\b|여기에 (?:텍스트|내용|글|설명)|(?:텍스트|내용)를? 입력하세요\.")
                .expect("the pattern is right")
        });
        let found = self
            .page
            .elements
            .iter()
            .filter(|e| !matches!(e.name.as_str(), "script" | "style"));
        let found =
            found.filter_map(|e| Some((e.line, FILLER.find(&e.text)?.as_str().to_string())));
        let found: Vec<_> = found.take(1).collect();
        for (line, words) in found {
            self.say("error", "filler", line, format!("\"{words}\" stands where real words belong. Write what this page would really say."));
        }
    }

    fn outside(&mut self, subject: &Subject) {
        if !subject.alone {
            return;
        }
        static FAR: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r#"(?i)(?:@import\s+(?:url\()?|url\()\s*["']?((?:https?:)?//[^\s"')]+)"#)
                .expect("the pattern is right")
        });
        let mut far: Vec<(u32, String)> = Vec::new();
        for e in &self.page.elements {
            let place = match e.name.as_str() {
                "script" | "img" | "source" | "video" | "audio" | "iframe" | "embed" => {
                    e.get("src")
                }
                "link" if e.get("rel").is_some_and(|r| r.contains("stylesheet")) => e.get("href"),
                "object" => e.get("data"),
                "style" => {
                    let hits = FAR.captures_iter(&e.text);
                    far.extend(hits.map(|c| {
                        let line = e.line
                            + e.text[..c.get(0).map_or(0, |m| m.start())]
                                .matches('\n')
                                .count() as u32;
                        (line, c[1].to_string())
                    }));
                    None
                }
                _ => None,
            };
            if let Some(place) = place.map(str::trim).filter(|p| {
                !p.is_empty()
                    && !p.starts_with("data:")
                    && !p.starts_with("blob:")
                    && !p.starts_with('#')
            }) {
                far.push((e.line, place.to_string()));
            }
        }
        for (line, place) in far.into_iter().take(4) {
            self.say("error", "outside", line, format!("{} cannot be loaded: this page stands alone. Put the code or an inline SVG into the page, and use fonts of the system.", brief(&place)));
        }
    }
}

fn look_rules<'r>(rules: &'r [Ready], look: &'r Look) -> impl Iterator<Item = (&'r Ready, bool)> {
    rules.iter().zip(look.used.iter().copied())
}

#[cfg(test)]
mod tests;
