//! How Windows shows it.

use super::{
    About, BEGINS, Drawn, EDGE, HALF, LONGEST, Order, QUIET, Rect, SIGN, Step, TIME, at_mouse,
    between, cut, ease,
};
use crate::windows::{self, Place};
use std::ptr::{null, null_mut};
use std::sync::Once;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};
use tauri::Window;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::Xps::{PW_CLIENTONLY, PrintWindow};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::PCWSTR;

const CLASS: PCWSTR = windows_sys::w!("NovifexLeaving");
const NOWHERE: i32 = -32000;

/// Takes a picture of the window, and answers whether that worked. After that, a thread does what `steps` say.
pub fn hang(window: &Window, steps: Receiver<Step>) -> Result<(), String> {
    let source = window.hwnd().map_err(|e| e.to_string())?.0 as usize;
    let (tell, taken) = channel();
    // Everything that is drawn or shown belongs to this thread and ends with it.
    std::thread::spawn(move || {
        let page = take(source as HWND);
        let _ = tell.send(page.as_ref().map(|_| ()).map_err(Clone::clone));
        let Ok(page) = page else { return };
        let (drawn, answer) = loop {
            match steps.recv() {
                Ok(Step::Show(drawn, answer)) => break (drawn, answer),
                Ok(Step::Do(Order::End)) | Err(_) => return,
                Ok(Step::Do(_)) => {}
            }
        };
        let shown = Shown::new(page, &drawn);
        let _ = answer.send(shown.as_ref().map(|_| ()).map_err(Clone::clone));
        if let Ok(shown) = shown {
            shown.run(&drawn.about, &steps);
        }
    });
    taken.recv().map_err(|e| e.to_string())?
}

/// What a person sees of a new window of ours: its page, and a line around it. Beside and below, Windows keeps an edge that
/// nobody sees, to resize it.
fn seen(place: Place, edge: i32) -> Rect {
    [
        f64::from(place.x + edge - 1),
        f64::from(place.y),
        f64::from(place.width + 2),
        f64::from(place.height + 2),
    ]
}

/// Physical pixels for each one of a page, on the screen at this place.
fn scale_at(x: i32, y: i32) -> (f64, u32) {
    let (mut dpi, mut other) = (96, 0);
    // SAFETY: the call only writes the two numbers.
    unsafe {
        let screen = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        GetDpiForMonitor(screen, MDT_EFFECTIVE_DPI, &mut dpi, &mut other);
    }
    (f64::from(dpi) / 96.0, dpi)
}

/// A picture in memory, blue, green, red and how solid it is, from the top down.
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    pixels: *mut u8,
    width: i32,
    height: i32,
}

impl Canvas {
    fn new(width: i32, height: i32) -> Result<Self, String> {
        let about = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // From the top down.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: `drop` gives back what is made here.
        unsafe {
            let mut room = null_mut();
            let bitmap =
                CreateDIBSection(null_mut(), &about, DIB_RGB_COLORS, &mut room, null_mut(), 0);
            if bitmap.is_null() {
                return Err(why());
            }
            let dc = CreateCompatibleDC(null_mut());
            let before = SelectObject(dc, bitmap);
            Ok(Self {
                dc,
                bitmap,
                before,
                pixels: room.cast(),
                width,
                height,
            })
        }
    }

    fn pixels(&mut self) -> &mut [[u8; 4]] {
        let count = self.width as usize * self.height as usize;
        // SAFETY: the bitmap has room for exactly these, lives as long as `self`, and nothing is left to draw into it.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.pixels.cast(), count)
        }
    }

    /// Lays a picture of the page (red, green, blue, how solid) over the upper end.
    fn lay(&mut self, over: &[u8]) {
        let (over, _) = over.as_chunks::<4>();
        for (to, &[red, green, blue, solid]) in self.pixels().iter_mut().zip(over) {
            let mix = |new: u8, old: u8| {
                let solid = u32::from(solid);
                ((u32::from(new) * solid + u32::from(old) * (255 - solid) + 127) / 255) as u8
            };
            *to = [
                mix(blue, to[0]),
                mix(green, to[1]),
                mix(red, to[2]),
                mix(255, to[3]),
            ];
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: all three were made in `new`.
        unsafe {
            SelectObject(self.dc, self.before);
            DeleteDC(self.dc);
            DeleteObject(self.bitmap);
        }
    }
}

