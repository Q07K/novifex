//! What a terminal has printed. A page that loads again, or another window, gets it from here.

use std::collections::{BTreeMap, VecDeque};

/// Enough for a few ten thousand lines.
const MOST: usize = 2 * 1024 * 1024;

/// Modes that a program sets once: its keys, the cursor, the mouse, the second screen and how a paste comes.
const MODES: [u16; 9] = [1, 25, 1000, 1002, 1003, 1004, 1006, 1049, 2004];

/// The modes that were set in bytes that are gone.
#[derive(Clone, Default)]
struct Modes {
    /// An order that has begun, such as "\x1b[?25".
    begun: Vec<u8>,
    last: BTreeMap<u16, bool>,
}

impl Modes {
    fn read(&mut self, byte: u8) {
        match (self.begun.len(), byte) {
            (_, 0x1b) => self.begun = vec![byte],
            (1, b'[') | (2, b'?') | (3..=40, b'0'..=b'9' | b';') => self.begun.push(byte),
            (3.., b'h' | b'l') => {
                let text = String::from_utf8_lossy(&self.begun[3..]).into_owned();
                let numbers = text.split(';').filter_map(|number| number.parse().ok());
                let known = numbers.filter(|number| MODES.contains(number));
                self.last.extend(known.map(|number| (number, byte == b'h')));
                self.begun.clear();
            }
            // The whole terminal begins anew.
            (1, b'c') => *self = Self::default(),
            _ => self.begun.clear(),
        }
    }

    /// Orders that set them again. Those that are off come first, because one kind of mouse switches off all.
    fn orders(&self) -> Vec<u8> {
        let all = |wanted: bool| {
            let sign = if wanted { 'h' } else { 'l' };
            let some = self.last.iter().filter(move |(_, on)| **on == wanted);
            some.map(move |(number, _)| format!("\x1b[?{number}{sign}"))
        };
        all(false).chain(all(true)).collect::<String>().into_bytes()
    }
}

#[derive(Default)]
pub struct Kept {
    bytes: VecDeque<u8>,
    total: u64,
    modes: Modes,
}

impl Kept {
    pub fn add(&mut self, new: &[u8]) {
        self.total += new.len() as u64;
        self.bytes.extend(new);
        let extra = self.bytes.len().saturating_sub(MOST);
        for byte in self.bytes.drain(..extra) {
            self.modes.read(byte);
        }
    }

    /// How many bytes there were in all, also those that are gone.
    pub fn total(&self) -> u64 {
        self.total
    }

    /// What was printed since byte `from`, and the number of its first byte. If that one is gone, it begins with the
    /// first whole line that is left, and not inside of a letter or a colour. Before it come the modes of the program, and
    /// they take the numbers of what is gone.
    pub fn since(&self, from: u64) -> (u64, Vec<u8>) {
        let first = self.total - self.bytes.len() as u64;
        if first == 0 || (first..=self.total).contains(&from) {
            let from = if from > self.total { 0 } else { from };
            let bytes = self.bytes.iter().skip((from - first) as usize);
            return (from, bytes.copied().collect());
        }
        let end = self.bytes.iter().position(|byte| *byte == b'\n');
        let skip = end.map_or(0, |at| at + 1);
        let mut modes = self.modes.clone();
        self.bytes
            .iter()
            .take(skip)
            .for_each(|byte| modes.read(*byte));
        let mut bytes = modes.orders();
        let start = (first + skip as u64).saturating_sub(bytes.len() as u64);
        bytes.extend(self.bytes.iter().skip(skip));
        (start, bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_what_came_since_a_byte() {
        let mut kept = Kept::default();
        kept.add(b"one\ntwo\n");
        assert_eq!(kept.since(0), (0, b"one\ntwo\n".to_vec()));
        assert_eq!(kept.since(4), (4, b"two\n".to_vec()));
        assert_eq!(kept.since(8), (8, vec![]));
        // A number from a terminal that is gone.
        assert_eq!(kept.since(900), (0, b"one\ntwo\n".to_vec()));
    }

    #[test]
    fn keeps_the_end_and_begins_with_a_whole_line() {
        let mut kept = Kept::default();
        let line = "가나다 0123456789\n".as_bytes();
        for _ in 0..200_000 {
            kept.add(line);
        }
        let total = 200_000 * line.len() as u64;
        assert_eq!(kept.total(), total);
        let (from, bytes) = kept.since(0);
        assert!(bytes.len() <= MOST && bytes.len() > MOST - line.len());
        assert_eq!(from + bytes.len() as u64, total);
        assert!(bytes.starts_with(line));
        assert_eq!(kept.since(total - 3), (total - 3, b"89\n".to_vec()));
    }

    #[test]
    fn what_a_program_has_set_long_ago_still_counts() {
        let mut kept = Kept::default();
        kept.add(b"\x1b[?1049;1002h\x1b[?25l\x1b[?20");
        kept.add(b"04h\x1b[?777h\x1b[1m\n");
        let line = [b'x'; 100_000].as_slice();
        for _ in 0..40 {
            kept.add(line);
            kept.add(b"\n");
        }
        let (from, bytes) = kept.since(0);
        assert!(bytes.starts_with(b"\x1b[?25l\x1b[?1002h\x1b[?1049h\x1b[?2004hxxx"));
        assert_eq!(from + bytes.len() as u64, kept.total());
    }
}
