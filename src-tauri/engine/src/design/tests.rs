use super::artifacts::{By, Shelf};
use super::check::{Subject, check};
use super::{files, templates, tools};
use crate::Desk;
use crate::exec::Folder;
use crate::testing::Temp;
use crate::tools::testing::{go, with_host};
use crate::tools::{Host, Outcome};
use novifex_rules::context::weigh;
use novifex_wire::design::{Answer, Command, Finding};
use serde_json::{Value, json};
use std::time::Duration;

const PAGE: &str = "<!doctype html>\n<html lang=\"en\">\n<head><meta name=\"viewport\" content=\"width=device-width\"><style>\nbody { background: #fff; color: #222 }\n.quiet { color: #bbb }\n</style></head>\n<body><h1>Orders</h1><p class=\"quiet\">Twelve since nine</p></body>\n</html>\n";

fn check_page(text: &str) -> Vec<Finding> {
    check(&Subject {
        text,
        css: false,
        others: &[],
        alone: true,
    })
}

/// Picks a side of every `{{English|Korean}}`.
fn in_language(page: &str, korean: bool) -> String {
    let mut parts = page.split("{{");
    let mut out = parts.next().unwrap_or("").to_string();
    for part in parts {
        let (both, rest) = part.split_once("}}").expect("every {{ is closed");
        let (en, ko) = both.split_once('|').expect("both languages are there");
        out.push_str(if korean { ko } else { en });
        out.push_str(rest);
    }
    out
}

/// The promise of the templates: light and dark, English and Korean, nothing to repair.
#[test]
fn templates_pass_their_own_checks() {
    let all = templates::list();
    assert_eq!(all.len(), 4);
    for template in &all {
        for korean in [false, true] {
            let page = in_language(&template.page, korean);
            assert!(
                page.contains("light-dark("),
                "{} has its tokens inside",
                template.id
            );
            let found = check_page(&page);
            assert!(found.is_empty(), "{}: {found:#?}", template.id);
        }
    }
    // The check does look at the dark side, or the test above would mean nothing.
    let ledger = in_language(&all[0].page, false);
    let broken = ledger.replace(
        "light-dark(#55625b, #a3b0a9)",
        "light-dark(#55625b, #3a4540)",
    );
    assert_ne!(ledger, broken);
    let found = check_page(&broken);
    assert!(
        found.iter().any(|f| f.text.starts_with("Dark theme:")),
        "{found:#?}"
    );
}

/// Every pair of names a page may put on each other, also those the sample page does not show.
#[test]
fn template_colours_can_be_read_in_both_themes() {
    for template in templates::list() {
        let temp = Temp::new();
        let folder = Folder::open(temp.path()).unwrap();
        templates::apply(&folder, &template.id).unwrap();
        let tokens = files::tokens(&folder);
        let color = |name: &str, theme: &str| {
            let list = tokens["colors"].as_array().unwrap();
            let found = list.iter().find(|c| c["name"] == format!("--{name}"));
            let value = found.unwrap_or_else(|| panic!("{} has no --{name}", template.id));
            super::color::Color::read(value[theme].as_str().unwrap()).unwrap()
        };
        let mut pairs = vec![
            ("on-accent", "accent", 4.5),
            ("on-accent", "accent-hover", 4.5),
            ("text", "accent-soft", 4.5),
            ("accent", "accent-soft", 3.0),
        ];
        // The field of the poster has its own colour for text.
        let grounds: &[&str] = if template.id == "poster" {
            &["bg", "raised"]
        } else {
            &["bg", "surface", "raised"]
        };
        for ground in grounds {
            pairs.extend(
                ["text", "muted", "accent", "good", "warn", "bad"].map(|t| (t, *ground, 4.5)),
            );
            pairs.push(("control", ground, 3.0));
        }
        if template.id == "poster" {
            pairs.push(("on-surface", "surface", 4.5));
        }
        for theme in ["light", "dark"] {
            for (text, ground, needed) in &pairs {
                let ratio = color(text, theme).contrast(color(ground, theme));
                assert!(
                    ratio >= *needed,
                    "{} {theme}: --{text} on --{ground} is {ratio:.2}",
                    template.id
                );
            }
        }
    }
}

