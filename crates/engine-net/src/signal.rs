//! The texts that introduce two sides of a link to each other.
//!
//! The game carries them, so they come from outside and nothing in them is trusted:
//! each has a limit, and one that does not read is refused whole.

use serde::{Deserialize, Serialize};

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
}
