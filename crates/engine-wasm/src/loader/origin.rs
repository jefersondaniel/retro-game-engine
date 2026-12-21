//! The web origin as an asset source: ranged fetches, probes, listings, and
//! case-insensitive lookups (ADR 0039).
//!
//! A web server cannot list directories, so listings and case-insensitive
//! lookups come from `asset-index.txt` at each root (the content's, and
//! `app://`'s), fetched once on first need and shared by every later request
//! to that root. Without an index, probes
//! fall back to `HEAD` requests and listings fail with a hint. Exact-case
//! reads never wait for the index.
//!
//! Ranged reads (ADR 0048) copy only what the game asked for into wasm memory,
//! which never shrinks. A server that ignores `Range` sends the whole file:
//! the response stays in the browser's memory as a [`HeldBody`] until the game
//! takes the asset. A `206` is checked against `Content-Range` when the header
//! is readable; a cross-origin server can hide it. Firefox accepts compressed
//! replies to ranged requests, and a server may then send a range of the
//! compressed bytes. Those cannot be decoded, so the read fetches the whole
//! file instead, which arrives like a server that ignored `Range`.
//!
//! A whole read of a file the game also reads in ranges can come back short.
//! Chrome caches each range, and a whole read of the same file revalidates
//! what the cache holds instead of fetching it all. A server that
//! compresses whole replies (GitHub Pages gzips `application/octet-stream`)
//! answers that with `304` against its compressed reply's weak `ETag`, and
//! Chrome then returns only the cached ranges as a `200` whose
//! `Content-Length` is the whole file's. [`is_cut_short`] spots that body,
//! here and in whole loads (`loader.rs`), and the read is made again past the
//! cache ([`HttpCache::Skip`]). A retry that brings no more bytes shows the
//! root's lengths cannot be judged ([`note_retry`]), as when a cross-origin
//! server hides `Content-Encoding`; that root's reads are not judged again.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use engine_core::host::sources::{AssetIndex, ASSET_INDEX_FILE};
use engine_core::{
    AssetEntry, AssetNotFound, AssetPathCase, AssetRangePastEnd, BinaryAssetData, BinaryRange,
    HeldFile,
};
use js_sys::{Promise, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{future_to_promise, JsFuture};
use web_sys::{Request, RequestCache, RequestInit, Response};

use super::WebRoot;

enum IndexSlot {
    Unknown,
    /// Resolves to the index text, or `null` when there is none.
    Pending(Promise),
    Ready(Option<Rc<AssetIndex>>),
}

thread_local! {
    static CONTENT_INDEX: RefCell<IndexSlot> = const { RefCell::new(IndexSlot::Unknown) };
    static APP_INDEX: RefCell<IndexSlot> = const { RefCell::new(IndexSlot::Unknown) };
    static HELD_BODIES: RefCell<HeldBodies> = RefCell::default();
    static CONTENT_LENGTHS_MISLEAD: Cell<bool> = const { Cell::new(false) };
    static APP_LENGTHS_MISLEAD: Cell<bool> = const { Cell::new(false) };
}

#[derive(Default)]
struct HeldBodies {
    next_id: u64,
    bodies: HashMap<u64, Uint8Array>,
}

/// A whole response kept in the browser's memory. Assets must be `Send`, and
/// JS values are not, so this holds an id into a table on the browser thread,
/// where every load and take runs.
struct HeldBody(u64);

impl HeldBody {
    fn keep(body: Uint8Array) -> Self {
        HELD_BODIES.with(|held| {
            let mut held = held.borrow_mut();
            let id = held.next_id;
            held.next_id += 1;
            held.bodies.insert(id, body);
            Self(id)
        })
    }
}

impl HeldFile for HeldBody {
    fn copy_out(&self) -> anyhow::Result<Vec<u8>> {
        HELD_BODIES
            .with(|held| held.borrow().bodies.get(&self.0).map(Uint8Array::to_vec))
            .ok_or_else(|| anyhow::anyhow!("a held response is only readable on its own thread"))
    }
}

impl Drop for HeldBody {
    fn drop(&mut self) {
        HELD_BODIES.with(|held| held.borrow_mut().bodies.remove(&self.0));
    }
}

/// The slot holding `root`'s asset index.
fn index_slot(root: WebRoot) -> &'static std::thread::LocalKey<RefCell<IndexSlot>> {
    match root {
        WebRoot::Content => &CONTENT_INDEX,
        WebRoot::App => &APP_INDEX,
    }
}

