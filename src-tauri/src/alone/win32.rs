//! On Windows, the bell is an event with the name of the folder, which the system keeps until the last program that holds it
//! is gone. Somebody has answered when it is turned off again.

use super::{PAUSE, Start};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, ResetEvent, SetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

pub struct Bell(OwnedHandle);

impl Bell {
    /// The bell with this name, and whether another program has it already.
    fn get(name: &str) -> Option<(Self, bool)> {
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: the name ends with a zero and lives through the call; the handle is checked before it is owned.
        let (raw, known) = unsafe {
            let raw = CreateEventW(std::ptr::null(), 1, 0, name.as_ptr());
            (raw, GetLastError() == ERROR_ALREADY_EXISTS)
        };
        if raw.is_null() {
            return None;
        }
        // SAFETY: `raw` was just created and nobody else owns it.
        Some((Self(unsafe { OwnedHandle::from_raw_handle(raw) }), known))
    }

    fn rings(&self, wait: u32) -> bool {
        // SAFETY: we hold the handle.
        unsafe { WaitForSingleObject(self.0.as_raw_handle(), wait) == WAIT_OBJECT_0 }
    }

    /// Calls `come` whenever another program rings, until it says that it could. No pass is needed here.
    pub fn answer(self, come: impl Fn(Option<String>) -> bool + Send + 'static) {
        std::thread::spawn(move || {
            while self.rings(INFINITE) {
                if come(None) {
                    // SAFETY: we hold the handle.
                    unsafe { ResetEvent(self.0.as_raw_handle()) };
                } else {
                    std::thread::sleep(PAUSE);
                }
            }
        });
    }
}

/// One name for a folder, however it is written. The name may not hold a path, because `\` has a meaning in it.
fn name_of(folder: &Path) -> String {
    let _ = std::fs::create_dir_all(folder);
    let folder = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.into());
    let mut hasher = DefaultHasher::new();
    folder.to_string_lossy().to_lowercase().hash(&mut hasher);
    format!("Local\\novifex-{:016x}", hasher.finish())
}

pub fn start(folder: &Path, patience: Option<Duration>) -> Option<Start> {
    let name = name_of(folder);
    let since = Instant::now();
    let mut rang = false;
    loop {
        let Some((bell, known)) = Bell::get(&name) else {
            return Some(Start::Go(None));
        };
        if !known {
            return Some(Start::Go(Some(bell)));
        }
        if rang && !bell.rings(0) {
            return Some(Start::Leave);
        }
        if patience.is_some_and(|patience| since.elapsed() > patience) {
            return None;
        }
        // The person has just started this program, so only this one can let the other come to the front.
        // SAFETY: both take no memory of ours, and we hold the handle.
        unsafe {
            AllowSetForegroundWindow(ASFW_ANY);
            SetEvent(bell.0.as_raw_handle());
        }
        rang = true;
        // Without it, nobody would notice that the other one is gone.
        drop(bell);
        std::thread::sleep(PAUSE);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{folder, go};
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    const SHORT: Duration = Duration::from_secs(3);

    #[test]
    fn the_second_start_calls_the_first_and_ends() {
        let folder = folder("two");
        let calls = Arc::new(AtomicU32::new(0));
        let heard = Arc::clone(&calls);
        // The first time, its window is still closing.
        go(&folder).answer(move |_| heard.fetch_add(1, Ordering::SeqCst) > 0);
        let spelled = folder.to_string_lossy().to_uppercase().replace('\\', "/") + "/";
        assert!(matches!(
            start(spelled.as_ref(), Some(SHORT)),
            Some(Start::Leave)
        ));
        // It may ring once more in the moment between the answer and the silence. The window then comes to the front again.
        assert!([2, 3].contains(&calls.load(Ordering::SeqCst)));
        // Another folder is another app.
        go(&super::super::tests::folder("other"));
        for name in ["two", "other"] {
            let _ = std::fs::remove_dir(super::super::tests::folder(name));
        }
    }
}
