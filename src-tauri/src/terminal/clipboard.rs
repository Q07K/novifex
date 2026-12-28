//! The text that the person copied. A page could only ask the browser for it, which asks the person every time.

use std::ptr::null_mut;
use std::time::Duration;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

/// CF_UNICODETEXT
const TEXT: u32 = 13;

/// Empty if something else was copied.
pub fn text(_: &tauri::AppHandle) -> Result<String, &'static str> {
    // Only one program at a time can look at it, usually for less than a moment.
    let mut tries = 0;
    // SAFETY: it is closed again below.
    while unsafe { OpenClipboard(null_mut()) } == 0 {
        tries += 1;
        if tries > 20 {
            return Err("Another program holds the clipboard. Try again.");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    // SAFETY: the clipboard is open, so what it gives stays. The size says how much may be read.
    unsafe {
        let mut text = String::new();
        let data = GetClipboardData(TEXT);
        let start = if data.is_null() {
            null_mut()
        } else {
            GlobalLock(data)
        };
        if !start.is_null() {
            let all = std::slice::from_raw_parts(start.cast::<u16>(), GlobalSize(data) / 2);
            let end = all.iter().position(|unit| *unit == 0);
            text = String::from_utf16_lossy(&all[..end.unwrap_or(all.len())]);
            GlobalUnlock(data);
        }
        CloseClipboard();
        Ok(text)
    }
}
