//! What only Windows needs or offers.

use std::sync::OnceLock;
use tauri::{AppHandle, WebviewWindow, WebviewWindowBuilder, Window, Wry};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2Controller, ICoreWebView2Settings5,
};
use windows::core::Interface;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, GA_ROOT, GetAncestor, IsWindowVisible, SW_SHOWNOACTIVATE, ShowWindow,
    WM_CLOSE, WindowFromPoint,
};

/// Nothing in our windows needs the network: the pages come out of the program, and the engine does the rest. So their
/// browser finds no host at all and asks no proxy. Without this, it would connect to a host before it stops the page in
/// the preview that wants to go there, and the name of a host can already carry something out. The first two are what
/// Tauri would set. The third gives each page in a preview a program of its own. Without it all of them share one, and a
/// page in an endless loop stops the others.
const FLAGS: &str = concat!(
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection ",
    "--autoplay-policy=no-user-gesture-required ",
    "--enable-features=IsolateSandboxedIframes:grouping/per-document ",
    r#"--no-proxy-server --host-resolver-rules="MAP * ~NOTFOUND""#
);

type Builder<'a> = WebviewWindowBuilder<'a, Wry, AppHandle>;

/// Keeps the page of a new window away from the network.
#[expect(clippy::unnecessary_wraps, reason = "elsewhere it can fail")]
pub fn offline(window: Builder<'_>) -> tauri::Result<Builder<'_>> {
    Ok(window.additional_browser_args(FLAGS))
}

/// For `instead`, which Windows calls without anything of ours.
static APP: OnceLock<AppHandle> = OnceLock::new();

/// Every line for a page and every order that ends a window goes through a window of Tauri that nobody sees. For Windows
/// it is a visible one all the same, so a program that asks this one to close may take it for ours, for example while
/// ours is minimised. It would end then: no page would hear anything again, no window could be closed, and the engine
/// would work on unseen. So it stays, and our window is asked instead. This must run before any of ours is open.
pub fn guard(app: &AppHandle) {
    let _ = APP.set(app.clone());
    keep_all();
}

/// Keeps the visible windows of this thread from ending when they are asked to close.
fn keep_all() {
    // SAFETY: `keep` is what the call wants, and it takes no memory of ours.
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(keep), 0) };
}

unsafe extern "system" fn keep(window: HWND, _: LPARAM) -> windows_sys::core::BOOL {
    // SAFETY: Windows has just named this window of our thread, and `instead` lives as long as the program.
    unsafe {
        if IsWindowVisible(window) != 0 {
            SetWindowSubclass(window, Some(instead), 0, 0);
        }
    }
    1
}

unsafe extern "system" fn instead(
    window: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if message != WM_CLOSE {
        // SAFETY: everything is passed on as it came.
        return unsafe { DefSubclassProc(window, message, w, l) };
    }
    if let Some(app) = APP.get() {
        super::close_one(app);
    }
    0
}

/// Two fingers would move what the page shows away from under the strip of frame.rs, and nobody would tell it. The zoom of
/// Ctrl and the wheel stays.
pub fn set_up(window: &WebviewWindow) -> tauri::Result<()> {
    window.with_webview(|view| {
        // SAFETY: the page is there, and this is its thread.
        let _ = unsafe { stop_pinching(&view.controller()) };
    })
}

/// # Safety
/// Only in the thread of the page.
unsafe fn stop_pinching(controller: &ICoreWebView2Controller) -> windows::core::Result<()> {
    unsafe {
        let settings = controller.CoreWebView2()?.Settings()?;
        let settings: ICoreWebView2Settings5 = settings.cast()?;
        settings.SetIsPinchZoomEnabled(false)
    }
}

/// Nobody asks for one here.
pub fn show_pass(_: &WebviewWindow, _: String) -> tauri::Result<()> {
    Ok(())
}

/// Shows the window without taking the keyboard away from the person.
pub fn show_quietly(window: &WebviewWindow) -> tauri::Result<()> {
    let handle = window.hwnd()?.0;
    // SAFETY: the window exists, because we hold it.
    unsafe { ShowWindow(handle, SW_SHOWNOACTIVATE) };
    Ok(())
}

/// Whether a window only hears of the mouse on another one when no button is down any more.
pub fn hears_late() -> bool {
    false
}

/// The place of this point inside a window, if the window is the one that a person sees there. That can also be one of
/// another program.
pub fn seen_at(x: i32, y: i32) -> impl Fn(&Window) -> Option<(i32, i32)> {
    // SAFETY: both only look something up, and both accept a window that is gone.
    let top = unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) };
    move |window| {
        let page = window.inner_position().ok()?;
        (window.hwnd().ok()?.0 == top).then_some((x - page.x, y - page.y))
    }
}

/// Where the mouse is, in physical pixels, and whether its main button is down.
pub fn mouse() -> ((i32, i32), bool) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetSystemMetrics, SM_SWAPBUTTON,
    };
    if let Some(at) = super::told() {
        return (at, true);
    }
    let mut at = POINT::default();
    // SAFETY: these only look something up. The last one asks for a button of the mouse itself, whatever it is used for.
    let down = unsafe {
        GetCursorPos(&mut at);
        let main = if GetSystemMetrics(SM_SWAPBUTTON) == 0 {
            VK_LBUTTON
        } else {
            VK_RBUTTON
        };
        GetAsyncKeyState(main.into()) < 0
    };
    ((at.x, at.y), down)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_nobody_sees_stays_when_it_is_asked_to_close() {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        // Like the one of Tauri: visible for Windows, but without a size and never in front.
        // SAFETY: "Static" is a class of Windows itself, and the window belongs to this thread.
        let make = || unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
                windows_sys::w!("Static"),
                std::ptr::null(),
                WS_POPUP | WS_VISIBLE,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        // SAFETY: both accept a window that is gone.
        let survives = |window| unsafe {
            SendMessageW(window, WM_CLOSE, 0, 0);
            IsWindow(window) != 0
        };
        assert!(!survives(make()));
        let kept = make();
        keep_all();
        assert!(survives(kept));
        // SAFETY: the window belongs to this thread.
        assert!(unsafe { DestroyWindow(kept) } != 0);
    }
}