fn why() -> String {
    std::io::Error::last_os_error().to_string()
}

/// The window as it is now. From itself and not from the screen, where another one may lie over it.
fn take(source: HWND) -> Result<Canvas, String> {
    let mut inner = RECT::default();
    // SAFETY: a window that is gone has no size.
    unsafe { GetClientRect(source, &mut inner) };
    let page = Canvas::new(inner.right.max(1), inner.bottom.max(1))?;
    // The second flag brings what the graphics card has drawn, which is all of a page.
    // SAFETY: the picture lives through the call.
    if unsafe { PrintWindow(source, page.dc, PW_CLIENTONLY | PW_RENDERFULLCONTENT) } == 0 {
        return Err("The window gave no picture.".into());
    }
    Ok(page)
}

/// Draws the window that the tabs are going to be.
fn picture(page: &Canvas, Drawn { about, row, .. }: &Drawn) -> Result<Canvas, String> {
    let mut whole = Canvas::new(about.width, about.height)?;
    let (red, green, blue) = about.ground;
    whole.pixels().fill([blue, green, red, 255]);
    if let Some(pane) = about.pane {
        let parts = cut(
            pane,
            about.head,
            about.hold,
            about.width - 2 * about.around,
            about.height - about.bar - about.around,
        );
        for (from, x, y) in parts {
            // SAFETY: both pictures live through the call, and a part outside of them stays as it is.
            unsafe {
                BitBlt(
                    whole.dc,
                    about.around + x,
                    about.bar + y,
                    from.width,
                    from.height,
                    page.dc,
                    from.x,
                    from.y,
                    SRCCOPY,
                )
            };
        }
        for pixel in whole.pixels() {
            pixel[3] = 255;
        }
    }
    whole.lay(row);
    Ok(whole)
}

unsafe extern "system" fn hear(own: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message != WM_ERASEBKGND {
        // SAFETY: everything is passed on as it came.
        return unsafe { DefWindowProcW(own, message, w, l) };
    }
    // Only the edge of this is seen.
    // SAFETY: Windows gives a place to draw to, and the brush is given back.
    unsafe {
        let mut inner = RECT::default();
        GetClientRect(own, &mut inner);
        let brush = CreateSolidBrush(GetWindowLongPtrW(own, GWLP_USERDATA) as COLORREF);
        FillRect(w as HDC, &inner, brush);
        DeleteObject(brush);
    }
    1
}

/// A window that nobody can use, and that has no place in the taskbar.
fn window(more: WINDOW_EX_STYLE) -> Result<HWND, String> {
    static ONCE: Once = Once::new();
    let quiet = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
    // SAFETY: the class is there before the window, and the window ends with `Shown`.
    let own = unsafe {
        let program = GetModuleHandleW(null());
        ONCE.call_once(|| {
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(hear),
                hInstance: program,
                lpszClassName: CLASS,
                ..Default::default()
            });
        });
        CreateWindowExW(
            quiet | more,
            CLASS,
            null(),
            WS_POPUP,
            NOWHERE,
            NOWHERE,
            1,
            1,
            null_mut(),
            null_mut(),
            program,
            null(),
        )
    };
    (!own.is_null()).then_some(own).ok_or_else(why)
}

/// Gives a window this picture. `solid` weakens all of it.
fn dress(own: HWND, picture: &Canvas, solid: u8) {
    let size = SIZE {
        cx: picture.width,
        cy: picture.height,
    };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        SourceConstantAlpha: solid,
        AlphaFormat: AC_SRC_ALPHA as u8,
        ..Default::default()
    };
    // SAFETY: the picture lives through the call, and a window that is gone makes it do nothing.
    unsafe {
        UpdateLayeredWindow(
            own,
            null_mut(),
            null(),
            &size,
            picture.dc,
            &POINT { x: 0, y: 0 },
            0,
            &blend,
            ULW_ALPHA,
        )
    };
}

/// Windows itself makes the picture smaller and larger, which it does as fast as the screen can show it. For that, the picture hangs
/// in a window outside of every screen.
struct Shown {
    whole: HWND,
    own: HWND,
    sign: HWND,
    link: isize,
    /// They stay as long as the windows that show them.
    _picture: Canvas,
    words: Canvas,
}

