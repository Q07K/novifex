//! What shows a page where the system has no view that can be laid over ours: a browser without a window draws it, our
//! page shows the pictures (see src/browser/drawn.js), and what the person does there comes back here.
//!
//! Each page has two sessions. `hands` is the one of our page, for the model and for picking elements. `guard` is ours
//! alone, and it stops what the page must not do. Nothing that is said to the other one can change that.

use super::pipe::{self, Browser, Message};
use super::rules::{self, HEARD, State};
use super::{Act, Answer, Event, Key, Place, VIEWS};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::Duration;
use tauri::async_runtime::{self, Mutex as Queue, Receiver, Sender, channel};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Url, Webview};

const NO_PROGRAM: &str =
    "Novifex needs Google Chrome, Chromium or Microsoft Edge to show pages. Install one of them.";
const CLOSED: &str = "This page is closed.";
/// The size of a page that nobody has seen yet.
const UNSEEN: Place = Place {
    x: 0,
    y: 0,
    width: 1280,
    height: 800,
    scale: 1.0,
};
/// How good a picture is, from 0 to 100.
const QUALITY: u8 = 85;
/// After so long without a change, the pictures begin anew, see `settle`.
const CALM: Duration = Duration::from_millis(250);

/// How long and how often we ask again where a page can go back to.
const MOMENT: Duration = Duration::from_millis(50);
const TRIES: u8 = 40;

/// The world of shown.js in a page, and what it calls to tell us something.
const WORLD: &str = "novifex-shown";
const SHOWN: &str = "novifexShown";
/// Where our own pages begin. No page can guess it, so all others that appear were opened by one.
static BIRTHPLACE: LazyLock<String> = LazyLock::new(|| {
    let number = RandomState::new().hash_one(0);
    format!("about:blank#{number:016x}")
});

#[derive(Clone)]
pub struct View {
    state: Rc<State>,
    page: Rc<Page>,
}

struct Page {
    /// No other view has the same, also not one before it under the same key.
    number: u64,
    browser: Arc<Browser>,
    /// Also the name of its main frame.
    target: String,
    hands: String,
    guard: String,
    /// The browser believes that each page has a window of its own, which can be put away.
    window: i64,
    pictures: Arc<Pictures>,
    now: RefCell<Now>,
    is_shown: Cell<bool>,
    is_awake: Cell<bool>,
    /// The width, height and scale it has, because giving it the same again costs a new layout.
    size: Cell<(i32, i32, f64)>,
    /// Counts what could have cost a picture, and whether somebody already waits for it to end.
    changes: Cell<u64>,
    settles: Cell<bool>,
    /// The model is at work, and only the person may choose files.
    keeps_files: Cell<bool>,
}

/// How things stand, as far as the browser has told.
#[derive(Default)]
struct Now {
    url: Option<Url>,
    title: String,
    /// The addresses it has been at, and the place of the open one.
    history: Vec<i64>,
    at: usize,
    /// The navigation that is on its way: the name that the browser gave it, and our number.
    loader: String,
    number: u64,
    /// Why it failed, as a number of `Event::At`.
    status: i32,
    /// Where the list came from that the person chooses from.
    list: Option<(String, i64)>,
}

// Pictures.

/// The newest picture of a page, until ours takes it. The browser makes the next ones only after that.
struct Pictures {
    browser: Arc<Browser>,
    guard: String,
    newest: Mutex<Option<(Vec<u8>, Value)>>,
    ring: Sender<()>,
    bell: Queue<Receiver<()>>,
    is_closed: AtomicBool,
}

