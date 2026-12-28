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

/// The next time that the window comes to the front, it may.
#[cfg(target_os = "linux")]
pub fn show_pass(window: &WebviewWindow, pass: String) -> tauri::Result<()> {
    use gtk::prelude::GtkWindowExt;
    let one = window.clone();
    window.run_on_main_thread(move || {
        if let Ok(window) = one.gtk_window() {
            window.set_startup_id(&pass);
        }
    })
}

/// Nobody asks for one here.
#[cfg(not(target_os = "linux"))]
pub fn show_pass(_: &WebviewWindow, _: String) -> tauri::Result<()> {
    Ok(())
}

/// The window was made so that it does not want the keyboard.
pub fn show_quietly(window: &WebviewWindow) -> tauri::Result<()> {
    window.show()
}

/// The place of the mouse inside a window, in physical pixels, if the window is the one that a person sees there. Another
/// program can be on top.
#[cfg(target_os = "linux")]
pub fn seen_at(_x: i32, _y: i32) -> impl Fn(&Window) -> Option<(i32, i32)> {
    use gtk::prelude::{DeviceExt, SeatExt, WidgetExt};
    let mouse = gtk::gdk::Display::default()
        .and_then(|display| display.default_seat())
        .and_then(|seat| seat.pointer());
    let found = mouse.and_then(|mouse| {
        // It is one of ours or none.
        let top = mouse.window_at_position().0?.toplevel();
        let (_, x, y, _) = top.device_position(&mouse);
        let scale = top.scale_factor();
        Some((top, (x * scale, y * scale)))
    });
    move |window| {
        let window = window.gtk_window().ok()?.window()?;
        let (top, place) = found.as_ref()?;
        (window == *top).then_some(*place)
    }
}

/// Nobody can say yet what is on top there. So a tab that is dropped over another window gets one of its own.
#[cfg(not(target_os = "linux"))]
pub fn seen_at(_x: i32, _y: i32) -> impl Fn(&Window) -> Option<(i32, i32)> {
    |_| None
}

/// Whether a window only hears of the mouse on another one when no button is down any more. So it is with Wayland.
pub fn hears_late() -> bool {
    #[cfg(target_os = "linux")]
    {
        use gtk::gdk::prelude::DisplayExtManual;
        gtk::gdk::Display::default().is_some_and(|display| display.backend().is_wayland())
    }
    #[cfg(not(target_os = "linux"))]
    false
}
