//! The link in a browser, which has WebRTC of its own.
//!
//! Everything runs on the page's thread. The browser's callbacks and promises only put
//! what happened in a queue, and whoever comes first works it off, so that nothing is
//! ever entered twice.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};
use std::time::Duration;

use js_sys::{Array, Function, Promise};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    RtcConfiguration, RtcDataChannel, RtcDataChannelInit, RtcDataChannelType, RtcIceCandidateInit,
    RtcIceServer, RtcIceTransportPolicy, RtcPeerConnection, RtcSdpType, RtcSessionDescriptionInit,
};

use crate::error::{CloseReason, SendError};
use crate::inbox::{datagram_queue, Inbox, MOST_MESSAGES};
use crate::link::{Event, LinkConfig, Path};
use crate::machine::{Effect, Input, Machine};
use crate::progress::Progress;
use crate::queue::Queue;
use crate::server::{read_all, Routes, NO_RELAY};
use crate::signal::{usable, Body, Route, Signal, SIGNAL_LIMIT};
use crate::wire::{Packet, DATAGRAM_LIMIT};

mod callbacks;
mod path;

use callbacks::Callbacks;

/// Bytes of messages that the browser may hold and has not sent. There may be
/// `MOST_MESSAGES` of them.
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
    /// What the browser sent of the message lane. It does not say what was confirmed.
    progress: Progress<Duration>,
    silence: Duration,
    routes: Routes,
    /// Of the page's clock, in milliseconds.
    start: f64,
    /// The page's timer that calls for this link.
    timer: Option<i32>,
    path: Option<Path>,
    /// The browser has not answered yet.
    path_asked: bool,
}

#[derive(Clone)]
struct Connection {
    peer: RtcPeerConnection,
    messages: RtcDataChannel,
    datagrams: RtcDataChannel,
    ended: Ended,
}

/// A promise that is kept when the link ends. A browser may never settle the promises
/// of a connection that was closed, and what waits for them would stay for ever.
#[derive(Clone)]
struct Ended {
    promise: Promise,
    keep: Option<Function>,
}

impl Host {
    pub(crate) fn new(config: LinkConfig) -> Self {
        let mut effects = Vec::new();
        let link = (random() << 32) | random();
        let machine = Machine::new(config.side, link, config.times(), &mut effects);
        let connection = Connection::new(&config);
        let failure = connection.as_ref().err().cloned();
        let page = Rc::new(Page {
            happened: RefCell::default(),
            working: Cell::new(false),
            state: RefCell::new(State {
                machine,
                connection: connection.ok(),
                inbox: Inbox::default(),
                datagrams_out: datagram_queue(),
                progress: Progress::new(),
                silence: config.times().silence,
                routes: config.routes,
                start: page_clock().unwrap_or(0.0),
                timer: None,
                path: None,
                path_asked: false,
            }),
        });
        if let Some(reason) = failure {
            page.tell(Input::Failed(reason));
            return Self {
                page,
                _callbacks: None,
            };
        }
        let connection = page.state.borrow().connection.clone();
        let callbacks = connection.map(|connection| Callbacks::new(&page, connection));
        let timer = callbacks.as_ref().and_then(Callbacks::start_timer);
        page.state.borrow_mut().timer = timer;
        page.carry_out(effects);
        if timer.is_none() {
            page.tell(Input::Failed(CloseReason::Failed(
                "this page has no timers",
            )));
        }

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
        // A page that slept may come here before its timer.
        self.page.tell(Input::Tick);
        self.page.state.borrow_mut().inbox.pop()
    }

    pub(crate) fn send_message(&mut self, message: &[u8]) -> Result<(), SendError> {
        self.page.tell(Input::Tick);
        {
            let mut state = self.page.state.borrow_mut();
            let now = state.now();
            let waiting = state.can_send()?.messages.buffered_amount();
            state.progress.note(waiting as usize, now);
            // Tiny messages take far more memory than their bytes.
            if state.progress.waiting() >= MOST_MESSAGES
                || waiting + message.len() as u32 > MOST_UNSENT_MESSAGES
            {
                return Err(SendError::Full);
            }
            let packet = Packet::write_message(message);
            if send(&state.can_send()?.messages, &packet) {
                state.progress.gave(packet.len(), now);
                return Ok(());
            }
        }
        // No message may be missing between two others.
        self.page.tell(Input::Failed(CANNOT_SEND));
        Err(SendError::Closed)
    }

