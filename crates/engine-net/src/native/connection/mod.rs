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
use rtc::peer_connection::configuration::setting_engine::{
    SctpSnapMode, SettingEngine, SettingEngineBuilder,
};
use rtc::peer_connection::event::{RTCDataChannelEvent, RTCPeerConnectionEvent};
use rtc::peer_connection::message::{RTCMessage, TaggedRTCMessage};
use rtc::peer_connection::sdp::{RTCSdpType, RTCSessionDescription};
use rtc::peer_connection::state::RTCPeerConnectionState;
use rtc::peer_connection::transport::{
    RTCDtlsRole, RTCIceCandidateInit, RTCIceCandidateType, RTCSctpSnapOutcome,
};
use rtc::peer_connection::{RTCPeerConnection, RTCPeerConnectionBuilder};
use rtc::sansio::Protocol;
use rtc::shared::{TaggedBytesMut, TransportContext, TransportProtocol};

use crate::error::{CloseReason, SendError};
use crate::inbox::MOST_MESSAGES;
use crate::link::{Event, Path};
use crate::machine::{Effect, Input, Machine, Side, Times};
use crate::native::servers::{Found, Place, Servers};
use crate::progress::Progress;
use crate::server::{Routes, NO_RELAY};
use crate::signal::{usable, Body, Route, Signal};
use crate::wire::{Lane, Packet, DATAGRAM_LIMIT, MESSAGE_LIMIT};

#[cfg(test)]
mod tests;

/// Arrived messages that may wait here. With more, nothing is read from the
/// connection, and SCTP tells the other side to slow down.
const MOST_WAITING: usize = 64;
/// Bytes of messages given to SCTP that the other side has not confirmed. There may be
/// `MOST_MESSAGES` of them.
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
    servers: Servers,
    machine: Machine,
    messages: RTCDataChannelId,
    datagrams: RTCDataChannelId,
    start: Instant,
    events: VecDeque<Event>,
    /// Messages and datagrams in `events`.
    waiting: usize,
    ended: Option<CloseReason>,
    /// When it ended, until the servers were told.
    leaving: Option<Instant>,
    /// What the other side confirmed of the message lane.
    progress: Progress<Instant>,

    silence: Duration,
    /// When the game wants the end at the latest, if it asked for it. To be looked up again
    /// when the other side's goodbye comes.
    asked_to_finish: Box<dyn Fn() -> Option<Instant>>,
    /// This side's routes, until its description is set. `None` is their end.
    early: Vec<Option<String>>,
    /// Whether the other side begins the encryption, and with it the data's association.
    other_begins: bool,
    /// The media id and the name fragment of this side's description.
    described: Option<(Option<String>, Option<String>)>,
}

