//! Tabs on their way out of a window. The window that they are going to be hangs at the mouse, half as large, and grows to
//! its place when they are let go. It is only a picture: the real window opens below it, and the picture goes as soon as
//! that one shows its page. It takes neither the mouse nor the keyboard.
//!
//! A thread of its own moves it, because the page and the thread of the windows are busy with the new window just when the
//! picture should grow.

#[cfg(windows)]
#[path = "leaving/win32.rs"]
mod native;
#[cfg(not(windows))]
#[path = "leaving/elsewhere.rs"]
mod native;

use crate::places;
use crate::windows::Place;
use serde::Deserialize;
use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager, State, Webview, Window, WindowEvent};

/// How large it is at the mouse, and how large it begins.
const HALF: f64 = 0.5;
const BEGINS: f64 = 0.3;
/// Its edge at the mouse, in pixels of a page. A window of ours has one pixel of the screen.
const EDGE: f64 = 2.0;
/// Where the mouse holds the new window, in pixels of its page. The same as in src/layout/travel.js.
const GRIP: (f64, f64) = (80.0, 20.0);
/// Where the middle of its sign is, as a part of its height.
const SIGN: f64 = 0.54;
/// "duration-normal" in design/tokens.json.
const TIME: Duration = Duration::from_millis(200);
/// The page says when it is over. Without a word, nothing may stay on the screen: this long after the button came up, and
/// this long after the picture grew. The page waits 9 seconds for a new window.
const QUIET: Duration = Duration::from_secs(1);
const LONGEST: Duration = Duration::from_secs(12);
/// Of one side, in pixels. Only something strange is larger.
const LARGEST: i32 = 8192;

/// What the page tells about the picture. The pixels follow behind it.
#[derive(Deserialize)]
struct About {
    /// Of the picture, in pixels of the screen of the page.
    width: i32,
    height: i32,
    /// The same in pixels of a page.
    room: (f64, f64),
    /// How high the part with the tabs is, which lies over the page. It is as wide as the picture.
    row: i32,
    /// The words on it.
    sign: (i32, i32),
    /// Where the page of the tab lies in its window. A chat from the list has none.
    pane: Option<Area>,
    /// How high the bar at the top of that page is.
    head: i32,
    /// Which part of that page stays in sight in a window of another size: 0 is the left or the upper end, 1 the right or the lower one.
    hold: (f64, f64),
    /// Where the page of the tab begins in the picture.
    bar: i32,
    /// What lies on its left, on its right and below it, with its edge.
    around: i32,
    /// Red, green and blue: of an empty page, of the edge at the mouse and of that of a window.
    ground: (u8, u8, u8),
    edge: (u8, u8, u8),
    line: (u8, u8, u8),
    /// The person wants less motion.
    still: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
struct Area {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    /// Another window of ours is under the mouse and shows itself where the tabs would go.
    Away(bool),
    /// The tabs were let go, and the new window opens here.
    Grow(Place),
    End,
}

/// What the thread of the picture hears.
enum Step {
    /// Show it, and answer whether that works.
    Show(Box<Drawn>, Sender<Result<(), String>>),
    Do(Order),
}

/// What the page has drawn.
struct Drawn {
    about: About,
    row: Vec<u8>,
    sign: Vec<u8>,
}

/// The window where the tabs come from, and the way to the thread.
#[derive(Default)]
pub struct Leaving(Mutex<Option<(String, Sender<Step>)>>);

impl Leaving {
    /// Without a sender, the picture goes by itself.
    fn end(&self, label: &str) {
        let mut held = self.0.lock().expect("nothing panics while it holds this");
        held.take_if(|(from, _)| from == label);
    }

    fn tell(&self, label: &str, step: Step) {
        let held = self.0.lock().expect("nothing panics while it holds this");
        if let Some((_, steps)) = held.as_ref().filter(|(from, _)| from == label) {
            // It may be over already.
            let _ = steps.send(step);
        }
    }
}

/// Takes a picture of the window as it is now. The page asks for it when tabs begin to move, before it hides a page of the browser
/// for that. Most of them never leave the window. Then the picture is not used.
#[tauri::command]
pub async fn leaving_take(webview: Webview, leaving: State<'_, Leaving>) -> Result<(), String> {
    let window = webview.window();
    let (step, steps) = channel();
    *leaving
        .0
        .lock()
        .expect("nothing panics while it holds this") = Some((window.label().into(), step));
    native::hang(&window, steps)
}

/// Shows the picture at the mouse. The bytes are the length of `About`, `About` itself, and red, green, blue and how solid it is
/// for every pixel of the row and then of the sign.
#[tauri::command]
pub async fn leaving_show(
    webview: Webview,
    leaving: State<'_, Leaving>,
    request: Request<'_>,
) -> Result<(), String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("This is not a picture.".into());
    };
    let (about, row, sign) = parts(bytes).ok_or("This is not a picture.")?;
    let drawn = Drawn {
        row: row.to_vec(),
        sign: sign.to_vec(),
        about,
    };
    let (tell, shown) = channel();
    leaving.tell(webview.window().label(), Step::Show(drawn.into(), tell));
    shown.recv().map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn leaving_do(app: AppHandle, webview: Webview, leaving: State<Leaving>, order: Order) {
    let order = match order {
        Order::Grow(place) => Order::Grow(places::fit(place, &places::screens(&app))),
        order => order,
    };
    leaving.tell(webview.window().label(), Step::Do(order));
}

/// Nobody is left who could end it.
pub fn on_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::Destroyed = event {
        window.state::<Leaving>().end(window.label());
    }
}

/// The page loads again.
pub fn on_load(webview: &Webview) {
    webview.state::<Leaving>().end(webview.window().label());
}

