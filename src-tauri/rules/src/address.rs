//! Which web addresses stay on this computer.

use std::net::IpAddr;

/// Whether this host, with or without a port, always means this computer. src/browser/addresses.js does the same for the
/// screens.
pub fn is_here(place: &str) -> bool {
    let host = match place.strip_prefix('[') {
        Some(six) => six.split(']').next(),
        None => place.split(':').next(),
    };
    let host = host.unwrap_or_default().to_ascii_lowercase();
    let host = host.strip_suffix('.').unwrap_or(&host);
    match host.parse::<IpAddr>() {
        Ok(address) => address.to_canonical().is_loopback(),
        Err(_) => host == "localhost" || host.ends_with(".localhost"),
    }
}

#[cfg(test)]
mod tests {
    use super::is_here;
    use std::collections::BTreeMap;

    #[test]
    fn answers_the_same_as_the_screens() {
        let all = include_str!("../../../test/here.json");
        let all: BTreeMap<String, Vec<String>> = serde_json::from_str(all).unwrap();
        for (name, places) in all {
            for place in places {
                assert_eq!(is_here(&place), name == "here", "{place}");
            }
        }
    }
}
