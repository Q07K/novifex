//! The pointer of the model: a small window with nothing but its picture, over a page of the browser. The page cannot know
//! of it, and it is in no picture that is taken of the page. It takes neither the mouse nor the keyboard, and the real
//! pointer stays with the person.

use crate::browser::{Picture, Point};
use std::cell::Cell;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Of one side, in pixels. Only something strange is larger.
const LARGEST: i32 = 256;

#[derive(Default)]
pub struct Pointer(Cell<HWND>);

impl Pointer {
    /// Shows it in `parent`, or hides it. It ends together with its parent.
    pub fn show(&self, parent: HWND, point: Option<Point>) -> Result<(), String> {
        let Some(point) = point else {
            // SAFETY: a window that is gone or was never there makes the call do nothing.
            unsafe { ShowWindow(self.0.get(), SW_HIDE) };
            return Ok(());
        };
        if self.0.get().is_null() {
            self.0.set(make(parent)?);
        }
        let own = self.0.get();
        if let Some(picture) = &point.picture {
            draw(own, picture)?;
        }
        let how = SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        // SAFETY: as above.
        unsafe { SetWindowPos(own, HWND_TOP, point.x, point.y, 0, 0, how) };
        Ok(())
    }
}

fn make(parent: HWND) -> Result<HWND, String> {
    let more = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE;
    let class = windows_sys::w!("Static");
    let none = null_mut();
    // SAFETY: "Static" is a class of Windows itself, and the parent is a window of this thread.
    let own = unsafe {
        CreateWindowExW(
            more,
            class,
            null(),
            WS_CHILD,
            0,
            0,
            1,
            1,
            parent,
            none,
            none,
            null(),
        )
    };
    if own.is_null() {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(own)
}

fn draw(own: HWND, picture: &Picture) -> Result<(), String> {
    let sides = 1..=LARGEST;
    let (width, height) = (picture.width, picture.height);
    if !sides.contains(&width)
        || !sides.contains(&height)
        || picture.pixels.len() != (width * height * 4) as usize
    {
        return Err("This is not a picture of a pointer.".into());
    }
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
    // SAFETY: the bitmap has room for exactly these bytes, and all that is made here is given back.
    let drawn = unsafe {
        let mut room = null_mut();
        let bitmap = CreateDIBSection(null_mut(), &about, DIB_RGB_COLORS, &mut room, null_mut(), 0);
        if bitmap.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        std::ptr::copy_nonoverlapping(picture.pixels.as_ptr(), room.cast(), picture.pixels.len());
        let from = CreateCompatibleDC(null_mut());
        let before = SelectObject(from, bitmap);
        let size = SIZE {
            cx: width,
            cy: height,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        let drawn = UpdateLayeredWindow(
            own,
            null_mut(),
            null(),
            &size,
            from,
            &POINT { x: 0, y: 0 },
            0,
            &blend,
            ULW_ALPHA,
        );
        let why = std::io::Error::last_os_error();
        SelectObject(from, before);
        DeleteDC(from);
        DeleteObject(bitmap);
        (drawn != 0).then_some(()).ok_or(why)
    };
    drawn.map_err(|why| why.to_string())
}
