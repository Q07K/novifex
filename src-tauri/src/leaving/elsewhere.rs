//! Nothing hangs at the mouse on this system yet. The page knows that and shows its label instead, see `hangs` in src/host.js.

use super::Step;
use std::sync::mpsc::Receiver;
use tauri::Window;

pub fn hang(_: &Window, _: Receiver<Step>) -> Result<(), String> {
    Err(crate::NOT_YET.into())
}