impl Pictures {
    fn newest(&self) -> MutexGuard<'_, Option<(Vec<u8>, Value)>> {
        self.newest
            .lock()
            .expect("nothing panics while it holds this")
    }

    fn put(&self, params: &Value) {
        let Some(picture) = params["data"].as_str().and_then(bytes) else {
            return;
        };
        let before = self
            .newest()
            .replace((picture, params["sessionId"].clone()));
        // Nobody has looked at that one, and nobody will.
        if let Some((_, number)) = before {
            self.seen(&number);
        }
        let _ = self.ring.try_send(());
    }

    fn seen(&self, number: &Value) {
        let params = json!({ "sessionId": number });
        self.browser
            .tell(&self.guard, "Page.screencastFrameAck", &params);
    }

    /// Lets go of whoever waits for the next one, and with that of the browser.
    fn close(&self) {
        self.is_closed.store(true, Ordering::Relaxed);
        let _ = self.ring.try_send(());
    }

    async fn take(&self) -> Option<Vec<u8>> {
        let mut bell = self.bell.lock().await;
        loop {
            if self.is_closed.load(Ordering::Relaxed) {
                return None;
            }
            let newest = self.newest().take();
            if let Some((picture, number)) = newest {
                self.seen(&number);
                return Some(picture);
            }
            bell.recv().await?;
        }
    }
}

/// Reads base64.
fn bytes(text: &str) -> Option<Vec<u8>> {
    let mut all = Vec::with_capacity(text.len() / 4 * 3);
    let (mut held, mut bits) = (0_u32, 0);
    for sign in text.trim_end_matches('=').bytes() {
        let value = match sign {
            b'A'..=b'Z' => sign - b'A',
            b'a'..=b'z' => sign - b'a' + 26,
            b'0'..=b'9' => sign - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        held = held << 6 | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            #[expect(clippy::cast_possible_truncation, reason = "the rest came before")]
            all.push((held >> bits) as u8);
        }
    }
    Some(all)
}

/// Waits for the next picture of a page.
pub async fn picture(webview: &Webview, key: Key) -> Answer<Vec<u8>> {
    let pictures = on_main(webview.app_handle(), move || {
        find(&key).map(|view| Arc::clone(&view.page.pictures))
    })
    .await??;
    pictures.take().await.ok_or_else(|| CLOSED.into())
}

// What the browser says.

/// Where a session belongs.
#[derive(Clone)]
struct Route {
    app: AppHandle,
    key: Key,
    number: u64,
    who: Who,
    outside: bool,
    pictures: Arc<Pictures>,
}

#[derive(Clone, Copy, PartialEq)]
enum Who {
    Hands,
    Guard,
    /// Ours too, for a frame of the page that has a program of its own.
    Frame,
}

/// By the name of the session. No two browsers use the same.
static ROUTES: Mutex<Option<HashMap<String, Route>>> = Mutex::new(None);

fn routes<T>(work: impl FnOnce(&mut HashMap<String, Route>) -> T) -> T {
    let mut routes = ROUTES.lock().expect("nothing panics while it holds this");
    work(routes.get_or_insert_default())
}

/// What `guard` hears besides requests and pictures.
const TOLD: [&str; 10] = [
    "Fetch.requestPaused",
    "Inspector.targetCrashed",
    "Network.loadingFailed",
    "Page.downloadWillBegin",
    "Page.fileChooserOpened",
    "Page.frameNavigated",
    "Page.frameStartedNavigating",
    "Page.frameStoppedLoading",
    "Page.navigatedWithinDocument",
    "Page.windowOpen",
];

/// Runs on the thread that reads, so it never waits for anything.
fn hear(browser: &Arc<Browser>, message: Message) {
    let Message {
        session,
        method,
        params,
    } = message;
    if method == "Target.attachedToTarget" {
        return attached(browser, &session, &params);
    }
    if method == "Target.detachedFromTarget" {
        let gone = params["sessionId"].as_str().unwrap_or_default();
        routes(|all| all.remove(gone));
        return;
    }
    let Some(route) = routes(|all| all.get(&session).cloned()) else {
        return;
    };
    let passes = match route.who {
        Who::Hands => HEARD.contains(&method.as_str()),
        _ if method == "Page.screencastFrame" => return route.pictures.put(&params),
        _ if method == "Runtime.bindingCalled" => params["name"] == SHOWN,
        // Most of what fails is a part of a page, and there can be many.
        _ if method == "Network.loadingFailed" => params["type"] == "Document",
        _ => TOLD.contains(&method.as_str()),
    };
    if !passes {
        return;
    }
    let app = route.app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(view) = find_same(&route.key, route.number) {
            view.hear(route.who, session, &method, params);
        }
    });
}

