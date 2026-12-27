//! The browser inside the app: web views of their own, each laid over a part of one of our windows. What a page may do is
//! the same on every system and stands in `browser/rules.rs`. Only what shows a page is made for one system, which is
//! `browser/webview2.rs` on Windows. The others have none yet.
//!
//! They are not made with Tauri, because Tauri puts its own objects and its way to call commands into every
//! page it opens. The pages here come from anywhere, so they get none of that, and a data folder of their own.
//! The page of the app decides what to show and where, and speaks with the pages through the DevTools protocol.
//!
//! A page of this computer (localhost, 127.x, ::1) may hold work of the person, and a model may have written it. So it
//! reaches nothing outside before the person allows the host. Two things hold this up:
//!
//! 1. Such pages live in a browser of their own, apart from pages from outside. Its flags send every connection that does
//!    not stay on this computer to `gate.rs`, let it look up no names, and take away WebRTC, which would go around the
//!    gate. Nothing in a page can change that: it holds for its frames and workers, for WebSockets, and for hints to
//!    connect early. A page from outside, which is free to reach what is outside, cannot show one of this computer in a
//!    frame.
//! 2. Requests are also stopped one by one, view by view. That is how we know which page wanted what, and can ask.
//!
//! The other way round, a page from outside reaches neither this computer nor the network around it: not by script, in a
//! frame, by a redirect or with a name that leads here. Every connection of its browser goes to a gate of its own, which
//! looks at the address and not at the name. Only a host that the person opened there can be near, such as a router, and
//! only while its page is open. If the page itself wants to go to this computer, we ask, unless the tab has had that very
//! server before.
//!
//! What this does not do:
//! - An address of this computer in the network, its name there, or any other name that leads here counts as outside. We
//!   ask before we open it, but a page that opened under it is free like every page from outside. As long as it is open,
//!   other pages from outside can reach that host too.
//! - A tab goes back to a host that it has had without a question. While a page from outside sends its own tab to such a
//!   host that is near, it can reach that host as well. In other tabs it cannot.
//! - The gates cannot tell which view a connection belongs to. A WebSocket passes if any open page of this computer may
//!   reach the host.
//! - A yes is for a host, not for what is sent there: an allowed host can get everything that the page knows.
//! - WebRTC and WebTransport reach nobody, not even an allowed host. Two pages of this computer cannot speak through
//!   WebRTC either.
//! - A WebSocket in a shared worker, a service worker or a frame of another host of this computer is stopped too, but
//!   nobody hears of it.
//! - A form cannot be sent across the border. We stop it and say so, and what was filled in stays on the page.
//! - A server on this computer can pass on what a page gives it. It is a program like any other, and not held here.
//! - Hosts outside are reached directly, without the proxy that Windows may be set to.
//! - The WebRTC flag belongs to the engine of the browser, which Windows keeps new. If it ever changes there, WebRTC would
//!   work again, and with it a way out for small pieces of data.
//! - Whoever starts the app can change these flags with a variable of WebView2.

mod rules;
#[cfg(windows)]
#[path = "browser/webview2.rs"]
mod view;
#[cfg(not(windows))]
#[path = "browser/elsewhere.rs"]
mod view;

use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Webview, Window, WindowEvent};
use view::View;

type Answer<T> = Result<T, String>;
/// The label of our window, and the name its page gave to the view.
type Key = (String, String);