fn settings(routes: Routes) -> SettingEngine {
    // By default a relay waits two seconds, in case a direct route works.
    let relay_wait = (routes == Routes::RelayOnly).then_some(Duration::ZERO);
    SettingEngineBuilder::new()
        // The host has no socket for multicast. A browser's hidden address is
        // learned from its first check.
        .with_multicast_dns_mode(MulticastDnsMode::Disabled)
        // Such an address waits a second by default, in case a better one comes.
        // `None` would mean that default.
        .with_prflx_acceptance_min_wait(Some(Duration::ZERO))
        .with_relay_acceptance_min_wait(relay_wait)
        // See `Connection::can_be_flooded`.
        .with_answering_dtls_role(RTCDtlsRole::Client)
        .with_sctp_snap(SctpSnapMode::Enabled)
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
        routes: Routes,
        link: u64,
        times: Times,
        now: Instant,
    ) -> Result<Self, CloseReason> {
        let failed = |_| CloseReason::Failed("the connection could not be made");
        let mut connection = RTCPeerConnectionBuilder::new()
            .with_setting_engine(settings(routes))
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
            servers: Servers::default(),
            machine: Machine::new(side, link, times, &mut effects),
            messages,
            datagrams,
            start: now,
            events: VecDeque::new(),
            waiting: 0,
            ended: None,
            leaving: None,
            progress: Progress::new(),
            silence: times.silence,
            asked_to_finish: Box::new(|| None),
            early: Vec::new(),
            other_begins: false,
            described: None,
        };
        this.carry_out(now, effects);
        Ok(this)
    }

    /// Offers the routes that `servers` finds, and sends through the relays it has.
    pub(crate) fn use_servers(&mut self, now: Instant, servers: Servers) {
        self.servers = servers;
        self.serve(now);
    }

    /// The addresses of a server's name, or none when it has none.
    pub(crate) fn looked_up(&mut self, now: Instant, server: usize, places: &[Place]) {
        self.servers.looked_up(now, server, places);
        self.serve(now);
    }

    /// Takes everything the servers have to say.
    fn serve(&mut self, now: Instant) {
        while let Some(packet) = self.servers.poll_arrived() {
            self.read(now, packet.at, packet.from, packet.bytes);
        }
        while let Some(found) = self.servers.poll_found() {
            match found {
                Found::Route(candidate) => self.add_route(now, candidate),
                Found::End => self.end_routes(now),
                Found::NoRelay => self.step(now, Input::Failed(NO_RELAY)),
            }
        }
    }

    /// How to learn at the other side's goodbye whether the game asked for the end first.
    pub(crate) fn on_goodbye(&mut self, asked: impl Fn() -> Option<Instant> + 'static) {
        self.asked_to_finish = Box::new(asked);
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
        self.check_confirmation(now);
        if self.servers.receive(now, at, from, bytes) {
            self.serve(now);
        } else {
            self.read(now, at, from, BytesMut::from(bytes));
        }
        self.settle(now);
    }

    fn read(&mut self, now: Instant, at: SocketAddr, from: SocketAddr, message: BytesMut) {
        let packet = TaggedBytesMut {
            now,
            transport: TransportContext {
                local_addr: at,
                peer_addr: from,
                ecn: None,
                transport_protocol: TransportProtocol::UDP,
            },
            message,
        };
        // Anyone can send to a socket, so a packet that makes no sense ends nothing.
        if self.connection.handle_read(packet).is_err() {
            log::debug!("rge-net: a packet was not understood");
        }
    }

    pub(crate) fn tick(&mut self, now: Instant) {
        self.check_confirmation(now);
        if self.connection.poll_timeout().is_some_and(|at| at <= now)
            && self.connection.handle_timeout(now).is_err()
        {
            log::debug!("rge-net: a timer of the connection failed");
        }
        self.servers.tick(now);
        self.serve(now);
        self.step(now, Input::Tick);
        self.settle(now);
    }

    /// Ends the link when the other side talks and never confirms a message: they would
    /// pile up without end. Before anything that arrived is looked at, because a
    /// confirmation that comes too late does not count.
    fn check_confirmation(&mut self, now: Instant) {
        if self
            .confirmation_deadline()
            .is_some_and(|deadline| now >= deadline)
        {
            self.step(now, Input::Failed(CloseReason::Silent));
        }
    }

    /// Only once connected. Until then there is one deadline for everything.
    fn confirmation_deadline(&self) -> Option<Instant> {
        self.progress
            .deadline(self.silence)
            .filter(|_| self.machine.connected())
    }

    fn note_confirmations(&mut self, now: Instant) {
        let unconfirmed = self.unconfirmed(self.messages);
        self.progress.note(unconfirmed, now);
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
        let confirmation = self.confirmation_deadline();
        let others = [
            self.connection.poll_timeout(),
            self.servers.next_tick(),
            confirmation,
        ];
        others.into_iter().flatten().chain([machine]).min()
    }

    pub(crate) fn poll_outgoing(&mut self) -> Option<Outgoing> {
        self.poll_packet().or_else(|| {
            // The goodbye to the other side has left, through a relay perhaps.
            self.servers.close(self.leaving.take()?);
            self.poll_packet()
        })
    }

    /// The same, but keeps the addresses at the relays.
    pub(crate) fn poll_packet(&mut self) -> Option<Outgoing> {
        loop {
            if let Some(packet) = self.servers.poll_outgoing() {
                return Some(packet);
            }
            let packet = self.connection.poll_write()?;
            let outgoing = Outgoing {
                from: packet.transport.local_addr,
                to: packet.transport.peer_addr,
                bytes: packet.message,
            };
            if let Some(direct) = self.servers.send(packet.now, outgoing) {
                return Some(direct);
            }
        }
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
        self.note_confirmations(now);
        // Tiny messages take far more memory than their bytes.
        if self.progress.waiting() >= MOST_MESSAGES
            || self.unconfirmed(self.messages) + message.len() > MOST_UNCONFIRMED
        {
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

    /// Ends the link once every message has arrived, or at `latest`. Messages that the game
    /// sent before may still be given, and then [`Self::all_sent`] says that it was all.
    pub(crate) fn finish(&mut self, now: Instant, latest: Instant) {
        self.step(now, Input::Finish(latest - self.start));
    }

    pub(crate) fn all_sent(&mut self, now: Instant) {
        self.step(now, Input::AllSent);
    }

    pub(crate) fn path(&self) -> Option<Path> {
        let ice = self.connection.sctp()?.transport().ice_transport();
        let pair = ice.get_selected_candidate_pair()?;
        let theirs = pair.remote();
        let relayed = [pair.local(), theirs].map(|end| end.typ == RTCIceCandidateType::Relay);
        // A packet from the other side's relay can come before the signal that names it, and
        // the library then takes the relay for the player.
        let named_later = || self.machine.names_relay(&theirs.address, theirs.port);
        Some(match relayed.contains(&true) || named_later() {
            true => Path::Relayed,
            false => Path::Direct,
        })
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
        self.progress.gave(packet.len(), now);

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
        self.note_confirmations(now);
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
        if matches!(&input, Input::Received(Lane::Messages, bytes) if *bytes == Packet::Goodbye.write())
        {
            // The game may have asked since the network thread last looked.
            if let Some(latest) = (self.asked_to_finish)() {
                self.finish(now, latest);
            }
        }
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
                Effect::Connected => {
                    // This side's hello has the whole time from here.
                    self.progress.restart(now);
                    self.events.push_back(Event::Connected);
                }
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
                    self.leaving = Some(now);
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
        if side == Side::Answer && self.can_be_flooded() {
            self.step(now, Input::Failed(CloseReason::BadSignal));
            return;
        }
        // Asks the other side to let this one begin. The library only offers the choice.
        let sdp = sdp.replace("a=setup:actpass", "a=setup:active");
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
        let Ok(description) = description else {
            return false;
        };
        let answered = description.sdp_type == RTCSdpType::Answer;
        self.other_begins = description
            .unmarshal()
            .is_ok_and(|sdp| RTCDtlsRole::from(&sdp) == RTCDtlsRole::Client);
        self.connection
            .set_remote_description(now, description)
            .is_ok()
            && !(answered && self.can_be_flooded())
    }

    /// Whether this side would wait for associations: the library takes 100,000 of them,
    /// keeps them all and looks through them for every packet.
    ///
    /// It waits for none when it begins, which it does with every browser. Between two of
    /// this kind neither has to: they begin with what the descriptions hold (`a=sctp-init`).
    /// To be asked when both descriptions are set, before anything was received.
    fn can_be_flooded(&self) -> bool {
        let begun = self.connection.sctp().map(|sctp| sctp.snap_outcome());
        self.other_begins && begun != Some(RTCSctpSnapOutcome::Negotiated)
    }
}
