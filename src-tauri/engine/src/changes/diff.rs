//! Differences between two texts, line by line.

use novifex_wire::work::{DiffLine, Hunk};
use std::collections::HashMap;
use std::ops::Range;

/// Unchanged lines shown around a change.
const AROUND: usize = 3;
/// Texts with more lines are not compared.
const MOST: usize = 20_000;
/// How many lines may differ in a part without a line of its own to hold on to. Beyond that, the part counts as replaced.
const STEPS: usize = 1000;
/// Characters of a line that are shown. Files made by programs can be one endless line.
const LONGEST: usize = 1000;

#[derive(Debug, Default, PartialEq)]
pub struct Diff {
    pub hunks: Vec<Hunk>,
    pub added: u32,
    pub removed: u32,
}

/// `None` if the texts are too long to compare. Line ends (`\n` or `\r\n`) do not count as a difference.
pub fn diff(old: &str, new: &str) -> Option<Diff> {
    let (old, new) = (lines(old), lines(new));
    if old.len().max(new.len()) > MOST {
        return None;
    }
    let mut numbers = HashMap::new();
    let mut row = Vec::with_capacity(old.len() + new.len());
    for line in old.iter().chain(&new) {
        let next = numbers.len() as u32;
        row.push(*numbers.entry(*line).or_insert(next));
    }
    let (a, b) = row.split_at(old.len());
    let (gone, come) = compare(a, b);
    Some(Diff {
        hunks: hunks(&old, &new, &gone, &come),
        added: come.iter().filter(|c| **c).count() as u32,
        removed: gone.iter().filter(|g| **g).count() as u32,
    })
}

/// A line without its end, and whether it had one. Only the last line can be without.
type Line<'a> = (&'a str, bool);

fn lines(text: &str) -> Vec<Line<'_>> {
    text.split_inclusive('\n')
        .map(|line| match line.strip_suffix('\n') {
            Some(line) => (line.strip_suffix('\r').unwrap_or(line), true),
            None => (line, false),
        })
        .collect()
}

/// Which lines of the old text are gone, and which of the new one have come.
fn compare(old: &[u32], new: &[u32]) -> (Vec<bool>, Vec<bool>) {
    let (mut gone, mut come) = (vec![false; old.len()], vec![false; new.len()]);
    let mut parts = vec![(0..old.len(), 0..new.len())];
    while let Some((mut a, mut b)) = parts.pop() {
        while !a.is_empty() && !b.is_empty() && old[a.start] == new[b.start] {
            (a.start, b.start) = (a.start + 1, b.start + 1);
        }
        while !a.is_empty() && !b.is_empty() && old[a.end - 1] == new[b.end - 1] {
            (a.end, b.end) = (a.end - 1, b.end - 1);
        }
        let anchors = anchors(&old[a.clone()], &new[b.clone()]);
        if anchors.is_empty() {
            shortest(old, new, a, b, &mut gone, &mut come);
            continue;
        }
        let (mut x, mut y) = (a.start, b.start);
        for (i, j) in anchors {
            let (i, j) = (a.start + i, b.start + j);
            parts.push((x..i, y..j));
            (x, y) = (i + 1, j + 1);
        }
        parts.push((x..a.end, y..b.end));
    }
    (gone, come)
}

/// Lines that appear exactly once on both sides, as many as keep their order (patience diff). People see such lines as
/// the ones that stayed, so holding on to them gives differences that make sense.
fn anchors(old: &[u32], new: &[u32]) -> Vec<(usize, usize)> {
    #[derive(Default)]
    struct Seen {
        old: usize,
        new: usize,
        at: usize,
    }
    let mut seen: HashMap<u32, Seen> = HashMap::new();
    for line in old {
        seen.entry(*line).or_default().old += 1;
    }
    for (at, line) in new.iter().enumerate() {
        if let Some(seen) = seen.get_mut(line) {
            (seen.new, seen.at) = (seen.new + 1, at);
        }
    }
    let pairs: Vec<(usize, usize)> = old
        .iter()
        .enumerate()
        .filter_map(|(at, line)| {
            let seen = &seen[line];
            (seen.old == 1 && seen.new == 1).then_some((at, seen.at))
        })
        .collect();
    // The longest rising run: `ends[n]` is the pair with the smallest place that ends a run of n + 1.
    let mut ends: Vec<usize> = Vec::new();
    let mut before = vec![usize::MAX; pairs.len()];
    for (n, (_, at)) in pairs.iter().enumerate() {
        let place = ends.partition_point(|end| pairs[*end].1 < *at);
        if place > 0 {
            before[n] = ends[place - 1];
        }
        match ends.get_mut(place) {
            Some(end) => *end = n,
            None => ends.push(n),
        }
    }
    let mut run = Vec::new();
    let mut at = ends.last().copied().unwrap_or(usize::MAX);
    while let Some(pair) = pairs.get(at) {
        run.push(*pair);
        at = before[at];
    }
    run.reverse();
    run
}

