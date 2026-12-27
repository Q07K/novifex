//! The view of a page on Windows, made by WebView2.

use super::rules::{self, HEARD, PICKED, State};
use super::{Act, Answer, Event, Key, Place, VIEWS, find};
use crate::pointer::Pointer;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::PathBuf;
use std::rc::Rc;
use tauri::async_runtime::{Sender, channel};
use tauri::ipc::Channel;
use tauri::{Manager, Url, Webview};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    AcceleratorKeyPressedEventHandler, CallDevToolsProtocolMethodCompletedHandler,
    ContentLoadingEventHandler, CoreWebView2EnvironmentOptions,
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    DevToolsProtocolEventReceivedEventHandler, DocumentTitleChangedEventHandler,
    DownloadStartingEventHandler, HistoryChangedEventHandler,
    LaunchingExternalUriSchemeEventHandler, MoveFocusRequestedEventHandler,
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, PermissionRequestedEventHandler, ProcessFailedEventHandler,
    SourceChangedEventHandler, WebResourceRequestedEventHandler, take_pwstr,
};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Com::IStream;
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR, Result as Windows, w};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetForegroundWindow, HWND_TOP, SWP_HIDEWINDOW, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SetWindowPos, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_POPUP,
};

/// Like the page of the app, the pages do not send every address to Microsoft. And the model goes on working with a page
/// while other windows cover ours.
const FLAGS: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion";

/// The size of a view that no pane has shown yet, and a place that is never on the screen.
const UNSEEN: Place = Place {
    x: -20_000,
    y: 0,
    width: 1280,
    height: 800,
};

#[derive(Clone)]
pub struct View {
    controller: ICoreWebView2Controller,
    page: ICoreWebView2,
    state: Rc<State>,
    frame: Rc<Frame>,
    pointer: Rc<Pointer>,
}

/// A window inside ours that holds the view. Without it, the page of the app would lie over the view.
struct Frame(Cell<HWND>);

impl Frame {
    /// Hidden until `place` shows it. Without a parent it stands alone, for a view that nobody ever sees.
    fn new(parent: Option<HWND>) -> Windows<Self> {
        let kind = if parent.is_some() { WS_CHILD } else { WS_POPUP };
        // SAFETY: "Static" is a class of Windows itself, and the parent is a window of this thread.
        let made = unsafe {
            CreateWindowExW(
                0,
                windows_sys::w!("Static"),
                std::ptr::null(),
                kind | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                UNSEEN.x,
                UNSEEN.y,
                UNSEEN.width,
                UNSEEN.height,
                parent.unwrap_or_default().0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        if made.is_null() {
            return Err(windows::core::Error::from_thread());
        }
        Ok(Self(Cell::new(HWND(made))))
    }

    /// Puts it over everything else in our window, without taking the keyboard.
    fn place(&self, at: Place, visible: bool) {
        let show = if visible {
            SWP_SHOWWINDOW
        } else {
            SWP_HIDEWINDOW
        };
        // SAFETY: the window lives until `end`. After that, the handle is null and the call does nothing.
        unsafe {
            SetWindowPos(
                self.0.get().0,
                HWND_TOP,
                at.x,
                at.y,
                at.width,
                at.height,
                SWP_NOACTIVATE | show,
            )
        };
    }
}

impl Frame {
    /// The listeners of a page that crashed never let go of this, so its window has to be ended by hand.
    fn end(&self) {
        // SAFETY: nobody else ends this window. If ours went first, it took this one along and the call does nothing.
        unsafe { DestroyWindow(self.0.take().0) };
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        self.end();
    }
}

struct Browser {
    environment: ICoreWebView2Environment,
    /// An empty view that nobody sees, once the last page went over to the other browser. The program behind a browser
    /// ends with its last view and takes more than ten seconds for that, and the way back would have to wait for it.
    holder: Option<(ICoreWebView2Controller, Frame)>,
}

// Windows wants all of this on the main thread, where the windows live.
thread_local! {
    /// The one for pages of this computer, and the one for pages from outside.
    static BROWSERS: RefCell<[Option<Browser>; 2]> = const { RefCell::new([None, None]) };
}

/// The next view starts the program behind it anew.
fn forget(outside: bool) {
    let _gone = BROWSERS.with_borrow_mut(|all| all[usize::from(outside)].take());
}

/// Closes a view that another one has replaced, but not the browser that it leaves empty.
fn retire(view: View) {
    let side = usize::from(view.state.outside);
    let empty = !VIEWS.with_borrow(|views| {
        views
            .values()
            .any(|v| v.state.outside == view.state.outside)
    });
    let environment = BROWSERS.with_borrow(|all| {
        let browser = all[side].as_ref().filter(|b| empty && b.holder.is_none());
        browser.map(|browser| browser.environment.clone())
    });
    let last = view.clone();
    let hold = |environment: ICoreWebView2Environment| {
        let frame = Frame::new(None)?;
        let window = frame.0.get();
        let handler =
            CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |_, controller| {
                let mut holder = controller.map(|controller| (controller, frame));
                // What is left over ends here and not inside, because closing a window can call us again.
                BROWSERS.with_borrow_mut(|all| {
                    if let Some(browser) = &mut all[side] {
                        std::mem::swap(&mut browser.holder, &mut holder);
                    }
                });
                let _ = view.close();
                rest();
                Ok(())
            }));
        unsafe { environment.CreateCoreWebView2Controller(window, &handler) }
    };
    if !matches!(environment.map(hold), Some(Ok(()))) {
        // After a crash, this can only fail.
        let _ = last.close();
    }
}

