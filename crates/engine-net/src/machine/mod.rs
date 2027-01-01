//! The rules of a link, without a connection, a thread or a clock.
//!
//! A host tells [`Machine`] what happened and does what it answers. The same rules
//! run on the native network thread and in a browser, and tests need neither.
//!
//! Time is how long ago the link was made.

use std::collections::VecDeque;
use std::time::Duration;

use crate::error::{CloseReason, Stage};
use crate::signal::{Body, Route, Signal};
use crate::wire::{Lane, Packet, DATAGRAM_LIMIT, PROTOCOL};

#[cfg(test)]
mod tests;

/// How often each side shows that it is still there.
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(1);
/// The most routes taken from the other side. A computer with several networks
/// and relays offers about a dozen.
pub(crate) const MOST_ROUTES: usize = 64;

/// Which side of the link this is. The game decides, and the two must differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Speaks first.
    Offer,
    /// Waits for the other's offer.
    Answer,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Times {
    /// From making the link to [`Effect::Connected`].
    pub connect: Duration,
    /// Without anything from the other side, once connected.
    pub silence: Duration,
}

/// Something that happened.
#[derive(Clone, Debug)]
pub(crate) enum Input {
    /// The other player's game sent this.
    Signal(Signal),
    /// This side's description is set, and this is its text.
    LocalDescription(String),
    /// The other side's description is set.
    RemoteDescription,
    LocalRoute(Route),
    LocalRoutesEnd,
    LaneOpened(Lane),
    LaneClosed,
    /// Bytes came on a lane.
    Received(Lane, Vec<u8>),
    /// The host cannot go on.
    Failed(CloseReason),
    /// The game sends nothing more, and wants the end once everything it sent has arrived,
    /// or at this time.
    Finish(Duration),
    /// After [`Input::Finish`]: the host has given all of that to the message lane.
    AllSent,
    /// Only time passed.
    Tick,
}

/// Something the host has to do, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    /// Make and set an offer, then say [`Input::LocalDescription`].
    CreateOffer,
    /// Make and set an answer, then say [`Input::LocalDescription`].
    CreateAnswer,
    /// Set the other side's description, then say [`Input::RemoteDescription`].
    SetRemote(Body),
    AddRoute(Route),
    /// The other side has no more routes.
    RoutesEnd,
    /// Hand this to the game, for the other player's.
    Signal(Signal),
    /// Send this on the message lane: before any message of the game's, or after the last.
    Send(Packet),
    /// Show the other side that this one is there, which anything on the message lane does.
    Heartbeat,
    Connected,
    Message(Vec<u8>),
    Datagram(Vec<u8>),
    /// The link ended. Nothing follows, and the host lets go of everything.
    Closed(CloseReason),
}

pub(crate) struct Machine {
    side: Side,
    times: Times,
    /// Known from the start on the offering side, from the offer on the other.
    link: Option<u64>,
    remote: Remote,
    /// The other side's routes until its description is set, with their link's
    /// number. `None` is the end of them.
    early: VecDeque<(u64, Option<Route>)>,
    /// The routes that were taken, each of them once.
    routes: Vec<Route>,
    messages_open: bool,
    datagrams_open: bool,
    greeted: bool,
    connected: bool,
    closed: bool,
    finishing: Option<Finishing>,
    last_heard: Duration,
    next_heartbeat: Duration,
}

/// How far the end is that the game asked for.
struct Finishing {
    latest: Duration,
    /// This side said goodbye.
    said: bool,
    /// The other side has everything up to that.
    was_heard: bool,
    /// The other side said goodbye, so this one has everything.
    heard: bool,
}

/// How far the other side's description is.
#[derive(Debug, PartialEq, Eq)]
enum Remote {
    Missing,
    /// The host is setting it.
    Given(Body),
    Set(Body),
}

impl Machine {
    /// `link` is a random number, which the answering side does not use.
    pub(crate) fn new(side: Side, link: u64, times: Times, effects: &mut Vec<Effect>) -> Self {
        if side == Side::Offer {
            effects.push(Effect::CreateOffer);
        }
        Self {
            side,
            times,
            link: (side == Side::Offer).then_some(link),
            remote: Remote::Missing,
            early: VecDeque::new(),
            routes: Vec::new(),
            messages_open: false,
            datagrams_open: false,
            greeted: false,
            connected: false,
            closed: false,
            finishing: None,
            last_heard: Duration::ZERO,
            next_heartbeat: Duration::ZERO,
        }
    }

    pub(crate) fn connected(&self) -> bool {
        self.connected && !self.closed
    }

    pub(crate) fn closed(&self) -> bool {
        self.closed
    }

    /// Whether the game sends nothing more.
    pub(crate) fn finishing(&self) -> bool {
        self.finishing.is_some()
    }