/// Something new waits for us before it begins: a window, a frame or a worker.
fn attached(browser: &Arc<Browser>, session: &str, params: &Value) {
    let new = params["sessionId"].as_str().unwrap_or_default();
    let what = &params["targetInfo"];
    if session.is_empty() {
        let is_new = what["type"] == "page" && params["waitingForDebugger"] == true;
        if is_new && what["url"] != BIRTHPLACE.as_str() {
            // A page opened a window. The view itself goes there, so this one ends before it asks a server for anything.
            // It has to run for that, or the page would wait for it and hang.
            stop_requests(browser, new, "*", None);
            browser.tell(new, "Runtime.runIfWaitingForDebugger", &json!({}));
            let end = json!({ "targetId": what["targetId"] });
            browser.tell("", "Target.closeTarget", &end);
        } else {
            browser.tell(new, "Runtime.runIfWaitingForDebugger", &json!({}));
        }
        return;
    }
    let of_page = routes(|all| {
        let of_page = all.get(session)?.clone();
        let who = Who::Frame;
        let own = Route { who, ..of_page };
        all.insert(new.into(), own.clone());
        Some(own)
    });
    if let Some(route) = of_page
        && (what["type"] == "iframe" || what["type"] == "page")
    {
        for (method, params) in watch(route.outside) {
            browser.tell(new, method, &params);
        }
    }
    browser.tell(new, "Runtime.runIfWaitingForDebugger", &json!({}));
}

fn stop_requests(browser: &Browser, session: &str, url: &str, kind: Option<&str>) {
    let params = requests(url, kind);
    browser.tell(session, "Fetch.enable", &params);
}

fn requests(url: &str, kind: Option<&str>) -> Value {
    let mut pattern = json!({ "urlPattern": url });
    if let Some(kind) = kind {
        pattern["resourceType"] = kind.into();
    }
    json!({ "patterns": [pattern] })
}

/// New pages and workers wait until we have looked at them.
fn attach_all() -> Value {
    json!({ "autoAttach": true, "waitForDebuggerOnStart": true, "flatten": true })
}

