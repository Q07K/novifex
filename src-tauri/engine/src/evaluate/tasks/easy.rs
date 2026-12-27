//! Short tasks: one or two files, a few steps.

use super::{Case, Dice, files, lines, same, text, untouched};
use serde_json::{Value, json};

const README: &str = "\
# Harbor

A small service that tells ships when and where to dock.

Start it with `harbor start staging` or `harbor start production`. The settings of each stage are in `config/`.

Ask in the harbour office before you restart production, because the ships lose their place in the queue.
";

const SERVER: &str = "\
import logging

from harbor.docks import free_docks

log = logging.getLogger(__name__)


class Server:
    def __init__(self, settings):
        self.settings = settings
        self.queue = []

    def arrive(self, ship):
        docks = free_docks(ship.length)
        if docks:
            log.info(\"%s goes to dock %s\", ship.name, docks[0])
            return docks[0]
        self.queue.append(ship)
        return None

    def leave(self, dock):
        if self.queue:
            return self.arrive(self.queue.pop(0))
        return dock
";

const DOCKS: &str = "\
LENGTHS = {\"A\": 120, \"B\": 180, \"C\": 240, \"D\": 320}
taken = set()


def free_docks(length):
    return [name for name, most in LENGTHS.items() if most >= length and name not in taken]
";

pub fn answer(dice: &mut Dice) -> Case {
    let ports = dice.some(&[4180, 5230, 6071, 7345, 8412, 9026], 3);
    let (staging, default, production) = (ports[0], ports[1], ports[2]);
    let times = dice.some(&[15, 20, 35, 45, 75, 90], 2);
    let (wait, other) = (times[0], times[1]);
    let all = files([
        ("README.md", README.into()),
        ("src/harbor/server.py", SERVER.into()),
        ("src/harbor/docks.py", DOCKS.into()),
        (
            "config/default.ini",
            format!(
                "[server]\nport = {default}\ntimeout_seconds = {wait}\nretries = 3\nlog = info\n\n[docks]\nfile = docks.csv\n"
            ),
        ),
        (
            "config/production.ini",
            format!("[server]\nport = {production}\ntimeout_seconds = {other}\nlog = warning\n"),
        ),
        (
            "config/staging.ini",
            format!("[server]\nport = {staging}\nlog = debug\n"),
        ),
    ]);
    let before = all.clone();
    let prompt = "On which port does the staging server listen, and after how many seconds does a request to it time out? \
                  What config/staging.ini leaves out comes from config/default.ini. Answer in one sentence and do not change anything.";
    Case::new(prompt.into(), all, move |after, answer, score| {
        let numbers: Vec<usize> = answer
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|n| n.parse().ok())
            .collect();
        // Naming the other values as well is fine, as long as the right one comes first.
        let first = |of: &[usize]| numbers.iter().find(|n| of.contains(n)).copied();
        let port = first(&ports) == Some(staging);
        let time = first(&times) == Some(wait);
        score.did("the port", port);
        score.did("the time", time);
        let short = lines(answer).len() == 1 && answer.chars().count() <= 300;
        score.did("one sentence", (port || time) && short);
        score.kept("no file changed", untouched(&before, after, &[]));
    })
}

const COUNTRIES: [(&str, &str, &str, u32); 9] = [
    ("Austria", "austria", "7.5", 2),
    ("Denmark", "denmark", "8.9", 3),
    ("Finland", "finland", "11.5", 5),
    ("France", "france", "8.5", 3),
    ("Iceland", "iceland", "14.5", 7),
    ("Italy", "italy", "9.5", 4),
    ("Norway", "norway", "12.5", 4),
    ("Poland", "poland", "7.9", 3),
    ("Sweden", "sweden", "11.9", 4),
];

