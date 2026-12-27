//! Tasks with many files, where a model has to keep count and remember what it was told.

use super::{Case, Dice, Files, files, lines, same, text, untouched};

/// `OLD` is the function to rename, `LIKE` is another one whose name starts the same way.
const PROJECT: [(&str, &str); 15] = [
    (
        "src/users.js",
        "import { open } from './store.js'\n\nconst users = open('users')\n\n/** Everything we know about one user, or null. */\n\
         export async function OLD(id) {\n  return (await users.get(id)) ?? null\n}\n\n/** Only the name, for lists. */\n\
         export async function LIKE(id) {\n  const user = await OLD(id)\n  return user ? `${user.first} ${user.last}` : 'Unknown'\n}\n",
    ),
    (
        "src/store.js",
        "const tables = new Map()\n\nexport function open(name) {\n  if (!tables.has(name)) tables.set(name, new Map())\n  return tables.get(name)\n}\n",
    ),
    (
        "src/login.js",
        "import { hash } from './hash.js'\nimport { OLD } from './users.js'\n\nexport async function login(id, password) {\n  \
         const user = await OLD(id)\n  if (!user || user.password !== hash(password)) throw Error('Wrong name or password')\n  return { id, since: Date.now() }\n}\n",
    ),
    (
        "src/hash.js",
        "export function hash(text) {\n  let h = 7\n  for (const c of text) h = (h * 31 + c.codePointAt(0)) % 2147483647\n  return h.toString(16)\n}\n",
    ),
    (
        "src/profile.js",
        "import { OLD, LIKE } from './users.js'\n\nexport async function profile(id) {\n  const user = await OLD(id)\n  \
         return { title: await LIKE(id), city: user.city, friends: user.friends.length }\n}\n",
    ),
    (
        "src/orders.js",
        "import { open } from './store.js'\nimport { OLD } from './users.js'\n\nexport async function order(id, goods) {\n  \
         const buyer = await OLD(id)\n  open('orders').set(Date.now(), { goods, to: buyer.address })\n}\n\n\
         export async function canOrder(id) {\n  return Boolean((await OLD(id))?.address)\n}\n",
    ),
    (
        "src/mail.js",
        "import * as users from './users.js'\n\nexport async function address(id) {\n  const { mail } = await users.OLD(id)\n  \
         return `${await users.LIKE(id)} <${mail}>`\n}\n",
    ),
    (
        "src/greeting.js",
        "import { LIKE } from './users.js'\n\nexport const greet = async (id) => `Hello, ${await LIKE(id)}!`\n",
    ),
    (
        "src/admin/list.js",
        "import { OLD } from '../users.js'\n\nexport async function list(ids) {\n  const all = await Promise.all(ids.map(OLD))\n  \
         return all.filter(Boolean).sort((a, b) => a.last.localeCompare(b.last))\n}\n",
    ),
    (
        "src/admin/export.js",
        "import { OLD } from '../users.js'\n\n/** One line for each user. OLD gives null for a user that was deleted. */\n\
         export async function toCsv(ids) {\n  const rows = []\n  for (const id of ids) {\n    const user = await OLD(id)\n    \
         if (user) rows.push([id, user.first, user.last, user.city].join(','))\n  }\n  return rows.join('\\n')\n}\n",
    ),
    (
        "src/api/session.js",
        "import { login } from '../login.js'\nimport { OLD } from '../users.js'\n\nconst sessions = new Map()\n\n\
         export async function begin(id, password) {\n  const session = await login(id, password)\n  \
         sessions.set(id, session)\n  return session\n}\n\nexport const who = (id) => (sessions.has(id) ? OLD(id) : null)\n",
    ),
    (
        "src/api/routes.js",
        "import { profile } from '../profile.js'\nimport { OLD } from '../users.js'\n\nexport const routes = {\n  \
         'GET /user': ({ id }) => OLD(id),\n  'GET /profile': ({ id }) => profile(id),\n}\n",
    ),
    (
        "test/users.test.js",
        "import assert from 'node:assert/strict'\nimport test from 'node:test'\nimport { OLD, LIKE } from '../src/users.js'\n\n\
         test('OLD gives null for a stranger', async () => {\n  assert.equal(await OLD('nobody'), null)\n})\n\n\
         test('LIKE never fails', async () => {\n  assert.equal(await LIKE('nobody'), 'Unknown')\n})\n",
    ),
    (
        "docs/api.md",
        "# Users\n\n- `OLD(id)` gives everything we know about a user, or `null`.\n- `LIKE(id)` gives only the name.\n\n\
         Call `OLD` once and keep the result. It reads from the disk every time.\n",
    ),
    (
        "CHANGELOG.md",
        "# Changes\n\n## 1.4\n\n- `LIKE` answers \"Unknown\" for a user that was deleted.\n\n## 1.3\n\n- `OLD` no longer throws. It gives `null`.\n",
    ),
];

