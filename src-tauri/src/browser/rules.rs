//! What the pages in the browser may do, on every system. See the start of `browser.rs` for what holds this up.

use super::{Event, VIEWS};
use crate::gate::{self, Border, Trouble};
use novifex_rules::address;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use tauri::ipc::Channel;
use tauri::{AppHandle, Url};

/// For pages of this computer, together with the port of the gate. "<-loopback>" also sends 169.254.x.x there, which the
/// browser would keep for itself.
const HELD: &[&str] = &[
    "--proxy-bypass-list=<-loopback>;localhost;*.localhost;localhost.;*.localhost.;127.0.0.0/8;[::1]",
    concat!(
        "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost, EXCLUDE *.localhost, EXCLUDE localhost., ",
        "EXCLUDE *.localhost., EXCLUDE 127.*, EXCLUDE ::ffff:7f*, EXCLUDE ::1",
    ),
];
/// For pages from outside, together with the port of their gate. Without the first part, the browser would connect to
/// addresses of this computer by itself.
const KEPT_OUT: &[&str] = &["--proxy-bypass-list=<-loopback>"];

/// The person picked something in the page, see src/browser/page.js.
pub const PICKED: &str = "Runtime.bindingCalled";
/// Events of the DevTools protocol that our page gets.
pub const HEARD: [&str; 7] = [
    "Log.entryAdded",
    "Page.fileChooserOpened",
    "Page.javascriptDialogClosed",
    "Page.javascriptDialogOpening",
    PICKED,
    "Runtime.consoleAPICalled",
    "Runtime.exceptionThrown",
];
/// A page can write errors faster than anybody can read them. More than this many are dropped until the next page.
const MOST_ERRORS: u32 = 100;

pub struct State {
    /// Made for pages from outside, and not for those of this computer.
    pub outside: bool,
    see: Channel<Event>,
    /// What the person typed or allowed, see `yes_to`.
    allowed: RefCell<HashSet<String>>,
    /// The host of the page that is open or on its way.
    host: RefCell<String>,
    /// The number of the navigation that has not ended yet, or 0.
    loading: Cell<u64>,
    /// Where it goes, until something comes from there.
    next: RefCell<String>,
    /// The number of the navigation that brought the open page.
    document: Cell<u64>,
    /// The page that was stopped last. Its request comes all the same, right after that.
    stopped: RefCell<Option<Url>>,
    failed: Cell<Option<i32>>,
    picking: Cell<bool>,
    errors: Cell<u32>,
}

/// Why an address did not open, as `Event::At` tells it and src/browser/addresses.js knows it. These are numbers of
/// WebView2. A view that is made in another way has to translate its own.
pub const NOT_SAFE: i32 = 1;
pub const NO_ANSWER: i32 = 7;
pub const BROKEN: i32 = 9;
pub const REFUSED: i32 = 12;
pub const NO_SUCH_HOST: i32 = 13;
pub const STOPPED: i32 = 14;

thread_local! {
    /// The ports of the gates: of the one for pages of this computer, and of the one for pages from outside.
    static GATES: Cell<[Option<u16>; 2]> = const { Cell::new([None, None]) };
}

pub fn gate_port(app: &AppHandle, outside: bool) -> std::io::Result<u16> {
    let mut gates = GATES.get();
    if let Some(port) = gates[usize::from(outside)] {
        return Ok(port);
    }
    let app = app.clone();
    let port = if outside {
        let border = Border::default();
        gate::open(move |host, port| {
            let found = gate::look_up(host, port);
            border.check(host, found, || may_pass(&app, host, true, State::opened))
        })
    } else {
        gate::open(move |host, port| {
            may_pass(&app, host, false, State::allows).then(|| gate::look_up(host, port))
        })
    }?;
    gates[usize::from(outside)] = Some(port);
    GATES.set(gates);
    Ok(port)
}

/// The flags that send a browser of the family of Chromium through its gate.
pub fn flags(outside: bool, gate: u16) -> Vec<String> {
    let more = if outside { KEPT_OUT } else { HELD };
    let mut all = vec![
        format!("--proxy-server=socks5://127.0.0.1:{gate}"),
        "--webrtc-ip-handling-policy=disable_non_proxied_udp".into(),
    ];
    all.extend(more.iter().map(|flag| (*flag).to_string()));
    all
}