/// What `guard` has to switch on in a page and in each frame that has a program of its own.
fn watch(outside: bool) -> [(&'static str, Value); 6] {
    let script = include_str!("shown.js");
    [
        // A page from outside may use what it needs.
        ("Fetch.enable", requests("*", outside.then_some("Document"))),
        ("Target.setAutoAttach", attach_all()),
        ("Page.enable", json!({})),
        ("Runtime.enable", json!({})),
        (
            "Runtime.addBinding",
            json!({ "name": SHOWN, "executionContextName": WORLD }),
        ),
        (
            "Page.addScriptToEvaluateOnNewDocument",
            json!({ "source": script, "worldName": WORLD, "runImmediately": true }),
        ),
    ]
}

impl View {
    pub fn state(&self) -> &State {
        &self.state
    }

    fn tell(&self) {
        let now = self.page.now.borrow();
        let (back, forward) = (now.at > 0, now.at + 1 < now.history.len());
        self.state
            .tell(now.url.clone(), now.title.clone(), back, forward);
    }

    fn order(&self, method: &str, params: &Value) {
        let page = &self.page;
        page.browser.tell(&page.guard, method, params);
    }

    fn go(&self, url: &str) {
        self.order("Page.navigate", &json!({ "url": url }));
    }

    fn hear(&self, who: Who, session: String, method: &str, params: Value) {
        if who == Who::Hands {
            if let Some(name) = HEARD.into_iter().find(|name| *name == method) {
                self.state.heard(name, params.to_string());
            }
            return;
        }
        // Frames have names of their own, also those that share a program with the page.
        let is_main = params["frameId"] == self.page.target.as_str();
        let text = |name: &str| params[name].as_str().unwrap_or_default();
        match method {
            "Fetch.requestPaused" => self.asks(&session, is_main, &params),
            "Page.frameStartedNavigating" if is_main => {
                if !text("navigationType").contains("ameDocument") {
                    self.starts(text("url"), text("loaderId"));
                }
            }
            "Network.loadingFailed" => {
                let mut now = self.page.now.borrow_mut();
                if now.loader == text("requestId") {
                    now.status = status(text("errorText"));
                }
            }
            "Page.frameNavigated" if params["frame"]["parentId"].is_null() && who == Who::Guard => {
                self.comes(&params["frame"]);
            }
            "Page.navigatedWithinDocument" if is_main => {
                self.page.now.borrow_mut().url = text("url").parse().ok();
                self.tell();
                self.look_back();
            }
            "Page.frameStoppedLoading" if is_main => self.ends(),
            "Page.windowOpen" if params["userGesture"] == true => self.go(text("url")),
            "Page.downloadWillBegin" => self.state.say(Event::Download),
            "Page.fileChooserOpened" => self.choose_files(session, &params),
            "Runtime.bindingCalled" => self.shows(session, &params),
            "Inspector.targetCrashed" if who == Who::Guard => self.state.say(Event::Gone),
            _ => {}
        }
    }

    /// The page is on its way to an address.
    fn starts(&self, url: &str, loader: &str) {
        let Some(host) = self.state.takes(url) else {
            // An address of the web comes to `asks` next, and only there we see whether a form comes along.
            if !url.starts_with("http:") && !url.starts_with("https:") {
                self.state.turned_away(url.into(), false);
            }
            return;
        };
        let number = next_number();
        {
            let mut now = self.page.now.borrow_mut();
            now.loader = loader.into();
            now.number = number;
            now.status = 0;
        }
        self.state.begins(number, url.into(), host);
        self.tell();
    }

    /// A request waits for a yes or a no.
    fn asks(&self, session: &str, is_main: bool, params: &Value) {
        let answer = |method: &str, more: Value| {
            let mut all = more;
            all["requestId"] = params["requestId"].clone();
            self.page.browser.tell(session, method, &all);
        };
        let request = &params["request"];
        let url = request["url"].as_str().unwrap_or_default();
        let is_document = params["resourceType"] == "Document";
        if is_document && is_main {
            let Some(host) = self.state.takes(url) else {
                let form = request["method"] != "GET";
                self.state.turned_away(url.into(), form);
                // Unlike elsewhere, its request does not come a second time.
                self.state.stops(url.into());
                return answer("Fetch.failRequest", json!({ "errorReason": "Aborted" }));
            };
            if params["redirectedRequestId"].is_string() {
                let number = self.page.now.borrow().number;
                self.state.begins(number, url.into(), host);
                self.tell();
            }
        } else if is_document && !self.state.may_frame(url) {
            return answer(
                "Fetch.failRequest",
                json!({ "errorReason": "BlockedByClient" }),
            );
        } else if self.state.stops(url.into()) {
            return answer(
                "Fetch.fulfillRequest",
                json!({ "responseCode": 403, "responsePhrase": "Not allowed" }),
            );
        }
        answer("Fetch.continueRequest", json!({}));
    }

    fn comes(&self, frame: &Value) {
        let failed = &frame["unreachableUrl"];
        let url = failed.as_str().or(frame["url"].as_str());
        let number = {
            let mut now = self.page.now.borrow_mut();
            now.url = url.and_then(|url| url.parse().ok());
            now.title.clear();
            now.list = None;
            now.number
        };
        self.state.came(number, failed.is_string());
        self.tell();
        self.look_back();
        self.changed();
    }

    fn ends(&self) {
        let (number, url, status) = {
            let now = self.page.now.borrow();
            (now.number, now.url.clone(), now.status)
        };
        // Before the first page, nothing can end.
        if number != 0 && self.state.ended(number, url, status) {
            self.tell();
        }
        self.changed();
    }

    fn route(&self) -> Option<Route> {
        routes(|all| all.get(&self.page.guard).cloned())
    }

    /// Chromium loses pictures when something changes just while a new page comes: one after a new size, and all of them
    /// if they began then. So they begin anew once it is calm, and that always gives one.
    fn changed(&self) {
        let page = &self.page;
        page.changes.set(page.changes.get() + 1);
        if page.is_shown.get() && !page.settles.replace(true) {
            self.settle();
        }
    }

    fn settle(&self) {
        let Some(route) = self.route() else { return };
        let before = self.page.changes.get();
        async_runtime::spawn_blocking(move || {
            std::thread::sleep(CALM);
            let app = route.app.clone();
            let _ = app.run_on_main_thread(move || {
                let Some(view) = find_same(&route.key, route.number) else {
                    return;
                };
                if view.page.changes.get() != before {
                    return view.settle();
                }
                view.page.settles.set(false);
                if view.page.is_shown.get() {
                    view.draw(false);
                    view.draw(true);
                }
            });
        });
    }

    fn draw(&self, on: bool) {
        if on {
            let picture = json!({ "format": "jpeg", "quality": QUALITY });
            self.order("Page.startScreencast", &picture);
        } else {
            self.order("Page.stopScreencast", &json!({}));
        }
    }

    /// Asks where the page can go back to.
    fn look_back(&self) {
        let guard = self.page.guard.clone();
        let Some(route) = self.route() else { return };
        let browser = Arc::clone(&self.page.browser);
        async_runtime::spawn(async move {
            // While one page takes the place of another, there is a moment without an answer.
            for _ in 0..TRIES {
                let asked = browser.ask(&guard, "Page.getNavigationHistory", json!({}));
                let Ok(history) = asked.await else {
                    let _ = async_runtime::spawn_blocking(|| std::thread::sleep(MOMENT)).await;
                    continue;
                };
                let _ = route.app.run_on_main_thread(move || {
                    if let Some(view) = find_same(&route.key, route.number) {
                        view.knows(&history);
                        view.tell();
                    }
                });
                return;
            }
        });
    }

    /// Lets the person choose files for a field of the page.
    fn choose_files(&self, session: String, params: &Value) {
        let page = &self.page;
        let window = self
            .route()
            .and_then(|route| route.app.get_window(&route.key.0));
        let Some(window) = window.filter(|_| page.is_shown.get() && !page.keeps_files.get()) else {
            return;
        };
        let browser = Arc::clone(&page.browser);
        let (node, many) = (
            params["backendNodeId"].clone(),
            params["mode"] == "selectMultiple",
        );
        let dialog = rfd::AsyncFileDialog::new().set_parent(&window);
        async_runtime::spawn(async move {
            let files = if many {
                dialog.pick_files().await
            } else {
                dialog.pick_file().await.map(|file| vec![file])
            };
            let Some(files) = files else { return };
            let files: Vec<_> = files.iter().map(|file| file.path().to_path_buf()).collect();
            let chosen = json!({ "files": files, "backendNodeId": node });
            browser.tell(&session, "DOM.setFileInputFiles", &chosen);
        });
    }

    fn knows(&self, history: &Value) {
        let entries = history["entries"].as_array().cloned().unwrap_or_default();
        let open = history["currentIndex"].as_u64().unwrap_or_default();
        let ids = |all: &[Value]| -> Vec<i64> {
            // A view begins with an empty page, which is no place to go back to.
            let is_real = |entry: &&Value| {
                let url = entry["url"].as_str().unwrap_or_default();
                !url.starts_with("about:blank")
            };
            let real = all.iter().filter(is_real);
            real.filter_map(|entry| entry["id"].as_i64()).collect()
        };
        let before = entries.len().min(usize::try_from(open).unwrap_or(0));
        let mut now = self.page.now.borrow_mut();
        now.at = ids(&entries[..before]).len();
        now.history = ids(&entries);
    }

    /// Something that shown.js saw.
    fn shows(&self, session: String, params: &Value) {
        let what = params["payload"].as_str().unwrap_or_default();
        let Ok(what) = serde_json::from_str::<Value>(what) else {
            return;
        };
        if let Some(title) = what["title"].as_str() {
            self.page.now.borrow_mut().title = title.into();
            return self.tell();
        }
        if what["list"].is_object() {
            let context = params["executionContextId"].as_i64().unwrap_or_default();
            self.page.now.borrow_mut().list = Some((session, context));
        }
        self.state.say(Event::Shown(what));
    }

    fn turn(&self, back: bool) {
        let now = self.page.now.borrow();
        let to = if back {
            now.at.checked_sub(1)
        } else {
            Some(now.at + 1)
        };
        if let Some(id) = to.and_then(|to| now.history.get(to)) {
            self.order("Page.navigateToHistoryEntry", &json!({ "entryId": id }));
        }
    }

    fn show(&self, place: Place) {
        self.size(place);
        self.wake(true);
        if !self.page.is_shown.replace(true) {
            self.draw(true);
        }
        self.changed();
    }

    /// A page sleeps like one in a window that was put away: it draws nothing, and its clocks run once a second.
    fn wake(&self, on: bool) {
        let page = &self.page;
        if page.is_awake.replace(on) == on {
            return;
        }
        if !on {
            // The model may have made it believe that it has the keyboard, and then it does not sleep.
            let focus = json!({ "enabled": false });
            page.browser
                .tell(&page.hands, "Emulation.setFocusEmulationEnabled", &focus);
        }
        let state = if on { "normal" } else { "minimized" };
        let bounds = json!({ "windowId": page.window, "bounds": { "windowState": state } });
        page.browser.tell("", "Browser.setWindowBounds", &bounds);
    }

    fn size(&self, place: Place) {
        let size = (place.width, place.height, place.scale);
        if self.page.size.replace(size) == size {
            return;
        }
        #[expect(clippy::cast_possible_truncation, reason = "no screen is that large")]
        let small = |length: i32| (f64::from(length) / place.scale).round().max(1.0) as i32;
        let size = json!({
            "width": small(place.width),
            "height": small(place.height),
            "deviceScaleFactor": place.scale,
            "mobile": false,
        });
        self.order("Emulation.setDeviceMetricsOverride", &size);
    }

    pub fn act(&self, act: Act) -> Answer<()> {
        match act {
            Act::Go(url) => self.go(rules::web_address(&url)?.as_str()),
            Act::Allow(url) => self.state.allow(&url)?,
            Act::Back => self.turn(true),
            Act::Forward => self.turn(false),
            Act::Reload => self.order("Page.reload", &json!({})),
            Act::Stop => self.order("Page.stopLoading", &json!({})),
            Act::Show(place) => self.show(place),
            Act::Hide { awake } => {
                if self.page.is_shown.replace(false) {
                    self.draw(false);
                }
                self.wake(awake);
            }
            // Our page has the keyboard and says what is typed.
            Act::Focus { .. } | Act::Point(_) => {}
            Act::Pick(on) => self.state.pick(on),
            Act::Input { method, params } => {
                if !method.starts_with("Input.") {
                    return Err("This is no input.".into());
                }
                let page = &self.page;
                page.browser.tell(&page.hands, &method, &params);
            }
            Act::Choose(number) => {
                let list = self.page.now.borrow_mut().list.take();
                if let Some((session, context)) = list {
                    let choose = json!({
                        "expression": format!("novifexSeen.choose({number})"),
                        "contextId": context,
                        "userGesture": true,
                    });
                    self.page
                        .browser
                        .tell(&session, "Runtime.evaluate", &choose);
                }
            }
            Act::Close => self.close(),
        }
        Ok(())
    }

    pub fn close(&self) {
        let page = &self.page;
        page.pictures.close();
        forget(&page.browser, page.number, &page.target);
    }
}

fn forget(browser: &Browser, number: u64, target: &str) {
    routes(|all| all.retain(|_, route| route.number != number));
    let end = json!({ "targetId": target });
    browser.tell("", "Target.closeTarget", &end);
}

fn find(key: &Key) -> Answer<View> {
    super::find(key)?
        .drawn()
        .cloned()
        .ok_or_else(|| CLOSED.into())
}

/// The view that has this number, if it is still the one under its key.
fn find_same(key: &Key, number: u64) -> Option<View> {
    find(key).ok().filter(|view| view.page.number == number)
}

fn next_number() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

/// The number that src/browser/addresses.js knows for what the browser calls "net::ERR_…".
fn status(error: &str) -> i32 {
    match error.strip_prefix("net::ERR_").unwrap_or_default() {
        "TIMED_OUT" | "CONNECTION_TIMED_OUT" => rules::NO_ANSWER,
        "CONNECTION_REFUSED" | "ADDRESS_UNREACHABLE" => rules::REFUSED,
        "NAME_NOT_RESOLVED" => rules::NO_SUCH_HOST,
        "ABORTED" => rules::STOPPED,
        name if name.starts_with("CERT_") || name.starts_with("SSL_") => rules::NOT_SAFE,
        name if name.starts_with("CONNECTION_") || name == "EMPTY_RESPONSE" => rules::BROKEN,
        _ => 0,
    }
}

// The two browsers.

/// One for pages of this computer, and one for pages from outside. They stay until the last page of both is closed,
/// because starting one takes a second.
static RUNNING: Mutex<[Option<Arc<Browser>>; 2]> = Mutex::new([None, None]);

fn running() -> MutexGuard<'static, [Option<Arc<Browser>>; 2]> {
    RUNNING.lock().expect("nothing panics while it holds this")
}