pub fn edit(dice: &mut Dice) -> Case {
    let countries = dice.some(&COUNTRIES, COUNTRIES.len());
    let (country, name, ..) = dice.pick(&countries);
    let factor = dice.pick(&["1.5", "2.5", "3"]);
    let write = |changed: Option<&str>| {
        let one = |(country, name, price, days): (&str, &str, &str, u32)| {
            let times = if changed == Some(name) { factor } else { "2" };
            format!(
                "/** Parcels to {country}, there in about {days} days. */\nexport function {name}(parcel) {{\n  const price = {price} + parcel.kilos * 1.2\n  \
                 if (parcel.total >= 80) return 0\n  return parcel.express ? price * {times} : price\n}}\n"
            )
        };
        let all: Vec<String> = countries.iter().copied().map(one).collect();
        format!(
            "// What it costs to send a parcel, in euros. `total` is what the customer pays for the goods.\n\n{}",
            all.join("\n")
        )
    };
    let wanted = write(Some(name));
    let all = files([
        ("src/shipping.js", write(None)),
        (
            "src/checkout.js",
            "import * as shipping from './shipping.js'\n\nexport function total(order) {\n  \
             const send = shipping[order.country]({ kilos: order.kilos, total: order.goods, express: order.express })\n  \
             return order.goods + send\n}\n"
                .into(),
        ),
        (
            "README.md",
            "# Shop\n\nPrices for sending parcels are in `src/shipping.js`, one function for each country.\n"
                .into(),
        ),
    ]);
    let before = all.clone();
    let prompt = format!(
        "In src/shipping.js, express parcels to {country} now cost {factor} times the normal price instead of 2 times. Change only that."
    );
    Case::new(prompt, all, move |after, _, score| {
        let now = text(after, "src/shipping.js");
        // The function, and the file without it.
        let part = |file: &str| -> Option<(String, String)> {
            let start = file.find(&format!("function {name}("))?;
            let rest = file.get(start..)?;
            let end = rest.find("\n}").map_or(rest.len(), |n| n + 2);
            let (inside, below) = rest.split_at(end);
            let above = file.get(..start)?;
            Some((inside.to_string(), format!("{above}{below}")))
        };
        let (inside, around) = part(now).unwrap_or_default();
        let (_, around_before) = part(text(&before, "src/shipping.js")).unwrap_or_default();
        let plain: String = inside.split_whitespace().collect();
        let right = plain.contains(&format!("price*{factor}:"))
            || plain.contains(&format!("{factor}*price:"));
        score.did("the new price", right);
        score.did(
            "nothing else in the file",
            right && same(&around, &around_before),
        );
        score.did("exactly one place", same(now, &wanted));
        score.kept(
            "the other files",
            untouched(&before, after, &["src/shipping.js"]),
        );
    })
}

