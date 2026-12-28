//! What the other systems have of it so far.

use tauri::{AppHandle, WebviewWindow, WebviewWindowBuilder, Window, Wry};

type Builder<'a> = WebviewWindowBuilder<'a, Wry, AppHandle>;

/// Keeps the page of a new window away from the network. Nothing in it needs that: the pages come out of the program, and
/// the engine does the rest. The rules of the page stop most of it, but WebKit would still connect early to a host that a
/// page only names, and the name can already carry something out. So everything goes to a gate that opens for nobody.
#[cfg(target_os = "linux")]
pub fn offline(window: Builder<'_>) -> tauri::Result<Builder<'_>> {
    use std::sync::Mutex;
    static GATE: Mutex<Option<u16>> = Mutex::new(None);
    let mut gate = GATE.lock().expect("nothing panics while it holds this");
    let port = match *gate {
        Some(port) => port,
        None => *gate.insert(crate::gate::open(|_, _| None)?),
    };
    let closed = format!("socks5://127.0.0.1:{port}");
    Ok(window.proxy_url(closed.parse().expect("this is an address")))
}

/// Not yet here, so only the rules of the page hold it back.
#[cfg(not(target_os = "linux"))]
#[expect(clippy::unnecessary_wraps, reason = "elsewhere it can fail")]
pub fn offline(window: Builder<'_>) -> tauri::Result<Builder<'_>> {
    Ok(window)
}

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
