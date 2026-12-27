//! Pictures that a request names. They travel inside of it, as an address that holds the whole file.

use std::path::{Path, PathBuf};

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Where the picture with this name is. The name may come from anywhere, so only one that we could have given counts: the
/// hash of a file. Nothing else in the folder and nothing outside of it can be reached.
pub fn picture_file(folder: &Path, name: &str) -> Option<PathBuf> {
    let (hash, end) = name.split_once('.')?;
    let ours = hash.len() == 32 && hash.bytes().all(|b| b.is_ascii_hexdigit());
    (ours && matches!(end, "png" | "jpg")).then(|| folder.join(name))
}

/// The picture as a `data:` address.
pub fn picture(folder: &Path, name: &str) -> Option<String> {
    let bytes = std::fs::read(picture_file(folder, name)?).ok()?;
    let kind = if name.ends_with(".png") {
        "png"
    } else {
        "jpeg"
    };
    Some(format!("data:image/{kind};base64,{}", base64(&bytes)))
}

pub fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let three = [
            part[0],
            *part.get(1).unwrap_or(&0),
            *part.get(2).unwrap_or(&0),
        ];
        let bits = u32::from_be_bytes([0, three[0], three[1], three[2]]);
        for n in 0..4 {
            if n <= part.len() {
                out.push(LETTERS[(bits >> (18 - 6 * n)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}
