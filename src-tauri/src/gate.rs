//! The only way out for the pages in the browser pane: a small SOCKS5 server that asks about every host.
//!
//! The browser sends each connection to it with the name of the host, whatever part of a page asked for it: requests,
//! WebSockets, workers, or hints to connect early. It never looks up a name itself. So a host that is not allowed hears
//! nothing, not even through the name that was asked for. And what is looked up here is what is connected to, so a name
//! cannot stand for one address when it is checked and for another one right after that.

use std::collections::{BTreeMap, HashSet};
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(10);
/// How long one address of a host has before the next one is tried beside it, as browsers do.
const HEAD_START: Duration = Duration::from_millis(250);

// Answers of SOCKS5, see RFC 1928.
const FINE: u8 = 0;
const NOT_ALLOWED: u8 = 2;
const NOT_REACHED: u8 = 4;

/// Why a host cannot be reached. SOCKS5 has no way to tell the browser that it would pass on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trouble {
    NoSuchHost,
    Refused,
    NoAnswer,
}

/// What went wrong last with a port of a host, until it can be reached again.
static TROUBLES: Mutex<BTreeMap<(String, u16), Trouble>> = Mutex::new(BTreeMap::new());
/// A page can ask for as many hosts as it likes.
const MOST_TROUBLES: usize = 100;

pub fn trouble(host: &str, port: u16) -> Option<Trouble> {
    let troubles = TROUBLES.lock().expect("nothing panics while it holds this");
    troubles.get(&(host.into(), port)).copied()
}

fn remember(host: &str, port: u16, trouble: Option<Trouble>) {
    let mut troubles = TROUBLES.lock().expect("nothing panics while it holds this");
    let place = (host.to_string(), port);
    troubles.remove(&place);
    if let Some(trouble) = trouble {
        if troubles.len() == MOST_TROUBLES {
            troubles.clear();
        }
        troubles.insert(place, trouble);
    }
}

/// Gives the addresses of a host that a page may reach, or nothing if it may not reach the host at all.
type Find = dyn Fn(&str, u16) -> Option<Vec<SocketAddr>> + Send + Sync;

pub fn look_up(host: &str, port: u16) -> Vec<SocketAddr> {
    let found = (host, port).to_socket_addrs();
    found.map(Iterator::collect).unwrap_or_default()
}

/// Keeps pages from outside away from this computer and from the network around it, whatever name they use.
#[derive(Default)]
pub struct Border {
    /// Hosts that have led outside. Later they can lead nowhere else, or a page could open the way in for itself by
    /// changing what its own name stands for.
    far: Mutex<HashSet<String>>,
}

impl Border {
    /// `opened` tells whether the person has opened this very host, for example the page of their router.
    pub fn check(
        &self,
        host: &str,
        mut found: Vec<SocketAddr>,
        opened: impl FnOnce() -> bool,
    ) -> Option<Vec<SocketAddr>> {
        let name = host.to_ascii_lowercase();
        let name = name.trim_end_matches('.').trim_start_matches("www.");
        let ours = ours();
        let is_far =
            |to: &SocketAddr| !is_near(to.ip()) && !ours.iter().any(|a| beside(*a, to.ip()));
        let mut far = self.far.lock().expect("nothing panics while it holds this");
        if found.iter().any(is_far) {
            found.retain(is_far);
            far.insert(name.into());
            return Some(found);
        }
        let was_far = far.contains(name);
        drop(far);
        (found.is_empty() || (!was_far && opened())).then_some(found)
    }
}

/// Addresses of this computer, of a network at home or at work, and those that stand for several devices at once.
fn is_near(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(address) => {
            let [one, two, ..] = address.octets();
            // 100.64.0.0/10 is for networks behind a provider or a VPN.
            matches!((one, two), (0 | 127 | 224.., _) | (100, 64..=127))
                || address.is_private()
                || address.is_link_local()
        }
        IpAddr::V6(address) => {
            address.is_loopback()
                || address.is_unspecified()
                || address.is_multicast()
                || address.is_unique_local()
                || address.is_unicast_link_local()
        }
    }
}

