//! Over the buttons that the page draws lies a strip of ours that nobody sees and that tells Windows what they are. So
//! Windows offers its layouts over the second one, and a window whose page hangs can still be closed. A right click on the
//! strip offers to move it, too.

use super::{Act, Look};
use crate::engine::Engine;
use std::cell::Cell;
use std::ptr::{null, null_mut};
use std::sync::Once;
use std::sync::mpsc::{Sender, channel};
use tauri::{Manager, WebviewWindow, Window};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ValidateRect;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::PCWSTR;

/// Of one button, in pixels of the page. The same as in src/layout/WindowButtons.vue.
const WIDTH: f64 = 48.0;
const HEIGHT: f64 = 40.0;
/// From left to right.
const BUTTONS: [u32; 3] = [HTMINBUTTON, HTMAXBUTTON, HTCLOSE];
const CLASS: PCWSTR = windows_sys::w!("NovifexButtons");
/// Asks the strip to show the menu of its window. WebView2 must not wait for that inside of a call of ours.
const MENU: u32 = WM_APP;

struct Strip {
    /// Physical pixels for each one of the page, which can be zoomed.
    scale: Cell<f64>,
    look: Cell<Look>,
    tell: Sender<Look>,
}

impl Strip {
    fn show(&self, look: Look) {
        if self.look.replace(look) != look {
            let _ = self.tell.send(look);
        }
    }

    /// The mouse is on this button. While one is held down, the others do not care.
    fn point(&self, at: Option<usize>) {
        let look = self.look.get();
        let over = at.filter(|_| look.down.is_none() || look.down == at);
        self.show(Look { over, ..look });
    }
}

/// The button at `x` in a strip that is so wide.
fn button_at(x: i32, width: i32) -> Option<usize> {
    let inside = width > 0 && (0..width).contains(&x);
    inside.then(|| (x * BUTTONS.len() as i32 / width) as usize)
}

/// Lays the strip over the buttons of a new window.
pub fn add(window: &WebviewWindow) -> tauri::Result<()> {
    let window = window.as_ref().window();
    // A window hears only in the thread that made it.
    window.clone().run_on_main_thread(move || {
        let (Ok(parent), Ok(scale)) = (window.hwnd(), window.scale_factor()) else {
            return;
        };
        let (tell, looks) = channel::<Look>();
        // Not from the strip itself: Windows may call it while Tauri is busy with something that must not be disturbed.
        std::thread::spawn(move || {
            for look in looks {
                let line = serde_json::json!({ "window": { "frame": look } }).to_string();
                let _ = window.state::<Engine>().say_to(window.label(), &line);
            }
        });
        make(
            parent.0,
            Strip {
                scale: Cell::new(scale),
                look: Cell::default(),
                tell,
            },
        );
        place(parent.0);
    })
}

fn make(parent: HWND, strip: Strip) -> HWND {
    static ONCE: Once = Once::new();
    // SAFETY: the class is there before the window, and `hear` frees what the window gets here.
    unsafe {
        let program = GetModuleHandleW(null());
        ONCE.call_once(|| {
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(hear),
                hInstance: program,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpszClassName: CLASS,
                ..Default::default()
            });
        });
        let strip = Box::into_raw(Box::new(strip));
        let style = WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS;
        CreateWindowExW(
            0,
            CLASS,
            null(),
            style,
            0,
            0,
            0,
            0,
            parent,
            null_mut(),
            program,
            strip.cast(),
        )
    }
}

/// Only in the thread of the windows.
fn strip_of<T>(parent: HWND, work: impl FnOnce(HWND, &Strip) -> T) -> Option<T> {
    // SAFETY: a window of this class has its strip for as long as it lives, and nobody ends it meanwhile.
    unsafe {
        let own = FindWindowExW(parent, null_mut(), CLASS, null());
        let strip = GetWindowLongPtrW(own, GWLP_USERDATA) as *const Strip;
        strip.as_ref().map(|strip| work(own, strip))
    }
}

/// Puts the strip into the corner, over everything else in the window.
fn place(parent: HWND) {
    strip_of(parent, |own, strip| {
        let mut room = RECT::default();
        // SAFETY: both windows are there, see `strip_of`.
        let maximized = unsafe {
            GetClientRect(parent, &mut room);
            IsZoomed(parent) != 0
        };
        // In the taskbar.
        if room.right == 0 {
            return;
        }
        let size = |length: f64| (length * strip.scale.get()).round() as i32;
        let (width, height) = (size(WIDTH * BUTTONS.len() as f64), size(HEIGHT));
        let left = room.right - width;
        // SAFETY: as above.
        unsafe { SetWindowPos(own, HWND_TOP, left, 0, width, height, SWP_NOACTIVATE) };
        let look = strip.look.get();
        // The buttons went away from under the mouse.
        let over = look.over.filter(|_| look.maximized == maximized);
        strip.show(Look {
            over,
            maximized,
            ..look
        });
    });
}

