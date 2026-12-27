//! The pictures of messages. Each one is a file in the data folder, and its name is the hash of what is in it. Records,
//! waiting messages and the screens only have the name.

use crate::changes::hash;
use crate::files::{decode, replace};
use novifex_model::{picture, picture_file};
use novifex_rules::record::Picture;
use novifex_wire::chat;
use std::path::{Path, PathBuf};

/// The screens make a picture smaller before they send it, so only something strange is larger.
const LARGEST: usize = 8 << 20;
const LONGEST: u32 = 4096;
const AT_ONCE: usize = 8;

pub fn folder(home: &Path) -> PathBuf {
    home.join("pictures")
}

/// Keeps the picture and gives it a name.
pub fn keep(home: &Path, base64: &str) -> Result<chat::Picture, String> {
    if base64.len() / 4 * 3 > LARGEST {
        return Err("The picture is too large.".into());
    }
    let bytes = decode(base64).unwrap_or_default();
    let (end, width, height) = measure(&bytes).ok_or("This is not a PNG or JPEG picture.")?;
    if width.max(height) > LONGEST {
        return Err("The picture is too large.".into());
    }
    let name = format!("{:032x}.{end}", hash::name(&bytes));
    let path = folder(home).join(&name);
    // A crash of the computer can leave a file without its content.
    if std::fs::read(&path).ok().as_ref() != Some(&bytes) {
        replace(&path, &bytes).map_err(|e| format!("Cannot keep the picture: {e}"))?;
    }
    Ok(chat::Picture {
        name,
        width,
        height,
    })
}

/// The picture as a `data:` address.
pub fn show(home: &Path, name: &str) -> Result<String, String> {
    picture(&folder(home), name).ok_or_else(|| GONE.into())
}

/// The pictures with these names, for a new message.
pub fn find(home: &Path, names: &[String]) -> Result<Vec<Picture>, String> {
    if names.len() > AT_ONCE {
        return Err(format!(
            "A message can have at most {AT_ONCE} pictures. Take some off."
        ));
    }
    let find = |name: &String| {
        let bytes = std::fs::read(picture_file(&folder(home), name)?).ok()?;
        let (_, width, height) = measure(&bytes)?;
        Some(Picture {
            name: name.clone(),
            width,
            height,
        })
    };
    let all = names.iter().map(|name| find(name).ok_or(GONE.to_string()));
    all.collect()
}

const GONE: &str = "A picture is no longer there. Take it off and add it again.";

pub fn to_wire(pictures: &[Picture]) -> Vec<chat::Picture> {
    let one = |p: &Picture| chat::Picture {
        name: p.name.clone(),
        width: p.width,
        height: p.height,
    };
    pictures.iter().map(one).collect()
}

pub fn from_wire(pictures: Vec<chat::Picture>) -> Vec<Picture> {
    let one = |p: chat::Picture| Picture {
        name: p.name,
        width: p.width,
        height: p.height,
    };
    pictures.into_iter().map(one).collect()
}