impl Shown {
    fn new(page: Canvas, drawn: &Drawn) -> Result<Self, String> {
        let picture = picture(&page, drawn)?;
        let mut words = Canvas::new(drawn.about.sign.0, drawn.about.sign.1)?;
        // Its colours are weakened by how solid it is, as Windows wants it.
        words.lay(&drawn.sign);
        let mut shown = Self {
            whole: window(0)?,
            own: null_mut(),
            sign: null_mut(),
            link: 0,
            _picture: picture,
            words,
        };
        shown.own = window(WS_EX_TOPMOST)?;
        shown.sign = window(WS_EX_TOPMOST)?;
        dress(shown.whole, &shown._picture, 255);
        // SAFETY: the windows are ours, and the values live through the calls.
        unsafe {
            ShowWindow(shown.whole, SW_SHOWNOACTIVATE);
            let round = DWMWCP_ROUND;
            DwmSetWindowAttribute(
                shown.own,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&raw const round).cast(),
                size_of_val(&round) as u32,
            );
            if DwmRegisterThumbnail(shown.own, shown.whole, &mut shown.link) < 0 {
                return Err("Windows does not show the picture.".into());
            }
        }
        Ok(shown)
    }

    /// Puts it there. `edge` is how wide its edge is, in physical pixels, and `solid` goes from 0 to 1, also for the sign.
    fn put(&self, at: Rect, edge: f64, colour: COLORREF, solid: f64, sign: f64) {
        let [x, y, width, height] = at.map(|side| side.round() as i32);
        let edge = edge.round() as i32;
        let part = |solid: f64| (solid.clamp(0.0, 1.0) * 255.0).round() as u8;
        let look = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
            rcDestination: RECT {
                left: edge,
                top: edge,
                right: width - edge,
                bottom: height - edge,
            },
            opacity: 255,
            fVisible: 1,
            ..Default::default()
        };
        let how = SWP_NOACTIVATE | SWP_SHOWWINDOW;
        // SAFETY: the windows are ours, and the values live through the calls.
        unsafe {
            SetLayeredWindowAttributes(self.own, 0, part(solid), LWA_ALPHA);
            if SetWindowLongPtrW(self.own, GWLP_USERDATA, colour as isize) != colour as isize {
                InvalidateRect(self.own, null(), 1);
                // The outer pixel of the edge is drawn by Windows.
                DwmSetWindowAttribute(
                    self.own,
                    DWMWA_BORDER_COLOR as u32,
                    (&raw const colour).cast(),
                    size_of_val(&colour) as u32,
                );
            }
            SetWindowPos(self.own, HWND_TOPMOST, x, y, width, height, how);
            DwmUpdateThumbnailProperties(self.link, &look);
        }
        dress(self.sign, &self.words, part(sign.min(solid)));
        let (left, top) = (
            x + (width - self.words.width) / 2,
            y + (f64::from(height) * SIGN) as i32 - self.words.height / 2,
        );
        // SAFETY: as above.
        unsafe { SetWindowPos(self.sign, HWND_TOPMOST, left, top, 0, 0, how | SWP_NOSIZE) };
    }

    /// Follows the mouse until the page says what comes next, and returns when nothing is left to see.
    fn run(&self, about: &About, steps: &Receiver<Step>) {
        let time = if about.still {
            0.001
        } else {
            TIME.as_secs_f64()
        };
        let mut before = Instant::now();
        let mut held = before;
        let (mut away, mut over) = (false, false);
        /// Since when it grows, from where and to where.
        struct Way {
            since: Instant,
            from: Rect,
            to: Rect,
        }
        let mut way: Option<Way> = None;
        // How much of it is there, from 0 to 1.
        let mut there = 0.0_f64;
        let mut last = None;
        loop {
            listen();
            let now = Instant::now();
            let (mouse, holds) = windows::mouse();
            let (scale, _) = scale_at(mouse.0, mouse.1);
            let size = BEGINS + (HALF - BEGINS) * ease(there);
            let here = at_mouse(mouse, about.room, scale, size);
            match steps.try_recv() {
                Ok(Step::Do(Order::Away(is))) => away = is,
                Ok(Step::Do(Order::Grow(place))) => {
                    let (_, dpi) = scale_at(
                        place.x + place.width as i32 / 2,
                        place.y + place.height as i32 / 2,
                    );
                    // SAFETY: these only look something up.
                    let edge = unsafe {
                        GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi)
                            + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
                    };
                    let to = seen(place, edge);
                    way = Some(Way {
                        since: now,
                        from: here,
                        to,
                    });
                }
                Ok(Step::Do(Order::End)) | Err(TryRecvError::Disconnected) => over = true,
                Ok(Step::Show(..)) | Err(TryRecvError::Empty) => {}
            }
            if holds {
                held = now;
            }
            over |= match &way {
                Some(way) => now - way.since > LONGEST,
                None => now - held > QUIET,
            };
            let step = (now - before).as_secs_f64() / time;
            before = now;
            let shows = !over && (way.is_some() || !away);
            there = (there + if shows { step } else { -step }).clamp(0.0, 1.0);
            if over && there == 0.0 {
                return;
            }
            let next = match &way {
                Some(way) => {
                    let gone = (now - way.since).as_secs_f64() / time;
                    let part = ease(gone);
                    let edge = EDGE * scale + (1.0 - EDGE * scale) * part;
                    let colour = blend(about.edge, about.line, part);
                    // What it says is no longer true.
                    let sign = 1.0 - gone * 2.0;
                    (between(way.from, way.to, part), edge, colour, there, sign)
                }
                None => {
                    let colour = blend(about.edge, about.line, 0.0);
                    (here, EDGE * scale, colour, ease(there), 1.0)
                }
            };
            if last != Some(next) {
                self.put(next.0, next.1, next.2, next.3, next.4);
                last = Some(next);
            }
            // Until the screen shows the next picture.
            // SAFETY: it only waits. Without a screen it does not, and then the pause below must do.
            if unsafe { DwmFlush() } < 0 {
                std::thread::sleep(Duration::from_millis(16));
            }
        }
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        // SAFETY: all of these are ours or null, and this is their thread.
        unsafe {
            if self.link != 0 {
                DwmUnregisterThumbnail(self.link);
            }
            for window in [self.sign, self.own, self.whole] {
                DestroyWindow(window);
            }
        }
    }
}

