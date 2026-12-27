//! There is no view of a page on this system yet. A page that wants one hears so.

use super::rules::State;
use super::{Act, Answer, Event, Key};
use std::convert::Infallible;
use std::path::PathBuf;
use tauri::Webview;
use tauri::ipc::Channel;

/// Nobody can make one.
#[derive(Clone)]
pub struct View(Infallible);

impl View {
    pub fn state(&self) -> &State {
        match self.0 {}
    }

    pub fn act(&self, _: Act) -> Answer<()> {
        match self.0 {}
    }

    pub fn close(&self) -> Answer<()> {
        match self.0 {}
    }

    pub fn moved(&self) {
        match self.0 {}
    }
}

pub fn rest() {}

pub async fn make(_: Key, _: Webview, _outside: bool, _: Channel<Event>, _: PathBuf) -> Answer<()> {
    Err(crate::NOT_YET.into())
}

pub async fn devtools(_: &Webview, _: Key, _method: String, _params: String) -> Answer<String> {
    Err(crate::NOT_YET.into())
}