/// The ending for the name, the width and the height, if the first bytes are those of a picture.
fn measure(bytes: &[u8]) -> Option<(&'static str, u32, u32)> {
    let number = |at: usize, long: usize| {
        let part = bytes.get(at..at + long)?;
        let number = part.iter().fold(0, |n, b| n << 8 | u32::from(*b));
        (number > 0).then_some(number)
    };
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.get(12..16)? == b"IHDR" {
        return Some(("png", number(16, 4)?, number(20, 4)?));
    }
    if !bytes.starts_with(b"\xff\xd8\xff") {
        return None;
    }
    // Parts follow each other, each with its kind and its length. One of them has the size.
    let mut at = 2;
    while *bytes.get(at)? == 0xff {
        let kind = *bytes.get(at + 1)?;
        if matches!(kind, 0xc0..=0xcf) && !matches!(kind, 0xc4 | 0xc8 | 0xcc) {
            return Some(("jpg", number(at + 7, 2)?, number(at + 5, 2)?));
        }
        at += 2 + number(at + 2, 2)? as usize;
    }
    None
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::testing::Temp;
    use novifex_model::base64;

    /// Only as much of a file as anybody looks at.
    pub fn png(width: u32, height: u32) -> String {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        bytes.extend(width.to_be_bytes());
        bytes.extend(height.to_be_bytes());
        base64(&bytes)
    }

    #[test]
    fn keeps_pictures_under_the_name_of_what_is_in_them() {
        let home = Temp::new();
        let first = keep(home.path(), &png(300, 200)).unwrap();
        assert_eq!((first.width, first.height), (300, 200));
        assert_eq!(keep(home.path(), &png(300, 200)).unwrap(), first);
        assert_ne!(keep(home.path(), &png(300, 201)).unwrap().name, first.name);
        assert_eq!(
            show(home.path(), &first.name).unwrap(),
            format!("data:image/png;base64,{}", png(300, 200))
        );
        let found = find(home.path(), std::slice::from_ref(&first.name)).unwrap();
        assert_eq!(to_wire(&found), [first]);

        let jpeg = b"\xff\xd8\xff\xe0\0\x04ab\xff\xc2\0\x0b\x08\x01\x02\x03\x04";
        let photo = keep(home.path(), &base64(jpeg)).unwrap();
        assert_eq!((photo.width, photo.height), (0x304, 0x102));
        assert!(photo.name.ends_with(".jpg"));
        let shown = show(home.path(), &photo.name).unwrap();
        assert!(shown.starts_with("data:image/jpeg;base64,"));
    }

    #[test]
    fn a_broken_file_is_mended_by_adding_the_picture_again() {
        let home = Temp::new();
        let name = keep(home.path(), &png(8, 8)).unwrap().name;
        std::fs::write(folder(home.path()).join(&name), "").unwrap();
        let find = || find(home.path(), std::slice::from_ref(&name));
        assert_eq!(find().unwrap_err(), GONE);
        keep(home.path(), &png(8, 8)).unwrap();
        assert_eq!(find().unwrap().len(), 1);
    }

    #[test]
    fn takes_nothing_else() {
        let home = Temp::new();
        let bad = [
            String::new(),
            "not base64".into(),
            base64(b"<svg xmlns='http://www.w3.org/2000/svg'/>"),
            base64(b"\x89PNG\r\n\x1a\n"),
            base64(b"\xff\xd8\xff\xe0\0\0"),
            png(0, 5),
        ];
        for content in bad {
            let why = keep(home.path(), &content).unwrap_err();
            assert_eq!(why, "This is not a PNG or JPEG picture.");
        }
        for content in [png(5000, 10), base64(&vec![0; LARGEST + 9])] {
            let why = keep(home.path(), &content).unwrap_err();
            assert_eq!(why, "The picture is too large.");
        }
        assert!(!folder(home.path()).exists());
    }

    /// Records and orders can come from anywhere.
    #[test]
    fn a_name_reaches_no_other_file() {
        let home = Temp::new();
        let good = keep(home.path(), &png(8, 8)).unwrap().name;
        let secret = home.path().join("settings.png");
        std::fs::copy(folder(home.path()).join(&good), &secret).unwrap();
        std::fs::copy(&secret, folder(home.path()).join("other.png")).unwrap();
        let whole = secret.to_string_lossy();
        for name in [
            "../settings.png",
            "..\\settings.png",
            &whole,
            "other.png",
            "",
            ".png",
            &format!("../pictures/{good}"),
            &format!("{good}:x"),
            &format!("{good}/."),
        ] {
            assert_eq!(show(home.path(), name).unwrap_err(), GONE, "{name}");
            assert_eq!(
                find(home.path(), &[name.to_string()]).unwrap_err(),
                GONE,
                "{name}"
            );
        }
        assert!(find(home.path(), &vec![good; AT_ONCE + 1]).is_err());
    }
}