/// The addresses that this computer has now.
#[cfg(windows)]
fn ours() -> Vec<IpAddr> {
    // A name that only Windows knows.
    let found = look_up("..localmachine", 0);
    found.iter().map(SocketAddr::ip).collect()
}

/// The addresses that this computer has now.
#[cfg(unix)]
fn ours() -> Vec<IpAddr> {
    let mut first = std::ptr::null_mut();
    // SAFETY: the call only writes the start of a list there.
    if unsafe { libc::getifaddrs(&raw mut first) } != 0 {
        return Vec::new();
    }
    let mut all = Vec::new();
    let mut next = first;
    // SAFETY: the list and what it points to live until it is freed below, and nobody uses it after that. The kind of an
    // address says which of the two shapes it has.
    unsafe {
        while let Some(one) = next.as_ref() {
            next = one.ifa_next;
            let Some(address) = one.ifa_addr.as_ref() else {
                continue;
            };
            match i32::from(address.sa_family) {
                libc::AF_INET => {
                    let address = one.ifa_addr.cast::<libc::sockaddr_in>().read_unaligned();
                    let bits = u32::from_be(address.sin_addr.s_addr);
                    all.push(IpAddr::V4(Ipv4Addr::from(bits)));
                }
                libc::AF_INET6 => {
                    let address = one.ifa_addr.cast::<libc::sockaddr_in6>().read_unaligned();
                    all.push(IpAddr::V6(address.sin6_addr.s6_addr.into()));
                }
                _ => {}
            }
        }
        libc::freeifaddrs(first);
    }
    all
}

/// With IPv6 every device at home has an address that can be reached from outside. The first half is the same for all.
fn beside(ours: IpAddr, other: IpAddr) -> bool {
    match (ours, other.to_canonical()) {
        (IpAddr::V6(ours), IpAddr::V6(other)) => ours.segments()[..4] == other.segments()[..4],
        (ours, other) => ours == other,
    }
}

/// Starts it for as long as the app runs, and gives its port on 127.0.0.1.
pub fn open(
    find: impl Fn(&str, u16) -> Option<Vec<SocketAddr>> + Send + Sync + 'static,
) -> io::Result<u16> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.local_addr()?.port();
    let find = Arc::new(find);
    thread::spawn(move || {
        for browser in listener.incoming().flatten() {
            let find = Arc::clone(&find);
            thread::spawn(move || pass(browser, &*find));
        }
    });
    Ok(port)
}

fn pass(mut browser: TcpStream, find: &Find) -> io::Result<()> {
    browser.set_read_timeout(Some(PATIENCE))?;
    let [5, ways] = take(&mut browser)? else {
        // A page that found the port and speaks HTTP to it.
        return Ok(());
    };
    io::copy(&mut (&browser).take(ways.into()), &mut io::sink())?;
    browser.write_all(&[5, 0])?;
    // It only asks for connections, and always gives the host as text.
    let [_, 1, _, 3, length] = take(&mut browser)? else {
        return Ok(());
    };
    let mut host = vec![0; length.into()];
    browser.read_exact(&mut host)?;
    let host = String::from_utf8_lossy(&host);
    let port = u16::from_be_bytes(take(&mut browser)?);
    let Some(found) = find(&host, port) else {
        return answer(&mut browser, NOT_ALLOWED);
    };
    let far = connect(found);
    remember(&host, port, far.as_ref().err().copied());
    let Ok(far) = far else {
        return answer(&mut browser, NOT_REACHED);
    };
    far.set_nodelay(true)?;
    answer(&mut browser, FINE)?;
    browser.set_read_timeout(None)?;
    let (back, home) = (far.try_clone()?, browser.try_clone()?);
    thread::spawn(move || flow(back, home));
    flow(browser, far);
    Ok(())
}