/// The fewest changes that turn one part into the other (Myers). Marks everything if that takes too many steps.
fn shortest(
    old: &[u32],
    new: &[u32],
    a: Range<usize>,
    b: Range<usize>,
    gone: &mut [bool],
    come: &mut [bool],
) {
    let (n, m) = (a.len() as i32, b.len() as i32);
    let most = (a.len() + b.len()).min(STEPS) as i32;
    let middle = most + 1;
    // For each diagonal (x - y), how far down the old text the best way has come.
    let mut far = vec![0i32; 2 * middle as usize + 1];
    let at = |diagonal: i32| (middle + diagonal) as usize;
    let mut history: Vec<Vec<i32>> = Vec::new();
    let end = (0..=most).find(|step| {
        history.push(far.clone());
        (-step..=*step).step_by(2).any(|k| {
            let down = k == -step || (k != *step && far[at(k - 1)] < far[at(k + 1)]);
            let mut x = if down {
                far[at(k + 1)]
            } else {
                far[at(k - 1)] + 1
            };
            while x < n && x - k < m && old[a.start + x as usize] == new[b.start + (x - k) as usize]
            {
                x += 1;
            }
            far[at(k)] = x;
            x >= n && x - k >= m
        })
    });
    let Some(steps) = end.filter(|_| n > 0 && m > 0) else {
        gone[a].fill(true);
        come[b].fill(true);
        return;
    };
    let (mut x, mut y) = (n, m);
    for step in (1..=steps).rev() {
        let far = &history[step as usize];
        let k = x - y;
        let down = k == -step || (k != step && far[at(k - 1)] < far[at(k + 1)]);
        if down {
            x = far[at(k + 1)];
            y = x - (k + 1);
            come[b.start + y as usize] = true;
        } else {
            x = far[at(k - 1)];
            y = x - (k - 1);
            gone[a.start + x as usize] = true;
        }
    }
}

fn hunks(old: &[Line], new: &[Line], gone: &[bool], come: &[bool]) -> Vec<Hunk> {
    // All lines of both texts in one row: the sign and where it is in each.
    let mut all = Vec::with_capacity(old.len().max(new.len()));
    let (mut i, mut j) = (0, 0);
    while i < old.len() || j < new.len() {
        let sign = match (gone.get(i), come.get(j)) {
            (Some(true), _) => '-',
            (_, Some(true)) => '+',
            _ => ' ',
        };
        all.push((sign, i, j));
        i += usize::from(sign != '+');
        j += usize::from(sign != '-');
    }
    let mut parts: Vec<Range<usize>> = Vec::new();
    for (at, _) in all.iter().enumerate().filter(|(_, line)| line.0 != ' ') {
        let (from, to) = (at.saturating_sub(AROUND), (at + AROUND + 1).min(all.len()));
        match parts.last_mut() {
            Some(last) if from <= last.end => last.end = to,
            _ => parts.push(from..to),
        }
    }
    let hunk = |part: Range<usize>| {
        let (_, i, j) = all[part.start];
        let mut lines = Vec::with_capacity(part.len());
        for (sign, i, j) in &all[part] {
            let (text, ended) = if *sign == '-' { old[*i] } else { new[*j] };
            lines.push(DiffLine {
                sign: *sign,
                text: short(text),
            });
            if !ended {
                lines.push(DiffLine {
                    sign: '\\',
                    text: "No newline at the end of the file".into(),
                });
            }
        }
        Hunk {
            old: i as u32 + 1,
            new: j as u32 + 1,
            lines,
        }
    };
    parts.into_iter().map(hunk).collect()
}