    /// Whether the other side named this address as one of its relays.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn names_relay(&self, address: &str, port: u16) -> bool {
        self.routes
            .iter()
            .any(|route| route.relay() == Some((address, port)))
    }

    /// When the machine wants [`Input::Tick`], if nothing else happens first.
    // A browser looks at the time now and then.
    #[cfg(any(test, not(target_arch = "wasm32")))]
    pub(crate) fn next_tick(&self) -> Option<Duration> {
        if self.closed {
            None
        } else if self.connected {
            let silent = self.last_heard + self.times.silence;
            let end = self
                .finishing
                .as_ref()
                .map_or(silent, |f| f.latest.min(silent));
            Some(self.next_heartbeat.min(end))
        } else {
            Some(self.times.connect)
        }
    }

    /// Takes one input and adds what to do about it. One input adds at most
    /// a few effects and the routes that waited, never more than [`MOST_ROUTES`].
    pub(crate) fn step(&mut self, now: Duration, input: Input, effects: &mut Vec<Effect>) {
        if self.closed {
            return;
        }
        // First, so that what comes too late does not count any more.
        self.check_deadline(now, effects);
        if self.closed {
            return;
        }
        if let Err(reason) = self.take(now, input, effects) {
            self.close(reason, effects);
        } else if self.connected && now >= self.next_heartbeat {
            // Counted from now, so that a host that slept sends one and not many.
            self.next_heartbeat = now + HEARTBEAT_INTERVAL;
            effects.push(Effect::Heartbeat);
        }
    }

    pub(crate) fn close(&mut self, reason: CloseReason, effects: &mut Vec<Effect>) {
        if !self.closed {
            self.closed = true;
            self.early = VecDeque::new();
            // However it ends then, it is what the game asked for.
            let reason = match self.finishing() {
                true => CloseReason::Closed,
                false => reason,
            };
            effects.push(Effect::Closed(reason));
        }
    }

    fn take(
        &mut self,
        now: Duration,
        input: Input,
        effects: &mut Vec<Effect>,
    ) -> Result<(), CloseReason> {
        match input {
            Input::Signal(signal) => self.signal(signal, effects)?,
            Input::LocalDescription(sdp) => {
                let body = match self.side {
                    Side::Offer => Body::Offer(sdp),
                    Side::Answer => Body::Answer(sdp),
                };
                self.say(body, effects);
            }
            Input::RemoteDescription => self.remote_is_set(effects),
            Input::LocalRoute(route) => self.say(Body::Route(route), effects),
            Input::LocalRoutesEnd => self.say(Body::RoutesEnd, effects),
            Input::LaneOpened(lane) => {
                let open = match lane {
                    Lane::Messages => &mut self.messages_open,
                    Lane::Datagrams => &mut self.datagrams_open,
                };
                let first = !std::mem::replace(open, true);
                if first && self.messages_open && self.datagrams_open {
                    // The lanes cannot open before both descriptions were set.
                    let link = self.link.ok_or(CloseReason::BadPeer)?;
                    effects.push(Effect::Send(Packet::Hello {
                        protocol: PROTOCOL,
                        link,
                    }));
                    self.connect_if_ready(now, effects);
                }
            }
            Input::LaneClosed => return Err(CloseReason::PeerLeft),
            Input::Received(lane, bytes) => {
                self.last_heard = now;
                self.received(now, lane, bytes, effects)?;
            }
            Input::Failed(reason) => return Err(reason),
            Input::Finish(_) if !self.connected => return Err(CloseReason::Closed),
            Input::Finish(latest) => {
                self.finishing.get_or_insert(Finishing {
                    latest,
                    said: false,
                    was_heard: false,
                    heard: false,
                });
            }
            Input::AllSent => {
                if let Some(finishing) = self.finishing.as_mut().filter(|f| !f.said) {
                    finishing.said = true;
                    effects.push(Effect::Send(Packet::Goodbye));
                }
            }
            Input::Tick => {}
        }
        Ok(())
    }

    fn check_deadline(&mut self, now: Duration, effects: &mut Vec<Effect>) {
        if !self.connected {
            if now >= self.times.connect {
                self.close(CloseReason::Timeout(self.stage()), effects);
            }
        } else if now >= self.last_heard + self.times.silence {
            self.close(CloseReason::Silent, effects);
        } else if self.finishing.as_ref().is_some_and(|f| now >= f.latest) {
            self.close(CloseReason::Closed, effects);
        }
    }

    fn stage(&self) -> Stage {
        if self.messages_open && self.datagrams_open {
            Stage::Greeting
        } else if self.remote == Remote::Missing {
            Stage::Signals
        } else {
            Stage::Routes
        }
    }

    fn say(&self, body: Body, effects: &mut Vec<Effect>) {
        // The answering side has nothing to say before the offer gave it the number.
        if let Some(link) = self.link {
            effects.push(Effect::Signal(Signal { link, body }));
        }
    }

    fn signal(&mut self, signal: Signal, effects: &mut Vec<Effect>) -> Result<(), CloseReason> {
        // A leftover of another connection.
        if self.link.is_some_and(|link| link != signal.link) {
            return Ok(());
        }
        match signal.body {
            Body::Route(route) => self.route(signal.link, Some(route), effects),
            Body::RoutesEnd => self.route(signal.link, None, effects),
            description => {
                let expected = match self.side {
                    Side::Offer => matches!(description, Body::Answer(_)),
                    Side::Answer => matches!(description, Body::Offer(_)),
                };
                match &self.remote {
                    Remote::Missing if expected => {
                        self.link = Some(signal.link);
                        self.early.retain(|(link, _)| *link == signal.link);
                        self.remote = Remote::Given(description.clone());
                        effects.push(Effect::SetRemote(description));
                    }
                    // The same one again: whoever carries signals may repeat them.
                    Remote::Given(known) | Remote::Set(known) if *known == description => {}
                    _ => return Err(CloseReason::BadSignal),
                }
            }
        }
        Ok(())
    }

    fn route(&mut self, link: u64, route: Option<Route>, effects: &mut Vec<Effect>) {
        if matches!(self.remote, Remote::Set(_)) {
            self.add_route(route, effects);
        } else if !self.early.contains(&(link, route.clone())) {
            // The newest stay: before the offer, the oldest may be another link's.
            if self.early.len() > MOST_ROUTES {
                self.early.pop_front();
            }
            self.early.push_back((link, route));
        }
    }

    fn add_route(&mut self, route: Option<Route>, effects: &mut Vec<Effect>) {
        match route {
            None => effects.push(Effect::RoutesEnd),
            // More than any computer has are not worth trying.
            Some(route) if self.routes.len() < MOST_ROUTES && !self.routes.contains(&route) => {
                self.routes.push(route.clone());
                effects.push(Effect::AddRoute(route));
            }
            Some(_) => {}
        }
    }

    fn remote_is_set(&mut self, effects: &mut Vec<Effect>) {
        if let Remote::Given(body) = std::mem::replace(&mut self.remote, Remote::Missing) {
            self.remote = Remote::Set(body);
            if self.side == Side::Answer {
                effects.push(Effect::CreateAnswer);
            }
            for (_, route) in std::mem::take(&mut self.early) {
                self.add_route(route, effects);
            }
        }
    }

    fn received(
        &mut self,
        now: Duration,
        lane: Lane,
        bytes: Vec<u8>,
        effects: &mut Vec<Effect>,
    ) -> Result<(), CloseReason> {
        if lane == Lane::Datagrams {
            if bytes.len() > DATAGRAM_LIMIT {
                return Err(CloseReason::BadPeer);
            }
            // The other side may be connected first, and a datagram may overtake its hello.
            if self.connected {
                effects.push(Effect::Datagram(bytes));
            }
            return Ok(());
        }
        match Packet::read(bytes).ok_or(CloseReason::BadPeer)? {
            Packet::Hello { protocol, .. } if protocol != PROTOCOL => {
                return Err(CloseReason::Incompatible {
                    ours: PROTOCOL,
                    theirs: protocol,
                });
            }
            Packet::Hello { link, .. } if !self.greeted && Some(link) == self.link => {
                self.greeted = true;
                self.connect_if_ready(now, effects);
            }
            Packet::Message(message) if self.connected => effects.push(Effect::Message(message)),
            Packet::Heartbeat if self.greeted => {}
            Packet::Goodbye if self.greeted => match &mut self.finishing {
                None => return Err(CloseReason::PeerLeft),
                Some(finishing) if !finishing.heard => {
                    finishing.heard = true;
                    effects.push(Effect::Send(Packet::GoodbyeHeard));
                }
                Some(_) => return Err(CloseReason::BadPeer),
            },
            Packet::GoodbyeHeard => match &mut self.finishing {
                Some(finishing) if finishing.said => finishing.was_heard = true,
                _ => return Err(CloseReason::BadPeer),
            },
            _ => return Err(CloseReason::BadPeer),
        }
        match &self.finishing {
            // The other side may not know yet that this one heard it. This end tells it.
            Some(finishing) if finishing.heard && finishing.was_heard => Err(CloseReason::Closed),
            _ => Ok(()),
        }
    }

    fn connect_if_ready(&mut self, now: Duration, effects: &mut Vec<Effect>) {
        if self.greeted && self.messages_open && self.datagrams_open && !self.connected {
            self.connected = true;
            self.last_heard = now;
            self.next_heartbeat = now + HEARTBEAT_INTERVAL;
            effects.push(Effect::Connected);
        }
    }
}
