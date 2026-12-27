//! The windows of the app. Every window shows the same page; what comes after `?` says which part of it.

#[cfg(not(windows))]
#[path = "windows/elsewhere.rs"]
mod native;
#[cfg(windows)]
#[path = "windows/win32.rs"]
mod native;

pub use native::guard;
#[cfg(windows)]
pub use native::mouse;

use crate::engine::Engine;
use crate::{frame, places};
use native::{seen_at, show_quietly};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use tauri::webview::NewWindowResponse;
use tauri::window::Color;
use tauri::{
    AppHandle, Manager, State, Url, UserAttentionType, Webview, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, Window, WindowEvent,
};
/// Labels of windows that show our own page. Anything else, such as the page of the browser, may not give orders.
pub const OURS: &str = "app-";

/// Nothing in our windows needs the network: the pages come out of the program, and the engine does the rest. So their
/// browser finds no host at all and asks no proxy. Without this, it would connect to a host before it stops the page in
/// the preview that wants to go there, and the name of a host can already carry something out. The first two are what
/// Tauri would set. The third gives each page in a preview a program of its own. Without it all of them share one, and a
/// page in an endless loop stops the others.
///
/// Only WebView2 takes them. WebKit has nothing like it, so elsewhere only the rules of the page itself hold it back.
const FLAGS: &str = concat!(
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection ",
    "--autoplay-policy=no-user-gesture-required ",
    "--enable-features=IsolateSandboxedIframes:grouping/per-document ",
    r#"--no-proxy-server --host-resolver-rules="MAP * ~NOTFOUND""#
);

/// A page that hangs must not keep its window open.
const PATIENCE: Duration = Duration::from_secs(3);
/// A page that still saves gets more time, but not for ever.
const SAVING: Duration = Duration::from_secs(30);

/// The label of the window of a second start while the first program still lives.
const WAITING: &str = "waiting";

#[derive(Default)]
pub struct Windows {
    /// For the labels of windows and for the waits below. Each number is used once.
    count: AtomicU32,
    /// Windows that close when their time is over, by label. The number tells an older wait that it no longer counts.
    closing: Mutex<HashMap<String, u32>>,
}

impl Windows {
    fn closing(&self) -> MutexGuard<'_, HashMap<String, u32>> {
        self.closing
            .lock()
            .expect("nothing panics while it holds this")
    }
}

/// Asks a window to close, because the system has asked the whole app.
#[cfg(windows)]
fn close_one(app: &AppHandle) {
    let windows = app.windows();
    let mut ours = windows.values().filter(|w| w.label().starts_with(OURS));
    let first = windows.get(&places::first(app).0);
    // The first one may be closed while others are open. A second start has only the one in which it waits.
    let window = first.or_else(|| ours.next());
    if let Some(window) = window.or_else(|| windows.get(WAITING)) {
        let _ = window.close();
    }
}

/// Where Tauri serves the pages of the app from.
const HOME: (&str, &str) = if cfg!(windows) {
    ("http", "tauri.localhost")
} else {
    ("tauri", "localhost")
};

/// The windows show pages of the app only.
fn is_app_page(url: &Url) -> bool {
    (url.scheme(), url.host_str(), url.port()) == (HOME.0, Some(HOME.1), None)
}

/// Where to put a new window, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    /// The rest is then where it goes back to.
    #[serde(default)]
    pub maximized: bool,
}

/// Opens the windows of the last time.
pub fn open_all(app: &AppHandle) -> tauri::Result<()> {
    let kept = places::read(app);
    let (first, others): (Vec<_>, Vec<_>) = kept.into_iter().partition(|w| w.page.is_empty());
    let label = open(app, "", first.first().and_then(|w| w.place))?;
    for window in others.iter().filter(|w| w.page.starts_with('?')) {
        // The app is of use without it, too.
        let _ = open(app, &window.page, window.place);
    }
    if !others.is_empty() && asked_for().is_none() {
        app.get_webview_window(&label)
            .map_or(Ok(()), |w| w.set_focus())?;
    }
    Ok(())
}

