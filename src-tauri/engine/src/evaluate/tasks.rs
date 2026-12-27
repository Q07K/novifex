//! The tasks: files made from a number, a request, and checks on what is left afterwards. The model never sees the
//! checks. The same number always makes the same files, so that every model gets the same work.

mod easy;
mod long;

use std::collections::BTreeMap;

/// Path with `/`, and text.
pub type Files = BTreeMap<String, String>;

pub struct Task {
    pub id: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    /// A rough time for a mid-size local model.
    pub minutes: u32,
    make: fn(&mut Dice) -> Case,
}

/// From easy to hard. Work that is done differently gets another id, or old records would be compared with it.
pub static TASKS: [Task; 8] = [
    Task {
        id: "answer",
        title: "Read and answer",
        about: "Finds two values in a few settings files and says them in one sentence.",
        minutes: 1,
        make: easy::answer,
    },
    Task {
        id: "edit",
        title: "Change one place",
        about: "Changes a single line in a file that has eight others just like it.",
        minutes: 1,
        make: easy::edit,
    },
    Task {
        id: "korean",
        title: "Answer in Korean",
        about: "Sums up the notes of a meeting in Korean, in exactly the form that was asked for.",
        minutes: 1,
        make: easy::korean,
    },
    Task {
        id: "schema",
        title: "JSON after a schema",
        about: "Turns loose sentences into a JSON file that has to fit a schema.",
        minutes: 2,
        make: easy::schema,
    },
    Task {
        id: "recover",
        title: "Recover from an error",
        about: "Repairs a file that is not where the error message says and has a second mistake.",
        minutes: 2,
        make: easy::recover,
    },
    Task {
        id: "rename",
        title: "Change many files",
        about: "Renames a function in twelve files without touching names that look alike.",
        minutes: 4,
        make: long::rename,
    },
    Task {
        id: "spread",
        title: "Put facts together",
        about: "Follows a trail through sixteen notes, some of them out of date.",
        minutes: 3,
        make: long::spread,
    },
    Task {
        id: "rule",
        title: "Keep a rule to the end",
        about: "Writes twelve pages and keeps two rules that were given only at the start.",
        minutes: 5,
        make: long::rule,
    },
];

impl Task {
    pub fn find(id: &str) -> Option<&'static Task> {
        TASKS.iter().find(|t| t.id == id)
    }

    /// Variant `number` of this task.
    pub fn case(&self, number: u64) -> Case {
        (self.make)(&mut Dice(number))
    }
}

type Judge = dyn Fn(&Files, &str, &mut Score) + Send;

/// One variant of a task.
pub struct Case {
    pub prompt: String,
    pub files: Files,
    judge: Box<Judge>,
}

impl Case {
    fn new(
        prompt: String,
        files: Files,
        judge: impl Fn(&Files, &str, &mut Score) + Send + 'static,
    ) -> Self {
        Self {
            prompt,
            files,
            judge: Box::new(judge),
        }
    }

    /// `after` are the files as the model left them, `answer` is its last reply.
    pub fn score(&self, after: &Files, answer: &str) -> Score {
        let mut score = Score::default();
        (self.judge)(after, answer, &mut score);
        score
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Score {
    done: u32,
    kept: u32,
    pub checks: u32,
    /// The checks that failed, in a few words each.
    pub missed: Vec<String>,
}

impl Score {
    /// Something the model had to do.
    fn did(&mut self, what: &str, ok: bool) {
        self.done += u32::from(ok);
        self.count(what, ok);
    }

    /// Something that was right before and has to stay right.
    fn kept(&mut self, what: &str, ok: bool) {
        self.kept += u32::from(ok);
        self.count(what, ok);
    }

    fn count(&mut self, what: &str, ok: bool) {
        self.checks += 1;
        if !ok {
            self.missed.push(what.into());
        }
    }

    /// What stayed right only counts next to something that was done, or an idle model would earn points.
    pub fn passed(&self) -> u32 {
        if self.done == 0 {
            0
        } else {
            self.done + self.kept
        }
    }
}

/// Random numbers that are the same on every computer.
pub struct Dice(u64);

impl Dice {
    /// SplitMix64. Below `most`.
    fn roll(&mut self, most: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % most as u64) as usize
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.roll(from.len())]
    }

    /// `count` different ones, in random order.
    fn some<T: Copy>(&mut self, from: &[T], count: usize) -> Vec<T> {
        let mut left = from.to_vec();
        (0..count)
            .map(|_| left.swap_remove(self.roll(left.len())))
            .collect()
    }
}

fn files<const N: usize>(list: [(&str, String); N]) -> Files {
    list.into_iter()
        .map(|(path, text)| (path.to_string(), text))
        .collect()
}

/// A missing file reads as empty.
fn text<'a>(files: &'a Files, path: &str) -> &'a str {
    files.get(path).map_or("", String::as_str)
}

fn same(a: &str, b: &str) -> bool {
    a.trim_end() == b.trim_end()
}

/// Whether every file from before is still as it was, except these. New files are fine: models keep notes.
fn untouched(before: &Files, after: &Files, except: &[&str]) -> bool {
    before
        .iter()
        .filter(|(path, _)| !except.contains(&path.as_str()))
        .all(|(path, old)| same(old, text(after, path)))
}

/// Lines that are not empty, without space around them.
fn lines(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect()
}