#[test]
fn a_template_never_replaces_a_file() {
    let temp = Temp::new();
    let folder = Folder::open(temp.path()).unwrap();
    temp.write("design.md", "mine");
    if folder.place("DESIGN.md").unwrap().full.exists() {
        assert!(
            templates::apply(&folder, "ledger")
                .unwrap_err()
                .contains("already")
        );
        assert_eq!(temp.read("design.md"), "mine");
    }
    std::fs::remove_file(temp.path().join("design.md")).unwrap();
    temp.write("tokens.css", "mine");
    assert!(templates::apply(&folder, "ledger").is_err());
    assert_eq!(temp.read("tokens.css"), "mine");
    assert!(!temp.path().join("DESIGN.md").exists(), "nothing half done");
    assert!(templates::apply(&folder, "../ledger").is_err());
}

#[test]
fn versions_are_kept_and_names_cannot_leave_the_shelf() {
    let temp = Temp::new();
    let shelf = Shelf::of(temp.path(), "c1").unwrap();
    for wrong in ["", "..", "a/b", "a\\b", "c 1"] {
        assert!(Shelf::of(temp.path(), wrong).is_err());
    }
    let one = shelf
        .save(
            "../../Order List!",
            Some("Orders"),
            Some("html"),
            PAGE.into(),
            By::Model,
        )
        .unwrap();
    assert_eq!((one.card.name.as_str(), one.version), ("order-list", 1));
    assert!(temp.path().join("artifacts/c1/order-list@1.json").is_file());
    let two = shelf
        .save(
            "order-list",
            None,
            None,
            PAGE.replace("#bbb", "#555"),
            By::Person,
        )
        .unwrap();
    assert_eq!(
        (two.version, two.card.title.as_str(), two.card.kind.as_str()),
        (2, "Orders", "html")
    );
    assert!(two.findings.is_empty() && !one.findings.is_empty());
    let by: Vec<&str> = two.history.iter().map(|v| v.by.as_str()).collect();
    assert_eq!(by, ["model", "person"]);
    // The same text again is no new version, and the old one can still be opened.
    assert_eq!(
        shelf
            .save("order-list", None, None, two.text.clone(), By::Person)
            .unwrap()
            .version,
        2
    );
    assert_eq!(shelf.open("Order List", Some(1)).unwrap().text, PAGE);
    assert!(shelf.open("order-list", Some(9)).is_err());
    assert!(
        shelf
            .open("other", None)
            .unwrap_err()
            .contains("order-list")
    );
    shelf
        .save("주문 목록", None, None, "# 주문".into(), By::Model)
        .unwrap();
    assert_eq!(shelf.list().len(), 2);
    assert!(
        shelf
            .save("big", None, None, "x".repeat(3 << 20), By::Model)
            .is_err()
    );
    // A damaged file hides only itself.
    std::fs::write(temp.path().join("artifacts/c1/order-list@3.json"), "{").unwrap();
    assert_eq!(shelf.open("order-list", Some(2)).unwrap().history.len(), 2);

    super::copy(temp.path(), "c1", "c2", one.history[0].at);
    let copied = Shelf::of(temp.path(), "c2").unwrap();
    assert!(copied.open("order-list", Some(1)).is_ok());
}

#[test]
fn two_savers_at_once_get_two_versions() {
    let temp = Temp::new();
    std::thread::scope(|scope| {
        for n in 0..8 {
            let home = temp.path();
            scope.spawn(move || {
                Shelf::of(home, "c1")
                    .unwrap()
                    .save("a", None, None, format!("text {n}"), By::Person)
                    .unwrap()
            });
        }
    });
    let shelf = Shelf::of(temp.path(), "c1").unwrap();
    assert_eq!(shelf.list()[0].versions, 8);
}