pub fn open(app: &AppHandle, page: &str, place: Option<Place>) -> tauri::Result<String> {
    let number = app.state::<Windows>().count.fetch_add(1, Ordering::Relaxed);
    let label = format!("{OURS}{number}");
    let url = WebviewUrl::App(format!("index.html{page}").into());
    let window = WebviewWindowBuilder::new(app, &label, url)
        // Replaced by the page's own <title>. The smoke test relies on that to know the page loaded.
        .title("Starting")
        .on_document_title_changed(|window, title| {
            let _ = window.set_title(&title);
        })
        .inner_size(1200.0, 800.0)
        // The row of tabs is the title bar, see frame.rs. The shadow, the round corners and the edges stay.
        .decorations(false)
        .prevent_overflow()
        .min_inner_size(480.0, 400.0)
        .visible(false)
        // A window for tests must not take the keyboard away from the person.
        .focused(asked_for().is_none())
        .zoom_hotkeys_enabled(true)
        .additional_browser_args(FLAGS)
        // The page moves files around itself, for example into the message box.
        .disable_drag_drop_handler()
        .on_navigation(is_app_page)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()?;
    let place = place.map(|place| places::fit(place, &places::screens(app)));
    if let Some(place) = place {
        window.set_position(tauri::PhysicalPosition::new(place.x, place.y))?;
        window.set_size(tauri::PhysicalSize::new(place.width, place.height))?;
    } else if let Some((x, y)) = asked_for() {
        window.set_position(tauri::PhysicalPosition::new(x, y))?;
    }
    places::add(&window.as_ref().window(), page);
    // It can be resized already. But only this makes Tauri lay its upper edge over the page.
    window.set_resizable(true)?;
    frame::add(&window)?;
    native::set_up(&window)?;
    if asked_for().is_some() {
        show_quietly(&window)?;
        return Ok(label);
    }
    // The colour of the empty page, so that a dark screen does not flash white. "canvas" in design/tokens.json.
    let dark = matches!(window.theme(), Ok(tauri::Theme::Dark));
    let (r, g, b) = if dark {
        (0x17, 0x16, 0x14)
    } else {
        (0xfd, 0xfb, 0xfa)
    };
    window.set_background_color(Some(Color(r, g, b, 0xff)))?;
    if place.is_some_and(|place| place.maximized) {
        window.maximize()?;
    }
    window.show()?;
    Ok(label)
}

/// Tells the person that another program has to end first. The page needs no engine, and closing it ends this program.
pub fn wait(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let url = WebviewUrl::App("index.html?waiting".into());
    let window = WebviewWindowBuilder::new(app, WAITING, url)
        .title("Novifex")
        .inner_size(480.0, 340.0)
        .resizable(false)
        .visible(false)
        .focused(asked_for().is_none())
        .additional_browser_args(FLAGS)
        .on_navigation(is_app_page)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()?;
    if let Some((x, y)) = asked_for() {
        window.set_position(tauri::PhysicalPosition::new(x, y))?;
        show_quietly(&window)?;
    } else {
        window.show()?;
    }
    Ok(window)
}

/// The first window. It is opened again if only others are left.
fn first(app: &AppHandle) -> tauri::Result<String> {
    let (label, place) = places::first(app);
    if app.get_window(&label).is_some() {
        return Ok(label);
    }
    open(app, "", place)
}

/// Brings the first window to the front. Returns false while it closes: then the app may be about to end.
pub fn come(app: &AppHandle) -> tauri::Result<bool> {
    let label = first(app)?;
    if app.state::<Windows>().closing().contains_key(&label) {
        return Ok(false);
    }
    let Some(window) = app.get_webview_window(&label) else {
        return Ok(false);
    };
    raise(&window)?;
    Ok(true)
}

/// Shows the window in front, also when it was minimised.
fn raise(window: &WebviewWindow) -> tauri::Result<()> {
    if asked_for().is_some() {
        return show_quietly(window);
    }
    // This also waits for an answer, so an app that hangs does not say that it has come.
    if window.is_minimized()? {
        window.unminimize()?;
    }
    window.set_focus()
}

