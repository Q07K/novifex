//! Design files for the canvas. They travel as base64, because every line between the app and the engine is JSON.

use crate::exec::{Folder, Place};
use novifex_model::base64 as encode;
use novifex_rules::policy::is_secret_file;
use novifex_wire::{Answer, design};
use std::path::Path;

const LARGEST: usize = 32 << 20;
/// More than anyone picks from.
const MOST: usize = 200;
/// What a preview of a page may load from the folder. Nothing that people keep keys in.
const OF_A_PAGE: [&str; 17] = [
    "html", "htm", "css", "js", "mjs", "svg", "png", "jpg", "jpeg", "gif", "webp", "avif", "ico",
    "woff", "woff2", "ttf", "otf",
];

/// Every design file that git would see, by name. With `page`, the pages that have these words in their path instead.
pub fn list(folder: &str, page: Option<&str>) -> Result<Answer, String> {
    let folder = Folder::open(Path::new(folder))?;
    let words = page.unwrap_or_default().to_lowercase().replace('\\', "/");
    let kinds: &[&str] = match page {
        Some(_) => &["html", "htm", "svg"],
        None => &["fig"],
    };
    let found = folder
        .walk(folder.root(), |e| {
            e.file_name() != ".git" && e.file_name() != "node_modules"
        })
        .sort_by_file_name(Ord::cmp)
        .build()
        .flatten()
        .filter(|e| e.file_type().is_some_and(|t| t.is_file()))
        .filter(|e| {
            let kind = e.path().extension().unwrap_or_default();
            kinds.iter().any(|known| kind.eq_ignore_ascii_case(known))
        })
        .map(|e| folder.shown(&e.path().to_string_lossy()))
        .filter(|path| {
            let path = path.to_lowercase();
            words.split_whitespace().all(|word| path.contains(word))
        })
        .take(MOST)
        .collect();
    Ok(Answer::Design(design::Answer::Files(found)))
}

/// A design file for the canvas, or a file that belongs to a page for its preview.
pub fn read(folder: &str, path: &str) -> Result<Answer, String> {
    let place = Folder::open(Path::new(folder))?.place(path)?;
    let of_a_page = place
        .full
        .extension()
        .is_some_and(|e| OF_A_PAGE.iter().any(|known| e.eq_ignore_ascii_case(known)))
        && !is_secret_file(&place.shown);
    let place = if of_a_page && place.inside {
        place
    } else {
        design_file(folder, path)?
    };
    let about = std::fs::metadata(&place.full).map_err(|e| match e.kind() {
        // The canvas offers to make a new file when it reads this.
        std::io::ErrorKind::NotFound => format!("There is no {}.", place.shown),
        _ => format!("Cannot read {}: {e}", place.shown),
    })?;
    if about.len() > LARGEST as u64 {
        return Err(too_large(&place.shown));
    }
    let bytes =
        std::fs::read(&place.full).map_err(|e| format!("Cannot read {}: {e}", place.shown))?;
    if !of_a_page && !is_design(&bytes) {
        return Err(format!("{} is not a design file.", place.shown));
    }
    Ok(Answer::Design(design::Answer::File {
        base64: encode(&bytes),
    }))
}

/// Never replaces a file that is something else, whatever its name says.
pub fn write(folder: &str, path: &str, base64: &str) -> Result<Answer, String> {
    let place = design_file(folder, path)?;
    if base64.len() / 4 * 3 > LARGEST {
        return Err(too_large(&place.shown));
    }
    let bytes = decode(base64).ok_or("The content is not base64.")?;
    if !is_design(&bytes) {
        return Err("The content is not a design file.".into());
    }
    let fail = |e: std::io::Error| format!("Cannot write {}: {e}", place.shown);
    if place.full.exists() {
        let before = std::fs::read(&place.full).map_err(fail)?;
        if !before.is_empty() && !is_design(&before) {
            return Err(format!(
                "{} is not a design file, so it was not replaced.",
                place.shown
            ));
        }
    }
    replace(&place.full, &bytes).map_err(fail)?;
    Ok(Answer::Nothing)
}

/// The place of a design file inside the folder.
pub fn design_file(folder: &str, path: &str) -> Result<Place, String> {
    let place = Folder::open(Path::new(folder))?.place(path)?;
    if !place.inside {
        return Err(format!("{} is outside the folder.", place.shown));
    }
    named_right(&place)?;
    Ok(place)
}

pub fn named_right(place: &Place) -> Result<(), String> {
    if !ends_in_fig(&place.full) || place.full.is_dir() {
        return Err(format!(
            "{} is not a design file. Name a file that ends in .fig.",
            place.shown
        ));
    }
    Ok(())
}

fn ends_in_fig(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("fig"))
}

fn too_large(shown: &str) -> String {
    format!(
        "{shown} is too large to open here. The limit is {} MB.",
        LARGEST >> 20
    )
}

/// A design file is a zip archive or, from older programs, the bare document.
fn is_design(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"fig-kiwi")
}

/// Writes next to the file first, so that a crash never leaves half a file.
pub fn replace(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let beside = path.with_file_name(name);
    let done = std::fs::write(&beside, bytes).and_then(|()| std::fs::rename(&beside, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&beside);
    }
    done
}

