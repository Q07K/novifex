//! The text that the person copied. A page could only ask the browser for it, which asks the person every time.

use std::sync::mpsc::{Sender, channel};
use std::time::Duration;
use tauri::AppHandle;

/// The program with the text gives it only now, and it may hang.
const WAIT: Duration = Duration::from_secs(3);

/// Empty if something else was copied.
pub fn text(app: &AppHandle) -> Result<String, &'static str> {
    let (say, hear) = channel();
    // Nothing else may touch it than the thread of the windows.
    let asked = app.run_on_main_thread(move || ask(say));
    asked
        .ok()
        .and_then(|()| hear.recv_timeout(WAIT).ok())
        .ok_or("Another program holds the clipboard. Try again.")
}

#[cfg(target_os = "linux")]
fn ask(say: Sender<String>) {
    use gtk::Clipboard;
    let copied = Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
    // The windows go on while the other program answers.
    copied.request_text(move |_, text| drop(say.send(text.unwrap_or_default().into())));
}

#[cfg(target_os = "macos")]
fn ask(say: Sender<String>) {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
    // SAFETY: the name is a constant of the system.
    let text = unsafe { NSPasteboard::generalPasteboard().stringForType(NSPasteboardTypeString) };
    let _ = say.send(text.map(|text| text.to_string()).unwrap_or_default());
}
