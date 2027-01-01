//! The texts that introduce two sides of a link to each other.
//!
//! The game carries them, so they come from outside and nothing in them is trusted:
//! each has a limit, and one that does not read is refused whole.

use serde::{Deserialize, Serialize};

use crate::machine::MOST_ROUTES;
use crate::wire::PACKET_LIMIT;

const VERSION: u8 = 1;
/// The longest signal, in bytes. A description of two data channels is about 1 KiB.
pub const SIGNAL_LIMIT: usize = 16 * 1024;
const ROUTE_LIMIT: usize = 1024;

/// One address the other side may try.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Route {
    pub candidate: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fragment: Option<String>,
}

impl Route {
    /// The address and port, when this is one at a relay.
    #[cfg(any(test, not(target_arch = "wasm32")))]
    pub(crate) fn relay(&self) -> Option<(&str, u16)> {
        // "candidate:1 1 udp 41885695 203.0.113.1 40000 typ relay ..."
        let mut words = self.candidate.split_ascii_whitespace().skip(4);
        let (address, port) = (words.next()?, words.next()?.parse().ok()?);
        (words.next() == Some("typ") && words.next() == Some("relay")).then_some((address, port))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Body {
    Offer(String),
    Answer(String),
    Route(Route),
    /// Every route was sent.
    RoutesEnd,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Signal {
    /// The connection this is about. The offering side picks the number.
    pub link: u64,
    pub body: Body,
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    v: u8,
    /// Hexadecimal, because a JSON number loses digits in a browser.
    link: String,
    body: Body,
}

impl Signal {
    /// The signal in `text`, or nothing when it is not one this version knows.
    pub(crate) fn read(text: &str) -> Option<Self> {
        if text.len() > SIGNAL_LIMIT {
            return None;
        }
        let envelope: Envelope = serde_json::from_str(text).ok()?;
        if envelope.v != VERSION {
            return None;
        }
        if let Body::Route(route) = &envelope.body {
            let length = |text: &Option<String>| text.as_ref().map_or(0, String::len);
            if route.candidate.len() + length(&route.mid) + length(&route.fragment) > ROUTE_LIMIT {
                return None;
            }
        }
        Some(Self {
            link: u64::from_str_radix(&envelope.link, 16).ok()?,
            body: envelope.body,
        })
    }

    pub(crate) fn write(&self) -> String {
        serde_json::to_string(&Envelope {
            v: VERSION,
            link: format!("{:016x}", self.link),
            body: self.body.clone(),
        })
        .expect("a signal holds only text and numbers")
    }
}

/// Whether a description asks for data channels and nothing else, such as sound, and
/// takes the largest message there is. The routes in it are limited like the later ones.
pub(crate) fn usable(sdp: &str) -> bool {
    // Hosts differ in what they read a line as: some skip spaces, take a name in any case
    // or end a line at `\r`. What any of them could take for such a line counts here.
    if sdp.replace("\r\n", "\n").contains('\r') {
        return false;
    }
    let values = |kind: &'static str| {
        sdp.lines()
            .filter_map(|line| line.split_once('='))
            .filter(move |(found, _)| found.trim().eq_ignore_ascii_case(kind))
            .map(|(_, value)| value.trim())
    };
    let between = [':', ' ', '\t'];
    let attributes = |name: &'static str| {
        values("a").filter_map(move |value| {
            let value = value.trim_start_matches(between);
            let end = value.find(between).unwrap_or(value.len());
            let (found, rest) = value.split_at(end);
            found
                .eq_ignore_ascii_case(name)
                .then(|| rest.trim_start_matches(between))
        })
    };
    let mut sections = values("m");
    let only_data = sections
        .next()
        .is_some_and(|media| media.starts_with("application "))
        && sections.next().is_none();
    // Without this line it is 64 KiB, and 0 is no limit (RFC 8841).
    let mut limits = attributes("max-message-size");
    let large_enough = limits.all(|limit| {
        limit
            .parse::<usize>()
            .is_ok_and(|limit| limit == 0 || limit >= PACKET_LIMIT)
    });
    let routes = attributes("candidate");
    only_data && large_enough && routes.count() <= MOST_ROUTES
}

/// A relayed route also names the address that asked for it. Nothing needs that, and the
/// other player is not to learn it.
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn without_origin(candidate: String) -> String {
    let words: Vec<_> = candidate.split(' ').collect();
    match words.iter().position(|word| *word == "raddr") {
        Some(at) if words[..at].ends_with(&["typ", "relay"]) => {
            let rest = words.get(at + 4..).unwrap_or_default();
            [&words[..at], &["raddr", "0.0.0.0", "rport", "9"], rest]
                .concat()
                .join(" ")
        }
        _ => candidate,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signals_read_back_as_written() {
        let route = Route {
            candidate: "candidate:1 1 udp 1 192.0.2.1 9 typ host".into(),
            mid: Some("0".into()),
            line: Some(0),
            fragment: None,
        };
        for body in [
            Body::Offer("v=0\r\n".into()),
            Body::Answer("v=0\r\n\"".into()),
            Body::Route(route),
            Body::RoutesEnd,
        ] {
            let signal = Signal {
                link: u64::MAX,
                body,
            };
            assert_eq!(Signal::read(&signal.write()), Some(signal));
        }
    }

    #[test]
    fn a_route_at_a_relay_has_an_address() {
        let relay = |candidate: &str| {
            let candidate = candidate.into();
            let route = Route {
                candidate,
                ..Route::default()
            };
            route
                .relay()
                .map(|(address, port)| (address.to_owned(), port))
        };
        assert_eq!(
            relay("candidate:1 1 udp 5 203.0.113.1 40000 typ relay raddr 0.0.0.0 rport 0"),
            Some(("203.0.113.1".into(), 40000))
        );
        assert_eq!(
            relay("candidate:1 1 udp 5 203.0.113.1 40000 typ host"),
            None
        );
        assert_eq!(relay("relay"), None);
    }

    #[test]
    fn other_texts_are_refused() {
        let end = Signal {
            link: 1,
            body: Body::RoutesEnd,
        }
        .write();
        assert!(Signal::read(&end.replace("\"v\":1", "\"v\":2")).is_none());
        assert!(Signal::read(&end[1..]).is_none());
        assert!(Signal::read("").is_none());
        assert!(Signal::read(&"[".repeat(SIGNAL_LIMIT)).is_none());
        let long = |length| {
            let candidate = "x".repeat(length);
            Signal {
                link: 1,
                body: Body::Route(Route {
                    candidate,
                    ..Route::default()
                }),
            }
            .write()
        };
        assert!(Signal::read(&long(ROUTE_LIMIT)).is_some());
        assert!(Signal::read(&long(ROUTE_LIMIT + 1)).is_none());
        let offer = Signal {
            link: 1,
            body: Body::Offer("x".repeat(SIGNAL_LIMIT)),
        }
        .write();
        assert!(Signal::read(&offer).is_none());
    }

    #[test]
    fn a_description_brings_a_limited_number_of_routes() {
        let with = |routes| {
            let route = "a=candidate:1 1 udp 1 192.0.2.1 9 typ host\r\n";
            let start = "v=0\r\nm=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n";
            let limit = "a=max-message-size:262144\r\n";
            [start, limit, &route.repeat(routes)].concat()
        };
        assert!(usable(&with(MOST_ROUTES)));
        assert!(!usable(&with(MOST_ROUTES + 1)));
        // Some host reads each of these as the same line.
        let disguises: [fn(&str) -> String; 10] = [
            |name| format!("\ra={name}:"),
            |name| format!("a=\r{name}:"),
            |name| format!("a= {name}:"),
            |name| format!("a=\t{name}:"),
            |name| format!("A={name}:"),
            |name| format!("a={}:", name.to_uppercase()),
            |name| format!("a={name} :"),
            |name| format!("a={name} "),
            |name| format!("a=:{name}:"),
            |name| format!("a=\t: {name}:"),
        ];
        for disguise in disguises {
            let routes = with(MOST_ROUTES + 1).replace("a=candidate:", &disguise("candidate"));
            assert!(!usable(&routes), "{routes:?}");
            let small = disguise("max-message-size") + "9";
            let small = with(1).replace("a=max-message-size:262144", &small);
            assert!(!usable(&small), "{small:?}");
        }
    }

    #[test]
    fn a_relayed_route_hides_who_asked_for_it() {
        let hidden = |text: &str| without_origin(text.into());
        let start = "candidate:1 1 udp 1 192.0.2.1 9 typ";
        assert_eq!(
            hidden(&format!(
                "{start} relay raddr 198.51.100.7 rport 5000 ufrag ab"
            )),
            format!("{start} relay raddr 0.0.0.0 rport 9 ufrag ab")
        );
        for same in ["host", "relay", "srflx raddr 10.0.0.1 rport 1"] {
            let same = format!("{start} {same}");
            assert_eq!(hidden(&same), same);
        }
    }
}