pub fn decode(text: &str) -> Option<Vec<u8>> {
    let text = text.as_bytes();
    if !text.len().is_multiple_of(4) {
        return None;
    }
    let padding = text.iter().rev().take_while(|b| **b == b'=').count();
    if padding > 2 {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    for part in text[..text.len() - padding].chunks(4) {
        let mut bits = 0;
        for letter in part {
            let value = match letter {
                b'A'..=b'Z' => letter - b'A',
                b'a'..=b'z' => letter - b'a' + 26,
                b'0'..=b'9' => letter - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            };
            bits = bits << 6 | u32::from(value);
        }
        bits <<= 6 * (4 - part.len());
        out.extend_from_slice(&bits.to_be_bytes()[1..part.len()]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Temp;

    const DESIGN: &[u8] = b"PK\x03\x04\x00\xff\x10 the rest";

    fn folder(temp: &Temp) -> String {
        temp.path().to_string_lossy().into()
    }

    #[test]
    fn bytes_survive_the_way_there_and_back() {
        for (plain, coded) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(encode(plain.as_bytes()), coded);
            assert_eq!(decode(coded).unwrap(), plain.as_bytes());
        }
        let all: Vec<u8> = (0..=255).cycle().take(1000).collect();
        assert_eq!(decode(&encode(&all)).unwrap(), all);
        for wrong in ["Zg=", "Zg", "Z===", "====", "Zm9v!mFy", "Zg==Zg==", "Zm 9"] {
            assert_eq!(decode(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_design_file_is_written_and_read() {
        let temp = Temp::new();
        write(&folder(&temp), "design/new.fig", &encode(DESIGN)).unwrap();
        let base64 = encode(DESIGN);
        assert_eq!(
            read(&folder(&temp), "design/new.fig"),
            Ok(Answer::Design(design::Answer::File { base64 }))
        );
        // Again, over a design file.
        write(&folder(&temp), "design/new.fig", &encode(DESIGN)).unwrap();
        let names = std::fs::read_dir(temp.path().join("design")).unwrap();
        assert_eq!(names.count(), 1, "no helper file is left");
        assert_eq!(
            read(&folder(&temp), "gone.fig").unwrap_err(),
            "There is no gone.fig."
        );
    }

    #[test]
    fn a_preview_reads_what_belongs_to_a_page_and_nothing_else() {
        let temp = Temp::new();
        for path in [
            "site/index.html",
            "site/a.css",
            ".env",
            "notes.txt",
            "id_rsa",
        ] {
            temp.write(path, "text");
        }
        for path in ["site/index.html", "site/a.css"] {
            let base64 = encode(b"text");
            assert_eq!(
                read(&folder(&temp), path),
                Ok(Answer::Design(design::Answer::File { base64 }))
            );
        }
        for path in [".env", "notes.txt", "id_rsa", "site", "../outside.html"] {
            assert!(read(&folder(&temp), path).is_err(), "{path}");
        }
        assert!(write(&folder(&temp), "site/index.html", &encode(DESIGN)).is_err());
    }

    #[test]
    fn the_list_has_only_design_files_of_the_project() {
        let temp = Temp::new();
        for path in [
            "b.fig",
            "design/a.FIG",
            "notes.txt",
            "node_modules/x/c.fig",
            ".git/d.fig",
            "dist/e.fig",
        ] {
            temp.write(path, "");
        }
        temp.write(".gitignore", "dist");
        let found = vec!["b.fig".into(), "design/a.FIG".into()];
        assert_eq!(
            list(&folder(&temp), None),
            Ok(Answer::Design(design::Answer::Files(found)))
        );
    }

    #[test]
    fn pages_are_found_by_words_of_their_path() {
        let temp = Temp::new();
        for path in [
            "index.html",
            "site/About us.HTM",
            "site/logo.svg",
            "site/a.css",
            "node_modules/x/index.html",
            "dist/index.html",
            "b.fig",
        ] {
            temp.write(path, "");
        }
        temp.write(".gitignore", "dist");
        for (words, pages) in [
            (
                "",
                &["index.html", "site/About us.HTM", "site/logo.svg"][..],
            ),
            ("INDEX", &["index.html"]),
            (" us site\\", &["site/About us.HTM"]),
            ("a.css", &[]),
        ] {
            let found = pages.iter().map(|path| path.to_string()).collect();
            assert_eq!(
                list(&folder(&temp), Some(words)),
                Ok(Answer::Design(design::Answer::Files(found))),
                "{words}"
            );
        }
    }

    #[test]
    fn nothing_else_can_be_read_or_replaced() {
        let temp = Temp::new();
        let outside = Temp::new();
        let (inner, good) = (folder(&temp), encode(DESIGN));
        temp.write("notes.txt", "text");
        temp.write("fake.fig", "a letter to a friend");
        temp.write("empty.fig", "");
        std::fs::create_dir(temp.path().join("dir.fig")).unwrap();
        std::fs::write(outside.path().join("a.fig"), DESIGN).unwrap();
        let far = outside.path().join("a.fig").to_string_lossy().to_string();
        for path in [
            "../a.fig",
            &far,
            "notes.txt",
            "dir.fig",
            "",
            "fake.fig",
            // Windows would say that it was written, but there would be no file.
            "nul",
        ] {
            assert!(read(&inner, path).is_err(), "read {path}");
            assert!(write(&inner, path, &good).is_err(), "write {path}");
        }
        assert_eq!(temp.read("fake.fig"), "a letter to a friend");
        assert!(write(&inner, "empty.fig", &good).is_ok());
        assert!(write(&inner, "b.fig", &encode(b"<html>")).is_err());
        assert!(write(&inner, "b.fig", "not base64").is_err());
        assert!(!temp.path().join("b.fig").exists());
    }

    #[test]
    fn a_huge_file_is_refused() {
        let temp = Temp::new();
        let file = std::fs::File::create(temp.path().join("a.fig")).unwrap();
        file.set_len(LARGEST as u64 + 1).unwrap();
        assert!(
            read(&folder(&temp), "a.fig")
                .unwrap_err()
                .contains("too large")
        );
        let long = "A".repeat(LARGEST / 3 * 4 + 8);
        assert!(
            write(&folder(&temp), "b.fig", &long)
                .unwrap_err()
                .contains("too large")
        );
    }
}
