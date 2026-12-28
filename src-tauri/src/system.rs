//! Small things the page cannot do itself.

use std::path::Path;
use tauri::{Url, Webview};

#[tauri::command]
pub async fn pick_folder(webview: Webview) -> Option<String> {
    let dialog = rfd::AsyncFileDialog::new().set_parent(&webview.window());
    let folder = dialog.pick_folder().await?;
    Some(folder.path().to_string_lossy().into())
}

/// What may leave the app: a web address for the browser of the system, or a path to show in its folder.
/// Nothing is ever started, because the text can come from a model.
enum Outside {
    Page(String),
    Path(String),
}

fn outside(target: &str) -> Result<Outside, String> {
    if let Ok(url) = Url::parse(target)
        && matches!(url.scheme(), "http" | "https")
    {
        return Ok(Outside::Page(url.into()));
    }
    let path = Path::new(target);
    if path.is_absolute() && !target.contains('"') && path.exists() {
        return Ok(Outside::Path(target.into()));
    }
    Err("Only web addresses and existing files can be opened.".into())
}

// Elsewhere it waits a moment, and the windows must not wait with it.
#[cfg_attr(windows, tauri::command)]
#[cfg_attr(not(windows), tauri::command(async))]
pub fn open_outside(target: String) -> Result<(), String> {
    if open(outside(&target)?) {
        Ok(())
    } else {
        Err("The system could not open it.".into())
    }
}

/// Whether the system took it.
#[cfg(windows)]
fn open(what: Outside) -> bool {
    let (file, arguments) = match what {
        Outside::Page(url) => (url, String::new()),
        Outside::Path(path) => {
            let path = path.replace('/', "\\");
            ("explorer.exe".into(), format!("/select,\"{path}\""))
        }
    };
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (verb, file, arguments) = (wide("open"), wide(&file), wide(&arguments));
    // SAFETY: the three texts end with a zero and live through the call.
    let result = unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            arguments.as_ptr(),
            std::ptr::null(),
            windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        )
    };
    // Values up to 32 are errors.
    result as usize > 32
}

/// Whether the system took it. Only a page or a folder is given to it: it would start a program that is given as a file.
#[cfg(not(windows))]
fn open(what: Outside) -> bool {
    let mut command = std::process::Command::new(if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    });
    match what {
        Outside::Page(url) => command.arg(url),
        // The Finder can show the file in its folder.
        Outside::Path(path) if cfg!(target_os = "macos") => command.arg("-R").arg(path),
        Outside::Path(path) => command.arg(Path::new(&path).parent().unwrap_or(Path::new("/"))),
    };
    command.stdin(std::process::Stdio::null());
    command.spawn().is_ok_and(|child| took(child, PATIENCE))
}

/// A program that finds nothing to open with says so well before that.
#[cfg(not(windows))]
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(3);

/// Whether this program did its work, or still does it after this time. It may go on for as long as what it opened.
#[cfg(not(windows))]
fn took(mut child: std::process::Child, patience: std::time::Duration) -> bool {
    let since = std::time::Instant::now();
    while since.elapsed() < patience {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
            Err(_) => return false,
        }
    }
    std::thread::spawn(move || child.wait());
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn it_is_told_when_nothing_opens() {
        let run = |line: &str| {
            let child = std::process::Command::new("sh").args(["-c", line]).spawn();
            took(child.unwrap(), std::time::Duration::from_millis(500))
        };
        assert!(run("exit 0"));
        // What xdg-open says when it knows no program for it.
        assert!(!run("sleep .1; exit 3"));
        // A browser that was not open yet.
        assert!(run("sleep 2; exit 1"));
    }

    #[test]
    fn only_pages_and_existing_paths_leave_the_app() {
        assert!(matches!(
            outside("https://example.com/a?b=c"),
            Ok(Outside::Page(_))
        ));
        let here = std::env::current_exe().unwrap();
        assert!(matches!(
            outside(&here.to_string_lossy()),
            Ok(Outside::Path(_))
        ));
        for bad in [
            "file:///C:/Windows/system32/calc.exe",
            "calc.exe",
            "javascript:alert(1)",
            "ms-settings:",
            "C:\\no\\such\\file",
            "",
        ] {
            assert!(outside(bad).is_err(), "{bad}");
        }
    }
}