/// The test chat of the tools has the id "t".
fn tool_of(temp: &Temp, name: &str) -> Box<dyn crate::tools::Does> {
    let mut all = tools(temp.path());
    all.retain(|t| t.tool().name == name);
    all.remove(0)
}

#[test]
fn the_model_makes_repairs_and_reads_its_page() {
    let temp = Temp::new();
    let tool = tool_of(&temp, "artifact");
    let say = |arguments: Value| go(&temp, &*tool, &arguments);
    let made =
        say(json!({"name": "orders", "title": "Orders", "content": format!("```html\n{PAGE}```")}))
            .unwrap();
    assert!(
        made.starts_with("Saved \"orders\" version 1 (html, 8 lines)."),
        "{made}"
    );
    assert!(
        made.contains("The checks found 1 to repair:\n- line 5: .quiet: text #bbbbbb on #ffffff"),
        "{made}"
    );
    let changed = say(
        json!({"name": "orders", "old": ".quiet { color: #bbb }", "new": ".quiet { color: #555 }"}),
    )
    .unwrap();
    assert!(
        changed.contains("version 2") && !changed.contains("to repair"),
        "{changed}"
    );
    assert!(say(json!({"name": "orders", "old": "nothing like this", "new": ""})).is_err());
    assert!(
        say(json!({"name": "orders", "old": "e", "new": "x"}))
            .unwrap_err()
            .contains("times")
    );
    let read = say(json!({"name": "orders"})).unwrap();
    assert!(
        read.starts_with(
            "Here is \"orders\" version 2 (html, \"Orders\"), lines 1 to 8 of 8:\n<!doctype html>"
        ),
        "{read}"
    );
    assert!(
        say(json!({"name": "orders", "from": 7}))
            .unwrap()
            .contains("lines 7 to 8 of 8")
    );
    // Kinds are guessed when the model leaves them out.
    assert!(
        say(json!({"name": "flow", "content": "flowchart LR\n a --> b"}))
            .unwrap()
            .contains("(mermaid")
    );
    assert!(
        say(json!({"name": "x", "kind": "pdf", "content": "x"}))
            .unwrap_err()
            .contains("html, svg")
    );
    assert!(say(json!({"name": "x", "old": "a"})).is_err());
    assert!(say(json!({"name": "x", "content": "a", "old": "a", "new": "b"})).is_err());
    assert!(
        say(json!({"name": "nobody"}))
            .unwrap_err()
            .contains("There are: ")
    );
}

#[test]
fn work_of_the_person_is_not_dropped() {
    let temp = Temp::new();
    let tool = tool_of(&temp, "artifact");
    go(
        &temp,
        &*tool,
        &json!({"name": "a", "content": "one", "kind": "code"}),
    )
    .unwrap();
    Shelf::of(temp.path(), "t")
        .unwrap()
        .save("a", None, None, "one, mine".into(), By::Person)
        .unwrap();
    let refused = go(&temp, &*tool, &json!({"name": "a", "content": "two"})).unwrap_err();
    assert!(
        refused.contains("The user changed \"a\" (version 2)"),
        "{refused}"
    );
    // A small change on top of it is fine.
    go(
        &temp,
        &*tool,
        &json!({"name": "a", "old": "one", "new": "1"}),
    )
    .unwrap();
    assert_eq!(
        Shelf::of(temp.path(), "t")
            .unwrap()
            .open("a", None)
            .unwrap()
            .text,
        "1, mine"
    );
    assert!(
        go(&temp, &*tool, &json!({"name": "a", "content": "two"})).is_err(),
        "it still has not read it"
    );
}

#[test]
fn a_design_system_of_the_folder_is_brought_up() {
    let temp = Temp::new();
    let folder = Folder::open(temp.path()).unwrap();
    templates::apply(&folder, "pocket").unwrap();
    let tool = tool_of(&temp, "artifact");
    let good = PAGE.replace("#bbb", "#555");
    let made = go(&temp, &*tool, &json!({"name": "a", "content": good})).unwrap();
    assert!(
        made.contains("design system that the page does not use"),
        "{made}"
    );
    let made = go(
        &temp,
        &*tool,
        &json!({"name": "a", "content": good.replace("#555", "var(--muted, #555)")}),
    )
    .unwrap();
    assert!(!made.contains("design system"), "{made}");
}

