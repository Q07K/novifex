use super::*;

fn html(text: &str) -> Vec<Finding> {
    let subject = Subject {
        text,
        css: false,
        others: &[],
        alone: true,
    };
    check(&subject)
}

fn css(text: &str) -> Vec<Finding> {
    let subject = Subject {
        text,
        css: true,
        others: &[],
        alone: false,
    };
    check(&subject)
}

/// The findings of one rule, as "line: text".
fn of(rule: &str, found: &[Finding]) -> Vec<String> {
    let found = found.iter().filter(|f| f.rule == rule);
    found.map(|f| format!("{}: {}", f.line, f.text)).collect()
}

fn body(css: &str, inside: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta name=\"viewport\" content=\"width=device-width\">\n<style>\n{css}\n</style></head>\n<body>{inside}</body></html>"
    )
}

/// The most important test: nothing is said about a page that is fine, however it is written.
#[test]
fn a_good_page_gets_no_findings() {
    let page = r##"<!doctype html>
<html lang="ko">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>주문 목록</title>
<style>
:root { color-scheme: light dark; --bg: light-dark(#ffffff, #16181c); --card: light-dark(#f4f5f7, #22252b); --text: light-dark(#1c1e21, #eceef1); --muted: light-dark(#5b6470, #a4adb8); --accent: light-dark(#1d4ed8, #9db8ff); --on-accent: light-dark(#ffffff, #0b1530) }
* { box-sizing: border-box; margin: 0 }
body { background: var(--bg); color: var(--text); font: 400 16px/1.6 "Pretendard", "Malgun Gothic", sans-serif; word-break: keep-all }
main { max-width: 960px; margin: 0 auto; padding: 32px 16px }
.hero { background: linear-gradient(120deg, #1e3a8a, #1d4ed8); color: #fff; padding: 48px 24px }
.photo { background: url(data:image/png;base64,AA==); color: #fff }
.badge { position: absolute; color: #fff }
.card { background: var(--card); padding: 16px; border-radius: 12px }
.card p { color: var(--muted); font-size: 14px }
.grid { display: grid; grid-template-columns: 240px 1fr; gap: 24px }
.cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 16px }
button { font: inherit; min-height: 44px; padding: 8px 16px; border: 0; border-radius: 8px; background: var(--accent); color: var(--on-accent) }
button:hover { filter: brightness(1.1) }
button:disabled { opacity: .5 }
button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px }
.quiet { background: transparent; color: inherit; text-decoration: underline }
li:nth-child(odd) { background: #000 }
.table { overflow-x: auto } table { min-width: 640px }
@media (max-width: 720px) { .grid { grid-template-columns: 1fr } }
@media print { body { color: #ccc } }
</style>
</head>
<body>
<main>
<div class="hero"><h1>오늘 들어온 주문</h1><p>아침 아홉 시부터 열두 건</p></div>
<div class="photo"><h2>사진 위의 글</h2></div>
<span class="badge">3</span>
<div class="grid"><nav aria-label="메뉴"><a href="#a" style="color: var(--accent)">전체</a></nav>
<section class="cards"><article class="card"><h2>김서연</h2><p>원두 200그램 두 봉지</p>
<button>보내기</button><button class="quiet">미루기</button><button disabled>취소</button>
<button aria-label="닫기"><svg viewBox="0 0 16 16"><path d="M0 0"/></svg></button><button id="more"></button></article></section></div>
<ul><li>하나</li><li>둘</li></ul>
<label for="q">찾기</label><input id="q" type="search" placeholder="이름">
<label><input type="checkbox"> 보낸 것도 보기</label>
<img src="data:image/gif;base64,AA==" alt="">
<div class="table"><table><tr><th>이름</th><td>값</td></tr></table></div>
</main>
<script>document.querySelector('#more').textContent = 'More'</script>
</body>
</html>"##;
    let found = html(page);
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn text_that_can_hardly_be_read() {
    let page = body(
        "body { background: #fff; color: #333 }\n.muted { color: #999 }\n.card { background: #1d4ed8 }\n.card p { color: rgba(255,255,255,.4) }\n.big { font-size: 32px; color: #888 }\n.faint { opacity: .4 }",
        "<p class=muted>One</p><p class=muted>Two</p><div class=card><p>Three</p><button>Four</button></div><p class=big>Five</p><p class=faint>Six</p>",
    );
    let found = of("contrast", &html(&page));
    assert_eq!(found.len(), 3, "{found:#?}");
    assert!(
        found.iter().any(|f| f.starts_with(
            "4: .muted: text #999999 on #ffffff has a contrast of 2.8, but needs 4.5. Use #7"
        ) && f.ends_with("It is in 2 places.")),
        "{found:#?}"
    );
    assert!(
        found.iter().any(|f| f.starts_with("6: .card p: text")),
        "{found:#?}"
    );
    assert!(
        found.iter().any(|f| f.contains("because of its opacity")),
        "{found:#?}"
    );
}

#[test]
fn both_themes_are_looked_at() {
    let dark =
        "@media (prefers-color-scheme: dark) { :root { --bg: #111; --text: #eee; --muted: #444 } }";
    let page = body(
        &format!(
            ":root {{ --bg: #fff; --text: #222; --muted: #555 }}\n{dark}\nbody {{ background: var(--bg); color: var(--text) }}\np {{ color: var(--muted) }}"
        ),
        "<h1>Title</h1><p>Text</p>",
    );
    let found = of("contrast", &html(&page));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0].starts_with("6: Dark theme: p: text #444444 on #111111"),
        "{found:#?}"
    );
    // A switch of the page itself counts as well.
    let page = body(
        ":root { --bg: #fff; --text: #222 }\n[data-theme=\"dark\"] { --bg: #222 }\nbody { background: var(--bg); color: var(--text) }",
        "<p>Text</p>",
    );
    assert_eq!(of("contrast", &html(&page)).len(), 1);
}

#[test]
fn a_style_sheet_without_a_page() {
    let found = css(
        ":root { --a: #eee }\n.b { color: #fff; background: var(--a) }\n.c { color: #bbb }\n.d:hover { color: #1d4ed8; background: #1e40af }",
    );
    let found = of("contrast", &found);
    assert_eq!(found.len(), 2, "{found:#?}");
    assert!(found.iter().any(|f| f.starts_with("4: .d:hover")));
}

#[test]
fn names_for_people_who_cannot_see_them() {
    let page = body(
        "a { color: #00c }",
        "\n<img src=\"data:,\">\n<input placeholder=\"Email\">\n<button><svg></svg></button>\n<a href=\"#x\"><img src=\"data:,\" alt=\"Home\"></a>\n<input type=hidden><input type=submit>\n<div aria-hidden=\"true\"><button></button></div>",
    );
    let found = html(&page);
    assert_eq!(of("alt", &found).len(), 1);
    let labels = of("label", &found);
    assert_eq!(labels.len(), 2, "{labels:#?}");
    assert!(
        labels[0].contains("text field has no label")
            && labels[0].contains("placeholder is no label")
    );
    assert!(labels[1].contains("button has no name"));
}

#[test]
fn what_breaks_on_a_phone() {
    let page = body(
        ".wrap { width: 1200px }\n.ok { width: 1200px; max-width: 100% }\n.side { display: grid; grid-template-columns: 280px 1fr }\n.three { display: grid; grid-template-columns: repeat(3, 1fr) }\n.icon { width: 16px; height: 16px }\n.tiny { padding: 2px 4px; font-size: 12px }",
        "<div class=wrap></div><button class=icon aria-label=Close></button><button class=tiny>Go</button>",
    );
    let found = html(&page);
    let widths = of("width", &found);
    assert_eq!(widths.len(), 3, "{widths:#?}");
    assert!(
        widths[0].starts_with("3: .wrap is always 1200px wide")
            && widths[1].starts_with("5: .side")
    );
    let touch = of("touch", &found);
    assert_eq!(touch.len(), 2, "{touch:#?}");
    let bare = "<!doctype html><html lang=en><body><p>Hi</p></body></html>";
    assert_eq!(of("viewport", &html(bare)).len(), 1);
    assert!(html("<p>A part of a page</p>").is_empty());
}

#[test]
fn the_language_and_words_that_stand_in() {
    let page = |lang: &str, text: &str| {
        format!(
            "<!doctype html><html{lang}><head><meta name=viewport content=x></head><body style=\"word-break: keep-all\"><p>{text}</p></body></html>"
        )
    };
    let korean = "이 화면은 오늘 들어온 주문을 보여 주고 보낼 것을 고르게 합니다. Export CSV";
    let of_lang = |text: String| of("lang", &html(&text));
    assert!(of_lang(page("", korean))[0].contains("lang=\"ko\""));
    assert!(of_lang(page(" lang=en", korean))[0].contains("The text is Korean"));
    assert!(of_lang(page(" lang=ko", korean)).is_empty());
    let english =
        "This page shows the orders of today and lets you choose which ones to send out first.";
    assert!(of_lang(page(" lang=ko", english))[0].contains("English"));
    assert!(of_lang(page(" lang=fr", "Voici les commandes du jour, à envoyer dès que possible, avec les adresses et les prix.")).is_empty());
    assert_eq!(
        of(
            "filler",
            &html(&page(" lang=en", "Lorem ipsum dolor sit amet"))
        )
        .len(),
        1
    );
    assert_eq!(
        of("filler", &html(&page(" lang=en", "[Your Company]"))).len(),
        1
    );
    assert!(
        of(
            "filler",
            &html(&page(" lang=en", "Your text is saved here"))
        )
        .is_empty()
    );
}

#[test]
fn taste_is_only_a_hint_and_said_once() {
    let page = body(
        ":root { --a: #1d4ed8; --b: #f4f5f7; --c: #1c1e21; --d: #5b6470 }\nbody { padding: 13px 16px; font-size: 11px; color: #1d4ed8 }\nh1 { margin: 0 0 7px; font-size: 13px; color: #123456 }\nbutton { background: #eee; outline: none }\n.a{font-size:14px}.b{font-size:15px}.c{font-size:16px}.d{font-size:17px}.e{font-size:18px}.f{font-size:19px}",
        "<button>Go</button>",
    );
    let found = html(&page);
    let one = |rule: &str| {
        let all = of(rule, &found);
        assert_eq!(all.len(), 1, "{rule}: {found:#?}");
        all[0].clone()
    };
    assert!(
        one("grid").contains("13px in line 4 → 12px")
            && one("grid").contains("7px in line 5 → 8px")
    );
    assert!(one("tokens").contains("#1d4ed8 in line 4 is var(--a)"));
    assert!(one("small").contains("11px"));
    assert!(one("sizes").contains("8 font sizes"));
    assert!(one("focus").contains("focus ring"));
    assert!(one("states").contains(":hover"));
    let hints = found.iter().filter(|f| f.level == "hint").count();
    assert_eq!(hints, 5, "{found:#?}");
}

#[test]
fn nothing_can_be_loaded_when_it_stands_alone() {
    let page = body(
        "@import url('https://fonts.example.com/css?family=Inter');\n.a { background: url(//cdn.example.com/a.png) }",
        "<script src=\"https://cdn.example.com/a.js\"></script><img src=\"hero.jpg\" alt=\"\"><img src=\"data:,\" alt=\"\">",
    );
    let found = of("outside", &html(&page));
    assert_eq!(found.len(), 4, "{found:#?}");
    assert!(found[0].starts_with("3: https://fonts"), "{found:#?}");
}

#[test]
fn broken_text_never_stops_the_checks() {
    for text in [
        "",
        "<",
        "<style>",
        "<style>a{",
        "<div style=\"color:\">x",
        "<p style='color: var(--a, var(--a))'>x</p>",
        "<style>:root{--a:var(--b);--b:var(--a)} p{color:var(--a)}</style><p>x",
        "<style>:not( {} [ {} ::{} p:is(a{color:red}</style><p>x",
        "<style>p{color:light-dark(red}</style><p>x",
        "\u{feff}<é><p>é",
    ] {
        html(text);
        css(text);
    }
}

/// A model that turns in circles writes such things. The engine carries every chat, so a check must never end it.
#[test]
fn absurd_pages_end_quietly() {
    let many = |text: &str, times: usize| text.repeat(times);
    let style = |css: &str| format!("<html lang=en><style>{css}</style><p>text</p>");
    let depth = 40_000;
    let deep = format!(
        "{}text",
        many(
            "<div style='font-size: .99em; opacity: .9; background: linear-gradient(#0001, #1111, #2221)'>",
            600
        )
    );
    let doubling: String = (0..40)
        .map(|n| format!("--v{n}: var(--v{0}) var(--v{0});", n + 1))
        .collect();
    let pages = [
        many("<div>", depth),
        many("<title>x</title>", depth),
        many("<a b=\"", depth),
        many("<", depth),
        deep.clone(),
        // A selector that can be tried in endless many ways, and never fits.
        format!(
            "<style>i {} {{ color: red }}</style>{deep}",
            many("div ", 30)
        ),
        style(&many("{", depth)),
        style(&many("@media print {", depth)),
        style(&many("a, b { & &, & + & {", 30)),
        style(&many("p, div {", 30)),
        style(&format!("{} {{ color: red }}", many(":not(", depth))),
        style(&format!("{} {{ color: red }}", many("p,", depth))),
        style(&format!("p {{ color: {} }}", many("light-dark(", depth))),
        style(&format!("p {{ color: {} }}", many("var(--a, ", depth))),
        style(&format!(
            ":root {{ {doubling} --v40: #fff }} p {{ color: var(--v0) }}"
        )),
        style(":root { --a: var(--b); --b: var(--a) } p { color: var(--a) }"),
        style(&many("p { color: red }", depth)),
        style("[가 { color: red } p[data-가"),
        many("<p style='}{(:not(['>", 3000),
    ];
    for page in pages {
        let start = std::time::Instant::now();
        check(&Subject {
            text: &page,
            css: false,
            others: &[],
            alone: true,
        });
        let css = Subject {
            text: &page,
            css: true,
            others: &[],
            alone: true,
        };
        check(&css);
        let time = start.elapsed();
        let name: String = page.chars().take(60).collect();
        println!("{time:?} {name}");
        assert!(time.as_secs() < 8, "{name}: {time:?}");
    }
}

/// Pieces of a page in any order, cut anywhere: whatever comes out, nothing may panic.
#[test]
fn broken_pages_end_quietly() {
    let words = [
        "<style>",
        "</style>",
        "<p",
        " style=\"",
        "\"",
        "'",
        ">",
        "</",
        "{",
        "}",
        "(",
        ")",
        "[",
        "]",
        ":",
        ";",
        ",",
        "&",
        "\\",
        "color",
        "background",
        "#fff",
        "#가",
        "var(",
        "--a",
        "light-dark(",
        "linear-gradient(",
        "rgb(",
        "1px",
        "50%",
        "가",
        "é",
        ":not(",
        ":is(",
        "::",
        ".",
        "#",
        "@media",
        "/*",
        "*/",
        "<!--",
        "-->",
        "<!",
        "font",
        "clamp(",
        "calc(",
        " ",
        "\n",
        "-",
        "<img src=",
        "<button class=a",
        "padding",
        "url(",
        "=",
        "~",
        "!important",
        "repeat(",
        "grid-template-columns",
        "width",
        "font-size",
        "\0",
    ];
    let mut seed = 7u64;
    let mut next = |most: usize| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % most
    };
    for _ in 0..4000 {
        let mut text = String::from(if next(2) == 0 { "<style>" } else { "" });
        for _ in 0..next(40) {
            text.push_str(words[next(words.len())]);
        }
        for css in [false, true] {
            check(&Subject {
                text: &text,
                css,
                others: &[],
                alone: true,
            });
        }
    }
}
