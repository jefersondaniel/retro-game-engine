//! This computer's own addresses, which the other player may reach it at.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

/// Each one is a socket and is tried with each of the other side's.
const MOST_ADDRESSES: usize = 8;

/// The addresses worth offering. Only a computer without a network has its
/// loopback address here, so that two games on it can still play.
pub(super) fn local_addresses() -> Vec<IpAddr> {
    let all = all_addresses();
    // First those that lead out: a computer can have many others, of virtual machines
    // for example. These two are nobody's, and nothing is sent to them.
    let anywhere = [
        IpAddr::from(Ipv4Addr::new(192, 0, 2, 1)),
        IpAddr::from(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1)),
    ];
    let leading_out = anywhere
        .into_iter()
        .filter_map(|to| address_towards((to, 9).into()));
    choose(leading_out.chain(all))
}

/// Of every network interface.
#[cfg(not(any(target_os = "vita", target_os = "android")))]
fn all_addresses() -> Vec<IpAddr> {
    let all = rtc::shared::ifaces::ifaces().unwrap_or_else(|_| {
        log::warn!("rge-net: the network interfaces could not be listed");
        Vec::new()
    });
    let addresses = all.into_iter().filter_map(|interface| interface.addr);
    addresses.map(|address| address.ip()).collect()
}

/// The Vita has one interface, whose address is the one that leads out. Android has more,
/// but the function that lists them came with 7.0, and a game that names it does not even
/// load on an older one.
#[cfg(any(target_os = "vita", target_os = "android"))]
fn all_addresses() -> Vec<IpAddr> {
    vec![Ipv4Addr::LOCALHOST.into()]
}

/// The address that the system sends from to get to `to`. Nothing is sent.
pub(super) fn address_towards(to: SocketAddr) -> Option<IpAddr> {
    let any: IpAddr = match to {
        SocketAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        SocketAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    let socket = UdpSocket::bind((any, 0)).ok()?;
    socket.connect(to).ok()?;
    Some(socket.local_addr().ok()?.ip())
}

fn choose(all: impl Iterator<Item = IpAddr>) -> Vec<IpAddr> {
    let mut chosen = Vec::new();
    let mut loopback = None;
    for ip in all {
        if ip.is_loopback() && ip.is_ipv4() {
            loopback = Some(ip);
        } else if usable(ip) && !chosen.contains(&ip) && chosen.len() < MOST_ADDRESSES {
            chosen.push(ip);
        }
    }
    if chosen.is_empty() {
        chosen.extend(loopback);
    }
    chosen
}

/// Link-local IPv6 needs the name of an interface, which means nothing to
/// another computer.
fn usable(ip: IpAddr) -> bool {
    let link_local = match ip {
        IpAddr::V4(ip) => ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_unicast_link_local() || ip.to_ipv4_mapped().is_some(),
    };
    !(link_local || ip.is_loopback() || ip.is_unspecified() || ip.is_multicast())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chosen(all: &[&str]) -> Vec<String> {
        choose(all.iter().map(|ip| ip.parse().unwrap()))
            .iter()
            .map(IpAddr::to_string)
            .collect()
    }

    #[test]
    fn offers_addresses_others_can_reach() {
        let all = [
            "127.0.0.1",
            "::1",
            "fe80::1",
            "169.254.3.4",
            "0.0.0.0",
            "ff02::1",
            "192.168.1.5",
            "2001:db8::5",
            "192.168.1.5",
        ];
        assert_eq!(chosen(&all), ["192.168.1.5", "2001:db8::5"]);
    }

    #[test]
    fn a_computer_without_a_network_offers_itself() {
        assert_eq!(chosen(&["127.0.0.1", "::1", "fe80::1"]), ["127.0.0.1"]);
    }

    #[test]
    fn there_is_a_limit() {
        let all: Vec<_> = (0..99).map(|n| format!("10.0.0.{n}")).collect();
        let all: Vec<_> = all.iter().map(String::as_str).collect();
        assert_eq!(chosen(&all).len(), MOST_ADDRESSES);
    }
}