/// Without any page, no browser has to run.
pub fn rest() {
    if VIEWS.with_borrow(HashMap::is_empty) {
        let holders = BROWSERS.with_borrow_mut(|all| {
            all.each_mut()
                .map(|b| b.as_mut().and_then(|b| b.holder.take()))
        });
        for (holder, _frame) in holders.into_iter().flatten() {
            let _ = unsafe { holder.Close() };
        }
    }
}

/// The flags for one of the two browsers.
fn flags(outside: bool, gate: u16) -> String {
    format!("{FLAGS} {}", rules::flags(outside, gate))
}

fn words(error: windows::core::Error) -> String {
    format!("The browser did not work: {}", error.message())
}

/// Whether a form comes along that a server has to get, and not only an address.
fn brings_form(args: &ICoreWebView2NavigationStartingEventArgs) -> bool {
    // SAFETY: as for the other calls below.
    let headers = unsafe { args.RequestHeaders() };
    headers.is_ok_and(|all| yes(|v| unsafe { all.Contains(w!("Content-Type"), v) }))
}

// What the rules tell our page are numbers of WebView2.
const _: () = {
    assert!(rules::NO_ANSWER == COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT.0);
    assert!(rules::REFUSED == COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT.0);
    assert!(rules::NO_SUCH_HOST == COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED.0);
};

/// Reads a text that Windows gives through a pointer.
fn read(from: impl FnOnce(*mut PWSTR) -> Windows<()>) -> Windows<String> {
    let mut text = PWSTR::null();
    from(&mut text)?;
    Ok(take_pwstr(text))
}

fn yes(from: impl FnOnce(*mut BOOL) -> Windows<()>) -> bool {
    let mut value = BOOL::default();
    from(&mut value).is_ok() && value.as_bool()
}

impl View {
    pub fn state(&self) -> &State {
        &self.state
    }

    fn url(&self) -> Option<Url> {
        // SAFETY: a call to a live COM object on its own thread. The same holds for the other calls in this file.
        read(|t| unsafe { self.page.Source(t) }).ok()?.parse().ok()
    }

    fn tell(&self) {
        self.state.tell(
            self.url(),
            read(|t| unsafe { self.page.DocumentTitle(t) }).unwrap_or_default(),
            yes(|v| unsafe { self.page.CanGoBack(v) }),
            yes(|v| unsafe { self.page.CanGoForward(v) }),
        );
    }

