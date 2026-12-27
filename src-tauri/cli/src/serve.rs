//! Speaks with the app: one order on each line of input, one note on each line of output.

use novifex_engine::Desk;
use novifex_wire::{Command, Event, Note, Order};
use std::io::{BufRead, Write};
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, channel};

pub fn serve() -> ExitCode {
    novifex_engine::keep_pipes_private();
    // One thread writes in the order in which things were told. So nobody who tells something waits for the app.
    let (tell, told) = channel();
    let writer = std::thread::spawn(move || write(&told));
    let events = tell.clone();
    let desk = Desk::open(novifex_engine::default_home(), move |event| {
        drop(events.send(Some(event)))
    });
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        match serde_json::from_str::<Order>(&line) {
            Ok(order) => {
                let quit = order.command == Command::Quit;
                desk.take(order.id, order.command);
                if quit {
                    break;
                }
            }
            Err(_) if line.trim().is_empty() => {}
            Err(error) => {
                let id = serde_json::from_str::<serde_json::Value>(&line)
                    .ok()
                    .and_then(|v| v["id"].as_u64())
                    .unwrap_or(0);
                let why = format!("The engine does not understand this order: {error}");
                let _ = tell.send(Some(Event::Refused { id, why }));
            }
        }
    }
    desk.close();
    let _ = tell.send(None);
    let _ = writer.join();
    ExitCode::SUCCESS
}

/// Numbers the notes and writes each one at once.
fn write(told: &Receiver<Option<Event>>) {
    let mut out = std::io::stdout().lock();
    let mut n = 0;
    while let Ok(Some(event)) = told.recv() {
        n += 1;
        let mut line =
            serde_json::to_string(&Note { n, event }).expect("a note is always valid JSON");
        line.push('\n');
        // The app may be gone. Reading ends as well then, and that ends the program.
        let _ = out.write_all(line.as_bytes()).and_then(|()| out.flush());
    }
}
