//! Time and names that are never used twice.

use std::hash::{BuildHasher, Hasher, RandomState};
use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds since 1970.
pub fn now() -> u64 {
    millis(SystemTime::now())
}

pub fn millis(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Nanoseconds since 1970 as a file would get them that is written now.
#[cfg(not(target_os = "linux"))]
pub fn of_files() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| d.as_nanos() as u64)
}

/// Linux gives files the time of a clock that stands still for some milliseconds, and longer on a busy computer. By the
/// usual clock, a new file can be older than the moment before it was written.
#[cfg(target_os = "linux")]
pub fn of_files() -> u64 {
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `now` is a whole timespec, and it lives through the call.
    unsafe { libc::clock_gettime(libc::CLOCK_REALTIME_COARSE, &raw mut now) };
    now.tv_sec as u64 * 1_000_000_000 + now.tv_nsec as u64
}

fn base36(mut n: u64) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).expect("only letters and digits")
}

/// Sorts by time, because file names of chats should.
pub fn new_id() -> String {
    // Every `RandomState` has keys of its own, and nothing here needs to be hard to guess.
    let random = RandomState::new().build_hasher().finish();
    format!("{}{:0>5}", base36(now()), base36(random % 36u64.pow(5)))
}

/// The same in the form that other programs expect.
pub fn new_uuid() -> String {
    let random = || RandomState::new().build_hasher().finish();
    let (a, b) = (random(), random());
    format!(
        "{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}",
        a >> 32,
        a >> 16 & 0xffff,
        a & 0xfff,
        b >> 48 & 0xfff,
        b & 0xffff_ffff_ffff
    )
}

/// Year, month and day where the person is.
#[cfg(windows)]
pub fn today() -> String {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut now = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    // SAFETY: `now` is a whole SYSTEMTIME, and it lives through the call.
    unsafe { GetLocalTime(&raw mut now) };
    format!("{}-{:02}-{:02}", now.wYear, now.wMonth, now.wDay)
}

/// Year, month and day where the person is.
#[cfg(unix)]
pub fn today() -> String {
    let seconds = (now() / 1000) as libc::time_t;
    // SAFETY: a `tm` of zeros is a valid one, and both live through the call.
    let now = unsafe {
        let mut now: libc::tm = std::mem::zeroed();
        libc::localtime_r(&raw const seconds, &raw mut now);
        now
    };
    format!(
        "{}-{:02}-{:02}",
        now.tm_year + 1900,
        now.tm_mon + 1,
        now.tm_mday
    )
}

/// The time in UTC, as other programs write it.
pub fn iso(ms: u64) -> String {
    let of_day = ms % 86_400_000;
    let (hours, minutes) = (of_day / 3_600_000, of_day / 60_000 % 60);
    let (seconds, rest) = (of_day / 1000 % 60, of_day % 1000);
    format!(
        "{}T{hours:02}:{minutes:02}:{seconds:02}.{rest:03}Z",
        date(ms)
    )
}

/// Year, month and day in UTC.
fn date(ms: u64) -> String {
    // Days to a calendar date, after Howard Hinnant's `civil_from_days`.
    let days = (ms / 86_400_000) as i64 + 719_468;
    let era = days / 146_097;
    let of_era = days % 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    format!(
        "{}-{month:02}-{day:02}",
        era * 400 + year_of_era + i64::from(month <= 2)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_names() {
        // The person can be a day ahead of UTC or behind it.
        let day = 86_400_000;
        let near = [now() - day, now(), now() + day].map(date);
        assert!(near.contains(&today()), "{near:?}");
        // It is never the same day in these two places. Only a program that starts there knows about it.
        #[cfg(unix)]
        {
            let there = |zone: &str| {
                let ran = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["clock::tests::says_today", "--exact", "--nocapture"])
                    .env("TZ", zone)
                    .output();
                let said = String::from_utf8(ran.unwrap().stdout).unwrap();
                let day = said.split_once("today: ").unwrap().1;
                day.lines().next().unwrap().to_string()
            };
            let (first, last) = (there("Pacific/Kiritimati"), there("Etc/GMT+12"));
            assert!(first > last, "{first} {last}");
        }
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(1_709_164_800_000), "2024-02-29");
        assert_eq!(date(1_798_675_199_000), "2026-12-30");
        let (a, b) = (new_id(), new_id());
        assert!(a != b && a.len() == b.len() && a[..6] == b[..6]);
    }

    #[test]
    fn a_time_that_programs_read() {
        assert_eq!(iso(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso(1_709_210_096_007), "2024-02-29T12:34:56.007Z");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_new_file_is_not_older_than_the_moment_before() {
        let temp = crate::testing::Temp::new();
        let is_older = |_: &i32| {
            let before = of_files();
            temp.write("a.txt", "a");
            let about = std::fs::metadata(temp.path().join("a.txt")).unwrap();
            let time = about.modified().unwrap().duration_since(UNIX_EPOCH);
            let time = time.unwrap().as_nanos() as u64;
            time < before
        };
        // The system may set its clock back in between, but not again and again.
        let older = (0..300).filter(is_older).count();
        assert!(older < 5, "{older} of 300");
    }

    #[test]
    fn says_today() {
        println!("today: {}", today());
    }
}
