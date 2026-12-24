#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{Url, WebviewUrl, WebviewWindowBuilder, webview::NewWindowResponse};

/// The shell shows its own pages only. Tauri serves them from this origin on Windows.
fn is_app_page(url: &Url) -> bool {
    url.origin().ascii_serialization() == "http://tauri.localhost"
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                // Replaced by the page's own <title>. The smoke test relies on that to know the page loaded.
                .title("Starting")
                .on_document_title_changed(|window, title| {
                    let _ = window.set_title(&title);
                })
                .inner_size(960.0, 640.0)
                .min_inner_size(480.0, 400.0)
                .zoom_hotkeys_enabled(true)
                .on_navigation(is_app_page)
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Novifex could not start");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowed(url: &str) -> bool {
        is_app_page(&url.parse().unwrap())
    }

    #[test]
    fn stays_on_its_own_pages() {
        assert!(allowed("http://tauri.localhost/"));
        assert!(allowed("http://tauri.localhost/index.html#top"));
        for url in [
            "https://example.com/",
            "http://tauri.localhost.example.com/",
            "http://tauri.localhost@example.com/",
            "http://tauri.localhost:8080/",
            "http://127.0.0.1/",
            "file:///C:/Windows/win.ini",
            "data:text/html,hi",
            "about:blank",
        ] {
            assert!(!allowed(url), "{url}");
        }
    }
}