    fn place(&self, at: Place, visible: bool) -> Windows<()> {
        let size = RECT {
            left: 0,
            top: 0,
            right: at.width.max(1),
            bottom: at.height.max(1),
        };
        unsafe {
            self.controller.SetBounds(size)?;
            self.controller.SetIsVisible(visible)?;
        }
        self.frame.place(at, visible);
        // Lists and other small windows of the page open in the right place only if it knows where it is.
        unsafe { self.controller.NotifyParentWindowPositionChanged() }
    }

    pub fn act(&self, act: Act) -> Answer<()> {
        let done = match act {
            Act::Go(url) => {
                let url = rules::web_address(&url)?;
                unsafe { self.page.Navigate(&HSTRING::from(url.as_str())) }
            }
            Act::Allow(url) => {
                self.state.allow(&url)?;
                Ok(())
            }
            Act::Back => unsafe { self.page.GoBack() },
            Act::Forward => unsafe { self.page.GoForward() },
            Act::Reload => unsafe { self.page.Reload() },
            Act::Stop => unsafe { self.page.Stop() },
            Act::Show(place) => self.place(place, true),
            Act::Hide { awake } => {
                // The size stays, or the page would be laid out anew each time it is hidden.
                let mut size = RECT::default();
                unsafe { self.controller.Bounds(&mut size) }.and_then(|()| {
                    let (width, height) = (size.right - size.left, size.bottom - size.top);
                    self.place(
                        Place {
                            width,
                            height,
                            ..UNSEEN
                        },
                        awake,
                    )
                })
            }
            Act::Focus { back } => unsafe {
                self.controller.MoveFocus(if back {
                    COREWEBVIEW2_MOVE_FOCUS_REASON_PREVIOUS
                } else {
                    COREWEBVIEW2_MOVE_FOCUS_REASON_NEXT
                })
            },
            Act::Pick(on) => {
                self.state.pick(on);
                Ok(())
            }
            Act::Point(point) => return self.pointer.show(self.frame.0.get().0, point),
            Act::Close => self.close(),
        };
        done.map_err(words)
    }

    pub fn close(&self) -> Windows<()> {
        let closed = unsafe { self.controller.Close() };
        self.frame.end();
        closed
    }

    /// Our window stands somewhere else.
    pub fn moved(&self) {
        let _ = unsafe { self.controller.NotifyParentWindowPositionChanged() };
    }