/// The window has another size.
pub fn resized(window: &Window) {
    if let Ok(parent) = window.hwnd() {
        place(parent.0);
    }
}

/// Lets Windows say when the mouse leaves the strip, or that it is not there at all.
fn follow(own: HWND) {
    let mut wish = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE | TME_NONCLIENT,
        hwndTrack: own,
        dwHoverTime: 0,
    };
    // SAFETY: `wish` is what the call wants, and it takes no memory of ours.
    unsafe { TrackMouseEvent(&mut wish) };
}

/// Does what the button does.
fn press(parent: HWND, button: usize) {
    // SAFETY: these only ask the window, and they accept one that is gone.
    unsafe {
        let order = match BUTTONS[button] {
            HTMINBUTTON => SC_MINIMIZE,
            HTMAXBUTTON if IsZoomed(parent) != 0 => SC_RESTORE,
            HTMAXBUTTON => SC_MAXIMIZE,
            _ => SC_CLOSE,
        };
        PostMessageW(parent, WM_SYSCOMMAND, order as usize, 0);
    }
}

/// The menu that a right click on a title bar shows.
fn menu(parent: HWND) {
    // SAFETY: the window is there, because its strip asks for this, and the menu belongs to it.
    unsafe {
        let menu = GetSystemMenu(parent, 0);
        let maximized = IsZoomed(parent) != 0;
        for (item, on) in [
            (SC_RESTORE, maximized),
            (SC_MOVE, !maximized),
            (SC_SIZE, !maximized),
            (SC_MAXIMIZE, !maximized),
        ] {
            EnableMenuItem(menu, item, if on { MF_ENABLED } else { MF_GRAYED });
        }
        let mut at = POINT::default();
        GetCursorPos(&mut at);
        let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON;
        let order = TrackPopupMenu(menu, flags, at.x, at.y, 0, parent, null());
        if order != 0 {
            PostMessageW(parent, WM_SYSCOMMAND, order as usize, 0);
        }
    }
}

unsafe extern "system" fn hear(own: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: Windows calls this for windows of our class only. `make` gives each of them a strip, which lives until the
    // last message.
    unsafe {
        if message == WM_NCCREATE {
            let made = &*(l as *const CREATESTRUCTW);
            SetWindowLongPtrW(own, GWLP_USERDATA, made.lpCreateParams as isize);
            return 1;
        }
        let kept = GetWindowLongPtrW(own, GWLP_USERDATA) as *mut Strip;
        let Some(strip) = kept.as_ref() else {
            return DefWindowProcW(own, message, w, l);
        };
        let parent = GetParent(own);
        let look = strip.look.get();
        let mut box_ = RECT::default();
        // A place on the screen or in the strip, both with a sign: a screen can be left of the main one.
        let (x, y) = (l as i16 as i32, (l >> 16) as i16 as i32);
        match message {
            WM_NCHITTEST => {
                GetWindowRect(own, &mut box_);
                // The upper edge of the window, which makes it higher. Something of Tauri below the strip knows what to do.
                let edge = GetSystemMetricsForDpi(SM_CYFRAME, GetDpiForWindow(own));
                if IsZoomed(parent) == 0 && y - box_.top < edge {
                    return HTTRANSPARENT as LRESULT;
                }
                let at = button_at(x - box_.left, box_.right - box_.left);
                at.map_or(HTTRANSPARENT as LRESULT, |n| BUTTONS[n] as LRESULT)
            }
            WM_NCMOUSEMOVE => {
                strip.point(BUTTONS.iter().position(|b| *b as usize == w));
                follow(own);
                DefWindowProcW(own, message, w, l)
            }
            WM_NCMOUSELEAVE => {
                strip.point(None);
                0
            }
            // The second one of two quick clicks comes under another name.
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
                let at = BUTTONS.iter().position(|b| *b as usize == w);
                strip.show(Look {
                    over: at,
                    down: at,
                    ..look
                });
                // From now on the mouse belongs to the strip, also outside of it.
                SetCapture(own);
                0
            }
            WM_MOUSEMOVE | WM_LBUTTONUP if look.down.is_some() => {
                GetClientRect(own, &mut box_);
                let inside = (0..box_.bottom).contains(&y);
                strip.point(button_at(x, box_.right).filter(|_| inside));
                if message == WM_LBUTTONUP {
                    let pressed = strip.look.get().over;
                    ReleaseCapture();
                    follow(own);
                    if let Some(button) = pressed {
                        press(parent, button);
                    }
                }
                0
            }
            // The button came up, or something else took the mouse away.
            WM_CAPTURECHANGED => {
                strip.show(Look { down: None, ..look });
                0
            }
            WM_NCLBUTTONUP => 0,
            WM_NCRBUTTONUP | MENU => {
                menu(parent);
                0
            }
            // The page below is what a person sees.
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                ValidateRect(own, null());
                0
            }
            WM_NCDESTROY => {
                SetWindowLongPtrW(own, GWLP_USERDATA, 0);
                drop(Box::from_raw(kept));
                0
            }
            _ => DefWindowProcW(own, message, w, l),
        }
    }
}