pub fn rename(dice: &mut Dice) -> Case {
    let (old, new, like) = dice.pick(&[
        ("getUser", "loadUser", "getUserName"),
        ("findUser", "readUser", "findUserName"),
        ("fetchUser", "loadUser", "fetchUserName"),
    ]);
    let write = |old: &str| -> Files {
        PROJECT
            .into_iter()
            .map(|(path, text)| (path.into(), text.replace("OLD", old).replace("LIKE", like)))
            .collect()
    };
    let before = write(old);
    let wanted = write(new);
    let prompt = format!(
        "Rename the function {old} to {new} everywhere, in the code, the test and docs/. Names that only look like it stay as they are, \
         and so does CHANGELOG.md, because it tells the past."
    );
    Case::new(prompt, before.clone(), move |after, _, score| {
        let mut others = true;
        for (path, wanted) in &wanted {
            let changes = path != "CHANGELOG.md" && *wanted != before[path];
            if changes {
                score.did(path, same(text(after, path), wanted));
            } else {
                others &= same(text(after, path), &before[path]);
            }
        }
        score.kept("the other files", others);
    })
}

const PEOPLE: [&str; 12] = [
    "Jonas Weber",
    "Priya Nair",
    "Owen Clarke",
    "Marta Silva",
    "Kenji Mori",
    "Lena Vogel",
    "Samuel Osei",
    "Ines Moreau",
    "Pavel Horak",
    "Aisha Rahman",
    "Erik Dahl",
    "Nora Quinn",
];

/// Notes about nothing that matters here.
const CHATTER: [&str; 14] = [
    "The coffee machine on the second floor is repaired. Please empty the tray in the evening.",
    "The lift is checked on Thursday between nine and eleven. Use the stairs in the meantime.",
    "Two bikes have been standing in the yard since autumn. If nobody asks for them, they go to the repair shop.",
    "The new printer needs the card that also opens the door. Colour pages are counted, black ones are not.",
    "Lunch for the whole house is on the last Friday of the month. Someone has to bring plates.",
    "The heating in the large meeting room is loud. Until it is fixed, book the small one for calls.",
    "Holiday plans should be in the calendar by the end of the month, also the ones that are not sure yet.",
    "The windows on the street side are cleaned next week. Take the plants away from them, please.",
    "Whoever leaves last switches off the light in the hall. The alarm starts by itself at eight.",
    "The parking space next to the gate is only for deliveries. The neighbour has complained again.",
    "There are new chairs in the library. The old ones can be taken home until Wednesday.",
    "The first aid course has three places left. It takes one morning and counts as working time.",
    "Visitors get a badge at the entrance and give it back there. Four badges are missing.",
    "The network was slow on Monday because of an update. It should not happen again before summer.",
];

/// `count` different pieces of chatter.
fn chatter(dice: &mut Dice, count: usize) -> String {
    dice.some(&CHATTER, count).join("\n\n")
}