fn take<const N: usize>(from: &mut TcpStream) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    from.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn answer(browser: &mut TcpStream, code: u8) -> io::Result<()> {
    // The address after the code only matters to programs that want to be connected to.
    browser.write_all(&[5, code, 0, 1, 0, 0, 0, 0, 0, 0])
}

fn connect(addresses: Vec<SocketAddr>) -> Result<TcpStream, Trouble> {
    let mut trouble = Trouble::NoSuchHost;
    let mut take = |heard: io::Result<TcpStream>| {
        let failed = |why: io::Error| {
            let refused = why.kind() == io::ErrorKind::ConnectionRefused;
            // One that says no tells more than another one that says nothing.
            if refused || trouble != Trouble::Refused {
                trouble = if refused {
                    Trouble::Refused
                } else {
                    Trouble::NoAnswer
                };
            }
        };
        heard.map_err(failed).ok()
    };
    let (say, hear) = mpsc::channel();
    for address in addresses {
        let say = say.clone();
        thread::spawn(move || say.send(TcpStream::connect_timeout(&address, PATIENCE)));
        if let Some(far) = hear.recv_timeout(HEAD_START).ok().and_then(&mut take) {
            return Ok(far);
        }
    }
    drop(say);
    hear.iter().find_map(take).ok_or(trouble)
}