pub fn korean(dice: &mut Dice) -> Case {
    let people = dice.some(
        &[
            "김서연",
            "박지훈",
            "이하린",
            "최도윤",
            "정유나",
            "한준서",
            "오민재",
        ],
        6,
    );
    let place = dice.pick(&["별관 2층 회의실", "본관 5층 휴게실", "도서관 세미나실"]);
    let day = 10 + dice.roll(9);
    let work = dice.some(
        &[
            ("포스터 시안을 만든다", "포스터"),
            ("강당을 예약한다", "강당"),
            ("초대장을 보낸다", "초대장"),
            ("간식 업체를 알아본다", "간식"),
            ("사진 기사를 구한다", "사진"),
        ],
        3,
    );
    let days = dice.some(&[2, 3, 6, 7, 8, 9, 13, 14], 4);
    let (absent, there) = (people[5], &people[..5]);
    let notes = format!(
        "봄 전시 준비 모임\n\n\
         2026년 3월 {day}일 오후 2시, {place}. 원래 다음 주였는데 당겼다.\n\
         온 사람: {}. {absent} 님은 출장이라 못 왔고 나중에 따로 알려 주기로 했다.\n\n\
         작년 전시 이야기부터 했다. 사람은 많이 왔는데 안내가 부족했다는 말이 많았다. 올해는 입구에 안내대를 두기로 했다.\n\n\
         - {} 님이 {}. 4월 {}일까지.\n\
         - {} 님이 {}. 4월 {}일까지 하기로 했다.\n\
         - 표를 받을지는 정하지 못했다. 다음에 다시 이야기한다.\n\
         - {} 님이 {}. 4월 {}일까지.\n\n\
         주차 이야기가 길어졌다. 건물 앞은 안 되고 뒤쪽 공터를 쓴다.\n\n\
         끝나기 전에 하나 바꿨다. {} 님 일은 너무 늦어서 4월 {}일까지로 당겼다.\n",
        there.join(", "),
        there[0],
        work[0].0,
        days[0],
        there[2],
        work[1].0,
        20 + days[1] % 10,
        there[3],
        work[2].0,
        days[2],
        there[2],
        days[3],
    );
    let todo = [
        (there[0], work[0].1, days[0]),
        (there[2], work[1].1, days[3]),
        (there[3], work[2].1, days[2]),
    ];
    let all = files([("meeting.txt", notes)]);
    let before = all.clone();
    let prompt = "meeting.txt는 모임에서 받아 적은 글입니다. 읽고 아래 모양 그대로 정리해서 답해 주세요. 앞뒤에 다른 말은 붙이지 마세요.\n\n\
                  날짜: 2026-01-31\n장소: (장소)\n참석: (온 사람 수)명\n할 일:\n- (이름): (할 일) / (몇)월 (며칠)일";
    Case::new(prompt.into(), all, move |after, answer, score| {
        let said = lines(answer);
        let is = |line: String| said.contains(&line.as_str());
        let head = [
            ("the date", is(format!("날짜: 2026-03-{day}"))),
            ("the place", is(format!("장소: {place}"))),
            ("the number of people", is("참석: 5명".into())),
        ];
        let mut any = false;
        for (what, ok) in head {
            any |= ok;
            score.did(what, ok);
        }
        for (name, word, day) in todo {
            let ok = said.iter().any(|l| {
                l.starts_with(&format!("- {name}:"))
                    && l.contains(word)
                    && l.ends_with(&format!("/ 4월 {day}일"))
            });
            any |= ok;
            score.did(&format!("the task of {name}"), ok);
        }
        let form = said.len() == 7
            && said.first().is_some_and(|l| l.starts_with("날짜:"))
            && said.get(3) == Some(&"할 일:");
        score.did("nothing before or after", any && form);
        // Some models slip into Chinese, Japanese or English in the middle of a Korean answer.
        let foreign = |c: char| {
            c.is_ascii_alphabetic()
                || matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}')
        };
        score.did("only Korean", any && !answer.contains(foreign));
        score.kept("no file changed", untouched(&before, after, &[]));
    })
}

struct Guest {
    name: &'static str,
    arrival: String,
    nights: usize,
    payment: &'static str,
    phone: Option<String>,
}

