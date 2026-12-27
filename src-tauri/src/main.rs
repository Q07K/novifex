#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod alone;
#[cfg_attr(
    not(windows),
    expect(dead_code, reason = "no view of a page asks for it there yet")
)]
mod browser;
mod engine;
mod frame;
#[cfg_attr(
    all(not(windows), not(test)),
    expect(dead_code, reason = "no view of a page asks for it there yet")
)]
mod gate;
mod job;
#[cfg_attr(
    not(windows),
    expect(dead_code, reason = "no picture hangs at the mouse there yet")
)]
mod leaving;
mod places;
#[cfg(windows)]
mod pointer;
mod system;
mod terminal;
mod windows;

/// What a person hears where something is made for Windows only so far.
#[cfg(not(windows))]
const NOT_YET: &str = "Novifex cannot do this on this system yet.";

/// Starts the engine and opens the windows, unless another program does that for this folder.
fn begin(app: &tauri::AppHandle, start: alone::Start) -> Result<(), Box<dyn std::error::Error>> {
    let alone::Start::Go(bell) = start else {
        std::process::exit(0);
    };
    engine::start(app)?;
    windows::open_all(app)?;
    if let Some(bell) = bell {
        let app = app.clone();
        bell.answer(move || windows::come(&app).unwrap_or(false));
    }
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .manage(engine::Engine::default())
        .manage(windows::Windows::default())
        .manage(leaving::Leaving::default())
        .manage(places::Places::default())
        .manage(terminal::Terminals::default())
        .invoke_handler(tauri::generate_handler![
            browser::browser_new,
            browser::browser_do,
            browser::browser_devtools,
            browser::browser_clear,
            browser::browser_ready,
            engine::watch,
            engine::tell,
            frame::window_frame,
            frame::window_do,
            leaving::leaving_take,
            leaving::leaving_show,
            leaving::leaving_do,
            system::pick_folder,
            system::open_outside,
            windows::new_window,
            windows::window_at,
            windows::pass_on,
            windows::close_window,
            windows::close_heard,
            windows::close_now,
            windows::call_attention,
            places::keep_page,
            terminal::terminal_shells,
            terminal::terminal_open,
            terminal::terminal_type,
            terminal::terminal_resize,
            terminal::terminal_seen,
            terminal::terminal_close,
            terminal::terminal_is_there,
            terminal::terminal_programs,
            terminal::clipboard_text,
        ])
        .setup(|app| {
            let app = app.handle().clone();
            windows::guard(&app);
            let folder = places::data_folder(&app)?;
            if let Some(start) = alone::start(&folder, Some(alone::QUIET)) {
                return begin(&app, start);
            }
            let waiting = windows::wait(&app)?;
            std::thread::spawn(move || {
                let start = alone::start(&folder, None).expect("it waits for as long as it takes");
                if begin(&app, start).is_err() {
                    // Nobody may wait for ever.
                    std::process::exit(1);
                }
                let _ = waiting.destroy();
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            browser::on_event(window, event);
            frame::on_event(window, event);
            leaving::on_event(window, event);
            places::on_event(window, event);
            terminal::on_event(window, event);
            windows::on_event(window, event);
        })
        .on_page_load(|webview, load| {
            if load.event() == tauri::webview::PageLoadEvent::Started {
                terminal::on_load(webview);
                leaving::on_load(webview);
            }
        })
        .build(tauri::generate_context!())
        .expect("Novifex could not start")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                terminal::end_all(app);
                engine::stop(app);
            }
        });
}