/// Until one side has said everything. An error means that nobody listens any more.
fn flow(mut from: TcpStream, mut to: TcpStream) {
    let _ = io::copy(&mut from, &mut to);
    let _ = to.shutdown(Shutdown::Write);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A server that says back what it hears, and counts who came.
    fn echo() -> (u16, Arc<std::sync::atomic::AtomicUsize>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let came = Arc::clone(&count);
        thread::spawn(move || {
            for guest in listener.incoming().flatten() {
                came.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                thread::spawn(move || flow(guest.try_clone().unwrap(), guest));
            }
        });
        (port, count)
    }

    fn ask(gate: u16, host: &str, port: u16) -> (TcpStream, u8) {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, gate)).unwrap();
        stream.write_all(&[5, 1, 0]).unwrap();
        assert_eq!(take(&mut stream).unwrap(), [5, 0]);
        let request = [
            &[5, 1, 0, 3, host.len() as u8],
            host.as_bytes(),
            &port.to_be_bytes(),
        ];
        stream.write_all(&request.concat()).unwrap();
        let said: [u8; 10] = take(&mut stream).unwrap();
        (stream, said[1])
    }

    #[test]
    fn lets_only_allowed_hosts_pass() {
        let (far, came) = echo();
        let gate = open(|host, port| (host == "127.0.0.1").then(|| look_up(host, port))).unwrap();

        let (mut stream, said) = ask(gate, "127.0.0.1", far);
        assert_eq!(said, FINE);
        stream.write_all(b"hello").unwrap();
        stream.shutdown(Shutdown::Write).unwrap();
        let mut heard = String::new();
        stream.read_to_string(&mut heard).unwrap();
        assert_eq!(heard, "hello");

        // Another name of the same server
        let (mut stream, said) = ask(gate, "localhost", far);
        assert_eq!(said, NOT_ALLOWED);
        assert_eq!(stream.read(&mut [0; 8]).unwrap(), 0);
        assert_eq!(came.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[test]
    fn tries_every_address_of_a_host() {
        // The server has only one of the two addresses of this name.
        let (far, _) = echo();
        assert!(connect(look_up("localhost", far)).is_ok());
        // Nobody listens there any more.
        let gone = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = gone.local_addr().unwrap().port();
        drop(gone);
        assert_eq!(
            connect(look_up("localhost", port)).err(),
            Some(Trouble::Refused)
        );
    }

    #[test]
    fn knows_why_a_host_cannot_be_reached() {
        let gate = open(|host, port| {
            Some(match host {
                "nowhere.test" => vec![],
                _ => look_up("127.0.0.1", port),
            })
        })
        .unwrap();
        let gone = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = gone.local_addr().unwrap().port();
        drop(gone);

        for (host, why) in [
            ("nowhere.test", Trouble::NoSuchHost),
            ("moving.test", Trouble::Refused),
        ] {
            assert_eq!(ask(gate, host, port).1, NOT_REACHED);
            assert_eq!(trouble(host, port), Some(why), "{host}");
        }
        let _back = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).unwrap();
        assert_eq!(ask(gate, "moving.test", port).1, FINE);
        assert_eq!(trouble("moving.test", port), None);
    }

    #[test]
    fn knows_what_is_near() {
        for near in [
            "127.0.0.1",
            "127.8.8.8",
            "0.0.0.0",
            "10.0.0.1",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.0.1",
            "169.254.169.254",
            "100.64.0.1",
            "224.0.0.251",
            "255.255.255.255",
            "::1",
            "::",
            "::ffff:127.0.0.1",
            "::ffff:192.168.0.1",
            "fe80::1",
            "fd00::1",
            "ff02::1",
        ] {
            assert!(is_near(near.parse().unwrap()), "{near}");
        }
        for far in [
            "203.0.113.1",
            "172.32.0.1",
            "192.169.0.1",
            "100.128.0.1",
            "2001:db8::1",
            "::ffff:203.0.113.1",
        ] {
            assert!(!is_near(far.parse().unwrap()), "{far}");
        }
        let at = |text: &str| -> IpAddr { text.parse().unwrap() };
        assert!(beside(at("2001:db8:1:2::3"), at("2001:db8:1:2:9::4")));
        assert!(beside(at("203.0.113.1"), at("::ffff:203.0.113.1")));
        assert!(!beside(at("2001:db8:1:2::3"), at("2001:db8:1:3::3")));
        assert!(!beside(at("203.0.113.1"), at("203.0.113.2")));
    }

    /// Without them, a page from outside could reach this computer by the address that others know it by.
    #[test]
    fn knows_the_addresses_of_this_computer() {
        let ours = ours();
        let far = ours.iter().find(|a| a.is_ipv4() && !a.is_loopback());
        let far = *far.expect("this computer is in a network");
        // Only an address of one's own can be used like this. Windows might ask the person about it.
        #[cfg(unix)]
        std::net::UdpSocket::bind((far, 0)).unwrap();
        assert!(ours.iter().any(|a| beside(*a, far)));
    }

    #[test]
    fn a_name_that_led_outside_does_not_lead_in() {
        let border = Border::default();
        let at = |all: &[&str]| -> Vec<SocketAddr> {
            let one = |text: &&str| SocketAddr::new(text.parse().unwrap(), 80);
            all.iter().map(one).collect()
        };
        let check = |host: &str, all: &[&str], opened: bool| border.check(host, at(all), || opened);
        let (near, far) = (["192.168.0.1"], ["203.0.113.1"]);

        assert_eq!(check("router.test", &near, false), None);
        assert_eq!(check("router.test", &near, true), Some(at(&near)));

        assert_eq!(check("www.example.com", &far, true), Some(at(&far)));
        for later in ["www.example.com", "example.com", "Example.com."] {
            assert_eq!(check(later, &near, true), None, "{later}");
        }
        let both = ["127.0.0.1", "203.0.113.1"];
        assert_eq!(check("both.example.com", &both, true), Some(at(&far)));
        assert_eq!(check("nowhere.example.com", &[], false), Some(vec![]));
    }

    #[test]
    fn does_not_answer_a_page_that_asks_it() {
        let gate = open(|host, port| Some(look_up(host, port))).unwrap();
        let mut page = TcpStream::connect((Ipv4Addr::LOCALHOST, gate)).unwrap();
        page.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
        assert!(!matches!(page.read(&mut [0; 8]), Ok(1..)));
    }
}