/// Physical pixels, counted from the corner of the window's content.
#[derive(Clone, Copy, Deserialize)]
pub struct Place {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Act {
    Go(String),
    /// The person said yes to the host of this address.
    Allow(String),
    Back,
    Forward,
    Reload,
    Stop,
    Show(Place),
    /// Out of sight. A page that is `awake` goes on working there, because the model uses it.
    Hide {
        awake: bool,
    },
    Focus {
        back: bool,
    },
    /// While the person picks elements, the arrow keys and Escape belong to our page.
    Pick(bool),
    /// The pointer of the model stands here, or nowhere.
    Point(Option<Point>),
    Close,
}

/// The pointer of the model.
#[derive(Deserialize)]
pub struct Point {
    /// The corner of the picture, in physical pixels from the corner of the page.
    pub x: i32,
    pub y: i32,
    /// Only if it is another one than before.
    pub picture: Option<Picture>,
}

#[derive(Deserialize)]
pub struct Picture {
    pub width: i32,
    pub height: i32,
    /// Blue, green, red and how solid it is, line by line. The colours are already weakened by the last one.
    pub pixels: Vec<u8>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    At {
        url: String,
        title: String,
        loading: bool,
        /// The address that is on its way, or "". Until something comes from there, the page before stays open.
        next: String,
        /// Another number means that another page is open.
        document: u64,
        back: bool,
        forward: bool,
        /// Why there is nothing to see: a COREWEBVIEW2_WEB_ERROR_STATUS.
        failed: Option<i32>,
    },
    /// It may go there, but only a view of the other kind can show it: pages of this computer and pages from outside do
    /// not share a browser.
    Crosses {
        url: String,
    },
    /// An address outside this computer that nobody allowed. Without `page` it is only a part of a page. With `form` it
    /// was to get what somebody filled in. Then it may also be one that only a view of the other kind can show.
    Blocked {
        url: String,
        page: bool,
        form: bool,
    },
    /// The page wanted to save a file.
    Download,
    Devtools {
        method: String,
        params: String,
    },
    Key(&'static str),
    /// The Tab key left the page at its end or, going back, at its start.
    Left {
        back: bool,
    },
    /// The program behind the page ended.
    Gone,
}

// The views belong to the main thread, where the windows live.
thread_local! {
    static VIEWS: RefCell<HashMap<Key, View>> = RefCell::default();
}

/// Logins and stored data of the pages, apart from those of the app and of the person's own browser.
fn data_folder(app: &AppHandle) -> Answer<PathBuf> {
    Ok(crate::places::data_folder(app)?.join("browser"))
}

fn find(key: &Key) -> Answer<View> {
    // A copy, because a call to the view can come back here before it ends.
    VIEWS
        .with_borrow(|views| views.get(key).cloned())
        .ok_or_else(|| "This page is closed.".into())
}

fn key(webview: &Webview, id: String) -> Key {
    (webview.window().label().to_string(), id)
}

/// Makes an empty view that nobody sees yet, for pages from `outside` or for those of this computer. It takes the place
/// of one that has the same name. `see` gets its events.
#[tauri::command]
pub async fn browser_new(
    webview: Webview,
    id: String,
    outside: bool,
    see: Channel<Event>,
) -> Answer<()> {
    let folder = data_folder(webview.app_handle())?;
    view::make(key(&webview, id), webview, outside, see, folder).await
}

/// Not `async`, so that it runs on the main thread, and in the order of the calls.
#[tauri::command]
pub fn browser_do(webview: Webview, id: String, act: Act) -> Answer<()> {
    let key = key(&webview, id);
    let view = find(&key)?;
    if !matches!(act, Act::Close) {
        return view.act(act);
    }
    VIEWS.with_borrow_mut(|views| views.remove(&key));
    let closed = view.act(act);
    view::rest();
    closed
}

/// One call of the DevTools protocol. Both `params` and the answer are JSON.
#[tauri::command]
pub async fn browser_devtools(
    webview: Webview,
    id: String,
    method: String,
    params: String,
) -> Answer<String> {
    view::devtools(&webview, key(&webview, id), method, params).await
}

/// Closes what an earlier page of this window left open, for example after it was loaded again.
#[tauri::command]
pub fn browser_clear(webview: Webview) {
    close_all(&webview.window());
}

fn close_all(window: &Window) {
    let gone: Vec<View> = VIEWS.with_borrow_mut(|views| {
        views
            .extract_if(|(label, _), _| label == window.label())
            .map(|(_, view)| view)
            .collect()
    });
    for view in gone {
        let _ = view.close();
    }
    view::rest();
}

pub fn on_event(window: &Window, event: &WindowEvent) {
    match event {
        WindowEvent::Destroyed => close_all(window),
        // Lists and other small windows of the pages open in the right place only if they know this.
        WindowEvent::Moved(_) => VIEWS.with_borrow(|views| {
            for (_, view) in views
                .iter()
                .filter(|((label, _), _)| label == window.label())
            {
                view.moved();
            }
        }),
        _ => {}
    }
}

/// Where programs that show web pages usually listen while somebody builds them.
const USUAL_PORTS: [std::ops::RangeInclusive<u16>; 14] = [
    1313..=1313,
    1420..=1430,
    3000..=3010,
    4000..=4003,
    4173..=4176,
    4200..=4202,
    4321..=4323,
    5000..=5001,
    5173..=5183,
    6006..=6007,
    8000..=8010,
    8080..=8090,
    8787..=8788,
    8888..=8889,
];

#[derive(Serialize)]
pub struct Ready {
    url: String,
    title: String,
}

/// Addresses of this computer that answer with a page: the usual ones, and `ports`.
#[tauri::command]
pub async fn browser_ready(ports: Vec<u16>) -> Vec<Ready> {
    let ports: BTreeSet<u16> = USUAL_PORTS.into_iter().flatten().chain(ports).collect();
    let asked: Vec<_> = ports
        .into_iter()
        .map(|port| tauri::async_runtime::spawn_blocking(move || ready(port)))
        .collect();
    let mut found = Vec::new();
    for answer in asked {
        found.extend(answer.await.ok().flatten());
    }
    found
}

fn ready(port: u16) -> Option<Ready> {
    // Some programs listen on only one of the two addresses that "localhost" stands for.
    let answer = [
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(Ipv6Addr::LOCALHOST),
    ]
    .into_iter()
    .find_map(|address| first_page(SocketAddr::new(address, port)))?;
    Some(Ready {
        url: format!("http://localhost:{port}/"),
        title: title(&answer),
    })
}

/// The start of what a server says about "/", if it is a web page.
fn first_page(address: SocketAddr) -> Option<String> {
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_millis(200)).ok()?;
    stream
        .set_read_timeout(Some(Duration::from_millis(1500)))
        .ok()?;
    let port = address.port();
    let request = format!(
        "GET / HTTP/1.1\r\nHost: localhost:{port}\r\nAccept: text/html\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).ok()?;
    let mut answer = Vec::new();
    // Servers that keep the connection open end this with the time limit. What came until then is enough.
    let _ = stream.take(32 * 1024).read_to_end(&mut answer);
    let answer = String::from_utf8_lossy(&answer).into_owned();
    let head = answer.split("\r\n\r\n").next()?.to_ascii_lowercase();
    let is_page = head.lines().any(|line| {
        line.strip_prefix("content-type:")
            .is_some_and(|kind| kind.trim().starts_with("text/html"))
    });
    // "/" may only send people on to the real start page.
    let moved = head.starts_with("http/1.") && head.contains("\r\nlocation:");
    (is_page || moved).then_some(answer)
}

fn title(answer: &str) -> String {
    let inside = answer
        .split_once("<title>")
        .and_then(|(_, rest)| rest.split_once("</title>"));
    inside
        .map_or("", |(title, _)| title.trim())
        .chars()
        .take(80)
        .collect()
}