/// The browsers may end.
pub fn rest() {
    *running() = [None, None];
}

async fn on_main<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce() -> T + Send + 'static,
) -> Answer<T> {
    let (done, mut answer) = channel(1);
    app.run_on_main_thread(move || {
        let _ = done.try_send(work());
    })
    .map_err(|e| e.to_string())?;
    let answer = answer.recv().await;
    answer.ok_or_else(|| "The app is closing.".into())
}

/// The one that runs, or a new one.
async fn browser(app: &AppHandle, outside: bool, folder: PathBuf) -> Answer<Arc<Browser>> {
    /// Two pages that open at the same time must not start two of them.
    static ONE_BY_ONE: Queue<()> = Queue::const_new(());
    /// Held by each while it runs, because no two can use the same folder.
    static ALONE: [Mutex<()>; 2] = [Mutex::new(()), Mutex::new(())];

    let _turn = ONE_BY_ONE.lock().await;
    let side = usize::from(outside);
    let known = running()[side].clone();
    if let Some(browser) = known.filter(|browser| browser.is_running()) {
        return Ok(browser);
    }
    let program = pipe::program().ok_or(NO_PROGRAM)?;
    let asked = app.clone();
    let port = on_main(app, move || rules::gate_port(&asked, outside)).await?;
    let flags = rules::flags(outside, port.map_err(|e| e.to_string())?);
    // Pages of the two never share anything that is kept.
    let folder = folder.join(if outside {
        "chromium-outside"
    } else {
        "chromium-here"
    });
    let gone = app.clone();
    let ended = move || {
        let _ = gone.run_on_main_thread(all_gone);
    };
    let start = move || pipe::start(program, folder, flags, &ALONE[side], hear, ended);
    let made = async_runtime::spawn_blocking(start).await;
    let made = made.map_err(|e| e.to_string())?;
    let browser = made.map_err(|e| format!("The browser did not start: {e}"))?;
    let set_up = [
        ("Target.setAutoAttach", attach_all()),
        // Every download is stopped, with a word to the person.
        (
            "Browser.setDownloadBehavior",
            json!({ "behavior": "deny", "eventsEnabled": false }),
        ),
        // None of them, so a page gets a no to whatever it asks for.
        ("Browser.grantPermissions", json!({ "permissions": [] })),
    ];
    for (method, params) in set_up {
        browser.ask("", method, params).await?;
    }
    running()[side] = Some(Arc::clone(&browser));
    Ok(browser)
}

