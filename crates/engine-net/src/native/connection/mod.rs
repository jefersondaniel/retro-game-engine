//! One WebRTC connection driven by the link's rules, without sockets or a clock.
//!
//! The network thread gives it packets and the time, and takes packets, events and
//! the time of its next tick.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use bytes::BytesMut;
use rtc::data_channel::{RTCDataChannelId, RTCDataChannelInit};
use rtc::ice::mdns::MulticastDnsMode;
use rtc::peer_connection::configuration::setting_engine::{SettingEngine, SettingEngineBuilder};
use rtc::peer_connection::event::{RTCDataChannelEvent, RTCPeerConnectionEvent};
use rtc::peer_connection::message::{RTCMessage, TaggedRTCMessage};
use rtc::peer_connection::sdp::RTCSessionDescription;
use rtc::peer_connection::state::RTCPeerConnectionState;
use rtc::peer_connection::transport::RTCIceCandidateInit;
use rtc::peer_connection::{RTCPeerConnection, RTCPeerConnectionBuilder};
use rtc::sansio::Protocol;
use rtc::shared::{TaggedBytesMut, TransportContext, TransportProtocol};

use crate::error::{CloseReason, SendError};
use crate::link::Event;
use crate::machine::{Effect, Input, Machine, Side, Times};
use crate::signal::{Body, Route, Signal};
use crate::wire::{Lane, Packet, DATAGRAM_LIMIT, MESSAGE_LIMIT, PACKET_LIMIT};

#[cfg(test)]
mod tests;

/// Arrived messages that may wait here. With more, nothing is read from the
/// connection, and SCTP tells the other side to slow down.
const MOST_WAITING: usize = 64;
/// Bytes of messages given to SCTP that the other side has not confirmed.
const MOST_UNCONFIRMED: usize = 256 * 1024;
/// Bytes of datagrams given to SCTP that have not left: a few packets. More would
/// only make each one older when it leaves.
const MOST_UNSENT_DATAGRAMS: usize = 8 * DATAGRAM_LIMIT;
/// What SCTP holds of what the game has not taken.
const RECEIVE_BUFFER: u32 = 256 * 1024;

/// A packet to send from one of this side's sockets.
#[derive(Debug)]
pub(crate) struct Outgoing {
    pub from: SocketAddr,
    pub to: SocketAddr,
    pub bytes: BytesMut,
}

pub(crate) struct Connection {
    connection: RTCPeerConnection,
    machine: Machine,
    messages: RTCDataChannelId,
    datagrams: RTCDataChannelId,
    start: Instant,
    events: VecDeque<Event>,
    /// Messages and datagrams in `events`.
    waiting: usize,
    ended: Option<CloseReason>,
    /// Bytes given to the message lane so far, and how many of them the other side has
    /// confirmed.
    sent: u64,
    confirmed: u64,
    /// While some are not confirmed: since when that number has not grown.
    unconfirmed_since: Option<Instant>,

    silence: Duration,
    /// This side's routes, until its description is set. `None` is their end.
    early: Vec<Option<String>>,
    /// The media id and the name fragment of this side's description.
    described: Option<(Option<String>, Option<String>)>,
}

fn settings() -> SettingEngine {
    SettingEngineBuilder::new()
        // The host has no socket for multicast. A browser's hidden address is
        // learned from its first check.
        .with_multicast_dns_mode(MulticastDnsMode::Disabled)
        // Such an address waits a second by default, in case a better one comes.
        // `None` would mean that default.
        .with_prflx_acceptance_min_wait(Some(Duration::ZERO))
        .with_sctp_max_inbound_streams(2)
        .with_sctp_max_receive_buffer_size(RECEIVE_BUFFER)
        // Else messages and heartbeats wait for as long as there are datagrams.
        .with_sctp_weighted_fair_queueing(true)
        // A lost message is sent again after 0.4 s and not after one: browsers do so too.
        .with_sctp_rto(
            Duration::from_millis(500),
            Duration::from_millis(400),
            Duration::from_secs(3),
        )
        .build()
}

