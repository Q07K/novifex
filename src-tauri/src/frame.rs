//! The buttons of a window. They stand in one row with the tabs, so the page draws them. What they do, and how they look
//! under the mouse, is up to the system.

#[cfg(not(windows))]
#[path = "frame/elsewhere.rs"]
mod native;
#[cfg(windows)]
#[path = "frame/win32.rs"]
mod native;

pub use native::add;

use serde::{Deserialize, Serialize};
use tauri::{Webview, Window, WindowEvent};

/// What the page shows. The buttons are numbered from left to right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Look {
    /// Under the mouse.
    over: Option<usize>,
    /// Held down.
    down: Option<usize>,
    maximized: bool,
}

pub fn on_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::Resized(_) = event {
        native::resized(window);
    }
}

/// The page says how large it draws, and hears how its buttons look.
#[tauri::command]
pub fn window_frame(webview: Webview, scale: f64) -> Look {
    native::look(&webview.window(), scale)
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Act {
    /// The mouse went down on the row of tabs, and the window follows it until it comes up.
    Drag,
    Menu,
    Minimize,
    Maximize,
    Close,
}

/// What the title bar of a window does.
#[tauri::command]
pub fn window_do(webview: Webview, act: Act) -> Result<(), String> {
    native::act(&webview.window(), act).map_err(|e| e.to_string())
}