/// `NOVIFEX_AT=x,y` puts a window there that has no place yet. For tests on a second screen: no window takes the keyboard
/// then, so none is maximised either.
fn asked_for() -> Option<(i32, i32)> {
    let text = std::env::var("NOVIFEX_AT").ok()?;
    let (x, y) = text.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

pub fn on_event(window: &Window, event: &WindowEvent) {
    let label = window.label();
    match event {
        WindowEvent::Destroyed => {
            window.state::<Windows>().closing().remove(label);
            let engine = window.state::<Engine>();
            engine.forget(label);
            // Tabs can no longer go there.
            let line = serde_json::json!({ "window": { "gone": label } }).to_string();
            for other in window.app_handle().windows().keys() {
                let _ = engine.say_to(other, &line);
            }
        }
        // The page saves first, and may ask the person. Every way to close a window comes through here.
        WindowEvent::CloseRequested { api, .. } if label.starts_with(OURS) => {
            if window.state::<Windows>().closing().contains_key(label) {
                // It was asked before, and its time is running.
                return api.prevent_close();
            }
            let close = serde_json::json!({ "last": is_last(window) });
            let line = serde_json::json!({ "window": { "close": close } }).to_string();
            // Without a page there is nothing to save.
            if window.state::<Engine>().say_to(label, &line).is_ok() {
                api.prevent_close();
                close_after(window, PATIENCE);
            }
        }
        _ => {}
    }
}

/// Whether all work ends with this window. Those that are about to close do not count.
fn is_last(window: &Window) -> bool {
    let windows = window.app_handle().windows();
    let state = window.state::<Windows>();
    let closing = state.closing();
    let mut others = windows.keys().filter(|l| *l != window.label());
    !others.any(|l| l.starts_with(OURS) && !closing.contains_key(l))
}

/// Closes the window when this time is over, unless its page says something else before.
fn close_after(window: &Window, time: Duration) {
    let state = window.state::<Windows>();
    let turn = state.count.fetch_add(1, Ordering::Relaxed);
    state.closing().insert(window.label().into(), turn);
    let window = window.clone();
    std::thread::spawn(move || {
        std::thread::sleep(time);
        let now = window
            .state::<Windows>()
            .closing()
            .get(window.label())
            .copied();
        if now == Some(turn) {
            let _ = window.destroy();
        }
    });
}

/// The page has heard that its window should close: it is `saving`, or it stays until the person has decided.
#[tauri::command]
pub fn close_heard(webview: Webview, windows: State<Windows>, saving: bool) {
    let window = webview.window();
    if saving {
        close_after(&window, SAVING);
    } else {
        windows.closing().remove(window.label());
        // Nobody sees the question of a window in the taskbar.
        let whole = webview.app_handle().get_webview_window(window.label());
        if let Some(whole) = whole.filter(|w| w.is_minimized().unwrap_or(false)) {
            let _ = raise(&whole);
        }
    }
}

/// `page` starts with `?`, for example `?chat=abc`. Without one, it is the first window, which may be open already.
#[tauri::command]
pub async fn new_window(
    app: AppHandle,
    page: String,
    place: Option<Place>,
) -> Result<String, String> {
    let opened = match page.as_str() {
        "" => first(&app),
        page if page.starts_with('?') => open(&app, page, place),
        _ => return Err("Not a page of the app.".into()),
    };
    opened.map_err(|e| e.to_string())
}

/// Where the mouse is and what is under it, in physical pixels.
#[derive(serde::Serialize)]
pub struct Mouse {
    x: i32,
    y: i32,
    /// Physical pixels for each logical one on that screen.
    scale: f64,
    /// Another window of the app, if a person sees it under the mouse.
    window: Option<Under>,
}

#[derive(serde::Serialize)]
pub struct Under {
    label: String,
    /// The place of the mouse inside the page of that window.
    x: i32,
    y: i32,
}

/// Where a page says that the mouse is. Only for tests, which move none, see `asked_for`.
static TOLD: Mutex<(i32, i32)> = Mutex::new((0, 0));

fn told() -> Option<(i32, i32)> {
    asked_for().map(|_| *TOLD.lock().expect("nothing panics while it holds this"))
}

/// Looks for itself where the mouse is. The page only knows logical pixels, which are not reliable across screens
/// with different scales.
#[tauri::command]
pub fn window_at(webview: Webview, x: f64, y: f64) -> Result<Mouse, String> {
    let from = webview.window();
    if asked_for().is_some() {
        *TOLD.lock().expect("nothing panics while it holds this") = (x as i32, y as i32);
    }
    let (x, y) = match told() {
        Some(at) => at,
        None => {
            let at = from.cursor_position().map_err(|e| e.to_string())?;
            (at.x as i32, at.y as i32)
        }
    };
    let screen = from
        .monitor_from_point(x.into(), y.into())
        .map_err(|e| e.to_string())?;
    let seen = seen_at(x, y);
    let others = webview.app_handle().windows().into_values();
    let under = others
        .filter(|w| w.label().starts_with(OURS) && w.label() != from.label())
        .find(|w| seen(w));
    let window = under.and_then(|w| {
        let page = w.inner_position().ok()?;
        Some(Under {
            label: w.label().into(),
            x: x - page.x,
            y: y - page.y,
        })
    });
    Ok(Mouse {
        x,
        y,
        scale: screen.map_or(1.0, |s| s.scale_factor()),
        window,
    })
}

/// Gives a message to another window, for example a tab that was dropped there.
#[tauri::command]
pub fn pass_on(
    webview: Webview,
    engine: State<Engine>,
    to: String,
    message: String,
) -> Result<(), String> {
    let line =
        serde_json::json!({ "window": { "from": webview.window().label(), "message": message } });
    engine.say_to(&to, &line.to_string())
}

/// Does the same as the X of the window.
#[tauri::command]
pub fn close_window(webview: Webview) -> Result<(), String> {
    webview.window().close().map_err(|e| e.to_string())
}

/// The page is done with everything.
#[tauri::command]
pub fn close_now(webview: Webview) -> Result<(), String> {
    webview.window().destroy().map_err(|e| e.to_string())
}

/// Lets the button in the taskbar blink until the person looks.
#[tauri::command]
pub fn call_attention(webview: Webview) -> Result<(), String> {
    let window = webview.window();
    if window.is_focused().unwrap_or(false) {
        return Ok(());
    }
    window
        .request_user_attention(Some(UserAttentionType::Informational))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowed(url: &str) -> bool {
        is_app_page(&url.parse().unwrap())
    }

    #[test]
    fn stays_on_its_own_pages() {
        let home = format!("{}://{}", HOME.0, HOME.1);
        assert!(allowed(&format!("{home}/")));
        assert!(allowed(&format!("{home}/index.html#top")));
        for more in [".example.com/", "@example.com/", ":8080/"] {
            assert!(!allowed(&format!("{home}{more}")), "{more}");
        }
        for url in [
            "https://example.com/",
            "http://localhost/",
            "https://tauri.localhost/",
            "http://127.0.0.1/",
            "file:///C:/Windows/win.ini",
            "data:text/html,hi",
            "about:blank",
        ] {
            assert!(!allowed(url), "{url}");
        }
    }
}