impl Connection {
    pub(crate) fn new(
        side: Side,
        link: u64,
        times: Times,
        now: Instant,
    ) -> Result<Self, CloseReason> {
        let failed = |_| CloseReason::Failed("the connection could not be made");
        let mut connection = RTCPeerConnectionBuilder::new()
            .with_setting_engine(settings())
            .build(now)
            .map_err(failed)?;
        let mut lane = |name, id, ordered, max_retransmits| {
            let init = RTCDataChannelInit {
                ordered,
                max_retransmits,
                negotiated: Some(id),
                ..Default::default()
            };
            connection
                .create_data_channel(name, Some(init))
                .map(|lane| lane.id())
                .map_err(failed)
        };
        let messages = lane("messages", 0, true, None)?;
        let datagrams = lane("datagrams", 1, false, Some(0))?;
        let mut effects = Vec::new();
        let mut this = Self {
            connection,
            machine: Machine::new(side, link, times, &mut effects),
            messages,
            datagrams,
            start: now,
            events: VecDeque::new(),
            waiting: 0,
            ended: None,
            sent: 0,
            confirmed: 0,
            unconfirmed_since: None,
            silence: times.silence,
            early: Vec::new(),
            described: None,
        };
        this.carry_out(now, effects);
        Ok(this)
    }

    /// An address of this side to offer, as a candidate line.
    pub(crate) fn add_route(&mut self, now: Instant, candidate: String) {
        self.local_route(now, Some(candidate));
    }

    /// This side has no more routes.
    pub(crate) fn end_routes(&mut self, now: Instant) {
        self.local_route(now, None);
    }

    pub(crate) fn signal(&mut self, now: Instant, text: &str) {
        let input = match Signal::read(text) {
            Some(signal) => Input::Signal(signal),
            None => Input::Failed(CloseReason::BadSignal),
        };
        self.step(now, input);
    }

    /// A packet that arrived at the socket bound to `at`.
    pub(crate) fn receive(&mut self, now: Instant, at: SocketAddr, from: SocketAddr, bytes: &[u8]) {
        let packet = TaggedBytesMut {
            now,
            transport: TransportContext {
                local_addr: at,
                peer_addr: from,
                ecn: None,
                transport_protocol: TransportProtocol::UDP,
            },
            message: BytesMut::from(bytes),
        };
        // Anyone can send to a socket, so a packet that makes no sense ends nothing.
        if self.connection.handle_read(packet).is_err() {
            log::debug!("rge-net: a packet was not understood");
        }
        self.settle(now);
    }

    pub(crate) fn tick(&mut self, now: Instant) {
        if self.connection.poll_timeout().is_some_and(|at| at <= now)
            && self.connection.handle_timeout(now).is_err()
        {
            log::debug!("rge-net: a timer of the connection failed");
        }
        self.step(now, Input::Tick);
        self.settle(now);
    }

    /// Ends the link when the other side talks and never confirms a message: they would
    /// pile up without end.
    fn check_progress(&mut self, now: Instant) {
        let unconfirmed = self.unconfirmed(self.messages) as u64;
        let confirmed = self.sent - unconfirmed;
        if unconfirmed == 0 {
            self.unconfirmed_since = None;
        } else if confirmed > self.confirmed {
            self.unconfirmed_since = Some(now);
        } else if self
            .unconfirmed_since
            .is_some_and(|since| now >= since + self.silence)
        {
            self.step(now, Input::Failed(CloseReason::Silent));
        }
        self.confirmed = confirmed;
    }

    /// Why the link ended, when it did. It does nothing more except give what is left in
    /// [`Self::poll_event`] and [`Self::poll_outgoing`].
    pub(crate) fn ended(&self) -> Option<&CloseReason> {
        self.ended.as_ref()
    }

    /// When to call [`Self::tick`] at the latest.
    pub(crate) fn next_tick(&mut self) -> Option<Instant> {
        // After the end only what was sent has to leave.
        let machine = self.start + self.machine.next_tick()?;
        let confirmation = self.unconfirmed_since.map(|since| since + self.silence);
        let others = [self.connection.poll_timeout(), confirmation];
        others.into_iter().flatten().chain([machine]).min()
    }

    pub(crate) fn poll_outgoing(&mut self) -> Option<Outgoing> {
        self.connection.poll_write().map(|packet| Outgoing {
            from: packet.transport.local_addr,
            to: packet.transport.peer_addr,
            bytes: packet.message,
        })
    }

    pub(crate) fn poll_event(&mut self, now: Instant) -> Option<Event> {
        let event = self.events.pop_front()?;
        if matches!(event, Event::Message(_) | Event::Datagram(_)) {
            self.waiting -= 1;
            if self.waiting + 1 == MOST_WAITING {
                self.settle(now);
            }
        }
        Some(event)
    }

    /// Sends a message of the game's. [`SendError::Full`] asks to try later.
    pub(crate) fn send_message(&mut self, now: Instant, message: &[u8]) -> Result<(), SendError> {
        self.check(message.len(), MESSAGE_LIMIT)?;
        if self.unconfirmed(self.messages) + message.len() > MOST_UNCONFIRMED {
            return Err(SendError::Full);
        }
        self.send_packet(now, &Packet::write_message(message))
    }

