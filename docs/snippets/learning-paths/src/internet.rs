//! Checked configuration example for the networking guide.
//!
//! The caller supplies the server addresses and temporary credentials.
//! Building a configuration needs no live service or network connection.

// ANCHOR: internet-config
use engine_net::{LinkConfig, Routes, Server, Side};

pub fn internet_config(
    side: Side,
    stun: &str,
    turn: &str,
    username: &str,
    password: &str,
    routes: Routes,
) -> LinkConfig {
    let mut config = LinkConfig::new(side);
    config.servers = vec![Server::stun(stun), Server::turn(turn, username, password)];
    config.routes = routes;
    config
}
// ANCHOR_END: internet-config

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_can_require_the_relay() {
        for side in [Side::Offer, Side::Answer] {
            let config = internet_config(
                side,
                "stun:stun.example.org",
                "turn:turn.example.org",
                "player",
                "temporary",
                Routes::RelayOnly,
            );
            assert_eq!(config.side, side);
            assert_eq!(config.routes, Routes::RelayOnly);
            assert_eq!(config.servers.len(), 2);
        }
    }
}