pub fn look(window: &Window, scale: f64) -> Look {
    let Ok(parent) = window.hwnd() else {
        return Look::default();
    };
    strip_of(parent.0, |_, strip| strip.scale.set(scale));
    place(parent.0);
    strip_of(parent.0, |_, strip| strip.look.get()).unwrap_or_default()
}

pub fn act(window: &Window, act: Act) -> tauri::Result<()> {
    let parent = window.hwnd()?.0;
    match act {
        Act::Drag => return window.start_dragging(),
        Act::Menu => {
            // SAFETY: this only leaves a message.
            strip_of(parent, |own, _| unsafe { PostMessageW(own, MENU, 0, 0) });
        }
        Act::Minimize => press(parent, 0),
        Act::Maximize => press(parent, 1),
        Act::Close => press(parent, 2),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::Receiver;

    /// A window with a strip of 144 x 40, and what the page would hear.
    fn window() -> (HWND, HWND, Receiver<Look>) {
        // SAFETY: "Static" is a class of Windows itself. Nobody sees the window.
        let parent = unsafe {
            CreateWindowExW(
                0,
                windows_sys::w!("Static"),
                null(),
                WS_POPUP,
                0,
                0,
                400,
                300,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            )
        };
        let (tell, looks) = channel();
        let strip = Strip {
            scale: Cell::new(1.0),
            look: Cell::default(),
            tell,
        };
        let own = make(parent, strip);
        place(parent);
        (parent, own, looks)
    }

    fn send(own: HWND, message: u32, w: u32, x: i32, y: i32) -> LRESULT {
        let l = (x as u16 as u32 | (y as u16 as u32) << 16) as LPARAM;
        // SAFETY: the window belongs to this thread.
        unsafe { SendMessageW(own, message, w as usize, l) }
    }

    /// What the window was asked to do.
    fn asked(parent: HWND) -> Option<u32> {
        let mut message = MSG::default();
        // SAFETY: `message` is there to be filled.
        let found = unsafe {
            PeekMessageW(
                &mut message,
                parent,
                WM_SYSCOMMAND,
                WM_SYSCOMMAND,
                PM_REMOVE,
            )
        };
        (found != 0).then_some(message.wParam as u32)
    }

    #[test]
    fn windows_knows_the_buttons_as_its_own() {
        let (parent, own, _) = window();
        let mut at = RECT::default();
        // SAFETY: the window belongs to this thread.
        unsafe { GetWindowRect(own, &mut at) };
        assert_eq!((at.left, at.top, at.right, at.bottom), (256, 0, 400, 40));
        let found = [256, 303, 304, 351, 352, 399].map(|x| send(own, WM_NCHITTEST, 0, x, 20));
        let wanted = [
            HTMINBUTTON,
            HTMINBUTTON,
            HTMAXBUTTON,
            HTMAXBUTTON,
            HTCLOSE,
            HTCLOSE,
        ];
        assert_eq!(found, wanted.map(|b| b as LRESULT));
        // The edge above them belongs to the window, unless it fills the screen.
        assert_eq!(send(own, WM_NCHITTEST, 0, 380, 1), HTTRANSPARENT as LRESULT);
        // SAFETY: as above.
        unsafe { DestroyWindow(parent) };
    }

    #[test]
    fn a_button_works_when_the_mouse_comes_up_on_it() {
        let (parent, own, looks) = window();
        let seen = || looks.try_iter().last().unwrap();
        send(own, WM_NCMOUSEMOVE, HTCLOSE, 380, 20);
        assert_eq!((seen().over, asked(parent)), (Some(2), None));
        send(own, WM_NCLBUTTONDOWN, HTCLOSE, 380, 20);
        assert_eq!(seen().down, Some(2));
        send(own, WM_LBUTTONUP, 0, 120, 20);
        assert_eq!((seen().down, asked(parent)), (None, Some(SC_CLOSE)));

        // Whoever changes their mind goes away with the mouse.
        send(own, WM_NCLBUTTONDOWN, HTMAXBUTTON, 330, 20);
        send(own, WM_MOUSEMOVE, 0, 120, 20);
        assert_eq!(seen().over, None);
        send(own, WM_MOUSEMOVE, 0, 60, 90);
        send(own, WM_LBUTTONUP, 0, 60, 90);
        assert_eq!((seen().down, asked(parent)), (None, None));

        send(own, WM_NCLBUTTONDOWN, HTMAXBUTTON, 330, 20);
        send(own, WM_LBUTTONUP, 0, 60, 20);
        assert_eq!(asked(parent), Some(SC_MAXIMIZE));
        // SAFETY: the window belongs to this thread.
        unsafe { DestroyWindow(parent) };
    }
}
