//! The link in a browser, which has WebRTC of its own.
//!
//! Everything runs on the page's thread. The browser's callbacks and promises only put
//! what happened in a queue, and whoever comes first works it off, so that nothing is
//! ever entered twice.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};
use std::time::Duration;

use wasm_bindgen::JsValue;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    RtcDataChannel, RtcDataChannelInit, RtcDataChannelType, RtcIceCandidateInit, RtcPeerConnection,
    RtcSdpType, RtcSessionDescriptionInit,
};

use crate::error::{CloseReason, SendError};
use crate::inbox::{datagram_queue, Inbox};
use crate::link::{Event, LinkConfig};
use crate::machine::{Effect, Input, Machine};
use crate::queue::Queue;
use crate::signal::{usable, Body, Route, Signal, SIGNAL_LIMIT};
use crate::wire::{Packet, DATAGRAM_LIMIT};

mod callbacks;

use callbacks::Callbacks;

/// Bytes of messages that the browser may hold and has not sent.
const MOST_UNSENT_MESSAGES: u32 = 1024 * 1024;
/// The same for datagrams: a few packets. More would only make each one older when
/// it leaves, so the rest wait in a queue where an old one makes room.
const MOST_UNSENT_DATAGRAMS: u32 = 8 * DATAGRAM_LIMIT as u32;

/// The game's end.
pub(crate) struct Host {
    page: Rc<Page>,
    /// Dropped with the link, and never from inside one of them.
    _callbacks: Option<Callbacks>,
}

/// What the callbacks and promises reach, for as long as the game has the link.
struct Page {
    happened: RefCell<VecDeque<Input>>,
    working: Cell<bool>,
    state: RefCell<State>,
}

struct State {
    machine: Machine,
    /// Nothing when the browser gave none, and after the end.
    connection: Option<Connection>,
    inbox: Inbox,
    datagrams_out: Queue,
    /// Of the page's clock, in milliseconds.
    start: f64,
}

#[derive(Clone)]
struct Connection {
    peer: RtcPeerConnection,
    messages: RtcDataChannel,
    datagrams: RtcDataChannel,
}

impl Host {
    pub(crate) fn new(config: LinkConfig) -> Self {
        let mut effects = Vec::new();
        let link = (random() << 32) | random();
        let machine = Machine::new(config.side, link, config.times(), &mut effects);
        let connection = Connection::new();
        let failed = connection.is_err();
        let page = Rc::new(Page {
            happened: RefCell::default(),
            working: Cell::new(false),
            state: RefCell::new(State {
                machine,
                connection: connection.ok(),
                inbox: Inbox::default(),
                datagrams_out: datagram_queue(),
                start: page_clock(),
            }),
        });
        if failed {
            page.tell(Input::Failed(CloseReason::Failed(
                "this browser gives no connection",
            )));
            return Self {
                page,
                _callbacks: None,
            };
        }
        let connection = page.state.borrow().connection.clone();
        let callbacks = connection.map(|connection| Callbacks::new(&page, connection));
        page.carry_out(effects);
        Self {
            page,
            _callbacks: callbacks,
        }
    }

    pub(crate) fn signal(&mut self, text: &str) {
        let signal = (text.len() <= SIGNAL_LIMIT)
            .then(|| Signal::read(text))
            .flatten();
        self.page.tell(match signal {
            Some(signal) => Input::Signal(signal),
            None => Input::Failed(CloseReason::BadSignal),
        });
    }

    pub(crate) fn poll(&mut self) -> Option<Event> {
        self.page.state.borrow_mut().inbox.pop()
    }

    pub(crate) fn send_message(&mut self, message: &[u8]) -> Result<(), SendError> {
        {
            let state = self.page.state.borrow();
            let connection = state.can_send()?;
            let waiting = connection.messages.buffered_amount();
            if waiting + message.len() as u32 > MOST_UNSENT_MESSAGES {
                return Err(SendError::Full);
            }
            if send(&connection.messages, &Packet::write_message(message)) {
                return Ok(());
            }
        }
        // No message may be missing between two others.
        self.page.tell(Input::Failed(CANNOT_SEND));
        Err(SendError::Closed)
    }