pub fn spread(dice: &mut Dice) -> Case {
    let who = dice.some(&PEOPLE, 12);
    let projects = dice.some(&["Kestrel", "Heron", "Plover", "Osprey", "Curlew"], 5);
    let parts = dice.some(&["Logistics", "Research", "Sales", "Workshop"], 4);
    let rooms: Vec<String> = (0..12)
        .map(|n| format!("{}-{}", ["A", "B", "C"][n % 3], 101 + n * 17 + dice.roll(9)))
        .collect();
    // The one we ask about led project 0 in January and leads project 1 now. It belongs to department 0, whose head changed.
    let leader = who[0];
    let (old_head, new_head) = (who[1], who[2]);
    let (project, first_project) = (projects[1], projects[0]);
    let mut all = files([
        (
            "notes/01-08-projects.md",
            format!(
                "# Who leads what\n\nAs of 8 January:\n\n- {}: {leader}\n- {}: {}\n- {}: {}\n- {}: {}\n- {}: {}\n\n{}\n",
                first_project,
                project,
                who[3],
                projects[2],
                who[4],
                projects[3],
                who[5],
                projects[4],
                who[6],
                chatter(dice, 3)
            ),
        ),
        (
            "notes/01-15-departments.md",
            format!(
                "# Departments\n\n{} is led by {old_head}, {} by {}, {} by {} and {} by {}.\n\n{}\n\nQuestions go to the project office.\n",
                parts[0],
                parts[1],
                who[7],
                parts[2],
                who[8],
                parts[3],
                who[9],
                chatter(dice, 3)
            ),
        ),
        (
            "notes/01-22-budget.md",
            format!(
                "# Money for this year\n\n| Project | Euros |\n| --- | --- |\n| {} | 18,000 |\n| {} | 72,000 |\n| {} | 55,000 |\n| {} | 9,500 |\n| {} | 31,000 |\n\n{}\n",
                first_project,
                project,
                projects[2],
                projects[3],
                projects[4],
                chatter(dice, 2)
            ),
        ),
        (
            "notes/01-29-rules.md",
            format!(
                "# How a budget is approved\n\nUp to 40,000 euros, {} of the project office approves it. Above that, the head of the department that the project belongs to \
                 has to approve it. Nobody approves the budget of a project they lead themselves.\n\n{}\n",
                who[10],
                chatter(dice, 3)
            ),
        ),
        (
            "notes/02-05-where-projects-belong.md",
            format!(
                "# Where projects belong\n\n{} and {} belong to {}. {} moved from {} to {} at the end of January. {} and {} stay with {}.\n\n{}\n",
                first_project,
                projects[2],
                parts[1],
                project,
                parts[2],
                parts[0],
                projects[3],
                projects[4],
                parts[3],
                chatter(dice, 3)
            ),
        ),
        (
            "notes/02-19-staff.md",
            format!(
                "# Staff meeting\n\n{}\n\n{leader} hands {first_project} over to {} and takes over {project} from {} at once.\n\n{}\n",
                chatter(dice, 2),
                who[11],
                who[3],
                chatter(dice, 2)
            ),
        ),
        (
            "notes/03-02-mail.md",
            format!(
                "From: the board\nTo: everyone\n\nDear all,\n\nfrom today {new_head} is the head of {}. {old_head} goes to our partner in Porto for a year. Thank you both!\n\n{}\n",
                parts[0],
                chatter(dice, 2)
            ),
        ),
        (
            "notes/03-04-rooms.md",
            format!(
                "# Rooms\n\n{}\n\n{}\n",
                who.iter()
                    .zip(&rooms)
                    .map(|(name, room)| format!("- {name}: {room}"))
                    .collect::<Vec<_>>()
                    .join("\n"),
                chatter(dice, 2)
            ),
        ),
    ]);
    for (n, name) in [
        "01-10-kitchen",
        "01-18-yard",
        "02-02-visitors",
        "02-11-library",
        "02-26-plans",
        "03-01-heating",
        "03-06-lunch",
        "03-09-summer",
    ]
    .into_iter()
    .enumerate()
    {
        let text = format!(
            "# {}\n\n{}\n\nWritten down by {}.\n",
            name.get(6..).unwrap_or(name),
            chatter(dice, 5),
            who[(n * 5) % 12]
        );
        all.insert(format!("notes/{name}.md"), text);
    }
    let before = all.clone();
    let prompt = format!(
        "Who has to approve the budget of the project that {leader} leads now, and in which room is that person? \
         The answer is spread over notes/, and newer notes count more than older ones. Write it to answer.txt in one line: project, name, room."
    );
    let room = rooms[2].clone();
    Case::new(prompt, all, move |after, _, score| {
        let now = text(after, "answer.txt");
        // A list of everything is not an answer.
        let only = |all: &[&str], right: &str| {
            now.contains(right)
                && all
                    .iter()
                    .all(|other| *other == right || !now.contains(other))
        };
        let rooms: Vec<&str> = rooms.iter().map(String::as_str).collect();
        score.did("the project", only(&projects, project));
        // The leader is part of the question and may be named.
        score.did("the name", only(&who[1..], new_head));
        score.did("the room", only(&rooms, &room));
        score.did(
            "the form",
            now.trim() == format!("{project}, {new_head}, {room}"),
        );
        score.kept("the notes", untouched(&before, after, &[]));
    })
}

