//! The network thread: it alone has the connection and the sockets.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use engine_core::host::threads;

use super::addresses::local_addresses;
use super::connection::{Connection, Outgoing};
use super::names::look_up;
use super::servers::Servers;
use super::shared::{Command, Shared};
use super::sockets::{start_network, Sockets};
use crate::error::CloseReason;
use crate::link::LinkConfig;
use crate::server::read_all;

/// The longest wait. Everything the thread waits for ends it, so this is only for a
/// wake-up that the system lost.
const LONGEST_WAIT: Duration = Duration::from_millis(50);

/// How many datagrams move at once before everything else gets its turn.
const MOST_AT_ONCE: usize = 128;
/// The same for signals, which take longer.
const MOST_SIGNALS_AT_ONCE: usize = 16;

/// Starts a link's thread, which ends by itself after the link did.
pub(super) fn start(config: LinkConfig, shared: Arc<Shared>) {
    // The game's time to connect starts here, also when the thread is slow to.
    let now = Instant::now();
    let game = shared.clone();
    let started = threads::spawn("rge-net", move || {
        let ending = Ending(&shared);
        if let Err(reason) = run(&config, &shared, now) {
            ending.0.ended(reason, std::iter::empty());
        }
    });
    if started.is_err() {
        let reason = CloseReason::Failed("no network thread could be started");
        game.ended(reason, std::iter::empty());
    }
}

/// Tells the game of the end also when the thread panics, or it would wait for ever.
struct Ending<'a>(&'a Shared);

impl Drop for Ending<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            let reason = CloseReason::Failed("the network thread stopped");
            self.0.ended(reason, std::iter::empty());
        }
    }
}

/// Runs a link to its end. Returns why it ended, unless the game was told already.
fn run(config: &LinkConfig, shared: &Shared, now: Instant) -> Result<(), CloseReason> {
    let addresses = read_all(&config.servers, config.routes)?;
    let failed = |_| CloseReason::Failed("no socket could be opened");
    start_network();
    let mut sockets = Sockets::bind(&local_addresses()).map_err(failed)?;
    if sockets.is_empty() {
        return Err(CloseReason::Failed("this device has no network"));
    }
    shared.set_waker(sockets.waker());
    let mut connection = Connection::new(
        config.side,
        config.routes,
        rand::random(),
        config.times(),
        now,
    )?;
    let servers = Servers::new(
        config.routes,
        sockets.addresses().collect(),
        &config.servers,
        &addresses,
    );
    let wanted = addresses
        .iter()
        .enumerate()
        .filter(|(index, _)| servers.wants(*index));
    let answers = look_up(wanted, || sockets.waker());
    connection.use_servers(now, servers);

    // An event that waits for the game to take others first.
    let mut held = None;
    let mut unsent = None;
    loop {
        let now = Instant::now();
        if threads::ending() {
            // The code of this thread is about to go away, and the game with it.
            connection.close(now, CloseReason::Closed);
            send_all(&mut connection, &sockets);
            return Err(CloseReason::Closed);
        }
        let mut commands_left = MOST_SIGNALS_AT_ONCE;
        while commands_left > 0 {
            let Some(command) = shared.next_command() else {
                break;
            };
            commands_left -= 1;
            match command {
                Command::Signal(text) => match std::str::from_utf8(&text) {
                    Ok(text) => connection.signal(now, text),
                    Err(_) => connection.close(now, CloseReason::BadSignal),
                },
                Command::Close(reason) => {
                    // The game wants nothing more, not even what waits for it, and may
                    // have dropped the link. Only the goodbye still leaves.
                    connection.close(now, reason.clone());
                    let last = send_last(&mut connection, &sockets);
                    repeat_last(&last, &mut connection, &sockets);
                    return Err(reason);
                }
            }
        }
        while let Some((server, found)) = answers.next() {
            connection.looked_up(now, server, &found);
        }
        // Before anything that arrived: the other side's goodbye ends a link that stays.
        let finish_at = shared.finish_at();
        let finishing = finish_at.is_some();
        if let Some(latest) = finish_at {
            connection.finish(now, latest);
        }
        sockets.receive(|at, from, bytes| connection.receive(now, at, from, bytes));
        if connection.next_tick().is_some_and(|at| at <= now) {
            connection.tick(now);
        }
        send_queued(&mut connection, shared, now, &mut unsent);
        // The game has sent nothing since it asked for the end.
        if finishing && unsent.is_none() {
            connection.all_sent(now);
        }
        shared.tell_path(|| connection.path());
        if connection.ended().is_none() {
            send_all(&mut connection, &sockets);
        }
        while let Some(event) = held.take().or_else(|| connection.poll_event(now)) {
            if let Err(event) = shared.tell(event) {
                held = Some(event);
                break;
            }
        }
        // Also while the game takes nothing: the end does not wait for it.
        if let Some(reason) = connection.ended().cloned() {
            let left: Vec<_> = std::iter::from_fn(|| connection.poll_event(now)).collect();
            let last = send_last(&mut connection, &sockets);
            // Only now: a program may exit as soon as it hears this.
            shared.ended(reason, held.into_iter().chain(left));
            repeat_last(&last, &mut connection, &sockets);
            return Ok(());
        }
        // Reading events can make room for more of them, and those can be answered.
        send_all(&mut connection, &sockets);
        let until = connection
            .next_tick()
            .map_or(LONGEST_WAIT, |at| at - Instant::now().min(at));
        let failed = |_| CloseReason::Failed("the sockets failed");
        let longest = match commands_left {
            0 => Duration::ZERO,
            _ => LONGEST_WAIT,
        };
        sockets.wait(until.min(longest)).map_err(failed)?;
    }
}

/// Sends what a link that ended still has to say, for [`repeat_last`].
fn send_last(connection: &mut Connection, sockets: &Sockets) -> Vec<Outgoing> {
    let packets: Vec<_> = std::iter::from_fn(|| connection.poll_packet()).collect();
    send_packets(&packets, sockets);
    packets
}

/// Nobody is left to send the end again when it gets lost, and the other side would
/// wait for seconds. So it leaves two more times: who has it drops the others.
fn repeat_last(packets: &[Outgoing], connection: &mut Connection, sockets: &Sockets) {
    for _ in 0..2 {
        if threads::ending() {
            break;
        }
        thread::sleep(Duration::from_millis(30));
        send_packets(packets, sockets);
    }
    // Only now, as a relay carries nothing for an address that was given back.
    send_all(connection, sockets);
}

fn send_packets(packets: &[Outgoing], sockets: &Sockets) {
    for packet in packets {
        sockets.send(packet.from, packet.to, &packet.bytes);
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
    for _ in 0..MOST_AT_ONCE {
        if !connection.takes_datagrams() {
            break;
        }
        let Some(datagram) = shared.next_datagram() else {
            break;
        };
        let _ = connection.send_datagram(now, &datagram);
    }
    while let Some(message) = unsent.take().or_else(|| shared.next_message()) {
        match connection.send_message(now, &message) {
            Ok(()) => {}
            Err(Full) => {
                *unsent = Some(message);
                return;
            }
            // The link has ended, or ends because of this.
            Err(_) => return,
        }
    }
}
