//! Ends the engine together with the app, even if the app crashes.

#[cfg(windows)]
#[path = "job/win32.rs"]
mod native;

#[cfg(windows)]
pub use native::Job;

/// Elsewhere there is nothing to do: the engine ends by itself when its input closes, and that happens with the app.
#[cfg(not(windows))]
pub struct Job;

#[cfg(not(windows))]
impl Job {
    pub fn around(_: &std::process::Child) -> Option<Self> {
        Some(Self)
    }
}