/// `root`'s asset index, fetched on first use; `None` when the site has none
/// or it does not parse (logged once).
pub(super) async fn origin_index(root: WebRoot) -> Option<Rc<AssetIndex>> {
    let promise = index_slot(root).with(|slot| {
        let mut slot = slot.borrow_mut();
        match &*slot {
            IndexSlot::Ready(index) => Err(index.clone()),
            IndexSlot::Pending(promise) => Ok(promise.clone()),
            IndexSlot::Unknown => {
                let promise = future_to_promise(async move {
                    Ok(match fetch_text(root, ASSET_INDEX_FILE).await {
                        Some(text) => JsValue::from_str(&text),
                        None => JsValue::NULL,
                    })
                });
                *slot = IndexSlot::Pending(promise.clone());
                Ok(promise)
            }
        }
    });
    let promise = match promise {
        Ok(promise) => promise,
        Err(ready) => return ready,
    };
    let text = JsFuture::from(promise)
        .await
        .ok()
        .and_then(|value| value.as_string());
    index_slot(root).with(|slot| {
        let mut slot = slot.borrow_mut();
        if let IndexSlot::Ready(index) = &*slot {
            return index.clone();
        }
        let index = text.and_then(|text| match AssetIndex::parse(&text) {
            Ok(index) => Some(Rc::new(index)),
            Err(error) => {
                engine_core::log::warn!("ignoring the web asset index of {root:?}: {error:#}");
                None
            }
        });
        *slot = IndexSlot::Ready(index.clone());
        index
    })
}

/// The stored path to fetch for `path`: as written when exact, else
/// resolved through the index (or as written without one).
pub(super) async fn resolve(
    root: WebRoot,
    path: &str,
    case: AssetPathCase,
) -> anyhow::Result<String> {
    if case == AssetPathCase::Exact {
        return Ok(path.to_string());
    }
    Ok(match origin_index(root).await {
        Some(index) => index
            .resolve(path, case)?
            .map_or_else(|| path.to_string(), str::to_string),
        None => path.to_string(),
    })
}

pub(super) async fn probe(
    root: WebRoot,
    path: &str,
    case: AssetPathCase,
) -> anyhow::Result<Option<AssetEntry>> {
    if let Some(index) = origin_index(root).await {
        return index.probe(path, case);
    }
    let response = fetch(root, path, "HEAD", None, HttpCache::Use).await?;
    match response.status() {
        200..=299 => {
            let size = content_length(&response).unwrap_or(0);
            let name = path.rsplit('/').next().unwrap_or(path);
            Ok(Some(AssetEntry::file(name, size)))
        }
        status if is_missing_status(status) => Ok(None),
        status => anyhow::bail!("probing {path:?} failed with HTTP {status}"),
    }
}

pub(super) async fn list(
    root: WebRoot,
    path: &str,
    case: AssetPathCase,
) -> anyhow::Result<Vec<AssetEntry>> {
    match origin_index(root).await {
        Some(index) => index.list(path, case),
        None => anyhow::bail!(
            "listing web assets needs {ASSET_INDEX_FILE} at the asset root; write it with `cargo rge asset-index`"
        ),
    }
}

/// Whether an HTTP status means nothing is at the URL. Other statuses (a
/// server error, a denied request) are failures (ADR 0047).
pub(super) fn is_missing_status(status: u16) -> bool {
    matches!(status, 404 | 410)
}