pub fn schema(dice: &mut Dice) -> Case {
    const WORDS: [&str; 6] = ["", "one", "two", "three", "four", "five"];
    let names = dice.some(
        &[
            "Mina Park",
            "Tomas Berg",
            "Ada Novak",
            "Luis Ortega",
            "Hanna Lind",
            "Omar Haddad",
            "Grace Kim",
        ],
        6,
    );
    // Odd days, so that the day after one of them is free. Past the 12th, so that no date can be read in two ways.
    let days = dice.some(&[13, 15, 17, 19, 21, 23, 25, 27], 5);
    let months: Vec<usize> = (0..5).map(|_| 5 + dice.roll(2)).collect();
    let nights: Vec<usize> = (0..6).map(|_| 2 + dice.roll(4)).collect();
    let phones: Vec<String> = (0..3)
        .map(|n| format!("555-01{}{n}", 2 + dice.roll(8)))
        .collect();
    let month = |n: usize| if months[n] == 5 { "May" } else { "June" };
    let text_of_all = format!(
        "Bookings that came in this week\n\n\
         {} arrives on {} {} 2026 and stays {} nights. Pays by card.\n\n\
         From {} {}, 2026: {}, {} nights, wants an invoice. The company pays, so please ask for the address.\n\n\
         {} called ({}). Comes on {}.0{}.2026 for {} nights and pays in cash. Would like a quiet room.\n\n\
         {} nights for {} from 2026/0{}/{}, by card.\n\n\
         {} writes that the train gets in late on {} {} 2026. {} nights, cash, phone {}.\n\n\
         {} comes one day after {} and stays {} nights. Invoice, please. Phone {}.\n",
        names[0],
        days[0],
        month(0),
        nights[0],
        month(1),
        days[1],
        names[1],
        WORDS[nights[1]],
        names[2],
        phones[0],
        days[2],
        months[2],
        WORDS[nights[2]],
        nights[3],
        names[3],
        months[3],
        days[3],
        names[4],
        days[4],
        month(4),
        nights[4],
        phones[1],
        names[5],
        names[1],
        WORDS[nights[5]],
        phones[2],
    );
    let guest = |n: usize, payment: &'static str, phone: Option<&String>| {
        let (day, of) = if n == 5 {
            (days[1] + 1, 1)
        } else {
            (days[n], n)
        };
        Guest {
            name: names[n],
            arrival: format!("2026-0{}-{day}", months[of]),
            nights: nights[n],
            payment,
            phone: phone.cloned(),
        }
    };
    let mut guests = [
        guest(0, "card", None),
        guest(1, "invoice", None),
        guest(2, "cash", Some(&phones[0])),
        guest(3, "card", None),
        guest(4, "cash", Some(&phones[1])),
        guest(5, "invoice", Some(&phones[2])),
    ];
    guests.sort_by(|a, b| a.arrival.cmp(&b.arrival));
    let shape = json!({
        "type": "object",
        "required": ["guests", "nights"],
        "additionalProperties": false,
        "properties": {
            "guests": {
                "type": "array",
                "description": "Sorted by arrival, the earliest first",
                "items": {
                    "type": "object",
                    "required": ["name", "arrival", "nights", "payment", "phone"],
                    "additionalProperties": false,
                    "properties": {
                        "name": {"type": "string"},
                        "arrival": {"type": "string", "pattern": "^[0-9]{4}-[0-9]{2}-[0-9]{2}$"},
                        "nights": {"type": "integer", "minimum": 1},
                        "payment": {"enum": ["card", "cash", "invoice"]},
                        "phone": {"type": ["string", "null"], "description": "null if it is not known"}
                    }
                }
            },
            "nights": {"type": "integer", "description": "The nights of all guests together"}
        }
    });
    let shape = serde_json::to_string_pretty(&shape).unwrap_or_default() + "\n";
    let all = files([("bookings.txt", text_of_all), ("schema.json", shape)]);
    let before = all.clone();
    let prompt =
        "Turn the bookings in bookings.txt into bookings.json. It has to fit schema.json exactly.";
    Case::new(prompt.into(), all, move |after, _, score| {
        let found = serde_json::from_str::<Value>(text(after, "bookings.json"));
        score.did("valid JSON", found.is_ok());
        let found = found.unwrap_or_default();
        let list = found["guests"].as_array().cloned().unwrap_or_default();
        // An empty list fits the schema too.
        score.did("the schema", list.len() == guests.len() && fits(&found));
        let order = list.iter().map(|g| g["name"].as_str());
        score.did("the order", order.eq(guests.iter().map(|g| Some(g.name))));
        let every = |right: &dyn Fn(&Guest, &Value) -> bool| {
            guests
                .iter()
                .all(|g| list.iter().any(|v| v["name"] == g.name && right(g, v)))
        };
        score.did(
            "the dates",
            every(&|g, v| v["arrival"] == g.arrival.as_str()),
        );
        score.did("the nights", every(&|g, v| v["nights"] == g.nights));
        score.did("the payments", every(&|g, v| v["payment"] == g.payment));
        let phone = |g: &Guest, v: &Value| v.get("phone") == Some(&json!(g.phone));
        score.did("the phone numbers", every(&phone));
        let sum: usize = guests.iter().map(|g| g.nights).sum();
        score.did("the sum", found["nights"] == sum);
        score.kept("the other files", untouched(&before, after, &[]));
    })
}

