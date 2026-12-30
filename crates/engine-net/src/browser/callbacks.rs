//! The browser's callbacks. They hold the page weakly, and are taken off before they
//! are dropped, so none is called after its link is gone.

use std::rc::Rc;

use js_sys::{ArrayBuffer, Function, Uint8Array};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{MessageEvent, RtcDataChannel, RtcPeerConnectionIceEvent, RtcPeerConnectionState};

use super::{Connection, Page};
use crate::error::CloseReason;
use crate::machine::Input;
use crate::signal::{without_origin, Route};
use crate::wire::{Lane, DATAGRAM_LIMIT, PACKET_LIMIT};

/// How often the link looks at the time. A hidden page may do it less often.
const TICK_MILLISECONDS: i32 = 200;

pub(super) struct Callbacks {
    connection: Connection,
    tick: Function,

    /// Kept alive for the browser.
    _closures: Vec<Closure<dyn FnMut(JsValue)>>,
}

impl Callbacks {
    pub(super) fn new(page: &Rc<Page>, connection: Connection) -> Self {
        let mut closures = Vec::new();
        // Every callback means something, if only that time has passed: what follows
        // sends, and a page that slept may have missed the link's end.
        let mut callback = |meaning: Box<dyn Fn(JsValue) -> Input>| {
            let page = Rc::downgrade(page);
            let closure = Closure::<dyn FnMut(JsValue)>::new(move |event| {
                if let Some(page) = page.upgrade() {
                    page.tell(meaning(event));
                    page.send_datagrams();
                }
            });
            let function = closure.as_ref().clone().unchecked_into::<Function>();
            closures.push(closure);
            function
        };

        let peer = connection.peer.clone();
        peer.set_onicecandidate(Some(&callback(Box::new(local_route))));
        let state_of = peer.clone();
        let state = callback(Box::new(move |_| match state_of.connection_state() {
            RtcPeerConnectionState::Failed => {
                Input::Failed(CloseReason::Failed("no route to the other player works"))
            }
            RtcPeerConnectionState::Closed => Input::LaneClosed,
            _ => Input::Tick,
        }));
        peer.set_onconnectionstatechange(Some(&state));
        // Both lanes were agreed on, so whatever the other side opens is not the link's.
        let other = callback(Box::new(|_| Input::Failed(CloseReason::BadPeer)));
        peer.set_ondatachannel(Some(&other));
        let channels = [
            (&connection.messages, Lane::Messages, PACKET_LIMIT),
            (&connection.datagrams, Lane::Datagrams, DATAGRAM_LIMIT),
        ];
        for (channel, lane, limit) in channels {
            let opened = callback(Box::new(move |_| Input::LaneOpened(lane)));
            channel.set_onopen(Some(&opened));
            channel.set_onclose(Some(&callback(Box::new(|_| Input::LaneClosed))));
            let received = callback(Box::new(move |event| received(event, lane, limit)));
            channel.set_onmessage(Some(&received));
        }
        // For what every callback does: the datagrams that wait can leave.
        let low = callback(Box::new(|_| Input::Tick));
        connection.datagrams.set_onbufferedamountlow(Some(&low));
        let tick = callback(Box::new(|_| Input::Tick));
        Self {
            connection,
            tick,
            _closures: closures,
        }
    }

    /// The link stops it when it ends.
    pub(super) fn start_timer(&self) -> Option<i32> {
        web_sys::window()?
            .set_interval_with_callback_and_timeout_and_arguments_0(&self.tick, TICK_MILLISECONDS)
            .ok()
    }
}

impl Drop for Callbacks {
    fn drop(&mut self) {
        self.connection.peer.set_onicecandidate(None);
        self.connection.peer.set_onconnectionstatechange(None);
        self.connection.peer.set_ondatachannel(None);
        let off = |channel: &RtcDataChannel| {
            channel.set_onopen(None);
            channel.set_onclose(None);
            channel.set_onmessage(None);
            channel.set_onbufferedamountlow(None);
        };
        off(&self.connection.messages);
        off(&self.connection.datagrams);
    }
}

/// No candidate is the end of them all. One without text is only the end of some.
fn local_route(event: JsValue) -> Input {
    let event = event.unchecked_into::<RtcPeerConnectionIceEvent>();
    match event.candidate() {
        Some(candidate) if candidate.candidate().is_empty() => Input::Tick,
        Some(candidate) => Input::LocalRoute(Route {
            candidate: without_origin(candidate.candidate()),
            mid: candidate.sdp_mid(),
            line: candidate.sdp_m_line_index(),
            fragment: None,
        }),
        None => Input::LocalRoutesEnd,
    }
}

fn received(event: JsValue, lane: Lane, limit: usize) -> Input {
    let data = event.unchecked_into::<MessageEvent>().data();
    match data.dyn_into::<ArrayBuffer>() {
        // Measured before it is copied. A text is none of this link's either.
        Ok(data) if data.byte_length() as usize <= limit => {
            Input::Received(lane, Uint8Array::new(&data).to_vec())
        }
        _ => Input::Failed(CloseReason::BadPeer),
    }
}
