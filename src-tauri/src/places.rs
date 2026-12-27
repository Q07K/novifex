//! Where the windows are and what they show, in a small file of the app, so that they come back at the next start.

use crate::windows::{OURS, Place};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Webview, Window, WindowEvent};

/// A window that is moved tells its place many times a second.
const PAUSE: Duration = Duration::from_secs(1);
/// There is no order to end the whole app. Whoever closes one window after the other wants all of them back.
const LEAVING: Duration = Duration::from_secs(10);
/// Height of the row of tabs, which is the title bar, in physical pixels, about.
const BAR: i32 = 40;

/// A window as it is written into the file.
#[derive(Clone, Serialize, Deserialize)]
pub struct Kept {
    /// What comes after index.html. It is empty for the first window, which knows by itself what it had open.
    pub page: String,
    #[serde(flatten)]
    pub place: Option<Place>,
    #[serde(skip)]
    label: String,
    /// When it was closed.
    #[serde(skip)]
    gone: Option<Instant>,
}

#[derive(Default)]
struct Known {
    windows: Vec<Kept>,
    /// Someone waits to write the file.
    waiting: bool,
}

#[derive(Default)]
pub struct Places(Mutex<Known>);

impl Places {
    fn lock(&self) -> MutexGuard<'_, Known> {
        self.0.lock().expect("nothing panics while it holds this")
    }
}

/// The folder of the app for this computer.
pub fn data_folder(app: &AppHandle) -> Result<PathBuf, String> {
    match std::env::var_os("NOVIFEX_HOME").filter(|home| !home.is_empty()) {
        Some(home) => Ok(home.into()),
        None => app.path().app_local_data_dir().map_err(|e| e.to_string()),
    }
}

/// The windows of the last time. A file that is missing or broken is as good as none.
pub fn read(app: &AppHandle) -> Vec<Kept> {
    let text = data_folder(app)
        .and_then(|folder| std::fs::read(folder.join("windows.json")).map_err(|e| e.to_string()));
    serde_json::from_slice(&text.unwrap_or_default()).unwrap_or_default()
}

/// Without its windows, the app still works. So nobody hears of it if this fails.
fn write(app: &AppHandle) {
    let places = app.state::<Places>();
    let mut known = places.lock();
    known
        .windows
        .retain(|w| w.page.is_empty() || w.gone.is_none_or(|gone| gone.elapsed() < LEAVING));
    let kept = serde_json::to_vec_pretty(&known.windows).unwrap_or_default();
    if let Ok(folder) = data_folder(app) {
        let fresh = folder.join("windows.json.new");
        let _ = std::fs::create_dir_all(&folder);
        let _ = std::fs::write(&fresh, kept)
            .and_then(|()| std::fs::rename(&fresh, folder.join("windows.json")));
    }
}

/// Reads where a window is now. While it is maximised or minimised, its place is the one that it goes back to.
fn look(window: &Window) {
    let place = || {
        let maximized = window.is_maximized()?;
        let (at, size) = (window.outer_position()?, window.inner_size()?);
        let normal = !maximized && !window.is_minimized()?;
        tauri::Result::Ok((maximized, normal.then_some((at, size))))
    };
    let Ok((maximized, now)) = place() else {
        return;
    };
    let places = window.state::<Places>();
    let mut known = places.lock();
    let Some(kept) = known.windows.iter_mut().find(|w| w.label == window.label()) else {
        return;
    };
    if let Some((at, size)) = now {
        kept.place = Some(Place {
            x: at.x,
            y: at.y,
            width: size.width,
            height: size.height,
            maximized,
        });
    } else if let Some(place) = &mut kept.place {
        // A window in the taskbar says that it is not maximised.
        place.maximized |= maximized;
    }
}

/// Looks at every window after a while and writes the file.
fn write_soon(app: &AppHandle, time: Duration) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(time);
        app.state::<Places>().lock().waiting = false;
        // The app may go on without a window until files are back. Then all that closed one after the other belong together.
        if !app.windows().keys().any(|label| label.starts_with(OURS)) {
            return;
        }
        app.windows().values().for_each(look);
        write(&app);
    });
}

/// The label of the first window and its place. It may be closed.
pub fn first(app: &AppHandle) -> (String, Option<Place>) {
    let places = app.state::<Places>();
    let known = places.lock();
    let first = known.windows.iter().find(|w| w.page.is_empty());
    first.map_or_else(Default::default, |w| (w.label.clone(), w.place))
}

/// From now on this window is kept.
pub fn add(window: &Window, page: &str) {
    let places = window.state::<Places>();
    let mut known = places.lock();
    // The first window was opened again.
    known
        .windows
        .retain(|w| !(page.is_empty() && w.page.is_empty()));
    known.windows.push(Kept {
        page: page.into(),
        place: None,
        label: window.label().into(),
        gone: None,
    });
    drop(known);
    look(window);
}