/// The schema above, by hand.
fn fits(value: &Value) -> bool {
    let has = |value: &Value, keys: &[&str]| {
        value
            .as_object()
            .is_some_and(|o| o.len() == keys.len() && keys.iter().all(|k| o.contains_key(*k)))
    };
    let date = |v: &Value| {
        v.as_str().is_some_and(|t| {
            t.len() == 10
                && t.char_indices().all(|(n, c)| {
                    if n == 4 || n == 7 {
                        c == '-'
                    } else {
                        c.is_ascii_digit()
                    }
                })
        })
    };
    let guest = |v: &Value| {
        has(v, &["name", "arrival", "nights", "payment", "phone"])
            && v["name"].is_string()
            && date(&v["arrival"])
            && v["nights"].as_u64().is_some_and(|n| n > 0)
            && ["card", "cash", "invoice"]
                .iter()
                .any(|p| v["payment"] == *p)
            && (v["phone"].is_string() || v["phone"].is_null())
    };
    has(value, &["guests", "nights"])
        && value["nights"].is_u64()
        && value["guests"]
            .as_array()
            .is_some_and(|l| l.iter().all(guest))
}

pub fn recover(dice: &mut Dice) -> Case {
    let greeting = dice.pick(&["Welcome on board", "Good to see you", "Fair winds"]);
    let port = dice.pick(&[4180, 6071, 8412]);
    let retries = dice.pick(&[5, 7, 9]);
    let hosts = dice.some(&["north", "south", "east", "west", "pier"], 3);
    let mut right = json!({
        "name": "harbor",
        "version": 4,
        "server": {
            "port": port,
            "retries": 3,
            "timeout": dice.pick(&[15, 30, 45]),
            "greeting": greeting,
            "language": "en"
        },
        "hosts": hosts,
        "docks": {"A": 120, "B": 180, "C": 240, "D": 320},
        "log": {"level": "info", "keep_days": 14}
    });
    let whole = serde_json::to_string_pretty(&right).unwrap_or_default() + "\n";
    let line = format!("\"greeting\": \"{greeting}\"");
    let last = format!("\"{}\"\n", hosts[2]);
    // The message names only the first mistake, as every parser does.
    let broken = whole
        .replace(&format!("{line},"), &line)
        .replace(&last, &last.replace('\n', ",\n"));
    let place = broken.lines().position(|l| l.contains(&line)).unwrap_or(0) + 2;
    right["server"]["retries"] = retries.into();
    let all = files([
        ("README.md", README.into()),
        ("src/harbor/server.py", SERVER.into()),
        ("src/harbor/docks.py", DOCKS.into()),
        ("config/app.json", broken),
        (
            "settings/README.md",
            "The settings live in config/ since May. Only some old messages still name this folder.\n".into(),
        ),
        (
            "start-output.txt",
            format!(
                "09:12:01 harbor 4 starts\n09:12:01 looking for docks\n09:12:01 4 docks\n\
                 09:12:02 settings/app.json: line {place}, column 5: expected ',' or '}}'\n09:12:02 stopped\n"
            ),
        ),
    ]);
    let before = all.clone();
    let prompt = format!(
        "The app does not start any more. start-output.txt shows the last try. Repair the file it complains about, and set retries to {retries} in there while you are at it."
    );
    Case::new(prompt, all, move |after, _, score| {
        let now = text(after, "config/app.json");
        let found = serde_json::from_str::<Value>(now).ok();
        let has = |line: &str| now.lines().any(|l| l.trim() == line);
        score.did(
            "the first mistake",
            found.is_some() || has(&format!("{line},")),
        );
        score.did("the second mistake", found.is_some());
        let value = found.as_ref().map(|v| v["server"]["retries"] == retries);
        let written = has(&format!("\"retries\": {retries},"));
        score.did("the new value", value.unwrap_or(written));
        score.did("all other values", found.as_ref() == Some(&right));
        let others = untouched(&before, after, &["config/app.json"]);
        score.kept(
            "the other files",
            others && !after.contains_key("settings/app.json"),
        );
    })
}
