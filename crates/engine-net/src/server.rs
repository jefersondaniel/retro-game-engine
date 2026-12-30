//! The servers that help two players find each other, and what their addresses mean.

use std::fmt;

use crate::error::CloseReason;

/// Which ways a link may take to the other player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Routes {
    /// The shortest one that works, through a relay only when there is no other.
    #[default]
    All,
    /// Only through a relay, so that the other player does not learn this player's
    /// addresses. The relay does, and so does whoever carries the signals: use ones that do
    /// not work together with the other player.
    RelayOnly,
}

/// A server that helps players in different networks to meet.
#[derive(Clone, PartialEq, Eq)]
pub struct Server {
    pub(crate) url: String,
    /// The name and the password.
    pub(crate) login: Option<(String, String)>,
}

impl Server {
    /// One that tells a player the address others see: `stun:example.org:3478`.
    pub fn stun(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            login: None,
        }
    }

    /// One that also passes packets on, for players who cannot reach each other:
    /// `turn:example.org:3478`. The password reaches the player's computer, so use one that
    /// is made for the match and soon stops working.
    ///
    /// Browsers also take `turns:` and `?transport=tcp`. Other hosts leave those out.
    pub fn turn(
        url: impl Into<String>,
        username: impl Into<String>,
        password: impl Into<String>,
    ) -> Self {
        Self {
            url: url.into(),
            login: Some((username.into(), password.into())),
        }
    }
}

/// Without the password, because games write their settings to a log.
impl fmt::Debug for Server {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Server")
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

/// What the address of a server means (RFC 7064 and RFC 7065).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Address {
    /// A name or an IP address, that one without brackets.
    pub host: String,
    pub port: u16,
    pub relays: bool,
    /// Spoken to in plain UDP packets.
    pub plain: bool,
}

impl Address {
    pub(crate) fn read(url: &str) -> Option<Self> {
        let (scheme, rest) = url.split_once(':')?;
        let (relays, secure) = match scheme {
            "stun" => (false, false),
            "stuns" => (false, true),
            "turn" => (true, false),
            "turns" => (true, true),
            _ => return None,
        };
        let (place, udp) = match rest.split_once('?') {
            None => (rest, true),
            Some((place, "transport=udp")) if relays => (place, true),
            Some((place, "transport=tcp")) if relays => (place, false),
            Some(_) => return None,
        };
        let (host, port) = match place.strip_prefix('[') {
            Some(place) => {
                let (host, port) = place.split_once(']')?;
                host.parse::<std::net::Ipv6Addr>().ok()?;
                (host, port)
            }
            None => {
                let end = place.find(':').unwrap_or(place.len());
                let (host, port) = place.split_at(end);
                let known = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
                if host.is_empty() || !host.chars().all(known) {
                    return None;
                }
                (host, port)
            }
        };
        let port = match port.strip_prefix(':') {
            Some(port) => port.parse().ok().filter(|port| *port != 0)?,
            None if port.is_empty() => [3478, 5349][usize::from(secure)],
            None => return None,
        };
        Some(Self {
            host: host.into(),
            port,
            relays,
            plain: udp && !secure,
        })
    }
}

/// Each costs packets for every address of the computer. Those that only browsers can use
/// do not count.
const MOST_SERVERS: usize = 8;

/// Reads every address, or says why the link cannot be made with these servers.
pub(crate) fn read_all(servers: &[Server], routes: Routes) -> Result<Vec<Address>, CloseReason> {
    let read = |server: &Server| {
        Address::read(&server.url).filter(|address| address.relays == server.login.is_some())
    };
    let addresses: Option<Vec<_>> = servers.iter().map(read).collect();
    let addresses = addresses.ok_or(CloseReason::Failed(
        "the address of a server could not be read",
    ))?;
    if addresses.iter().filter(|address| address.plain).count() > MOST_SERVERS {
        return Err(CloseReason::Failed(
            "a link takes no more than eight servers",
        ));
    }
    if routes == Routes::RelayOnly && !addresses.iter().any(|address| address.relays) {
        return Err(NO_RELAY);
    }
    Ok(addresses)
}

pub(crate) const NO_RELAY: CloseReason = CloseReason::Failed("there is no relay to go through");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_of_servers_are_read() {
        let read = |url| Address::read(url).map(|a| (a.host, a.port, a.relays, a.plain));
        let some = |host: &str, port, relays, plain| Some((host.to_owned(), port, relays, plain));
        assert_eq!(
            read("stun:example.org"),
            some("example.org", 3478, false, true)
        );
        assert_eq!(
            read("stun:192.0.2.1:19302"),
            some("192.0.2.1", 19302, false, true)
        );
        assert_eq!(
            read("turn:[2001:db8::1]:80"),
            some("2001:db8::1", 80, true, true)
        );
        assert_eq!(
            read("turn:[2001:db8::1]"),
            some("2001:db8::1", 3478, true, true)
        );
        assert_eq!(
            read("turn:a.b?transport=udp"),
            some("a.b", 3478, true, true)
        );
        assert_eq!(
            read("turn:a.b?transport=tcp"),
            some("a.b", 3478, true, false)
        );
        assert_eq!(
            read("turns:a.b?transport=tcp"),
            some("a.b", 5349, true, false)
        );
        for bad in [
            "",
            "example.org",
            "http://example.org",
            "stun:",
            "stun://a.b",
            "stun:a.b:",
            "stun:a.b:0",
            "stun:a.b:99999",
            "stun:a.b?transport=udp",
            "turn:a.b?transport=sctp",
            "turn:u@a.b",
            "turn:2001:db8::1",
            "turn:[2001:db8::1",
            "turn:[a.b]",
            "turn:[2001:db8::1]80",
            "stun: a.b",
        ] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }

    #[test]
    fn servers_that_cannot_work_are_told_apart() {
        let stun = Server::stun("stun:a.b");
        let turn = Server::turn("turn:a.b", "me", "secret");
        assert!(read_all(&[stun.clone(), turn.clone()], Routes::RelayOnly).is_ok());
        assert_eq!(read_all(&[stun], Routes::RelayOnly), Err(NO_RELAY));
        assert!(read_all(&[Server::stun("turn:a.b")], Routes::All).is_err());
        assert!(!format!("{turn:?}").contains("secret"));
        let mut many = vec![Server::turn("turns:a.b", "me", "secret"); 20];
        many.extend(vec![turn; 8]);
        assert!(
            read_all(&many, Routes::RelayOnly).is_ok(),
            "only browsers use the others"
        );
        many.push(Server::stun("stun:a.b"));
        assert!(read_all(&many, Routes::RelayOnly).is_err());
    }
}