fn short(text: &str) -> String {
    if text.len() <= LONGEST {
        return text.into();
    }
    match text.char_indices().nth(LONGEST) {
        Some((at, _)) => format!("{} […]", &text[..at]),
        None => text.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hunks as `diff -u` prints them.
    fn print(old: &str, new: &str) -> String {
        let mut out = String::new();
        for hunk in diff(old, new).unwrap().hunks {
            out.push_str(&format!("@{} {}\n", hunk.old, hunk.new));
            for line in hunk.lines {
                out.push_str(&format!("{}{}\n", line.sign, line.text));
            }
        }
        out
    }

    /// Whatever the way, the marks must lead from one text to the other.
    fn check(old: &[u32], new: &[u32]) -> usize {
        let (gone, come) = compare(old, new);
        let left = |all: &[u32], marks: &[bool]| -> Vec<u32> {
            let kept = all.iter().zip(marks).filter(|(_, mark)| !**mark);
            kept.map(|(line, _)| *line).collect()
        };
        assert_eq!(left(old, &gone), left(new, &come));
        gone.iter().chain(&come).filter(|m| **m).count()
    }

    /// Numbers that look random and are the same in every run.
    fn numbers(count: usize, below: u32, mut seed: u32) -> Vec<u32> {
        let next = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) % below
        };
        std::iter::repeat_with(next).take(count).collect()
    }

    #[test]
    fn shows_changes_with_the_lines_around() {
        assert_eq!(print("a\nb\nc\n", "a\nb\nc\n"), "");
        assert_eq!(
            print("1\n2\n3\n4\n5\n6\n7\n8\n9\n", "1\n2\n3\n4\nx\n6\n7\n8\n9\n"),
            "@2 2\n 2\n 3\n 4\n-5\n+x\n 6\n 7\n 8\n"
        );
        assert_eq!(print("", "a\nb\n"), "@1 1\n+a\n+b\n");
        assert_eq!(print("a\n", ""), "@1 1\n-a\n");
        let old: String = (1..=20).map(|n| format!("{n}\n")).collect();
        let far = old
            .replace("\n2\n3\n", "\n3\n")
            .replace("19\n", "19\nnew\n");
        let hunks = diff(&old, &far).unwrap().hunks;
        let starts: Vec<_> = hunks.iter().map(|h| (h.old, h.new)).collect();
        assert_eq!(starts, [(1, 1), (17, 16)]);
    }

    #[test]
    fn line_ends_do_not_count_but_a_missing_last_one_does() {
        assert_eq!(print("a\r\nb\r\n", "a\nb\n"), "");
        assert_eq!(
            print("a\nb", "a\nb\n"),
            "@1 1\n a\n-b\n\\No newline at the end of the file\n+b\n"
        );
    }

    #[test]
    fn a_new_function_is_shown_as_one_piece() {
        let one = |name: &str| format!("fn {name}() {{\n    go();\n}}\n\n");
        let old = one("a") + &one("c");
        let new = one("a") + &one("b") + &one("c");
        let hunks = diff(&old, &new).unwrap().hunks;
        let signs: String = hunks[0].lines.iter().map(|l| l.sign).collect();
        assert_eq!((hunks.len(), signs.trim()), (1, "++++"));
    }

    #[test]
    fn finds_a_right_way_through_anything() {
        for seed in 0..200 {
            let old = numbers(seed as usize % 40, 6, seed);
            let new = numbers((seed as usize * 7) % 40, 6, seed + 1000);
            check(&old, &new);
        }
        assert_eq!(check(&[1, 2, 1, 2, 1], &[2, 1, 2, 1, 2]), 2);
    }

    #[test]
    fn long_texts_do_not_take_long() {
        let since = std::time::Instant::now();
        let old: Vec<u32> = (0..10_000).collect();
        let other: Vec<u32> = (20_000..30_000).collect();
        assert_eq!(check(&old, &other), 20_000);
        let mut moved = old.clone();
        moved.rotate_left(5000);
        assert_eq!(check(&old, &moved), 10_000);
        // Few different lines, so there is nothing to hold on to.
        check(&numbers(10_000, 5, 1), &numbers(10_000, 5, 2));
        let edited: Vec<u32> = old.iter().map(|n| n * u32::from(n % 9 > 0)).collect();
        check(&old, &edited);
        assert!(since.elapsed().as_secs() < 10, "{:?}", since.elapsed());
        assert_eq!(diff(&"a\n".repeat(MOST + 1), ""), None);
    }

    #[test]
    fn an_endless_line_is_cut() {
        let text = print("", &"가".repeat(5000));
        assert!(text.contains("가 […]") && text.chars().count() < 1100);
    }
}