    pub(crate) fn send_datagram(&mut self, datagram: &[u8]) -> Result<(), SendError> {
        self.page.tell(Input::Tick);
        let mut state = self.page.state.borrow_mut();
        state.can_send()?;
        state.datagrams_out.push_newest(datagram.to_vec());
        state.send_datagrams();
        Ok(())
    }

    /// The answer to an earlier call's question, and the question again.
    pub(crate) fn path(&mut self) -> Option<Path> {
        self.page.ask_path();
        self.page.state.borrow().path
    }

    pub(crate) fn finish(&mut self, longest: Duration) {
        let end = self.page.state.borrow().now() + longest;
        self.page.tell(Input::Finish(end));
        // The browser has all messages already.
        self.page.tell(Input::AllSent);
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
            let input = match input {
                Input::LocalRoutesEnd if state.lacks_relay() => Input::Failed(NO_RELAY),
                input => input,
            };
            let now = state.now();
            // First, like the machine's own deadlines.
            if state.is_stuck(now) {
                let stuck = Input::Failed(CloseReason::Silent);
                state.machine.step(now, stuck, &mut effects);
            }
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
                    self.describe(connection, RtcSdpType::Offer);
                    continue;
                }
                Effect::CreateAnswer => {
                    self.describe(connection, RtcSdpType::Answer);
                    continue;
                }
                Effect::SetRemote(body) => {
                    self.set_remote(&connection, body);
                    continue;
                }
                Effect::AddRoute(route) => {
                    add_route(&connection, route);
                    continue;
                }
                Effect::RoutesEnd => continue,
                Effect::Send(_) | Effect::Heartbeat => {
                    let packet = match effect {
                        Effect::Send(packet) => packet,
                        // What still waits shows as much, and more would only pile up.
                        _ if connection.messages.buffered_amount() > 0 => continue,
                        _ => Packet::Heartbeat,
                    };
                    let packet = packet.write();
                    if send(&connection.messages, &packet) {
                        let now = state.now();
                        state.progress.gave(packet.len(), now);
                    } else {
                        self.happened
                            .borrow_mut()
                            .push_back(Input::Failed(CANNOT_SEND));
                    }
                    continue;
                }
                Effect::Closed(reason) => {
                    state.connection = None;
                    state.inbox.finish(reason, std::iter::empty());
                    if let (Some(timer), Some(window)) = (state.timer.take(), web_sys::window()) {
                        window.clear_interval_with_handle(timer);
                    }
                    connection.peer.close();
                    if let Some(keep) = &connection.ended.keep {
                        let _ = keep.call0(&JsValue::UNDEFINED);
                    }

                    continue;
                }
                Effect::Signal(signal) => Event::Signal(signal.write()),
                Effect::Connected => {
                    // This side's hello has the whole time from here.
                    let now = state.now();
                    state.progress.restart(now);
                    Event::Connected
                }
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
    fn describe(self: &Rc<Self>, connection: Connection, kind: RtcSdpType) {
        let Connection { peer, ended, .. } = connection;
        let set = peer.set_local_description(&RtcSessionDescriptionInit::new(kind));
        self.when_done(ended.or(set), move |done| {
            match done.then(|| peer.local_description()).flatten() {
                Some(description) => Input::LocalDescription(description.sdp()),
                None => Input::Failed(CloseReason::Failed("no description could be made")),
            }
        });
    }