/// Asks the open pages about a host, those of this computer or those from outside. The gate does this from a thread of
/// its own.
fn may_pass(app: &AppHandle, host: &str, outside: bool, says: fn(&State, &str) -> bool) -> bool {
    // As in a URL
    let host = if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_string()
    };
    let (say, hear) = std::sync::mpsc::channel();
    let asked = app.run_on_main_thread(move || {
        let may = VIEWS.with_borrow(|views| {
            views
                .values()
                .any(|view| view.state().outside == outside && says(view.state(), &host))
        });
        let _ = say.send(may);
    });
    asked.is_ok() && hear.recv().unwrap_or(false)
}

/// Names that always mean this computer. A name can end with a dot, and "::ffff:127.0.0.1" is one more way to write an
/// address: a page that opened under one that is missing here would be free to reach everything.
fn is_here(url: &Url) -> bool {
    address::is_here(url.host_str().unwrap_or_default())
}

/// The part of the host that a yes covers. Many sites send people from `example.com` to `www.example.com`.
fn site(host: &str) -> &str {
    host.strip_prefix("www.").unwrap_or(host)
}

/// What a yes to this address covers: its site, or this one server if it is on this computer. The other servers here have
/// nothing to do with it.
fn yes_to(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default();
    match url.port_or_known_default() {
        Some(port) if is_here(url) => format!("{host}:{port}"),
        _ => site(host).into(),
    }
}

impl State {
    pub fn new(outside: bool, see: Channel<Event>, allowed: HashSet<String>) -> Self {
        Self {
            outside,
            see,
            allowed: RefCell::new(allowed),
            host: RefCell::default(),
            loading: Cell::new(0),
            next: RefCell::default(),
            document: Cell::new(0),
            stopped: RefCell::default(),
            failed: Cell::new(None),
            picking: Cell::new(false),
            errors: Cell::new(0),
        }
    }

    pub fn say(&self, event: Event) {
        let _ = self.see.send(event);
    }

    /// Tells our page how things stand. The view knows what is asked for here.
    pub fn tell(&self, url: Option<Url>, title: String, back: bool, forward: bool) {
        let url = url.map(String::from).unwrap_or_default();
        self.say(Event::At {
            url: if url == "about:blank" {
                String::new()
            } else {
                url
            },
            title,
            loading: self.loading.get() != 0,
            next: self.next.borrow().clone(),
            document: self.document.get(),
            back,
            forward,
            failed: self.failed.get(),
        });
    }

    /// What the person has allowed so far, for the view that takes the place of this one.
    pub fn allowed(&self) -> HashSet<String> {
        self.allowed.borrow().clone()
    }

    /// The person said yes to the host of this address.
    pub fn allow(&self, address: &str) -> Result<(), &'static str> {
        let url = Url::parse(address).map_err(|_| NO_ADDRESS)?;
        self.allowed.borrow_mut().insert(yes_to(&url));
        Ok(())
    }

    /// The person picks elements, or no longer.
    pub fn pick(&self, on: bool) {
        self.picking.set(on);
    }

    /// Whether this key belongs to our page and not to the one in the view.
    pub fn keeps(&self, key: &'static str, down: bool) -> bool {
        let ours = self.picking.get();
        if ours && down {
            self.say(Event::Key(key));
        }
        ours
    }

    /// Whether the person said yes to this host.
    pub fn allows(&self, host: &str) -> bool {
        self.allowed.borrow().iter().any(|site| {
            host == site
                || host
                    .strip_suffix(site.as_str())
                    .is_some_and(|rest| rest.ends_with('.'))
        })
    }

    /// Whether the person said yes to this very host, which may be near, and its page is open.
    fn opened(&self, host: &str) -> bool {
        let host = site(host);
        site(&self.host.borrow()) == host && self.allowed.borrow().contains(host)
    }

    /// A page from `outside` cannot go to this computer by itself.
    pub fn may_open(&self, url: &Url, outside: bool) -> bool {
        is_web(url)
            && if is_here(url) {
                !outside || self.allowed.borrow().contains(&yes_to(url))
            } else {
                self.allows(url.host_str().unwrap_or_default())
            }
    }
}

// A view asks these at every step of a page. The number of a navigation is the one that the view gave it.
impl State {
    /// The host of an address that the page wants to go to, or `None` if it must not go there in this view.
    pub fn takes(&self, address: &str) -> Option<String> {
        if address == "about:blank" {
            return Some(String::new());
        }
        let url = Url::parse(address).ok()?;
        let fits = self.may_open(&url, self.outside) && is_here(&url) != self.outside;
        fits.then(|| host_of(Some(url)))
    }

