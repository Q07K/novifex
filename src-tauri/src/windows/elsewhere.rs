//! What the other systems have of it so far.

use tauri::{AppHandle, WebviewWindow, Window};

pub fn guard(_: &AppHandle) {}

pub fn set_up(_: &WebviewWindow) -> tauri::Result<()> {
    Ok(())
}

/// The window was made so that it does not want the keyboard.
pub fn show_quietly(window: &WebviewWindow) -> tauri::Result<()> {
    window.show()
}

/// Nobody can say yet what is on top there. So a tab that is dropped over another window gets one of its own.
pub fn seen_at(_x: i32, _y: i32) -> impl Fn(&Window) -> bool {
    |_| false
}