/// Bytes `range` of the file stored at `stored`; errors name `path`, as the
/// game wrote it.
pub(super) async fn read_range(
    root: WebRoot,
    stored: &str,
    path: &str,
    range: Range<u64>,
) -> anyhow::Result<BinaryAssetData> {
    let last = range.end.max(range.start + 1) - 1;
    let header = format!("bytes={}-{last}", range.start);
    let mut response = fetch(root, stored, "GET", Some(&header), HttpCache::Use).await?;
    if matches!(response.status(), 206 | 416) && is_compressed(&response) {
        response = fetch(root, stored, "GET", None, HttpCache::Use).await?;
    }
    let status = response.status();
    if status == 416 {
        return unsatisfiable_range(root, stored, path, range, &response).await;
    }
    if is_missing_status(status) {
        return Err(AssetNotFound::new(path)
            .hint(format_args!("HTTP {status}"))
            .into());
    }
    anyhow::ensure!(response.ok(), "reading {path:?} failed with HTTP {status}");
    let reply = body_array(&response).await?;
    if status == 206 {
        return partial_reply(path, range, &response, &reply);
    }
    let reply = if is_cut_short(root, &response, reply.length()) {
        let first = reply.length();
        let retry = whole_file_past_cache(root, stored, path).await?;
        note_retry(root, first, retry.length());
        retry
    } else {
        reply
    };
    whole_reply(path, range, reply)
}

/// The whole file, fetched again without the browser's HTTP cache, after a
/// whole reply came back short (see the module comment).
async fn whole_file_past_cache(
    root: WebRoot,
    stored: &str,
    path: &str,
) -> anyhow::Result<Uint8Array> {
    let response = fetch(root, stored, "GET", None, HttpCache::Skip).await?;
    let status = response.status();
    if is_missing_status(status) {
        return Err(AssetNotFound::new(path)
            .hint(format_args!("HTTP {status}"))
            .into());
    }
    anyhow::ensure!(response.ok(), "reading {path:?} failed with HTTP {status}");
    body_array(&response).await
}

/// A `206`: the server sent part of the file. Checks that it is the part
/// asked for, and copies it once.
fn partial_reply(
    path: &str,
    range: Range<u64>,
    response: &Response,
    reply: &Uint8Array,
) -> anyhow::Result<BinaryAssetData> {
    let sent = header(response, "Content-Range").and_then(|value| ContentRange::parse(&value));
    if let Some(first) = sent.as_ref().and_then(|sent| sent.first) {
        anyhow::ensure!(
            first == range.start,
            "reading {range:?} of {path:?} answered from offset {first}"
        );
    }
    let wanted = range.end.saturating_sub(range.start);
    let end = u64::from(reply.length()).min(wanted) as u32;
    let read = BinaryRange::new(range.start, reply.subarray(0, end).to_vec());
    let read = match sent.and_then(|sent| sent.total) {
        Some(total) => read.with_file_length(total),
        None => read,
    };
    BinaryAssetData::from_range(path, range, read)
}

/// A `200`: the server ignored `Range` and sent the whole file. Only the
/// range enters wasm memory unless the game asks for the rest.
fn whole_reply(
    path: &str,
    range: Range<u64>,
    reply: Uint8Array,
) -> anyhow::Result<BinaryAssetData> {
    let length = u64::from(reply.length());
    let part = reply
        .subarray(range.start.min(length) as u32, range.end.min(length) as u32)
        .to_vec();
    let is_whole_file = part.len() as u64 == length;
    let read = BinaryRange::new(range.start, part).with_file_length(length);
    let data = BinaryAssetData::from_range(path, range, read)?;
    Ok(if is_whole_file {
        data
    } else {
        data.holding_file(Box::new(HeldBody::keep(reply)))
    })
}

