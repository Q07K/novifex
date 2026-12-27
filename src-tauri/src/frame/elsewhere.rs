//! Elsewhere the page alone draws the buttons and hears the mouse on them, and the window does what they say.

use super::{Act, Look};
use crate::engine::Engine;
use tauri::{Manager, WebviewWindow, Window};

pub fn add(_: &WebviewWindow) -> tauri::Result<()> {
    Ok(())
}

pub fn look(window: &Window, _scale: f64) -> Look {
    Look {
        maximized: window.is_maximized().unwrap_or(false),
        ..Look::default()
    }
}

/// The window has another size. The button for that looks different when it fills the screen.
pub fn resized(window: &Window) {
    let line = serde_json::json!({ "window": { "frame": look(window, 1.0) } }).to_string();
    let _ = window.state::<Engine>().say_to(window.label(), &line);
}

pub fn act(window: &Window, act: Act) -> tauri::Result<()> {
    match act {
        Act::Drag => window.start_dragging(),
        // There is none that a program could ask for.
        Act::Menu => Ok(()),
        Act::Minimize => window.minimize(),
        Act::Maximize if window.is_maximized()? => window.unmaximize(),
        Act::Maximize => window.maximize(),
        Act::Close => window.close(),
    }
}
