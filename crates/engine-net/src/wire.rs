//! What travels on the two lanes.
//!
//! The first byte on the message lane tells the game's messages from the link's own
//! packets. The datagram lane carries only the game's bytes.

/// The version of everything in this file. Both sides must have the same.
pub(crate) const PROTOCOL: u8 = 2;

/// The largest message a game can send, in bytes.
pub const MESSAGE_LIMIT: usize = 16 * 1024;
/// The largest datagram a game can send, in bytes: it has to fit in one packet.
pub const DATAGRAM_LIMIT: usize = 1150;
/// The largest packet on the message lane: a message and the byte before it.
pub(crate) const PACKET_LIMIT: usize = MESSAGE_LIMIT + 1;

const MESSAGE: u8 = 0;
const HELLO: u8 = 1;
const HEARTBEAT: u8 = 2;
const GOODBYE: u8 = 3;
const GOODBYE_HEARD: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lane {
    Messages,
    Datagrams,
}

/// A packet on the message lane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Packet {
    Message(Vec<u8>),
    Hello {
        protocol: u8,
        link: u64,
    },
    Heartbeat,
    /// After the last message. When it arrives, all of them have. Who gets it ends the link,
    /// which tells the sender so, or says [`Self::GoodbyeHeard`].
    Goodbye,
    /// The answer of a side that finishes too, whose own messages may still be on their way.
    GoodbyeHeard,
}

impl Packet {
    /// The packet in `bytes`, or nothing when they are not one.
    pub(crate) fn read(mut bytes: Vec<u8>) -> Option<Self> {
        if bytes.len() > PACKET_LIMIT {
            return None;
        }
        match *bytes.first()? {
            MESSAGE => {
                bytes.remove(0);
                Some(Self::Message(bytes))
            }
            // A later version may say more, so only the start is fixed.
            HELLO => Some(Self::Hello {
                protocol: *bytes.get(1)?,
                link: u64::from_le_bytes(bytes.get(2..10)?.try_into().ok()?),
            }),
            HEARTBEAT if bytes.len() == 1 => Some(Self::Heartbeat),
            GOODBYE if bytes.len() == 1 => Some(Self::Goodbye),
            GOODBYE_HEARD if bytes.len() == 1 => Some(Self::GoodbyeHeard),
            _ => None,
        }
    }

    /// The packet that carries `message`.
    pub(crate) fn write_message(message: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(message.len() + 1);
        bytes.push(MESSAGE);
        bytes.extend_from_slice(message);
        bytes
    }

    pub(crate) fn write(&self) -> Vec<u8> {
        match self {
            Self::Message(message) => Self::write_message(message),
            Self::Hello { protocol, link } => {
                let mut bytes = vec![HELLO, *protocol];
                bytes.extend_from_slice(&link.to_le_bytes());
                bytes
            }
            Self::Heartbeat => vec![HEARTBEAT],
            Self::Goodbye => vec![GOODBYE],
            Self::GoodbyeHeard => vec![GOODBYE_HEARD],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets_read_back_as_written() {
        for packet in [
            Packet::Message(vec![]),
            Packet::Message(vec![HELLO, 1, 2]),
            Packet::Message(vec![7; MESSAGE_LIMIT]),
            Packet::Hello {
                protocol: 9,
                link: u64::MAX - 1,
            },
            Packet::Heartbeat,
            Packet::Goodbye,
            Packet::GoodbyeHeard,
        ] {
            assert_eq!(Packet::read(packet.write()), Some(packet));
        }
    }

    #[test]
    fn other_bytes_are_no_packet() {
        for bytes in [vec![], vec![9], vec![HEARTBEAT, 0], vec![HELLO, 1, 2, 3]] {
            assert_eq!(Packet::read(bytes), None);
        }
        assert_eq!(Packet::read(vec![MESSAGE; PACKET_LIMIT + 1]), None);
    }
}
