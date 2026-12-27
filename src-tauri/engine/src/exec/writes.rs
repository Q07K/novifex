//! When the programs that we started wrote something. No system says who changed a file, so its time is the only sign
//! whether that was their work.

use super::job::Job;
use crate::clock::of_files as now;

/// How far the time of a file may be from the moment in which it was written, in nanoseconds.
const SLACK: u64 = 30_000_000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Writes {
    /// From and to, in nanoseconds since 1970.
    times: Vec<(u64, u64)>,
    last: Look,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Look {
    at: u64,
    /// Bytes that the programs had written by then, and how many of them came to us.
    written: u64,
    printed: u64,
}

impl Writes {
    /// To be called when programs are started. They count from nothing.
    pub fn begin(&mut self) {
        let at = now();
        self.last = Look {
            at,
            ..Look::default()
        };
    }

    /// To be called many times a second. `printed` is how much of their output has arrived.
    pub fn look(&mut self, job: Option<&Job>, printed: u64) {
        let written = job.and_then(Job::written);
        let look = Look {
            at: now(),
            written: written.unwrap_or(0),
            printed,
        };
        let last = std::mem::replace(&mut self.last, look);
        let wrote = look.written.saturating_sub(last.written);
        // What only came to us is in no file. Where the system does not count, they may have written all the time.
        if written.is_some() && (wrote == 0 || wrote == look.printed - last.printed) {
            return;
        }
        match self.times.last_mut() {
            Some((_, to)) if *to == last.at => *to = look.at,
            _ => self.times.push((last.at, look.at)),
        }
    }

    /// Whether they wrote something around this moment.
    pub fn at(&self, time: u64) -> bool {
        let near = |(from, to): &(u64, u64)| time + SLACK >= *from && time <= to + SLACK;
        self.times.iter().any(near)
    }

    /// As if they had written from now until then.
    #[cfg(test)]
    pub fn during(work: impl FnOnce()) -> Self {
        let from = now();
        work();
        Self {
            times: vec![(from, now())],
            ..Self::default()
        }
    }
}

#[cfg(windows)]
#[cfg(test)]
mod tests {
    use super::super::{Shell, run};
    use crate::testing::Temp;
    use novifex_model::Stop;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn knows_when_a_command_wrote_and_when_it_only_waited() {
        let temp = Temp::new();
        let line = "sleep 0.6; echo one > a.txt; sleep 0.6";
        let ran = std::thread::scope(|threads| {
            threads.spawn(|| {
                std::thread::sleep(Duration::from_millis(300));
                temp.write("mine.txt", "mine\n");
            });
            run(
                &Shell::find(),
                line,
                temp.path(),
                Duration::from_secs(20),
                &Stop::default(),
                &mut |_| {},
            )
        });
        let writes = ran.unwrap().writes;
        let time = |name: &str| {
            let about = std::fs::metadata(temp.path().join(name)).unwrap();
            let since = about.modified().unwrap().duration_since(UNIX_EPOCH);
            since.unwrap().as_nanos() as u64
        };
        assert!(writes.at(time("a.txt")), "{writes:?}");
        assert!(!writes.at(time("mine.txt")), "{writes:?}");
    }
}