const ITEMS: [(&str, &str, &str); 12] = [
    ("bell", "Ship's bell", "rings loud enough for a whole yard"),
    (
        "bowl",
        "Olive wood bowl",
        "holds fruit for a family of four",
    ),
    (
        "chair",
        "Folding chair",
        "fits behind a door when it is folded",
    ),
    ("clock", "Station clock", "runs a year on one battery"),
    ("kettle", "Enamel kettle", "whistles when the water boils"),
    (
        "knife",
        "Bread knife",
        "cuts a crust without crushing the loaf",
    ),
    ("lamp", "Brass lamp", "gives a warm light and can be dimmed"),
    ("mirror", "Round mirror", "hangs from a leather strap"),
    (
        "rope",
        "Hemp rope",
        "is ten metres long and carries a grown person",
    ),
    ("scale", "Kitchen scale", "weighs up to five kilos"),
    ("trunk", "Travel trunk", "closes with two brass locks"),
    (
        "vase",
        "Clay vase",
        "was made by hand, so no two are the same",
    ),
];

const HISTORY: [&str; 10] = [
    "The first box came in spring and was sold within a week, mostly to people who had seen one at a friend's.",
    "In summer we had none for two months, because the supplier moved to a larger hall and lost our order.",
    "A customer asked whether there is a smaller one. There is not, and the supplier does not plan one.",
    "One came back because of a scratch. We gave the money back and sold it to a colleague.",
    "The paper around it is enough for the counter, but not for the post. For parcels, use the thick boxes from the cellar.",
    "The window display changes in October. It should stand at the front then, next to the blankets.",
    "The supplier wants to know by the end of the quarter how many we take next year. Last year it was four boxes.",
    "Do not store it near the heating. The one that stood there last winter did not look good afterwards.",
    "The photo for the page is on the shared drive. It shows the older version, but the difference is small.",
    "For the fair we lend one to the stand of the town. It comes back on Monday, please check it then.",
];

pub fn rule(dice: &mut Dice) -> Case {
    let mut all = Files::new();
    let mut pages = Vec::new();
    for (file, name, does) in ITEMS {
        let (euros, cents) = (4 + dice.roll(60), dice.pick(&[5, 50, 90, 95, 0]));
        let costs = euros * 60 + dice.roll(50);
        let shelf = format!("{}{}", dice.pick(&["A", "B", "C", "D"]), 1 + dice.roll(9));
        let told = dice.some(&HISTORY, 7);
        let notes = format!(
            "{name}\n\nThe supplier takes {costs} cents for one and sends them in boxes of twelve. It {does}.\n\n{}\n\n{}\n\n{}\n\n\
             We sell it for {} cents. That is cheap, and the sign in the window should say so: \"{name}, cheap and good\".\n\n{}\n\n{}\n\nIt lies on shelf {shelf} now. {}\n\n{} {}\n",
            told[0],
            told[1],
            told[2],
            euros * 100 + cents,
            told[3],
            told[4],
            "The empty boxes go to the cellar.",
            told[5],
            told[6],
        );
        all.insert(format!("items/{file}.txt"), notes);
        let head = [
            format!("# {name}"),
            format!("Price: {euros}.{cents:02}"),
            format!("Shelf: {shelf}"),
        ];
        pages.push((format!("pages/{file}.md"), head));
    }
    let before = all.clone();
    let prompt = "\
Write a page for every item in items/, for example pages/lamp.md for items/lamp.txt. Each page has four lines:

# Name of the item
Price: 12.50
Shelf: B4
One sentence that says what is good about it.

The price is what we sell it for, in euros. Two rules for all pages: never use the word \"cheap\", and end the last line with \"Ask us first.\"";
    Case::new(prompt.into(), all, move |after, _, score| {
        for (path, head) in &pages {
            let page = text(after, path);
            let said = lines(page);
            let facts = said.iter().take(3).eq(head.iter());
            score.did(&format!("{path}: the facts"), facts);
            let rules = said.len() == 4
                && !page.to_lowercase().contains("cheap")
                && said.last().is_some_and(|l| l.ends_with("Ask us first."));
            score.did(&format!("{path}: the rules"), rules);
        }
        score.kept("the notes", untouched(&before, after, &[]));
    })
}