    /// The page did not get there. Tells ours why. `form`: it brought what somebody filled in.
    pub fn turned_away(&self, address: String, form: bool) {
        self.stopped.replace(asked(&address));
        let may = Url::parse(&address).is_ok_and(|url| self.may_open(&url, self.outside));
        self.say(if may && !form {
            Event::Crosses { url: address }
        } else {
            Event::Blocked {
                url: address,
                page: true,
                form,
            }
        });
    }

    /// The page is on its way to where `takes` let it go.
    pub fn begins(&self, number: u64, address: String, host: String) {
        self.loading.set(number);
        self.host.replace(host);
        self.next.replace(address);
        self.stopped.take();
        self.errors.set(0);
    }

    /// Something comes from there. `empty`: only the browser's own page, because the server gave none.
    pub fn came(&self, number: u64, empty: bool) {
        self.failed.set(empty.then_some(0));
        self.next.take();
        self.document.set(number);
    }

    /// It is over, and `now` is open. `status` says why if it failed. Answers false if nobody has to hear of it: another
    /// one has taken its place, or we did not let it begin.
    pub fn ended(&self, number: u64, now: Option<Url>, status: i32) -> bool {
        if self.loading.get() != number {
            return false;
        }
        self.loading.set(0);
        // It may not have come, so that the page before is still there.
        self.host.replace(host_of(now.clone()));
        self.next.take();
        // Something that was stopped or saved leaves the page before as it is, also if that one had failed.
        if self.failed.get().is_some() && self.document.get() == number {
            let why = now.filter(|_| self.outside).and_then(|url| why_not(&url));
            self.failed.set(Some(why.unwrap_or(status)));
        }
        true
    }

    /// Whether a frame of the page may show this. In a page of this computer, web addresses are checked with every other
    /// request, see `stops`. A page from outside must not show one of this computer, which could reach everything from
    /// there.
    pub fn may_frame(&self, address: &str) -> bool {
        Url::parse(address).is_ok_and(|url| match url.scheme() {
            "http" | "https" => !(self.outside && is_here(&url)),
            scheme => matches!(scheme, "about" | "data" | "blob"),
        })
    }

    /// Whether this request must not leave the browser. Our page hears of it, unless it knows already.
    pub fn stops(&self, address: String) -> bool {
        let Some(url) = asked(&address) else {
            return false;
        };
        // Or the server would get it twice: from here, and from the view that the page crosses to.
        let stopped = self.stopped.borrow_mut().take_if(|page| *page == url);
        // A page from outside may use what it needs.
        let may = self.outside || !is_web(&url) || self.may_open(&url, false);
        if stopped.is_some() {
            return true;
        }
        if !may {
            self.say(Event::Blocked {
                url: address,
                page: false,
                form: false,
            });
        }
        !may
    }