fn parts(bytes: &[u8]) -> Option<(About, &[u8], &[u8])> {
    let (length, rest) = bytes.split_first_chunk::<4>()?;
    let (about, pixels) = rest.split_at_checked(u32::from_le_bytes(*length) as usize)?;
    let about: About = serde_json::from_slice(about).ok()?;
    let sides = 1..=LARGEST;
    let all = [
        about.width,
        about.height,
        about.row,
        about.sign.0,
        about.sign.1,
    ];
    if !all.iter().all(|side| sides.contains(side)) || about.row > about.height {
        return None;
    }
    let size = |width: i32, height: i32| width as usize * height as usize * 4;
    let (row, sign) = pixels.split_at_checked(size(about.width, about.row))?;
    (sign.len() == size(about.sign.0, about.sign.1)).then_some((about, row, sign))
}

/// What of the page of the tab is in the picture, and where. The new window has another size, so the two halves of the bar go to the
/// sides, and below it stays what the page holds on to.
fn cut(pane: Area, head: i32, hold: (f64, f64), width: i32, height: i32) -> [(Area, i32, i32); 3] {
    let head = head.min(pane.height).min(height);
    let wide = pane.width.min(width);
    let high = (pane.height - head).min(height - head);
    let part = |room: i32, hold: f64| (f64::from(room) * hold).round() as i32;
    let x = part(width - wide, hold.0);
    let half = wide / 2;
    let bar = |x, width| Area {
        x,
        width,
        height: head,
        ..pane
    };
    let page = Area {
        x: pane.x + part(pane.width - wide, hold.0),
        y: pane.y + head + part(pane.height - head - high, hold.1),
        width: wide,
        height: high,
    };
    [
        (bar(pane.x, half), x, 0),
        (
            bar(pane.x + pane.width - (wide - half), wide - half),
            x + half,
            0,
        ),
        (page, x, head + part(height - head - high, hold.1)),
    ]
}

/// "ease-out" in design/tokens.json: cubic-bezier(0.2, 0, 0, 1).
fn ease(time: f64) -> f64 {
    let time = time.clamp(0.0, 1.0);
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..20 {
        let s: f64 = (low + high) / 2.0;
        let x = 0.6 * s * (1.0 - s).powi(2) + s.powi(3);
        if x < time { low = s } else { high = s }
    }
    let s = (low + high) / 2.0;
    3.0 * s.powi(2) * (1.0 - s) + s.powi(3)
}

/// Left, top, width and height, in physical pixels.
type Rect = [f64; 4];

fn between(from: Rect, to: Rect, part: f64) -> Rect {
    std::array::from_fn(|n| from[n] + (to[n] - from[n]) * part)
}

/// At the mouse, so large. The mouse holds it where it will hold the new window.
fn at_mouse(mouse: (i32, i32), room: (f64, f64), scale: f64, size: f64) -> Rect {
    let one = scale * size;
    [
        f64::from(mouse.0) - GRIP.0 * one,
        f64::from(mouse.1) - GRIP.1 * one,
        room.0 * one,
        room.1 * one,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(about: &str, pixels: usize) -> Vec<u8> {
        let mut all = (about.len() as u32).to_le_bytes().to_vec();
        all.extend(about.as_bytes());
        all.extend(std::iter::repeat_n(7, pixels));
        all
    }

    fn about(width: i32) -> String {
        serde_json::json!({
            "width": width, "height": 10, "room": [4, 10], "row": 2, "sign": [3, 1], "pane": null, "head": 1, "hold": [0, 1], "bar": 1, "around": 1,
            "ground": [1, 2, 3], "edge": [1, 2, 3], "line": [1, 2, 3], "still": false,
        })
        .to_string()
    }

    #[test]
    fn takes_only_pictures_with_all_their_pixels() {
        let good = bytes(&about(4), 4 * 2 * 4 + 3 * 4);
        let (_, row, sign) = parts(&good).unwrap();
        assert_eq!((row.len(), sign.len()), (32, 12));
        for bad in [
            bytes(&about(4), 43),
            bytes(&about(4), 45),
            bytes(&about(0), 12),
            bytes(&about(LARGEST + 1), 12),
            bytes("{}", 44),
            vec![255; 3],
            vec![255; 8],
        ] {
            assert!(parts(&bad).is_none());
        }
    }

    #[test]
    fn keeps_both_ends_of_the_bar_and_what_the_page_holds_on_to() {
        let area = |x, y, width, height| Area {
            x,
            y,
            width,
            height,
        };
        // A chat holds on to its middle and its lower end.
        assert_eq!(
            cut(area(100, 40, 1400, 960), 48, (0.5, 1.0), 1200, 860),
            [
                (area(100, 40, 600, 48), 0, 0),
                (area(900, 40, 600, 48), 600, 0),
                (area(200, 188, 1200, 812), 0, 48),
            ]
        );
        // A terminal begins at the upper left.
        assert_eq!(
            cut(area(100, 40, 1400, 960), 48, (0.0, 0.0), 1200, 860)[2],
            (area(100, 88, 1200, 812), 0, 48)
        );
        assert_eq!(
            cut(area(100, 40, 400, 300), 48, (0.5, 1.0), 560, 440),
            [
                (area(100, 40, 200, 48), 80, 0),
                (area(300, 40, 200, 48), 280, 0),
                (area(100, 88, 400, 252), 80, 188),
            ]
        );
    }

    #[test]
    fn slows_down_towards_the_end() {
        assert!(ease(0.0) < 0.001 && ease(1.0) > 0.999);
        assert!(ease(0.5) > 0.8);
        let steps: Vec<_> = (0..=50).map(|n| ease(f64::from(n) / 50.0)).collect();
        assert!(steps.is_sorted());
    }
}