/// A `416`: nothing of the file is in the range. A range starting exactly at
/// the end is empty, as on every other host, and one past the end is an
/// `AssetRangePastEnd`. Telling them apart takes the file's size, from the
/// reply or else a lookup; without it, the range counts as past the end.
async fn unsatisfiable_range(
    root: WebRoot,
    stored: &str,
    path: &str,
    range: Range<u64>,
    response: &Response,
) -> anyhow::Result<BinaryAssetData> {
    let reported = header(response, "Content-Range")
        .and_then(|value| ContentRange::parse(&value))
        .and_then(|sent| sent.total);
    let file_length = match reported {
        Some(total) => Some(total),
        None => file_size(root, stored).await,
    };
    match file_length {
        Some(total) if range.start == total => BinaryAssetData::from_range(
            path,
            range.clone(),
            BinaryRange::new(range.start, Vec::new()).with_file_length(total),
        ),
        Some(total) if range.start < total => anyhow::bail!(
            "reading {range:?} of {path:?} failed with HTTP 416, but the file has {total} bytes"
        ),
        file_length => Err(AssetRangePastEnd {
            path: path.to_owned(),
            range,
            file_length,
        }
        .into()),
    }
}

/// The size of the file stored at `path`, from the asset index or a `HEAD`.
async fn file_size(root: WebRoot, path: &str) -> Option<u64> {
    if let Some(index) = origin_index(root).await {
        let entry = index.probe(path, AssetPathCase::Exact).ok()??;
        return Some(entry.size);
    }
    let response = fetch(root, path, "HEAD", None, HttpCache::Use).await.ok()?;
    if !response.ok() {
        return None;
    }
    content_length(&response)
}

/// Whether the reply's bytes are compressed. A cross-origin server can hide
/// this; then the browser fails to decode the body, which fails the read.
fn is_compressed(response: &Response) -> bool {
    header(response, "Content-Encoding")
        .is_some_and(|encoding| !encoding.eq_ignore_ascii_case("identity"))
}

/// Whether an uncompressed body is shorter than its `Content-Length` says:
/// the browser's cache answered with only the parts of the file it held. A
/// compressed body is never judged, since its `Content-Length` counts
/// compressed bytes. When a cross-origin server hides `Content-Encoding`, an
/// incompressible file's body looks short; the first retry shows that, and
/// [`note_retry`] stops judging the root.
pub(super) fn is_cut_short(root: WebRoot, response: &Response, body_length: u32) -> bool {
    !lengths_mislead(root).with(Cell::get)
        && cut_short(
            u64::from(body_length),
            content_length(response),
            is_compressed(response),
        )
}

/// Records how a retry past the cache went. One that brought no more bytes
/// means the first body was whole and its `Content-Length` counted something
/// else, so the root's lengths are not judged again this session.
pub(super) fn note_retry(root: WebRoot, first_length: u32, retry_length: u32) {
    if retry_length <= first_length {
        lengths_mislead(root).with(|mislead| mislead.set(true));
    }
}

fn lengths_mislead(root: WebRoot) -> &'static std::thread::LocalKey<Cell<bool>> {
    match root {
        WebRoot::Content => &CONTENT_LENGTHS_MISLEAD,
        WebRoot::App => &APP_LENGTHS_MISLEAD,
    }
}

fn cut_short(body_length: u64, content_length: Option<u64>, compressed: bool) -> bool {
    !compressed && content_length.is_some_and(|declared| body_length < declared)
}

/// Whether a fetch may be answered from the browser's HTTP cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HttpCache {
    Use,
    /// `cache: "no-store"`: the reply comes from the server, whole, and is not
    /// stored, so it cannot be mixed with ranges the cache holds. Nor does it
    /// replace them: each later whole read of that file comes back short first
    /// and is fetched again.
    Skip,
}

impl HttpCache {
    pub(super) fn apply(self, init: &RequestInit) {
        if self == Self::Skip {
            init.set_cache(RequestCache::NoStore);
        }
    }
}

fn content_length(response: &Response) -> Option<u64> {
    header(response, "Content-Length")?.parse().ok()
}