    fn set_remote(self: &Rc<Self>, connection: &Connection, body: Body) {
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
        let set = connection.peer.set_remote_description(&description);
        let set = connection.ended.or(set);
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

    fn ask_path(self: &Rc<Self>) {
        let connection = {
            let mut state = self.state.borrow_mut();
            let Some(connection) = state.connection.clone().filter(|_| !state.path_asked) else {
                return;
            };
            state.path_asked = true;
            connection
        };
        // Not raced against the link's end, where each question would leave a handler until
        // then. A browser that never answers keeps this one.
        let report = JsFuture::from(connection.peer.get_stats());
        let page = Rc::downgrade(self);
        spawn_local(async move {
            // Before the state is borrowed: an error thrown while the report is read would
            // leave it borrowed for ever.
            let path = report.await.ok().and_then(path::path_in);
            if let Some(page) = page.upgrade() {
                let mut state = page.state.borrow_mut();
                state.path_asked = false;
                state.path = path.or(state.path);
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
    fn now(&self) -> Duration {
        let now = page_clock().unwrap_or(self.start);
        Duration::from_secs_f64((now - self.start).max(0.0) / 1000.0)
    }

    /// Whether nothing but a relay may be used, and there is none now that all routes are
    /// known. The browser adds each to the description.
    fn lacks_relay(&self) -> bool {
        let description = self
            .connection
            .as_ref()
            .and_then(|c| c.peer.local_description());
        let relay = |sdp: String| sdp.lines().any(|line| line.contains(" typ relay"));
        self.routes == Routes::RelayOnly && !description.is_some_and(|d| relay(d.sdp()))
    }

    /// Whether the other side may be heard and none of the messages leave.
    fn is_stuck(&mut self, now: Duration) -> bool {
        let Some(connection) = &self.connection else {
            return false;
        };
        let late = self
            .progress
            .deadline(self.silence)
            .is_some_and(|deadline| now >= deadline);
        self.progress
            .note(connection.messages.buffered_amount() as usize, now);
        // After a sleep only what still waits is stuck, and before the start of the
        // game there is one deadline for everything.
        late && self
            .progress
            .deadline(self.silence)
            .is_some_and(|deadline| now >= deadline)
            && self.machine.connected()
    }

    fn can_send(&self) -> Result<&Connection, SendError> {
        match &self.connection {
            _ if self.machine.closed() || self.machine.finishing() => Err(SendError::Closed),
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
    fn new(config: &LinkConfig) -> Result<Self, CloseReason> {
        read_all(&config.servers, config.routes)?;
        let failed =
            CloseReason::Failed("this browser refuses the connection or one of its servers");
        page_clock().ok_or(failed.clone())?;
        // The error's text would name the servers.
        let peer = RtcPeerConnection::new_with_configuration(&settings(config));
        let peer = peer.map_err(|_| failed)?;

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
            ended: Ended::new(),
        })
    }
}

fn settings(config: &LinkConfig) -> RtcConfiguration {
    let settings = RtcConfiguration::new();
    let servers = Array::new();
    for server in &config.servers {
        let entry = RtcIceServer::new();
        entry.set_urls(&JsValue::from_str(&server.url));
        if let Some((username, password)) = &server.login {
            entry.set_username(username);
            entry.set_credential(password);
        }
        servers.push(&entry);
    }
    settings.set_ice_servers(&servers);
    settings.set_ice_transport_policy(match config.routes {
        Routes::All => RtcIceTransportPolicy::All,
        Routes::RelayOnly => RtcIceTransportPolicy::Relay,
    });
    settings
}

impl Ended {
    fn new() -> Self {
        let mut keep = None;
        let promise = Promise::new(&mut |resolve, _| keep = Some(resolve.unchecked_into()));
        Self { promise, keep }
    }

    /// Waits for `promise` or the link's end.
    fn or<T: AsRef<JsValue>>(&self, promise: T) -> JsFuture {
        let both = Array::of2(promise.as_ref(), &self.promise);
        JsFuture::from(Promise::race(&both))
    }
}

fn send(lane: &RtcDataChannel, bytes: &[u8]) -> bool {
    lane.send_with_u8_array(bytes).is_ok()
}

/// One that the browser cannot use, such as a kind it does not know, is left out.
fn add_route(connection: &Connection, route: Route) {
    let init = RtcIceCandidateInit::new(&route.candidate);
    init.set_sdp_mid(route.mid.as_deref());
    init.set_sdp_m_line_index(route.line);
    let peer = &connection.peer;
    let added = peer.add_ice_candidate_with_opt_rtc_ice_candidate_init(Some(&init));
    let added = connection.ended.or(added);
    spawn_local(async move {
        // Without the error: its text can hold an address.
        if added.await.is_err() {
            log::debug!("rge-net: a route of the other side was not understood");
        }
    });
}

/// Milliseconds since the page was opened. It never goes back.
fn page_clock() -> Option<f64> {
    Some(web_sys::window()?.performance()?.now())
}

/// 32 random bits. They only tell links apart and protect nothing.
fn random() -> u64 {
    (js_sys::Math::random() * f64::from(u32::MAX)) as u64
}
