//! The web origin as an asset source: ranged fetches, probes, listings, and
//! case-insensitive lookups (ADR 0039).
//!
//! A web server cannot list directories, so listings and case-insensitive
//! lookups come from `asset-index.txt` at the asset root, fetched once on
//! first need and shared by every later request. Without an index, probes
//! fall back to `HEAD` requests and listings fail with a hint. Exact-case
//! reads never wait for the index.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use engine_core::host::sources::{AssetIndex, ASSET_INDEX_FILE};
use engine_core::{slice_range, AssetEntry, AssetNotFound, AssetPathCase};
use js_sys::{Promise, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{future_to_promise, JsFuture};
use web_sys::{Request, RequestInit, Response};

use super::asset_url;

enum IndexSlot {
    Unknown,
    /// Resolves to the index text, or `null` when there is none.
    Pending(Promise),
    Ready(Option<Rc<AssetIndex>>),
}

thread_local! {
    static INDEX: RefCell<IndexSlot> = const { RefCell::new(IndexSlot::Unknown) };
}

/// The origin's asset index, fetched on first use; `None` when the site
/// has none or it does not parse (logged once).
pub(super) async fn origin_index() -> Option<Rc<AssetIndex>> {
    let promise = INDEX.with(|slot| {
        let mut slot = slot.borrow_mut();
        match &*slot {
            IndexSlot::Ready(index) => Err(index.clone()),
            IndexSlot::Pending(promise) => Ok(promise.clone()),
            IndexSlot::Unknown => {
                let promise = future_to_promise(async {
                    Ok(match fetch_text(ASSET_INDEX_FILE).await {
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
    INDEX.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let IndexSlot::Ready(index) = &*slot {
            return index.clone();
        }
        let index = text.and_then(|text| match AssetIndex::parse(&text) {
            Ok(index) => Some(Rc::new(index)),
            Err(error) => {
                engine_core::log::warn!("ignoring the web asset index: {error:#}");
                None
            }
        });
        *slot = IndexSlot::Ready(index.clone());
        index
    })
}

/// The stored path to fetch for `path`: as written when exact, else
/// resolved through the index (or as written without one).
pub(super) async fn resolve(path: &str, case: AssetPathCase) -> anyhow::Result<String> {
    if case == AssetPathCase::Exact {
        return Ok(path.to_string());
    }
    Ok(match origin_index().await {
        Some(index) => index
            .resolve(path, case)?
            .map_or_else(|| path.to_string(), str::to_string),
        None => path.to_string(),
    })
}

pub(super) async fn probe(path: &str, case: AssetPathCase) -> anyhow::Result<Option<AssetEntry>> {
    if let Some(index) = origin_index().await {
        return index.probe(path, case);
    }
    let response = fetch(path, "HEAD", None).await?;
    match response.status() {
        200..=299 => {
            let size = response
                .headers()
                .get("Content-Length")
                .ok()
                .flatten()
                .and_then(|length| length.parse().ok())
                .unwrap_or(0);
            let name = path.rsplit('/').next().unwrap_or(path);
            Ok(Some(AssetEntry::file(name, size)))
        }
        status if is_missing_status(status) => Ok(None),
        status => anyhow::bail!("probing {path:?} failed with HTTP {status}"),
    }
}

pub(super) async fn list(path: &str, case: AssetPathCase) -> anyhow::Result<Vec<AssetEntry>> {
    match origin_index().await {
        Some(index) => index.list(path, case),
        None => anyhow::bail!(
            "listing web assets needs {ASSET_INDEX_FILE} at the asset root; write it with scripts/asset_index.sh"
        ),
    }
}

/// Bytes `range` of `path`. Servers that ignore `Range` reply `200` with
/// the whole file, which is sliced here.
/// Whether an HTTP status means nothing is at the URL. Other statuses (a
/// server error, a denied request) are failures (ADR 0047).
pub(super) fn is_missing_status(status: u16) -> bool {
    matches!(status, 404 | 410)
}

pub(super) async fn read_range(path: &str, range: Range<u64>) -> anyhow::Result<Vec<u8>> {
    let last = range.end.max(range.start + 1) - 1;
    let header = format!("bytes={}-{last}", range.start);
    let response = fetch(path, "GET", Some(&header)).await?;
    let status = response.status();
    anyhow::ensure!(
        status != 416,
        "range {}..{} starts past the end of {path:?}",
        range.start,
        range.end
    );
    if is_missing_status(status) {
        return Err(AssetNotFound::new(path)
            .hint(format_args!("HTTP {status}"))
            .into());
    }
    anyhow::ensure!(response.ok(), "reading {path:?} failed with HTTP {status}");
    let bytes = body(&response).await?;
    if status == 206 {
        let wanted = range.end.saturating_sub(range.start) as usize;
        Ok(bytes[..bytes.len().min(wanted)].to_vec())
    } else {
        Ok(slice_range(&bytes, range)?.to_vec())
    }
}

async fn fetch(path: &str, method: &str, range: Option<&str>) -> anyhow::Result<Response> {
    let url = asset_url(path)?;
    let init = RequestInit::new();
    init.set_method(method);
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

async fn body(response: &Response) -> anyhow::Result<Vec<u8>> {
    let buffer = response
        .array_buffer()
        .map_err(|error| anyhow::anyhow!("reading a response failed: {error:?}"))?;
    let buffer = JsFuture::from(buffer)
        .await
        .map_err(|error| anyhow::anyhow!("reading a response failed: {error:?}"))?;
    Ok(Uint8Array::new(&buffer).to_vec())
}

async fn fetch_text(path: &str) -> Option<String> {
    let response = fetch(path, "GET", None).await.ok()?;
    if !response.ok() {
        return None;
    }
    let text = JsFuture::from(response.text().ok()?).await.ok()?;
    text.as_string()
}