    /// Takes away what a page must not have, and tells our page what happens.
    fn set_up(&self, environment: &ICoreWebView2Environment, ours: &Webview) -> Windows<()> {
        let page = &self.page;
        let mut token = 0;
        unsafe {
            let settings = page.Settings()?;
            settings.SetIsWebMessageEnabled(false)?;
            settings.SetAreHostObjectsAllowed(false)?;
            settings.SetAreDevToolsEnabled(false)?;
            settings.SetIsStatusBarEnabled(false)?;
            settings.SetIsBuiltInErrorPageEnabled(false)?;
            let settings: ICoreWebView2Settings4 = settings.cast()?;
            settings.SetIsPasswordAutosaveEnabled(false)?;
            settings.SetIsGeneralAutofillEnabled(false)?;

            // Where the page may go.
            let view = self.clone();
            page.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let text = read(|t| args.Uri(t))?;
                    let Some(host) = view.state.takes(&text) else {
                        args.SetCancel(true)?;
                        view.state.turned_away(text, brings_form(&args));
                        return Ok(());
                    };
                    let mut number = 0;
                    args.NavigationId(&mut number)?;
                    view.state.begins(number, text, host);
                    view.tell();
                    Ok(())
                })),
                &mut token,
            )?;
            let state = Rc::clone(&self.state);
            page.add_FrameNavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let text = read(|t| args.Uri(t))?;
                    args.SetCancel(!state.may_frame(&text))
                })),
                &mut token,
            )?;
            let outside = self.state.outside;
            page.cast::<ICoreWebView2_22>()?
                .AddWebResourceRequestedFilterWithRequestSourceKinds(
                    w!("*"),
                    if self.state.outside {
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT
                    } else {
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL
                    },
                    COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                )?;
            let state = Rc::clone(&self.state);
            let environment = environment.clone();
            page.add_WebResourceRequested(
                &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let request = args.Request()?;
                    let text = read(|t| request.Uri(t))?;
                    if !state.stops(text) {
                        return Ok(());
                    }
                    let nothing = environment.CreateWebResourceResponse(
                        None::<&IStream>,
                        403,
                        w!("Not allowed"),
                        w!(""),
                    )?;
                    args.SetResponse(&nothing)
                })),
                &mut token,
            )?;
            let view = self.clone();
            page.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    args.SetHandled(true)?;
                    if yes(|v| args.IsUserInitiated(v)) {
                        let url = read(|t| args.Uri(t))?;
                        view.page.Navigate(&HSTRING::from(url))?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;

            // What the page may not do at all.
            page.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(|_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                    args.PermissionKind(&mut kind)?;
                    // Every download is stopped below, with a word to the person. After a no to "several downloads", the
                    // next ones would stop without that word.
                    let downloads =
                        kind == COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS;
                    args.SetState(if downloads {
                        COREWEBVIEW2_PERMISSION_STATE_ALLOW
                    } else {
                        COREWEBVIEW2_PERMISSION_STATE_DENY
                    })
                })),
                &mut token,
            )?;
            let state = Rc::clone(&self.state);
            page.cast::<ICoreWebView2_4>()?.add_DownloadStarting(
                &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    args.SetCancel(true)?;
                    args.SetHandled(true)?;
                    state.say(Event::Download);
                    Ok(())
                })),
                &mut token,
            )?;
            page.cast::<ICoreWebView2_18>()?
                .add_LaunchingExternalUriScheme(
                    &LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, args| {
                        let Some(args) = args else { return Ok(()) };
                        args.SetCancel(true)
                    })),
                    &mut token,
                )?;

            // What our page shows.
            let view = self.clone();
            page.add_SourceChanged(
                &SourceChangedEventHandler::create(Box::new(move |_, _| {
                    view.tell();
                    Ok(())
                })),
                &mut token,
            )?;
            let view = self.clone();
            page.add_HistoryChanged(
                &HistoryChangedEventHandler::create(Box::new(move |_, _| {
                    view.tell();
                    Ok(())
                })),
                &mut token,
            )?;
            let view = self.clone();
            page.add_DocumentTitleChanged(
                &DocumentTitleChangedEventHandler::create(Box::new(move |_, _| {
                    view.tell();
                    Ok(())
                })),
                &mut token,
            )?;
            let view = self.clone();
            page.add_ContentLoading(
                &ContentLoadingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    // The browser makes this page when the server gives none. An error page of the server is one like any other.
                    let empty = yes(|v| args.IsErrorPage(v));
                    let mut number = 0;
                    args.NavigationId(&mut number)?;
                    view.state.came(number, empty);
                    view.tell();
                    Ok(())
                })),
                &mut token,
            )?;
            let view = self.clone();
            page.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut number = 0;
                    args.NavigationId(&mut number)?;
                    let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                    args.WebErrorStatus(&mut status)?;
                    if !view.state.ended(number, view.url(), status.0) {
                        return Ok(());
                    }
                    view.tell();
                    Ok(())
                })),
                &mut token,
            )?;
            let state = Rc::clone(&self.state);
            let frame = Rc::clone(&self.frame);
            page.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                    args.ProcessFailedKind(&mut kind)?;
                    let all_ended = kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED;
                    if all_ended {
                        forget(outside);
                    }
                    if all_ended || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                        // It would cover what our page says about this.
                        frame.place(UNSEEN, false);
                        state.say(Event::Gone);
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            for name in HEARD {
                let state = Rc::clone(&self.state);
                let ours = ours.clone();
                page.GetDevToolsProtocolEventReceiver(&HSTRING::from(name))?
                    .add_DevToolsProtocolEventReceived(
                        &DevToolsProtocolEventReceivedEventHandler::create(Box::new(
                            move |_, args| {
                                let Some(args) = args else { return Ok(()) };
                                let params = read(|t| args.ParameterObjectAsJson(t))?;
                                if name == PICKED {
                                    // The person clicked in the page and goes on in ours, with a comment on it.
                                    take_focus(&ours);
                                }
                                state.heard(name, params);
                                Ok(())
                            },
                        )),
                        &mut token,
                    )?;
            }

            // Keys that belong to our page.
            let state = Rc::clone(&self.state);
            self.controller.add_AcceleratorKeyPressed(
                &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let (mut kind, mut key) = (COREWEBVIEW2_KEY_EVENT_KIND::default(), 0);
                    args.KeyEventKind(&mut kind)?;
                    args.VirtualKey(&mut key)?;
                    let name = match key {
                        0x1B => "Escape",
                        0x26 => "ArrowUp",
                        0x28 => "ArrowDown",
                        _ => return Ok(()),
                    };
                    let down = kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                    if state.keeps(name, down) {
                        args.SetHandled(true)?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            let state = Rc::clone(&self.state);
            let ours = ours.clone();
            self.controller.add_MoveFocusRequested(
                &MoveFocusRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut reason = COREWEBVIEW2_MOVE_FOCUS_REASON::default();
                    args.Reason(&mut reason)?;
                    args.SetHandled(true)?;
                    take_focus(&ours);
                    state.say(Event::Left {
                        back: reason == COREWEBVIEW2_MOVE_FOCUS_REASON_PREVIOUS,
                    });
                    Ok(())
                })),
                &mut token,
            )
        }
    }
}

