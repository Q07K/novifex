//! A small HTTP/1.1 client. It exists because a reply must stop the moment the person says so: closing the socket is
//! what makes a model server stop writing, and the common blocking clients cannot close it while they wait.

use crate::Error;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// Shared between the person's stop button and the work.
#[derive(Clone, Debug, Default)]
pub struct Stop {
    own: Arc<AtomicBool>,
    /// The work that this one is a part of.
    whole: Option<Arc<Stop>>,
}

impl Stop {
    /// For a part of the work that can be stopped on its own. It also ends when the whole work is stopped.
    pub fn part(&self) -> Self {
        Self {
            own: Arc::default(),
            whole: Some(Arc::new(self.clone())),
        }
    }

    pub fn press(&self) {
        self.own.store(true, Ordering::Relaxed);
    }

    /// Whether this is the same one.
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.own, &other.own)
    }

    pub fn pressed(&self) -> bool {
        self.own.load(Ordering::Relaxed) || self.whole.as_ref().is_some_and(|w| w.pressed())
    }
}

const TICK: Duration = Duration::from_millis(100);
const CONNECT: Duration = Duration::from_secs(5);
/// Windows asks around in the network for many seconds before it says that a name does not exist.
const NAME: Duration = Duration::from_secs(2);
/// Error pages and model lists are small. A chat reply is read line by line and may be longer.
const MOST: usize = 8 << 20;

struct Address {
    tls: bool,
    host: String,
    port: u16,
    path: String,
}

fn parse(url: &str) -> Result<Address, Error> {
    let bad = |why: &str| Error::Address(format!("{why} ({url})"));
    let (tls, rest) = match url.split_once("://") {
        Some(("http", rest)) => (false, rest),
        Some(("https", rest)) => (true, rest),
        _ => return Err(bad("it must start with http:// or https://")),
    };
    let (host, path) = rest
        .find('/')
        .map_or((rest, "/"), |n| (&rest[..n], &rest[n..]));
    if host.contains('@') || url.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return Err(bad("it must not hold a name, a password or spaces"));
    }
    let default = if tls { 443 } else { 80 };
    let (name, port) = match host.rsplit_once(':') {
        Some((name, port)) if !port.contains(']') => (
            name,
            port.parse().map_err(|_| bad("the port is not a number"))?,
        ),
        _ => (host, default),
    };
    if name.is_empty() {
        return Err(bad("the host is missing"));
    }
    Ok(Address {
        tls,
        host: name.trim_matches(['[', ']']).to_string(),
        port,
        path: path.to_string(),
    })
}

trait Pipe: Read + Write + Send {}
impl<T: Read + Write + Send> Pipe for T {}

pub struct Answer {
    pub status: u16,
    /// Names in small letters.
    pub headers: Vec<(String, String)>,
    pipe: Box<dyn Pipe>,
    /// Bytes that arrived but were not used yet.
    ahead: Vec<u8>,
    body: Body,
    patience: Duration,
}

enum Body {
    Length(usize),
    /// Bytes left in this chunk. `None` before the first one.
    Chunked(Option<usize>),
    UntilClose,
    End,
}

pub struct Call<'a> {
    pub url: &'a str,
    pub key: Option<&'a str>,
    /// `None` makes it a GET.
    pub json: Option<&'a str>,
    /// How long the server may stay silent.
    pub patience: Duration,
}

pub fn send(call: &Call, stop: &Stop) -> Result<Answer, Error> {
    let method = if call.json.is_some() { "POST" } else { "GET" };
    send_as(method, call, &[("Accept", "*/*")], stop)
}