/// A browser ended. Its pages hear of it.
fn all_gone() {
    let gone: Vec<View> = VIEWS.with_borrow(|views| {
        let ours = views.values().filter_map(super::View::drawn);
        ours.filter(|v| !v.page.browser.is_running())
            .cloned()
            .collect()
    });
    for view in gone {
        view.state.say(Event::Gone);
    }
}

/// Nothing opens before all of it stands, or a page could do more than it may.
async fn set_up(browser: &Browser, guard: &str, outside: bool) -> Answer<()> {
    let version = browser.ask("", "Browser.getVersion", json!({})).await?;
    // The person does see it. Many sites turn away a browser that says it has no window.
    let name = version["userAgent"]
        .as_str()
        .unwrap_or_default()
        .replace("HeadlessChrome", "Chrome");
    let mut all = Vec::from(watch(outside));
    all.extend([
        ("Network.enable", json!({ "maxTotalBufferSize": 0 })),
        ("Inspector.enable", json!({})),
        (
            "Emulation.setUserAgentOverride",
            json!({ "userAgent": name }),
        ),
        (
            "Page.setInterceptFileChooserDialog",
            json!({ "enabled": true }),
        ),
    ]);
    for (method, params) in all {
        browser.ask(guard, method, params).await?;
    }
    Ok(())
}