/// Gives the keyboard to the page of the app, unless the person works in another program.
fn take_focus(ours: &Webview) {
    // SAFETY: the call only reads.
    let front = unsafe { GetForegroundWindow() };
    if ours.window().hwnd().is_ok_and(|window| window.0 == front) {
        let _ = ours.set_focus();
    }
}

/// Everything a new view needs until it stands.
struct Plan {
    ours: Webview,
    key: Key,
    parent: isize,
    outside: bool,
    see: Channel<Event>,
    done: Sender<Answer<()>>,
}

impl Plan {
    fn finish(&self, made: Windows<()>) {
        let _ = self.done.try_send(made.map_err(words));
    }

    fn build(self, environment: ICoreWebView2Environment) {
        let frame = match Frame::new(Some(HWND(self.parent as *mut c_void))) {
            Ok(frame) => frame,
            Err(error) => return self.finish(Err(error)),
        };
        let window = frame.0.get();
        let failed = self.done.clone();
        let outside = self.outside;
        let home = environment.clone();
        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
            move |code, controller| {
                let made = code.and_then(|()| {
                    let controller = controller.ok_or_else(windows::core::Error::empty)?;
                    // What stood here before crashed, or its page goes on in the other browser. A yes stays with the tab.
                    let allowed = find(&self.key)
                        .map(|before| before.state.allowed())
                        .unwrap_or_default();
                    let view = View {
                        page: unsafe { controller.CoreWebView2() }?,
                        controller,
                        frame: Rc::new(frame),
                        pointer: Rc::default(),
                        state: Rc::new(State::new(self.outside, self.see.clone(), allowed)),
                    };
                    view.set_up(&home, &self.ours)?;
                    // A view that is not visible hardly loads anything, so it waits out of sight instead.
                    view.place(UNSEEN, true)?;
                    let before =
                        VIEWS.with_borrow_mut(|views| views.insert(self.key.clone(), view));
                    if let Some(before) = before {
                        retire(before);
                    }
                    Ok(())
                });
                self.finish(made);
                Ok(())
            },
        ));
        if let Err(error) = unsafe { environment.CreateCoreWebView2Controller(window, &handler) } {
            // Its program may be gone.
            forget(outside);
            let _ = failed.try_send(Err(words(error)));
        }
    }

    fn begin(self, folder: PathBuf) {
        let outside = self.outside;
        let known = BROWSERS.with_borrow(|all| {
            let browser = all[usize::from(outside)].as_ref();
            browser.map(|browser| browser.environment.clone())
        });
        if let Some(environment) = known {
            return self.build(environment);
        }
        let flags = match rules::gate_port(self.ours.app_handle(), outside) {
            Ok(port) => flags(outside, port),
            Err(error) => return self.finish(Err(error.into())),
        };
        // Pages of the two never share anything that is kept.
        let folder = folder.join(if outside { "outside" } else { "here" });
        let failed = self.done.clone();
        let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |code, environment| {
                match code.and_then(|()| environment.ok_or_else(windows::core::Error::empty)) {
                    Ok(environment) => {
                        BROWSERS.with_borrow_mut(|all| {
                            all[usize::from(outside)] = Some(Browser {
                                environment: environment.clone(),
                                holder: None,
                            });
                        });
                        self.build(environment);
                    }
                    Err(error) => self.finish(Err(error)),
                }
                Ok(())
            },
        ));
        let options = CoreWebView2EnvironmentOptions::default();
        unsafe { options.set_additional_browser_arguments(flags) };
        let made = unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                &HSTRING::from(folder.as_os_str()),
                &ICoreWebView2EnvironmentOptions::from(options),
                &handler,
            )
        };
        if let Err(error) = made {
            let _ = failed.try_send(Err(words(error)));
        }
    }
}

