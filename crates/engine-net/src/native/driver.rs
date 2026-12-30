//! The network thread: it alone has the connection and the sockets.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use super::addresses::local_addresses;
use super::connection::Connection;
use super::shared::{Command, Shared};
use super::sockets::Sockets;
use crate::error::CloseReason;
use crate::link::{Event, LinkConfig};

/// The longest wait. Everything the thread waits for ends it, so this is only for a
/// wake-up that the system lost.
const LONGEST_WAIT: Duration = Duration::from_millis(50);

/// Starts a link's thread, which ends by itself after the link did.
pub(super) fn start(config: LinkConfig, shared: Arc<Shared>) {
    let game = shared.clone();
    let started = thread::Builder::new()
        .name("rge-net".into())
        .spawn(move || {
            if let Err(reason) = run(&config, &shared) {
                let _ = shared.tell(Event::Closed(reason));
            }
        });
    if started.is_err() {
        let _ = game.tell(Event::Closed(CloseReason::Failed(
            "no network thread could be started",
        )));
    }
}

/// Runs a link to its end. An error is an end that the game was not told of yet.
fn run(config: &LinkConfig, shared: &Shared) -> Result<(), CloseReason> {
    let failed = |_| CloseReason::Failed("no socket could be opened");
    let mut sockets = Sockets::bind(&local_addresses()).map_err(failed)?;
    shared.set_waker(sockets.waker());
    let now = Instant::now();
    let mut connection = Connection::new(config.side, rand::random(), config.times(), now)?;
    for (index, at) in sockets.addresses().enumerate() {
        connection.add_route(now, host_candidate(index, at));
    }
    connection.end_routes(now);

    // An event that waits for the game to take others first.
    let mut held = None;
    let mut unsent = None;
    loop {
        let now = Instant::now();
        while let Some(command) = shared.next_command() {
            match command {
                Command::Signal(text) => match std::str::from_utf8(&text) {
                    Ok(text) => connection.signal(now, text),
                    Err(_) => connection.close(now, CloseReason::BadSignal),
                },
                Command::Close(reason) => {
                    // The game wants nothing more, not even what waits for it, and may
                    // have dropped the link. Only the goodbye still leaves.
                    connection.close(now, reason.clone());
                    send_all(&mut connection, &sockets);
                    return Err(reason);
                }
            }
        }
        sockets.receive(|at, from, bytes| connection.receive(now, at, from, bytes));
        if connection.next_tick().is_some_and(|at| at <= now) {
            connection.tick(now);
        }
        send_queued(&mut connection, shared, now, &mut unsent);
        send_all(&mut connection, &sockets);
        while let Some(event) = held.take().or_else(|| connection.poll_event(now)) {
            let last = matches!(event, Event::Closed(_));
            if let Err(event) = shared.tell(event) {
                held = Some(event);
                break;
            }
            if last {
                return Ok(());
            }
        }
        // Reading events can make room for more of them, and those can be answered.
        send_all(&mut connection, &sockets);
        let until = connection
            .next_tick()
            .map_or(LONGEST_WAIT, |at| at - Instant::now().min(at));
        let failed = |_| CloseReason::Failed("the sockets failed");
        sockets.wait(until.min(LONGEST_WAIT)).map_err(failed)?;
    }
}

fn send_all(connection: &mut Connection, sockets: &Sockets) {
    while let Some(packet) = connection.poll_outgoing() {
        sockets.send(packet.from, packet.to, &packet.bytes);
    }
}

/// Moves what the game sent into the connection, as much as that takes now.
fn send_queued(
    connection: &mut Connection,
    shared: &Shared,
    now: Instant,
    unsent: &mut Option<Vec<u8>>,
) {
    use crate::error::SendError::Full;
    // Datagrams first: a message can wait.
    while connection.takes_datagrams() {
        let Some(datagram) = shared.next_datagram() else {
            break;
        };
        let _ = connection.send_datagram(now, &datagram);
    }
    while let Some(message) = unsent.take().or_else(|| shared.next_message()) {
        if connection.send_message(now, &message) == Err(Full) {
            *unsent = Some(message);
            return;
        }
    }
}

/// A candidate line (RFC 8839) for an address of this computer. The system lists its
/// preferred addresses first, and so does the priority.
fn host_candidate(index: usize, at: std::net::SocketAddr) -> String {
    const HOST: u32 = 126 << 24;
    let priority = HOST + ((u16::MAX as u32 - index as u32) << 8) + 255;
    format!(
        "candidate:{} 1 udp {priority} {} {} typ host",
        index + 1,
        at.ip(),
        at.port()
    )
}