/// Makes one as `browser_new` wants it.
pub async fn make(
    key: Key,
    ours: Webview,
    outside: bool,
    see: Channel<Event>,
    folder: PathBuf,
) -> Answer<()> {
    let app = ours.app_handle().clone();
    let browser = browser(&app, outside, folder).await?;
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    // A window of its own, or only one of the pages would draw.
    let new = json!({ "url": *BIRTHPLACE, "newWindow": true });
    let made = browser.ask("", "Target.createTarget", new).await?;
    let target = text(&made["targetId"]);
    let whose = json!({ "targetId": target });
    let window = browser.ask("", "Browser.getWindowForTarget", whose);
    let window = window.await?["windowId"].as_i64().unwrap_or_default();
    let attach = json!({ "targetId": target, "flatten": true });
    let attached = browser.ask("", "Target.attachToTarget", attach.clone());
    let hands = text(&attached.await?["sessionId"]);
    let attached = browser.ask("", "Target.attachToTarget", attach);
    let guard = text(&attached.await?["sessionId"]);

    let number = next_number();
    let (ring, bell) = channel(1);
    let pictures = Arc::new(Pictures {
        browser: Arc::clone(&browser),
        guard: guard.clone(),
        newest: Mutex::new(None),
        ring,
        bell: Queue::new(bell),
        is_closed: AtomicBool::new(false),
    });
    for (session, who) in [(&hands, Who::Hands), (&guard, Who::Guard)] {
        let route = Route {
            app: app.clone(),
            key: key.clone(),
            number,
            who,
            outside,
            pictures: Arc::clone(&pictures),
        };
        routes(|all| all.insert(session.clone(), route));
    }
    if let Err(e) = set_up(&browser, &guard, outside).await {
        forget(&browser, number, &target);
        return Err(e);
    }

    on_main(&app, move || {
        // What stood here before crashed, or its page goes on in the other browser. A yes stays with the tab.
        let allowed = find(&key)
            .map(|before| before.state.allowed())
            .unwrap_or_default();
        let view = View {
            state: Rc::new(State::new(outside, see, allowed)),
            page: Rc::new(Page {
                number,
                browser,
                target,
                hands,
                guard,
                window,
                pictures,
                now: RefCell::default(),
                is_shown: Cell::new(false),
                is_awake: Cell::new(true),
                size: Cell::default(),
                changes: Cell::new(0),
                settles: Cell::new(false),
                keeps_files: Cell::new(false),
            }),
        };
        view.size(UNSEEN);
        let view = super::View::Drawn(view);
        let before = VIEWS.with_borrow_mut(|views| views.insert(key, view));
        if let Some(before) = before {
            before.close();
        }
    })
    .await
}