#[test]
fn a_page_of_the_project_is_checked_with_its_styles() {
    let temp = Temp::new();
    temp.write("site/index.html", "<!doctype html><html lang=en><head><meta name=viewport content=x><link rel=stylesheet href=\"css/a.css?v=2\"><link rel=stylesheet href=\"https://example.com/b.css\"><link rel=stylesheet href=\"../../../secret.css\"></head><body><p>Hello</p></body></html>");
    temp.write(
        "site/css/a.css",
        "@import \"names.css\";\np { color: var(--quiet) }",
    );
    temp.write("site/css/names.css", ":root { --quiet: #ccc }");
    let tool = tool_of(&temp, "check_design");
    let said = go(&temp, &*tool, &json!({"path": "site/index.html"})).unwrap();
    assert!(said.contains("text #cccccc on #ffffff"), "{said}");
    assert!(
        !said.contains("cannot be loaded"),
        "a project may load what it wants: {said}"
    );
    let said = go(&temp, &*tool, &json!({"path": "site/css/a.css"})).unwrap();
    assert!(
        said.contains("found nothing"),
        "one colour alone says little: {said}"
    );
    assert!(
        go(&temp, &*tool, &json!({"path": "main.rs"}))
            .unwrap_err()
            .contains("Only HTML")
    );
    assert!(go(&temp, &*tool, &json!({})).is_err());
}

#[test]
fn finds_the_tokens_of_a_folder() {
    let temp = Temp::new();
    temp.write("src/a.css", ":root { --bg: #fff; --gap-m: 16px; --font: \"Inter\", sans-serif; --text-m: 1rem; --radius: 8px; --z: 3; --link: var(--blue); --blue: rgb(0 0 255) }\n@media (prefers-color-scheme: dark) { :root { --bg: #111 } }\n.card { --inner: #f00 }");
    temp.write(
        "DESIGN.md",
        "---\nname: Shop\ncolors:\n  primary: \"#0a7\"\n---\n# Shop\n",
    );
    temp.write(
        "tailwind.config.js",
        "export default { theme: { colors: { ink: '#123456' } } }",
    );
    temp.write("node_modules/x.css", ":root { --other: #0f0 }");
    let found = files::tokens(&Folder::open(temp.path()).unwrap());
    assert_eq!(
        found["files"],
        json!(["DESIGN.md", "src/a.css", "tailwind.config.js"])
    );
    assert_eq!(found["design"], true);
    assert_eq!(
        found["colors"],
        json!([
            {"name": "--bg", "light": "#ffffff", "dark": "#111111"},
            {"name": "--link", "light": "#0000ff", "dark": "#0000ff"},
            {"name": "--blue", "light": "#0000ff", "dark": "#0000ff"},
            {"name": "primary", "light": "#00aa77", "dark": "#00aa77"},
            {"name": "ink", "light": "#123456", "dark": "#123456"},
        ])
    );
    assert_eq!(
        found["spaces"],
        json!([{"name": "--gap-m", "value": "16px"}])
    );
    assert_eq!(
        found["sizes"],
        json!([{"name": "--text-m", "value": "1rem"}])
    );
    assert_eq!(
        found["radii"],
        json!([{"name": "--radius", "value": "8px"}])
    );
    assert_eq!(found["fonts"].as_array().unwrap().len(), 1);
    let empty = Temp::new();
    let found = files::tokens(&Folder::open(empty.path()).unwrap());
    assert_eq!(
        (found["design"].clone(), found["colors"].clone()),
        (json!(false), json!([]))
    );
}