/// As Windows writes a colour: blue, green, red.
fn blend(from: (u8, u8, u8), to: (u8, u8, u8), part: f64) -> COLORREF {
    let mix = |from: u8, to: u8| {
        (f64::from(from) + (f64::from(to) - f64::from(from)) * part).round() as u32
    };
    mix(from.0, to.0) | mix(from.1, to.1) << 8 | mix(from.2, to.2) << 16
}

/// A thread with windows has to hear what Windows tells them.
fn listen() {
    // SAFETY: the message is only used here.
    unsafe {
        let mut message = MSG::default();
        while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
            DispatchMessageW(&message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grows_from_the_mouse_to_the_new_window() {
        let small = at_mouse((1000, 500), (800.0, 600.0), 1.5, HALF);
        assert_eq!(small, [940.0, 485.0, 600.0, 450.0]);
        let place = Place {
            x: 700,
            y: -1700,
            width: 1200,
            height: 800,
            maximized: false,
        };
        // What Windows says about such a window.
        let to = seen(place, 8);
        assert_eq!(to, [707.0, -1700.0, 1202.0, 802.0]);
        assert_eq!(between(small, to, 0.0), small);
        assert_eq!(between(small, to, 1.0), to);
    }

    #[test]
    fn a_colour_goes_over_into_another() {
        assert_eq!(blend((255, 0, 16), (0, 0, 0), 0.0), 0x10_00ff);
        assert_eq!(blend((255, 0, 16), (1, 2, 3), 1.0), 0x03_0201);
    }

    #[test]
    fn what_is_not_solid_lets_the_picture_through() {
        let mut canvas = Canvas::new(1, 3).unwrap();
        canvas.pixels().fill([10, 20, 30, 255]);
        canvas.lay(&[200, 100, 50, 255, 200, 100, 50, 0]);
        assert_eq!(
            canvas.pixels(),
            [[50, 100, 200, 255], [10, 20, 30, 255], [10, 20, 30, 255]]
        );
    }
}