fn header(response: &Response, name: &str) -> Option<String> {
    response.headers().get(name).ok().flatten()
}

/// A `Content-Range` header: `bytes 0-63/1024`, `bytes 0-63/*` or
/// `bytes */1024`.
#[derive(Debug, PartialEq, Eq)]
struct ContentRange {
    first: Option<u64>,
    total: Option<u64>,
}

impl ContentRange {
    fn parse(value: &str) -> Option<Self> {
        let (span, total) = value.trim().strip_prefix("bytes")?.split_once('/')?;
        let first = match span.trim() {
            "*" => None,
            span => Some(span.split_once('-')?.0.parse().ok()?),
        };
        let total = match total.trim() {
            "*" => None,
            total => Some(total.parse().ok()?),
        };
        Some(Self { first, total })
    }
}

async fn fetch(
    root: WebRoot,
    path: &str,
    method: &str,
    range: Option<&str>,
    cache: HttpCache,
) -> anyhow::Result<Response> {
    let url = root.url(path)?;
    let init = RequestInit::new();
    init.set_method(method);
    cache.apply(&init);
    let request = Request::new_with_str_and_init(&url, &init)
        .map_err(|error| anyhow::anyhow!("bad request for {url}: {error:?}"))?;
    if let Some(range) = range {
        request
            .headers()
            .set("Range", range)
            .map_err(|error| anyhow::anyhow!("bad Range header: {error:?}"))?;
    }
    let window = web_sys::window().ok_or_else(|| anyhow::anyhow!("window is unavailable"))?;
    let response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|error| anyhow::anyhow!("fetching {url} failed: {error:?}"))?;
    response
        .dyn_into::<Response>()
        .map_err(|_| anyhow::anyhow!("fetching {url} did not return a Response"))
}

/// The response body, still in the browser's memory.
async fn body_array(response: &Response) -> anyhow::Result<Uint8Array> {
    let buffer = response
        .array_buffer()
        .map_err(|error| anyhow::anyhow!("reading a response failed: {error:?}"))?;
    let buffer = JsFuture::from(buffer)
        .await
        .map_err(|error| anyhow::anyhow!("reading a response failed: {error:?}"))?;
    Ok(Uint8Array::new(&buffer))
}

async fn fetch_text(root: WebRoot, path: &str) -> Option<String> {
    let response = fetch(root, path, "GET", None, HttpCache::Use).await.ok()?;
    if !response.ok() {
        return None;
    }
    let text = JsFuture::from(response.text().ok()?).await.ok()?;
    text.as_string()
}

#[cfg(test)]
mod tests {
    use super::{cut_short, ContentRange};

    #[test]
    fn a_body_shorter_than_its_declared_length_is_cut_short() {
        // Chrome's answer from cached ranges: 8816 bytes of a 206449-byte file.
        assert!(cut_short(8816, Some(206_449), false));
        assert!(!cut_short(206_449, Some(206_449), false));
        assert!(!cut_short(206_449, None, false));
        // A compressed body's length counts decoded bytes, its header encoded ones.
        assert!(!cut_short(8816, Some(206_449), true));
    }

    #[test]
    fn content_range_headers_parse() {
        let parsed = |value| ContentRange::parse(value);
        assert_eq!(
            parsed("bytes 8-63/1024"),
            Some(ContentRange {
                first: Some(8),
                total: Some(1024)
            })
        );
        assert_eq!(
            parsed("bytes 8-63/*"),
            Some(ContentRange {
                first: Some(8),
                total: None
            })
        );
        assert_eq!(
            parsed("bytes */1024"),
            Some(ContentRange {
                first: None,
                total: Some(1024)
            })
        );
        for broken in [
            "",
            "bytes",
            "bytes 8-63",
            "items 8-63/1024",
            "bytes x-y/1024",
        ] {
            assert_eq!(parsed(broken), None, "{broken}");
        }
    }
}
