//! Which way the packets go, as far as the browser tells.

use js_sys::{Map, Reflect};
use wasm_bindgen::{JsCast, JsValue};

use crate::link::Path;

/// The path in a report of `RTCPeerConnection.getStats()`, once there is one.
pub(super) fn path_in(report: JsValue) -> Option<Path> {
    let report: Map = report.unchecked_into();
    let mut entries = Vec::new();
    report.for_each(&mut |entry, _| entries.push(entry));
    // Chrome and Safari name the pair in the transport's entry. Firefox marks it.
    let named = entries
        .iter()
        .find_map(|entry| text(entry, "selectedCandidatePairId"))
        .map(|id| report.get(&JsValue::from_str(&id)));
    let pair = named.or_else(|| {
        entries
            .into_iter()
            .find(|entry| value(entry, "selected").is_truthy())
    })?;
    let kind = |end: &str| {
        let candidate = report.get(&JsValue::from_str(&text(&pair, end)?));
        text(&candidate, "candidateType")
    };
    let ends = [kind("localCandidateId")?, kind("remoteCandidateId")?];
    Some(match ends.iter().any(|kind| kind == "relay") {
        true => Path::Relayed,
        false => Path::Direct,
    })
}

fn value(entry: &JsValue, name: &str) -> JsValue {
    Reflect::get(entry, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
}

fn text(entry: &JsValue, name: &str) -> Option<String> {
    value(entry, name).as_string()
}