#[test]
fn saving_into_the_folder_asks_before_it_replaces() {
    let temp = Temp::new();
    let folder = Folder::open(temp.path()).unwrap();
    let put = |path: &str, replace: bool| files::export(&folder.place(path)?, "new", replace);
    assert_eq!(put("site/a.html", false), Ok(true));
    temp.write("site/a.html", "old");
    assert_eq!(put("site/a.html", false), Ok(false));
    assert_eq!(temp.read("site/a.html"), "old");
    assert_eq!(put("site/a.html", true), Ok(true));
    assert_eq!(temp.read("site/a.html"), "new");
    for wrong in [
        "../a.html",
        "site",
        ".",
        ".git/hooks/pre-commit",
        ".GIT/config",
    ] {
        assert!(put(wrong, true).is_err(), "{wrong}");
    }
}

#[test]
fn two_versions_are_compared_line_by_line() {
    let temp = Temp::new();
    let shelf = Shelf::of(temp.path(), "c1").unwrap();
    let save = |text: &str| {
        let text = text.to_string();
        shelf
            .save("a", None, Some("code"), text, By::Model)
            .unwrap();
    };
    save("one\ntwo\n");
    save("one\nthree\n");
    let desk = Desk::open(temp.path().into(), |_| {});
    let compare = |left, right| {
        let (chat, name) = ("c1".into(), "a".into());
        let asked = Command::Compare {
            chat,
            name,
            left,
            right,
        };
        match desk.order(novifex_wire::Command::Design(asked))? {
            novifex_wire::Answer::Design(Answer::Compared(hunks)) => Ok::<_, String>(hunks),
            other => panic!("{other:?}"),
        }
    };
    let found = serde_json::to_string(&compare(1, 2).unwrap()).unwrap();
    assert!(found.contains("two") && found.contains("three"), "{found}");
    assert!(compare(2, 2).unwrap().is_empty());
    assert!(compare(1, 9).is_err(), "there is no version 9");
}

/// A window that says this about every diagram. None is no window at all.
struct Window(Option<&'static str>);

impl Host for Window {
    fn output(&self, _: &str) {}
    fn app(&self, _: &str, _: &Value) -> Outcome {
        Err("not asked".into())
    }
    fn app_within(&self, tool: &str, arguments: &Value, _: Duration) -> Option<Outcome> {
        assert_eq!(tool, "design_draw");
        assert!(arguments["text"].as_str().unwrap().contains("-->"));
        Some(Ok(self.0?.into()))
    }
    fn hand_over(&self, _: &str, _: &str) -> Outcome {
        Err("nobody".into())
    }
}

#[test]
fn the_model_hears_that_its_diagram_cannot_be_drawn() {
    let temp = Temp::new();
    let ask = |name: &str, arguments: Value, says| {
        with_host(
            &temp,
            &*tool_of(&temp, name),
            &arguments,
            20_000,
            &Window(says),
        )
        .unwrap()
    };
    let flow = json!({"name": "flow", "kind": "mermaid", "content": "flowchart LR\n a[x --> b"});
    let wrong = ask("artifact", flow.clone(), Some("Parse error on line 2"));
    assert!(
        wrong.contains("It shows an error instead")
            && wrong.contains("The checks found 1 to repair:")
            && wrong.contains("cannot be drawn: Parse error on line 2"),
        "{wrong}"
    );
    let good = ask("artifact", flow.clone(), Some(""));
    assert!(
        good.ends_with("The user can open it beside the chat."),
        "{good}"
    );
    let unseen = ask("artifact", flow, None);
    assert!(unseen.contains("Nobody has checked"), "{unseen}");

    let again = |says| ask("check_design", json!({"artifact": "flow"}), says);
    assert!(again(Some("Parse error")).contains("cannot be drawn: Parse error"));
    assert!(again(Some("")).contains("found nothing"));
    assert!(again(None).contains("Nobody has checked"));
}

#[test]
fn the_tools_are_short() {
    let all: Vec<_> = tools("".as_ref()).iter().map(|t| t.tool()).collect();
    let text = serde_json::to_string(&all).unwrap();
    assert!(weigh(&text) < 500, "{} tokens", weigh(&text));
}