    pub(crate) fn send_datagram(&mut self, datagram: &[u8]) -> Result<(), SendError> {
        let mut state = self.page.state.borrow_mut();
        state.can_send()?;
        state.datagrams_out.push_newest(datagram.to_vec());
        state.send_datagrams();
        Ok(())
    }

    pub(crate) fn close(&mut self) {
        self.page.tell(Input::Failed(CloseReason::Closed));
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.close();
    }
}

const CANNOT_SEND: CloseReason = CloseReason::Failed("a message could not be sent");

impl Page {
    /// Something happened. It is worked off now, or by the call that is already at it.
    fn tell(self: &Rc<Self>, input: Input) {
        self.happened.borrow_mut().push_back(input);
        if self.working.replace(true) {
            return;
        }
        loop {
            // The borrow ends before anything else is done.
            let next = self.happened.borrow_mut().pop_front();
            let Some(input) = next else { break };
            let mut effects = Vec::new();
            let mut state = self.state.borrow_mut();
            let now = Duration::from_secs_f64((page_clock() - state.start).max(0.0) / 1000.0);
            state.machine.step(now, input, &mut effects);
            drop(state);
            self.carry_out(effects);
        }
        self.working.set(false);
    }

    fn carry_out(self: &Rc<Self>, effects: Vec<Effect>) {
        for effect in effects {
            let mut state = self.state.borrow_mut();
            let Some(connection) = state.connection.clone() else {
                // The browser gave no connection: all there is to tell is the end.
                if let Effect::Closed(reason) = effect {
                    state.inbox.finish(reason, std::iter::empty());
                }
                continue;
            };
            let event = match effect {
                Effect::CreateOffer => {
                    self.describe(connection.peer, RtcSdpType::Offer);
                    continue;
                }
                Effect::CreateAnswer => {
                    self.describe(connection.peer, RtcSdpType::Answer);
                    continue;
                }
                Effect::SetRemote(body) => {
                    self.set_remote(connection.peer, body);
                    continue;
                }
                Effect::AddRoute(route) => {
                    add_route(connection.peer, route);
                    continue;
                }
                Effect::RoutesEnd => continue,
                Effect::Send(packet) => {
                    if !send(&connection.messages, &packet.write()) {
                        self.happened
                            .borrow_mut()
                            .push_back(Input::Failed(CANNOT_SEND));
                    }
                    continue;
                }
                Effect::Heartbeat => {
                    // What still waits shows as much, and more would only pile up.
                    if connection.messages.buffered_amount() == 0
                        && !send(&connection.messages, &Packet::Heartbeat.write())
                    {
                        self.happened
                            .borrow_mut()
                            .push_back(Input::Failed(CANNOT_SEND));
                    }
                    continue;
                }
                Effect::Closed(reason) => {
                    state.connection = None;
                    state.inbox.finish(reason, std::iter::empty());
                    // No callback comes after this.
                    connection.peer.close();
                    continue;
                }
                Effect::Signal(signal) => Event::Signal(signal.write()),
                Effect::Connected => Event::Connected,
                Effect::Message(message) => Event::Message(message),
                Effect::Datagram(datagram) => Event::Datagram(datagram),
            };
            if state.inbox.push(event).is_err() {
                // A browser cannot be told to let the other side wait.
                self.happened
                    .borrow_mut()
                    .push_back(Input::Failed(CloseReason::Overload));
            }
        }
    }

    /// Makes and sets this side's description. An empty one of the right type asks the
    /// browser to do both at once.
    fn describe(self: &Rc<Self>, peer: RtcPeerConnection, kind: RtcSdpType) {
        let set = peer.set_local_description(&RtcSessionDescriptionInit::new(kind));
        self.when_done(JsFuture::from(set), move |done| {
            match done.then(|| peer.local_description()).flatten() {
                Some(description) => Input::LocalDescription(description.sdp()),
                None => Input::Failed(CloseReason::Failed("no description could be made")),
            }
        });
    }

