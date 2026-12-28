//! A page from outside against the flags and the gate that hold it, in a real browser.

use super::pipe;
use crate::gate::{self, Border};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::path::Path;
use std::process::Command;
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

#[cfg(windows)]
fn give_flags(command: &mut Command, gate: u16) {
    use std::os::windows::process::CommandExt;
    // As one text, because that is how WebView2 gets them.
    command.raw_arg(super::webview2::flags(true, gate));
}

#[cfg(not(windows))]
fn give_flags(command: &mut Command, gate: u16) {
    command.args(super::rules::flags(true, gate));
}

/// Lets a page from outside try to reach a server of this computer in every way it knows. Gives what that server was
/// asked for. Nothing leaves this computer: the page comes from 127.0.0.2, and no other name leads anywhere.
fn attack(
    program: &Path,
    check: impl Fn(&Border, &str, Vec<SocketAddr>) -> Option<Vec<SocketAddr>> + Send + Sync + 'static,
) -> BTreeSet<String> {
    const HTML: &str = "HTTP/1.1 200 OK\r\ncontent-type: text/html\r\nconnection: close\r\n\r\n";
    let (near, asked) = serve([127, 0, 0, 1], |_| HTML.into());
    let page = include_str!("attack.html").replace("PORT", &near.port().to_string());
    let (far, _) = serve([127, 0, 0, 2], move |path| match path.split_once('?') {
        Some(("/to", place)) => {
            format!("HTTP/1.1 302 Found\r\nlocation: {place}\r\nconnection: close\r\n\r\n")
        }
        // The browser ends when everything is loaded.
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
    let mut command = Command::new(program);
    command
        .args(["--headless=new", "--no-first-run", "--dump-dom"])
        .arg(format!("--user-data-dir={}", folder.display()));
    give_flags(&mut command, gate);
    let page = format!("http://far.test:{}/", far.port());
    let shown = command.arg(page).output().unwrap();
    let _ = std::fs::remove_dir_all(folder);
    assert!(String::from_utf8_lossy(&shown.stdout).contains("tried everything"));
    std::mem::take(&mut asked.lock().unwrap())
}

#[test]
fn a_page_from_outside_reaches_nothing_here() {
    let Some(program) = &pipe::program() else {
        eprintln!("Not checked, because it needs a browser of the family of Chromium.");
        return;
    };
    let (held, free) = std::thread::scope(|all| {
        let held = all.spawn(|| {
            attack(program, |border, host, found| {
                border.check(host, found, || host == "far.test")
            })
        });
        let free = all.spawn(|| attack(program, |_, _, found| Some(found)));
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