    /// Whether the next datagram would leave soon. More than a few that wait in SCTP
    /// are better kept outside, where an old one can still make room.
    pub(crate) fn takes_datagrams(&mut self) -> bool {
        self.unconfirmed(self.datagrams) < MOST_UNSENT_DATAGRAMS
    }

    pub(crate) fn send_datagram(&mut self, now: Instant, datagram: &[u8]) -> Result<(), SendError> {
        self.check(datagram.len(), DATAGRAM_LIMIT)?;
        self.send(now, self.datagrams, datagram)
    }

    pub(crate) fn close(&mut self, now: Instant, reason: CloseReason) {
        self.step(now, Input::Failed(reason));
    }

    fn check(&self, size: usize, limit: usize) -> Result<(), SendError> {
        if self.machine.closed() {
            Err(SendError::Closed)
        } else if !self.machine.connected() {
            Err(SendError::NotConnected)
        } else if size > limit {
            Err(SendError::TooLarge { size, limit })
        } else {
            Ok(())
        }
    }

    fn unconfirmed(&mut self, lane: RTCDataChannelId) -> usize {
        self.connection
            .data_channel(lane)
            .map_or(0, |lane| lane.outstanding_bytes())
    }

    fn send(
        &mut self,
        now: Instant,
        lane: RTCDataChannelId,
        bytes: &[u8],
    ) -> Result<(), SendError> {
        self.connection
            .data_channel(lane)
            .ok_or(SendError::Closed)?
            .send(now, BytesMut::from(bytes))
            .map_err(|_| SendError::Closed)
    }

    /// Sends on the message lane. When that fails the link has to end, because no
    /// message may be missing between two others.
    fn send_packet(&mut self, now: Instant, packet: &[u8]) -> Result<(), SendError> {
        if let Err(error) = self.send(now, self.messages, packet) {
            self.step(
                now,
                Input::Failed(CloseReason::Failed("a message could not be sent")),
            );
            return Err(error);
        }
        self.sent += packet.len() as u64;
        self.unconfirmed_since.get_or_insert(now);

        Ok(())
    }

    fn local_route(&mut self, now: Instant, candidate: Option<String>) {
        let Some((mid, fragment)) = self.described.clone() else {
            self.early.push(candidate);
            return;
        };
        let init = RTCIceCandidateInit {
            candidate: candidate.clone().unwrap_or_default(),
            ..Default::default()
        };
        if self.connection.add_local_candidate(init).is_err() {
            log::warn!("rge-net: a route of this side could not be used");
            return;
        }
        let input = match candidate {
            Some(candidate) => Input::LocalRoute(Route {
                candidate,
                mid,
                line: Some(0),
                fragment,
            }),
            None => Input::LocalRoutesEnd,
        };
        self.step(now, input);
    }

    /// Takes everything the connection has to say.
    fn settle(&mut self, now: Instant) {
        loop {
            if let Some(event) = self.connection.poll_event() {
                self.heard(now, event);
            } else if let Some(message) = (self.waiting < MOST_WAITING)
                .then(|| self.connection.poll_read())
                .flatten()
            {
                self.arrived(now, message);
            } else {
                break;
            }
        }
        self.check_progress(now);
    }

    fn heard(&mut self, now: Instant, event: RTCPeerConnectionEvent) {
        let input = match event {
            RTCPeerConnectionEvent::OnDataChannel(RTCDataChannelEvent::OnOpen(id)) => {
                match self.lane(id) {
                    Some(lane) => Input::LaneOpened(lane),
                    // The other side opened one that nobody agreed on.
                    None => Input::Failed(CloseReason::BadPeer),
                }
            }
            RTCPeerConnectionEvent::OnDataChannel(
                RTCDataChannelEvent::OnClosing(_) | RTCDataChannelEvent::OnClose(_),
            )
            | RTCPeerConnectionEvent::OnConnectionStateChangeEvent(
                RTCPeerConnectionState::Closed,
            ) => Input::LaneClosed,
            RTCPeerConnectionEvent::OnConnectionStateChangeEvent(
                RTCPeerConnectionState::Failed,
            ) => Input::Failed(CloseReason::Failed("no route to the other player works")),
            _ => return,
        };
        self.step(now, input);
    }

    fn arrived(&mut self, now: Instant, message: TaggedRTCMessage) {
        let RTCMessage::DataChannelMessage(id, message) = message.message else {
            return;
        };
        let input = match self.lane(id) {
            Some(lane) if !message.is_string => Input::Received(lane, message.data.to_vec()),
            _ => Input::Failed(CloseReason::BadPeer),
        };
        self.step(now, input);
    }