/// For servers that are not model servers: with another method and more headers.
pub fn send_as(
    method: &str,
    call: &Call,
    headers: &[(&str, &str)],
    stop: &Stop,
) -> Result<Answer, Error> {
    let to = parse(call.url)?;
    let body = call.json.unwrap_or("");
    let host = if to.host.contains(':') {
        format!("[{}]", to.host)
    } else {
        to.host.clone()
    };
    let mut head = format!(
        "{method} {} HTTP/1.1\r\nHost: {host}:{}\r\nConnection: close\r\n",
        to.path, to.port
    );
    for (name, value) in headers {
        if value.contains(['\r', '\n']) {
            return Err(Error::Address(format!(
                "the header {name} holds a line break"
            )));
        }
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    if let Some(key) = call.key.filter(|k| !k.is_empty()) {
        if key.contains(['\r', '\n']) {
            return Err(Error::Address("the API key holds a line break".into()));
        }
        head.push_str(&format!("Authorization: Bearer {key}\r\n"));
    }
    if call.json.is_some() {
        head.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            body.len()
        ));
    }
    head.push_str("\r\n");
    head.push_str(body);
    let mut answer = Answer {
        status: 0,
        headers: Vec::new(),
        pipe: deliver(to, head, call.patience, stop)?,
        ahead: Vec::new(),
        body: Body::UntilClose,
        patience: call.patience,
    };
    answer.read_head(stop)?;
    Ok(answer)
}

/// Connects and sends the request in a thread of its own. Looking up a name, connecting to a server that is not there
/// and writing to one that does not read cannot be interrupted, so after a stop nobody waits for that thread.
fn deliver(
    to: Address,
    request: String,
    patience: Duration,
    stop: &Stop,
) -> Result<Box<dyn Pipe>, Error> {
    let (tell, told) = channel();
    let stopped = stop.clone();
    std::thread::spawn(move || {
        let sent = connect(&to, patience).and_then(|mut pipe| {
            write(&mut *pipe, request.as_bytes(), patience, &stopped)?;
            Ok(pipe)
        });
        let _ = tell.send(sent);
    });
    loop {
        match told.recv_timeout(TICK) {
            Ok(sent) => return sent,
            Err(RecvTimeoutError::Timeout) if stop.pressed() => return Err(Error::Stopped),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                return Err(Error::Broken("the server stopped listening".into()));
            }
        }
    }
}

/// The addresses behind the name of a computer. Gives up soon, also when the system goes on looking.
pub fn look_up(host: &str, port: u16) -> std::io::Result<Vec<SocketAddr>> {
    let (tell, told) = channel();
    let host = host.to_string();
    std::thread::spawn(move || {
        let found = (host.as_str(), port).to_socket_addrs();
        let _ = tell.send(found.map(Iterator::collect));
    });
    told.recv_timeout(NAME)
        .unwrap_or_else(|_| Err(std::io::ErrorKind::TimedOut.into()))
}

fn connect(to: &Address, patience: Duration) -> Result<Box<dyn Pipe>, Error> {
    let place = format!("{}:{}", to.host, to.port);
    let gone = |e: std::io::Error| Error::Unreachable(format!("{place} ({e})"));
    let mut last = None;
    // "localhost" is often two addresses, and a server may listen on only one of them.
    let unknown = |_| Error::Unknown(to.host.clone());
    for address in look_up(&to.host, to.port).map_err(unknown)? {
        match TcpStream::connect_timeout(&address, CONNECT) {
            Ok(tcp) => {
                tcp.set_nodelay(true)
                    .and_then(|()| tcp.set_write_timeout(Some(patience)))
                    .and_then(|()| tcp.set_read_timeout(Some(TICK)))
                    .map_err(gone)?;
                if !to.tls {
                    return Ok(Box::new(tcp));
                }
                tcp.set_read_timeout(Some(CONNECT)).map_err(gone)?;
                let tls = native_tls::TlsConnector::new()
                    .map_err(|e| Error::Unreachable(e.to_string()))?;
                let safe = tls
                    .connect(&to.host, tcp)
                    .map_err(|e| Error::Unreachable(format!("{place} ({e})")))?;
                safe.get_ref().set_read_timeout(Some(TICK)).map_err(gone)?;
                return Ok(Box::new(safe));
            }
            Err(e) => last = Some(e),
        }
    }
    Err(last.map_or_else(|| Error::Unreachable(place.clone()), gone))
}

