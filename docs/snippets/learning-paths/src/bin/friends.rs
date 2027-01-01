//! Desktop launcher and TCP lobby client for the networking tutorial.
//!
//! Only lobby notices and signal texts cross these bounded queues. The
//! link itself stays with the game. The process serves a single match.

use learning_paths_snippet as my_game;

// ANCHOR: friends-desktop
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::thread;

use engine_net::{Side, SIGNAL_LIMIT};
use my_game::friends::{Lobby, Notice, Walk};

struct DesktopLobby {
    incoming: Receiver<Notice>,
    outgoing: SyncSender<String>,
}

impl Lobby for DesktopLobby {
    fn join() -> Self {
        let (tell, incoming) = sync_channel(128);
        let (outgoing, send) = sync_channel(128);
        thread::spawn(move || {
            if exchange(&tell, send).is_err() {
                let _ = tell.send(Notice::Lost);
            }
        });
        Self { incoming, outgoing }
    }

    fn next(&mut self) -> Option<Notice> {
        self.incoming.try_recv().ok()
    }

    fn forward(&mut self, text: String) -> bool {
        !text.is_empty() && text.len() <= SIGNAL_LIMIT && self.outgoing.try_send(text).is_ok()
    }
}

fn exchange(incoming: &SyncSender<Notice>, outgoing: Receiver<String>) -> anyhow::Result<()> {
    let address = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:7070".into());
    let mut socket = TcpStream::connect(address)?;
    let mut role = [0];
    socket.read_exact(&mut role)?;
    let side = match role[0] {
        b'O' => Side::Offer,
        b'A' => Side::Answer,
        _ => anyhow::bail!("unknown side"),
    };
    incoming.send(Notice::Paired(side))?;

    let mut writer = socket.try_clone()?;
    thread::spawn(move || {
        for text in outgoing {
            let header = (text.len() as u16).to_be_bytes();
            if writer.write_all(&header).is_err() || writer.write_all(text.as_bytes()).is_err() {
                break;
            }
        }
        let _ = writer.shutdown(Shutdown::Both);
    });

    loop {
        // ANCHOR: friends-read
        let mut header = [0; 2];
        socket.read_exact(&mut header)?;
        let size = usize::from(u16::from_be_bytes(header));
        anyhow::ensure!((1..=SIGNAL_LIMIT).contains(&size), "bad signal length");

        let mut bytes = vec![0; size];
        socket.read_exact(&mut bytes)?;
        let text = String::from_utf8(bytes)?;
        incoming.send(Notice::Signal(text))?;
        // ANCHOR_END: friends-read
    }
}

engine::run!(Walk<DesktopLobby>);
// ANCHOR_END: friends-desktop