pub async fn devtools(
    webview: &Webview,
    key: Key,
    method: String,
    params: String,
) -> Answer<String> {
    let params: Value = serde_json::from_str(&params).map_err(|e| e.to_string())?;
    // Our page says so while the model is at work.
    let files = (method == "Page.setInterceptFileChooserDialog").then(|| params["enabled"] == true);
    let found = on_main(webview.app_handle(), move || {
        find(&key).map(|view| {
            let page = &view.page;
            if let Some(keeps) = files {
                page.keeps_files.set(keeps);
            }
            (Arc::clone(&page.browser), page.hands.clone())
        })
    });
    let (browser, hands) = found.await??;
    let answer = browser.ask(&hands, &method, params).await?;
    Ok(answer.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_picture_from_text() {
        assert_eq!(bytes("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(bytes("/+8="), Some(vec![0xff, 0xef]));
        assert_eq!(bytes("").unwrap(), b"");
        assert_eq!(bytes("no text"), None);
    }

    #[test]
    fn knows_why_a_page_failed() {
        let numbers = [
            ("CONNECTION_REFUSED", rules::REFUSED),
            ("CONNECTION_RESET", rules::BROKEN),
            ("CERT_DATE_INVALID", rules::NOT_SAFE),
            ("HTTP_RESPONSE_CODE_FAILURE", 0),
        ];
        for (name, number) in numbers {
            assert_eq!(status(&format!("net::ERR_{name}")), number, "{name}");
        }
    }
}