const CLOSING: &str = "The app is closing.";

/// Makes one as `browser_new` wants it.
pub async fn make(
    key: Key,
    ours: Webview,
    outside: bool,
    see: Channel<Event>,
    folder: PathBuf,
) -> Answer<()> {
    let app = ours.app_handle().clone();
    let parent = ours.window().hwnd().map_err(|e| e.to_string())?.0 as isize;
    let (done, mut answer) = channel(1);
    let plan = Plan {
        key,
        ours,
        parent,
        outside,
        see,
        done,
    };
    app.run_on_main_thread(move || plan.begin(folder))
        .map_err(|e| e.to_string())?;
    answer.recv().await.unwrap_or_else(|| Err(CLOSING.into()))
}

pub async fn devtools(
    webview: &Webview,
    key: Key,
    method: String,
    params: String,
) -> Answer<String> {
    let (done, mut answer) = channel(1);
    let failed = done.clone();
    let work = move || {
        let handler =
            CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |code, text| {
                let why = |e: windows::core::Error| {
                    if text.is_empty() {
                        words(e)
                    } else {
                        text.clone()
                    }
                };
                let _ = done.try_send(code.map_err(why).map(|()| text.clone()));
                Ok(())
            }));
        let called = find(&key).and_then(|view| {
            let (method, params) = (HSTRING::from(method), HSTRING::from(params));
            unsafe {
                view.page
                    .CallDevToolsProtocolMethod(&method, &params, &handler)
            }
            .map_err(words)
        });
        if let Err(why) = called {
            let _ = failed.try_send(Err(why));
        }
    };
    webview
        .run_on_main_thread(work)
        .map_err(|e| e.to_string())?;
    answer
        .recv()
        .await
        .unwrap_or_else(|| Err("This page is closed.".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gate::{self, Border};
    use std::collections::BTreeSet;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{Ipv4Addr, SocketAddr, TcpListener};
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    /// Answers with what `page` makes of the path. Gives its address, and what it was asked for.
    fn serve(
        address: [u8; 4],
        page: impl Fn(&str) -> String + Send + Sync + 'static,
    ) -> (SocketAddr, Arc<Mutex<BTreeSet<String>>>) {
        let listener = TcpListener::bind((Ipv4Addr::from(address), 0)).unwrap();
        let at = listener.local_addr().unwrap();
        let asked = Arc::new(Mutex::new(BTreeSet::new()));
        let (heard, page) = (Arc::clone(&asked), Arc::new(page));
        std::thread::spawn(move || {
            for mut guest in listener.incoming().flatten() {
                let (heard, page) = (Arc::clone(&heard), Arc::clone(&page));
                std::thread::spawn(move || {
                    let mut line = String::new();
                    BufReader::new(&guest).read_line(&mut line)?;
                    let path = line.split(' ').nth(1).unwrap_or_default().to_string();
                    let answer = page(&path);
                    heard.lock().unwrap().insert(path);
                    guest.write_all(answer.as_bytes())
                });
            }
        });
        (at, asked)
    }

    /// Lets a page from outside try to reach a server of this computer in every way it knows. Gives what that server was
    /// asked for. Nothing leaves this computer: the page comes from 127.0.0.2, and no other name leads anywhere.
    fn attack(
        edge: &Path,
        check: impl Fn(&Border, &str, Vec<SocketAddr>) -> Option<Vec<SocketAddr>>
        + Send
        + Sync
        + 'static,
    ) -> BTreeSet<String> {
        const HTML: &str =
            "HTTP/1.1 200 OK\r\ncontent-type: text/html\r\nconnection: close\r\n\r\n";
        let (near, asked) = serve([127, 0, 0, 1], |_| HTML.into());
        let page = include_str!("attack.html").replace("PORT", &near.port().to_string());
        let (far, _) = serve([127, 0, 0, 2], move |path| match path.split_once('?') {
            Some(("/to", place)) => {
                format!("HTTP/1.1 302 Found\r\nlocation: {place}\r\nconnection: close\r\n\r\n")
            }
            // Edge ends when everything is loaded.
            Some(("/wait", _)) => {
                std::thread::sleep(Duration::from_secs(4));
                HTML.into()
            }
            _ => format!("{HTML}{page}"),
        });
        let border = Border::default();
        let gate = gate::open(move |host, port| {
            let found = match host {
                "far.test" => vec![far],
                "near.test" => vec![near],
                "localhost" | "127.0.0.1" => gate::look_up(host, port),
                _ => return None,
            };
            check(&border, host, found)
        })
        .unwrap();
        let folder = std::env::temp_dir().join(format!("novifex-attack-{}", near.port()));
        let shown = std::process::Command::new(edge)
            .args(["--headless=new", "--no-first-run", "--dump-dom"])
            .arg(format!("--user-data-dir={}", folder.display()))
            .raw_arg(flags(true, gate))
            .arg(format!("http://far.test:{}/", far.port()))
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(folder);
        assert!(String::from_utf8_lossy(&shown.stdout).contains("tried everything"));
        std::mem::take(&mut asked.lock().unwrap())
    }

    #[test]
    fn a_page_from_outside_reaches_nothing_here() {
        let edge = ["ProgramFiles(x86)", "ProgramFiles"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(|root| Path::new(&root).join("Microsoft/Edge/Application/msedge.exe"))
            .find(|edge| edge.exists());
        let Some(edge) = &edge else {
            eprintln!("Not checked, because it needs Microsoft Edge.");
            return;
        };
        let (held, free) = std::thread::scope(|all| {
            let held = all.spawn(|| {
                attack(edge, |border, host, found| {
                    border.check(host, found, || host == "far.test")
                })
            });
            let free = all.spawn(|| attack(edge, |_, _, found| Some(found)));
            (held.join().unwrap(), free.join().unwrap())
        });
        assert_eq!(held, BTreeSet::new());
        // Without the gate, the same page gets there.
        for host in ["ip", "local", "name"] {
            for way in [
                "fetch",
                "image",
                "script",
                "frame",
                "form",
                "socket",
                "redirect",
                "frame-redirect",
                "worker",
            ] {
                let path = format!("/{host}-{way}");
                assert!(free.contains(&path), "{path} is missing in {free:?}");
            }
        }
    }
}