    fn set_remote(self: &Rc<Self>, peer: RtcPeerConnection, body: Body) {
        let (kind, sdp) = match &body {
            Body::Offer(sdp) if usable(sdp) => (RtcSdpType::Offer, sdp),
            Body::Answer(sdp) if usable(sdp) => (RtcSdpType::Answer, sdp),
            _ => {
                let refused = Input::Failed(CloseReason::BadSignal);
                self.happened.borrow_mut().push_back(refused);
                return;
            }
        };
        let description = RtcSessionDescriptionInit::new(kind);
        description.set_sdp(sdp);
        let set = JsFuture::from(peer.set_remote_description(&description));
        self.when_done(set, |done| match done {
            true => Input::RemoteDescription,
            false => Input::Failed(CloseReason::BadSignal),
        });
    }

    /// Tells what a promise came to, unless the game has let go of the link by then.
    fn when_done(self: &Rc<Self>, promise: JsFuture, then: impl FnOnce(bool) -> Input + 'static) {
        let page: Weak<Self> = Rc::downgrade(self);
        spawn_local(async move {
            let done = promise.await.is_ok();
            if let Some(page) = page.upgrade() {
                page.tell(then(done));
            }
        });
    }

    fn send_datagrams(&self) {
        // Not while something else is at work: that sends them, or the next one does.
        if let Ok(mut state) = self.state.try_borrow_mut() {
            state.send_datagrams();
        }
    }
}

impl State {
    fn can_send(&self) -> Result<&Connection, SendError> {
        match &self.connection {
            _ if self.machine.closed() => Err(SendError::Closed),
            Some(connection) if self.machine.connected() => Ok(connection),
            Some(_) => Err(SendError::NotConnected),
            None => Err(SendError::Closed),
        }
    }

    /// Gives the browser the datagrams that wait, as long as it sends them soon.
    fn send_datagrams(&mut self) {
        let Some(connection) = &self.connection else {
            return;
        };
        while connection.datagrams.buffered_amount() < MOST_UNSENT_DATAGRAMS {
            let Some(datagram) = self.datagrams_out.pop() else {
                return;
            };
            // One that is refused is lost, as on the way.
            send(&connection.datagrams, &datagram);
        }
    }
}

impl Connection {
    fn new() -> Result<Self, JsValue> {
        let peer = RtcPeerConnection::new()?;
        let lane = |name, id, ordered, most_retransmits: Option<u16>| {
            let init = RtcDataChannelInit::new();
            init.set_negotiated(true);
            init.set_id(id);
            init.set_ordered(ordered);
            if let Some(most) = most_retransmits {
                init.set_max_retransmits(most);
            }
            let lane = peer.create_data_channel_with_data_channel_dict(name, &init);
            lane.set_binary_type(RtcDataChannelType::Arraybuffer);
            lane
        };
        let messages = lane("messages", 0, true, None);
        let datagrams = lane("datagrams", 1, false, Some(0));
        datagrams.set_buffered_amount_low_threshold(MOST_UNSENT_DATAGRAMS / 2);
        Ok(Self {
            peer,
            messages,
            datagrams,
        })
    }
}

fn send(lane: &RtcDataChannel, bytes: &[u8]) -> bool {
    lane.send_with_u8_array(bytes).is_ok()
}

/// One that the browser cannot use, such as a kind it does not know, is left out.
fn add_route(peer: RtcPeerConnection, route: Route) {
    let init = RtcIceCandidateInit::new(&route.candidate);
    init.set_sdp_mid(route.mid.as_deref());
    init.set_sdp_m_line_index(route.line);
    let added = peer.add_ice_candidate_with_opt_rtc_ice_candidate_init(Some(&init));
    spawn_local(async move {
        // Without the error: its text can hold an address.
        if JsFuture::from(added).await.is_err() {
            log::debug!("rge-net: a route of the other side was not understood");
        }
    });
}

/// Milliseconds since the page was opened. It never goes back.
fn page_clock() -> f64 {
    let window = web_sys::window();
    window
        .and_then(|window| window.performance())
        .map_or(0.0, |clock| clock.now())
}

/// 32 random bits. They only tell links apart and protect nothing.
fn random() -> u64 {
    (js_sys::Math::random() * f64::from(u32::MAX)) as u64
}