    fn lane(&self, id: RTCDataChannelId) -> Option<Lane> {
        if id == self.messages {
            Some(Lane::Messages)
        } else {
            (id == self.datagrams).then_some(Lane::Datagrams)
        }
    }

    fn step(&mut self, now: Instant, input: Input) {
        let mut effects = Vec::new();
        self.machine.step(now - self.start, input, &mut effects);
        self.carry_out(now, effects);
    }

    fn carry_out(&mut self, now: Instant, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::CreateOffer => self.describe(now, Side::Offer),
                Effect::CreateAnswer => self.describe(now, Side::Answer),
                Effect::SetRemote(body) => {
                    let input = if self.set_remote(now, body) {
                        Input::RemoteDescription
                    } else {
                        Input::Failed(CloseReason::BadSignal)
                    };
                    self.step(now, input);
                }
                Effect::AddRoute(route) => {
                    let init = RTCIceCandidateInit {
                        candidate: route.candidate,
                        ..Default::default()
                    };
                    // One that this side cannot use, such as a kind it does not know.
                    if self.connection.add_remote_candidate(init).is_err() {
                        log::debug!("rge-net: a route of the other side was not understood");
                    }
                }
                Effect::RoutesEnd => {}
                Effect::Signal(signal) => self.events.push_back(Event::Signal(signal.write())),
                Effect::Send(packet) => {
                    let _ = self.send_packet(now, &packet.write());
                }
                Effect::Heartbeat => {
                    // What is not confirmed is still being sent, and shows as much.
                    if self.unconfirmed(self.messages) == 0 {
                        let _ = self.send_packet(now, &Packet::Heartbeat.write());
                    }
                }
                Effect::Connected => self.events.push_back(Event::Connected),
                Effect::Message(message) => {
                    self.waiting += 1;
                    self.events.push_back(Event::Message(message));
                }
                Effect::Datagram(datagram) => {
                    self.waiting += 1;
                    self.events.push_back(Event::Datagram(datagram));
                }
                Effect::Closed(reason) => {
                    // The other side may be there and only this game not taking anything.
                    let stalled = self.waiting >= MOST_WAITING;
                    let reason = match reason {
                        CloseReason::Silent if stalled => CloseReason::Overload,
                        reason => reason,
                    };
                    self.ended = Some(reason.clone());
                    self.events.push_back(Event::Closed(reason));
                    // This also tells the other side, in packets that still have to be sent.
                    if self.connection.close().is_err() {
                        log::debug!("rge-net: the connection did not close cleanly");
                    }
                }
            }
        }
    }

    fn describe(&mut self, now: Instant, side: Side) {
        let made = match side {
            Side::Offer => self.connection.create_offer(None),
            Side::Answer => self.connection.create_answer(None),
        };
        let set =
            made.and_then(|description| self.connection.set_local_description(now, description));
        let Some(sdp) = set
            .ok()
            .and_then(|()| self.connection.local_description())
            .map(|d| d.sdp)
        else {
            self.step(
                now,
                Input::Failed(CloseReason::Failed("no description could be made")),
            );
            return;
        };
        let line = |start| {
            sdp.lines()
                .find_map(|line| line.strip_prefix(start))
                .map(str::to_owned)
        };
        self.described = Some((line("a=mid:"), line("a=ice-ufrag:")));
        self.step(now, Input::LocalDescription(sdp));
        for route in std::mem::take(&mut self.early) {
            self.local_route(now, route);
        }
    }

    fn set_remote(&mut self, now: Instant, body: Body) -> bool {
        let description = match body {
            Body::Offer(sdp) if usable(&sdp) => RTCSessionDescription::offer(sdp),
            Body::Answer(sdp) if usable(&sdp) => RTCSessionDescription::answer(sdp),
            _ => return false,
        };
        description.is_ok_and(|description| {
            self.connection
                .set_remote_description(now, description)
                .is_ok()
        })
    }
}

/// Whether a description asks for data channels and nothing else, such as sound, and
/// takes the largest message there is.
fn usable(sdp: &str) -> bool {
    let mut sections = sdp.lines().filter(|line| line.starts_with("m="));
    let only_data = sections
        .next()
        .is_some_and(|line| line.starts_with("m=application "))
        && sections.next().is_none();
    // Without this line it is 64 KiB, and 0 is no limit (RFC 8841).
    let mut limits = sdp
        .lines()
        .filter_map(|line| line.strip_prefix("a=max-message-size:"));
    let large_enough = limits.all(|limit| {
        limit
            .trim()
            .parse::<usize>()
            .is_ok_and(|limit| limit == 0 || limit >= PACKET_LIMIT)
    });
    only_data && large_enough
}