    /// An event of the DevTools protocol, one of `HEARD`.
    pub fn heard(&self, name: &'static str, params: String) {
        if !self.outside
            && name == "Log.entryAdded"
            && let Some(url) = failed_socket(&params)
            && !is_here(&url)
            && !self.allows(url.host_str().unwrap_or_default())
        {
            self.say(Event::Blocked {
                url: url.into(),
                page: false,
                form: false,
            });
        }
        if name != PICKED && !name.starts_with("Page") {
            let is_error = name.ends_with("Thrown")
                || params.contains(r#""type":"error""#)
                || params.contains(r#""level":"error""#);
            if !is_error || self.errors.get() >= MOST_ERRORS {
                return;
            }
            self.errors.set(self.errors.get() + 1);
        }
        self.say(Event::Devtools {
            method: name.into(),
            params,
        });
    }
}

const NO_ADDRESS: &str = "This is not a web address.";

/// An address that the person or the model typed, if a view can open it at all.
pub fn web_address(text: &str) -> Result<Url, &'static str> {
    let url = Url::parse(text).map_err(|_| NO_ADDRESS)?;
    if !is_web(&url) {
        return Err("Only addresses with http or https can be opened here.");
    }
    Ok(url)
}

/// The address of a WebSocket that did not come about, from an event of the browser's own log. Requests are stopped
/// before they reach the gate, but WebSockets only there, so this is how we hear of them.
fn failed_socket(params: &str) -> Option<Url> {
    let params: serde_json::Value = serde_json::from_str(params).ok()?;
    let text = params["entry"]["text"].as_str()?;
    let (url, _) = text
        .strip_prefix("WebSocket connection to '")?
        .split_once('\'')?;
    url.parse().ok()
}

/// What a server is asked for: the address without the part after "#".
fn asked(text: &str) -> Option<Url> {
    let mut url = Url::parse(text).ok()?;
    url.set_fragment(None);
    Some(url)
}

fn host_of(url: Option<Url>) -> String {
    url.and_then(|url| Some(url.host_str()?.into()))
        .unwrap_or_default()
}

fn is_web(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
}

/// The browser hears only that the gate did not connect. The gate knows why.
fn why_not(url: &Url) -> Option<i32> {
    let trouble = gate::trouble(url.host_str()?, url.port_or_known_default()?);
    Some(match trouble? {
        Trouble::NoSuchHost => NO_SUCH_HOST,
        Trouble::Refused => REFUSED,
        Trouble::NoAnswer => NO_ANSWER,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// A view for pages from `outside` or not, and what our page hears of it.
    fn view(outside: bool, allowed: &[&str]) -> (State, impl Fn() -> Vec<String>) {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let tell = Arc::clone(&heard);
        let see = Channel::new(move |event| {
            if let tauri::ipc::InvokeResponseBody::Json(text) = event {
                tell.lock().unwrap().push(text);
            }
            Ok(())
        });
        let allowed = allowed.iter().map(|a| yes_to(&url(a))).collect();
        let hear = move || std::mem::take(&mut *heard.lock().unwrap());
        (State::new(outside, see, allowed), hear)
    }

    #[test]
    fn a_page_that_belongs_into_the_other_view_crosses_and_any_other_is_stopped() {
        let (near, hear) = view(false, &["https://a.example"]);
        assert_eq!(near.takes("http://localhost:3000/").unwrap(), "localhost");
        assert_eq!(near.takes("about:blank").unwrap(), "");
        for (address, form, wanted) in [
            ("https://a.example/", false, r#"{"crosses":"#),
            ("https://a.example/", true, r#""page":true,"form":true"#),
            ("https://b.example/", false, r#"{"blocked":"#),
            ("mailto:a@b.example", false, r#"{"blocked":"#),
        ] {
            assert_eq!(near.takes(address), None, "{address}");
            near.turned_away(address.into(), form);
            let heard = hear();
            assert!(heard.len() == 1 && heard[0].contains(wanted), "{heard:?}");
        }
        let (far, _) = view(true, &["https://a.example"]);
        assert!(far.takes("https://a.example/").is_some());
        assert!(far.takes("http://localhost:3000/").is_none());
    }

    #[test]
    fn a_page_that_was_turned_away_is_not_asked_for_and_told_only_once() {
        let (near, hear) = view(false, &["https://a.example"]);
        near.turned_away("https://a.example/x".into(), false);
        hear();
        assert!(near.stops("https://a.example/x".into()));
        assert!(hear().is_empty());
        // From now on it is a request like any other.
        assert!(!near.stops("https://a.example/x".into()));
        assert!(near.stops("https://b.example/y".into()));
        assert!(hear()[0].contains(r#""page":false"#));
        let (far, hear) = view(true, &[]);
        assert!(!far.stops("https://b.example/y".into()) && hear().is_empty());
    }

    #[test]
    fn a_frame_of_a_page_from_outside_shows_nothing_of_this_computer() {
        let ((near, _), (far, _)) = (view(false, &[]), view(true, &[]));
        assert!(near.may_frame("http://localhost:1/") && !far.may_frame("http://localhost:1/"));
        for state in [near, far] {
            assert!(state.may_frame("https://a.example/") && state.may_frame("data:text/html,a"));
            assert!(!state.may_frame("file:///etc/hosts") && !state.may_frame("no address"));
        }
    }

    #[test]
    fn only_the_last_navigation_counts() {
        let (near, _) = view(false, &[]);
        near.begins(1, "http://localhost/a".into(), "localhost".into());
        near.begins(2, "http://localhost/b".into(), "localhost".into());
        assert!(!near.ended(1, None, 0));
        near.came(2, true);
        assert!(near.ended(2, Some(url("http://localhost/b")), REFUSED));
        assert_eq!(near.failed.get(), Some(REFUSED));
        // Something that is saved leaves the page as it is.
        near.begins(3, "http://localhost/c".into(), "localhost".into());
        assert!(near.ended(3, Some(url("http://localhost/b")), 0));
        assert_eq!((near.document.get(), near.failed.get()), (2, Some(REFUSED)));
    }

    #[test]
    fn our_page_hears_only_errors_and_not_without_end() {
        let (near, hear) = view(false, &[]);
        let said = |kind: &str| {
            near.heard(
                "Runtime.consoleAPICalled",
                format!(r#"{{"type":"{kind}"}}"#),
            )
        };
        said("log");
        assert!(hear().is_empty());
        for _ in 0..MOST_ERRORS + 5 {
            said("error");
        }
        assert_eq!(hear().len() as u32, MOST_ERRORS);
        near.heard("Page.javascriptDialogOpening", "{}".into());
        near.heard(PICKED, "{}".into());
        assert_eq!(hear().len(), 2);
    }

    fn url(text: &str) -> Url {
        text.parse().unwrap()
    }

    fn state(allowed: &[&str]) -> State {
        State::new(
            false,
            Channel::new(|_| Ok(())),
            allowed.iter().map(|a| yes_to(&url(a))).collect(),
        )
    }

    #[test]
    fn opens_only_this_computer_by_itself() {
        let state = state(&[]);
        for fine in [
            "http://localhost:5173/a?b#c",
            "https://app.localhost/",
            "http://127.0.0.1:8000/",
            "http://127.1/",
            "http://[::1]:3000/",
            "http://localhost.:3000/",
            "http://app.localhost./",
            "http://[::ffff:127.0.0.1]/",
        ] {
            assert!(state.may_open(&url(fine), false), "{fine}");
        }
        for not in [
            "https://example.com/",
            "http://localhost@example.com/",
            "http://localhost.example.com/",
            "http://127.0.0.1.example.com/",
            "http://192.168.0.2/",
            "http://[::ffff:192.168.0.2]/",
            "file:///C:/Windows/win.ini",
            "data:text/html,hi",
            "javascript:alert(1)",
            "edge://settings",
        ] {
            assert!(!state.may_open(&url(not), false), "{not}");
        }
    }

    #[test]
    fn a_page_from_outside_needs_a_yes_to_go_here() {
        let state = state(&["https://example.com/", "http://localhost:3000/"]);
        for here in ["http://localhost:3000/a", "http://localhost:3001/"] {
            assert!(state.may_open(&url(here), false), "{here}");
        }
        assert!(state.may_open(&url("http://localhost:3000/a"), true));
        for other in [
            "http://localhost:3001/",
            "http://localhost/",
            "http://127.0.0.1:3000/",
            "http://app.localhost:3000/",
        ] {
            assert!(!state.may_open(&url(other), true), "{other}");
        }
    }

    #[test]
    fn a_host_is_near_only_while_its_page_is_open() {
        let state = state(&[
            "http://192.168.0.1/",
            "https://example.com/",
            "http://localhost/",
        ]);
        let at = |host: &str| state.host.replace(host.into());
        assert!(!state.opened("192.168.0.1"));
        at("192.168.0.1");
        assert!(state.opened("192.168.0.1") && !state.opened("example.com"));
        at("example.com");
        assert!(state.opened("www.example.com") && !state.opened("192.168.0.1"));
        // This one is allowed, but it may be another device.
        assert!(state.allows("in.example.com") && !state.opened("in.example.com"));
        at("localhost");
        assert!(!state.opened("localhost"));
    }

    #[test]
    fn hears_which_socket_failed() {
        let entry = |text: &str| serde_json::json!({ "entry": { "text": text } }).to_string();
        let said = entry("WebSocket connection to 'wss://live.example.com/a' failed: net::ERR");
        assert_eq!(failed_socket(&said), Some(url("wss://live.example.com/a")));
        for other in ["Failed to load resource: 404", "WebSocket connection to 'x"] {
            assert_eq!(failed_socket(&entry(other)), None);
        }
    }

    #[test]
    fn a_yes_covers_one_site() {
        let state = state(&["https://www.example.com/start"]);
        for fine in [
            "https://example.com/",
            "https://www.example.com/",
            "http://docs.example.com/a",
        ] {
            assert!(state.may_open(&url(fine), false), "{fine}");
        }
        for not in [
            "https://badexample.com/",
            "https://example.com.evil.test/",
            "file://example.com/share",
        ] {
            assert!(!state.may_open(&url(not), false), "{not}");
        }
    }
}