fn write(
    pipe: &mut dyn Pipe,
    mut bytes: &[u8],
    patience: Duration,
    stop: &Stop,
) -> Result<(), Error> {
    while !bytes.is_empty() {
        if stop.pressed() {
            return Err(Error::Stopped);
        }
        // In parts, so that a stop counts between them.
        match pipe.write(&bytes[..bytes.len().min(64 << 10)]) {
            Ok(0) => return Err(Error::Broken("the server stopped listening".into())),
            Ok(n) => bytes = &bytes[n..],
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) if is_quiet(&e) => return Err(silent(patience)),
            Err(e) => return Err(Error::Broken(e.to_string())),
        }
    }
    pipe.flush().map_err(|e| Error::Broken(e.to_string()))
}

fn silent(patience: Duration) -> Error {
    Error::Broken(format!("no word for {} seconds", patience.as_secs()))
}

fn is_quiet(e: &std::io::Error) -> bool {
    matches!(
        e.kind(),
        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
    )
}

impl Answer {
    /// Waits for more bytes. `false` means the server closed the connection.
    fn fill(&mut self, stop: &Stop) -> Result<bool, Error> {
        let since = Instant::now();
        let mut some = [0; 16 << 10];
        loop {
            if stop.pressed() {
                return Err(Error::Stopped);
            }
            match self.pipe.read(&mut some) {
                Ok(0) => return Ok(false),
                Ok(n) => {
                    self.ahead.extend_from_slice(&some[..n]);
                    return Ok(true);
                }
                Err(e) if is_quiet(&e) => {
                    if since.elapsed() > self.patience {
                        return Err(silent(self.patience));
                    }
                }
                // Many servers close a finished connection without saying goodbye first.
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::ConnectionAborted | ErrorKind::UnexpectedEof
                    ) =>
                {
                    return Ok(false);
                }
                Err(e) => return Err(Error::Broken(e.to_string())),
            }
        }
    }

    /// One line of the protocol itself, without its line break.
    fn protocol_line(&mut self, stop: &Stop) -> Result<String, Error> {
        loop {
            if let Some(end) = self.ahead.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = self.ahead.drain(..=end).collect();
                return Ok(String::from_utf8_lossy(&line).trim_end().to_string());
            }
            if self.ahead.len() > 64 << 10 || !self.fill(stop)? {
                return Err(Error::Broken("the answer is not HTTP".into()));
            }
        }
    }

    fn read_head(&mut self, stop: &Stop) -> Result<(), Error> {
        loop {
            let first = self.protocol_line(stop)?;
            let status = first
                .strip_prefix("HTTP/1.")
                .and_then(|rest| rest.get(2..5))
                .and_then(|code| code.parse().ok());
            self.status = status.ok_or_else(|| Error::Broken("the answer is not HTTP".into()))?;
            self.body = Body::UntilClose;
            self.headers.clear();
            loop {
                let line = self.protocol_line(stop)?;
                let Some((name, value)) = line.split_once(':') else {
                    break;
                };
                let name = name.to_ascii_lowercase();
                self.headers.push((name.clone(), value.trim().to_string()));
                match name.as_str() {
                    "content-length" => self.body = Body::Length(value.trim().parse().unwrap_or(0)),
                    "transfer-encoding" if value.to_ascii_lowercase().contains("chunked") => {
                        self.body = Body::Chunked(None)
                    }
                    _ => {}
                }
            }
            if self.status != 100 {
                return Ok(());
            }
        }
    }

    /// The next piece of the body, or `None` at its end.
    pub fn piece(&mut self, stop: &Stop) -> Result<Option<Vec<u8>>, Error> {
        loop {
            match self.body {
                Body::End => return Ok(None),
                Body::Length(0) => self.body = Body::End,
                Body::Chunked(None | Some(0)) => {
                    let mut line = self.protocol_line(stop)?;
                    if matches!(self.body, Body::Chunked(Some(_))) {
                        // The line break after the chunk before.
                        line = self.protocol_line(stop)?;
                    }
                    let size = line.split(';').next().unwrap_or("").trim();
                    let size = usize::from_str_radix(size, 16)
                        .map_err(|_| Error::Broken("a chunk has no size".into()))?;
                    self.body = if size == 0 {
                        Body::End
                    } else {
                        Body::Chunked(Some(size))
                    };
                }
                Body::UntilClose if self.ahead.is_empty() => {
                    if !self.fill(stop)? {
                        self.body = Body::End;
                    }
                }
                _ if self.ahead.is_empty() => {
                    if !self.fill(stop)? {
                        return Err(Error::Broken("the reply ended in the middle".into()));
                    }
                }
                Body::UntilClose => return Ok(Some(std::mem::take(&mut self.ahead))),
                Body::Length(ref mut left) | Body::Chunked(Some(ref mut left)) => {
                    let n = self.ahead.len().min(*left);
                    *left -= n;
                    return Ok(Some(self.ahead.drain(..n).collect()));
                }
            }
        }
    }

    pub fn text(&mut self, stop: &Stop) -> Result<String, Error> {
        let mut all = Vec::new();
        while let Some(piece) = self.piece(stop)? {
            all.extend(piece);
            if all.len() > MOST {
                return Err(Error::Broken("the answer is far too long".into()));
            }
        }
        Ok(String::from_utf8_lossy(&all).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_stops_alone_and_with_the_whole() {
        let whole = Stop::default();
        let (one, two) = (whole.part(), whole.part());
        one.press();
        assert!(one.pressed() && !two.pressed() && !whole.pressed());
        whole.press();
        assert!(two.pressed() && two.part().pressed());
    }

    #[test]
    fn a_name_that_nobody_has_is_refused_soon() {
        let since = Instant::now();
        assert!(look_up("no-such-computer.invalid", 80).is_err());
        assert!(since.elapsed() < NAME * 2, "{:?}", since.elapsed());
        assert!(!look_up("localhost", 80).unwrap().is_empty());
    }

    #[test]
    fn a_stop_counts_while_the_server_does_not_read() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let stop = Stop::default();
        let press = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            press.press();
        });
        let since = Instant::now();
        let call = Call {
            url: &url,
            key: None,
            json: Some(&"x".repeat(64 << 20)),
            patience: Duration::from_secs(60),
        };
        assert!(matches!(send(&call, &stop), Err(Error::Stopped)));
        assert!(since.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_server_that_never_reads_is_given_up() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let (tell, told) = channel();
        std::thread::spawn(move || {
            let call = Call {
                url: &url,
                key: None,
                json: Some(&"x".repeat(64 << 20)),
                patience: Duration::from_millis(300),
            };
            let _ = tell.send(send(&call, &Stop::default()).err());
        });
        let found = told.recv_timeout(Duration::from_secs(10));
        assert!(
            matches!(&found, Ok(Some(Error::Broken(why))) if why.starts_with("no word")),
            "{found:?}"
        );
    }

    #[test]
    fn reads_an_address() {
        let a = parse("http://localhost:8000/v1/models").unwrap();
        assert_eq!(
            (a.tls, a.host.as_str(), a.port, a.path.as_str()),
            (false, "localhost", 8000, "/v1/models")
        );
        let a = parse("https://[::1]/x").unwrap();
        assert_eq!((a.tls, a.host.as_str(), a.port), (true, "::1", 443));
        for bad in [
            "localhost:8000",
            "ftp://a",
            "http://",
            "http://a:b/",
            "http://me:pw@a/",
            "http://a/ b",
        ] {
            assert!(matches!(parse(bad), Err(Error::Address(_))), "{bad}");
        }
    }
}