/// The window shows something else now. An empty `page` means that it is of no use any more. The first window has none.
#[tauri::command]
pub fn keep_page(webview: Webview, places: tauri::State<Places>, page: String) {
    let label = webview.window().label().to_owned();
    let mut known = places.lock();
    if page.starts_with('?') {
        if let Some(kept) = known.windows.iter_mut().find(|w| w.label == label)
            && !kept.page.is_empty()
        {
            kept.page = page;
        }
    } else {
        known
            .windows
            .retain(|w| w.label != label || w.page.is_empty());
    }
    drop(known);
    write(webview.app_handle());
}

pub fn on_event(window: &Window, event: &WindowEvent) {
    if !window.label().starts_with(OURS) {
        return;
    }
    let app = window.app_handle();
    match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            let places = window.state::<Places>();
            if !std::mem::replace(&mut places.lock().waiting, true) {
                write_soon(app, PAUSE);
            }
        }
        WindowEvent::CloseRequested { .. } => look(window),
        WindowEvent::Destroyed => {
            for kept in &mut window.state::<Places>().lock().windows {
                if kept.label == window.label() {
                    kept.gone = Some(Instant::now());
                }
            }
            write(app);
            write_soon(app, LEAVING);
        }
        _ => {}
    }
}

/// The parts of the screens that windows may use. The main one is the first.
pub fn screens(app: &AppHandle) -> Vec<Place> {
    let main = app.primary_monitor().ok().flatten();
    let all = app.available_monitors().unwrap_or_default();
    main.iter()
        .chain(&all)
        .map(|screen| {
            let area = screen.work_area();
            Place {
                x: area.position.x,
                y: area.position.y,
                width: area.size.width,
                height: area.size.height,
                maximized: false,
            }
        })
        .collect()
}

/// A place that a person can reach on the screens that exist now. The screen where it was may be gone or smaller.
pub fn fit(place: Place, screens: &[Place]) -> Place {
    let (middle, bar) = (place.x + place.width as i32 / 2, place.y + BAR / 2);
    let holds = |screen: &&Place| {
        (screen.x..screen.x + screen.width as i32).contains(&middle)
            && (screen.y..screen.y + screen.height as i32 - BAR).contains(&bar)
    };
    let found = screens.iter().find(holds);
    let Some(screen) = found.or(screens.first()) else {
        return place;
    };
    let (width, height) = (
        place.width.min(screen.width),
        place.height.min(screen.height),
    );
    if found.is_some() && (width, height) == (place.width, place.height) {
        return place;
    }
    let inside = |at: i32, from: i32, room: u32| at.clamp(from, from + room as i32);
    Place {
        x: inside(place.x, screen.x, screen.width - width),
        y: inside(place.y, screen.y, screen.height - height),
        width,
        height,
        ..place
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, y: i32, width: u32, height: u32) -> Place {
        Place {
            x,
            y,
            width,
            height,
            maximized: false,
        }
    }

    #[test]
    fn stays_where_it_can_be_reached() {
        let screens = [at(0, 0, 1920, 1040), at(-1920, -200, 1920, 1040)];
        for place in [
            at(100, 100, 1200, 800),
            // One half of the screen. The shadow around a window counts, so it begins outside.
            at(-7, 0, 960, 1040),
            at(-1500, -100, 800, 600),
            // On both screens, and with its end below them.
            at(-300, 400, 1200, 800),
        ] {
            assert_eq!(fit(place, &screens), place);
        }
    }

    #[test]
    fn comes_to_a_screen_that_exists() {
        let screens = [at(0, 0, 1920, 1040)];
        assert_eq!(fit(at(-1500, -100, 800, 600), &screens), at(0, 0, 800, 600));
        assert_eq!(
            fit(at(2500, 1300, 800, 600), &screens),
            at(1120, 440, 800, 600)
        );
        // Its tabs would be under the taskbar.
        assert_eq!(
            fit(at(100, 1030, 800, 600), &screens),
            at(100, 440, 800, 600)
        );
        // From a larger screen.
        assert_eq!(
            fit(at(400, 200, 3000, 1800), &screens),
            at(0, 0, 1920, 1040)
        );
        assert_eq!(fit(at(5, 5, 100, 100), &[]), at(5, 5, 100, 100));
    }

    #[test]
    fn the_file_can_be_read_again() {
        let text = r#"[
            { "page": "", "x": 1, "y": -2, "width": 900, "height": 700, "maximized": true },
            { "page": "?at=x" }
        ]"#;
        let kept: Vec<Kept> = serde_json::from_str(text).unwrap();
        let place = kept[0].place.unwrap();
        assert!(place.maximized);
        assert_eq!((place.x, place.y), (1, -2));
        assert!(kept[1].place.is_none());
        let again = serde_json::to_string(&kept).unwrap();
        assert_eq!(
            again,
            r#"[{"page":"","x":1,"y":-2,"width":900,"height":700,"maximized":true},{"page":"?at=x"}]"#
        );
    }
}
