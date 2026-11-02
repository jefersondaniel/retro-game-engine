//! Browser asset fetching for the wasm host runner.
//!
//! The framework owns load channels and decoding contracts. This module fetches
//! workspace-relative asset bytes through browser APIs, sends built-in images
//! to decode workers (`loader/off_thread.rs`), queues every other synchronous
//! decode on the budgeted `DecodeScheduler` (`loader/decode_queue.rs`), and
//! returns decoded completions to `Assets` without blocking the game frame.
//! Ranged reads, probes, listings, and case-insensitive lookups on the origin
//! live in `loader/origin.rs`; sources the game mounts run on the same
//! budgeted queue, since their calls are synchronous.

use engine_core::host::{complete_query, serve_request};
use engine_core::{
    decode_load_request_with_deps, AssetEntry, AssetListing, AssetNotFound, AssetPathCase,
    AssetProbe, AssetSource, CompletedLoad, CompletedLoadTx, LoadDependencyRequester, LoadDeps,
    LoadOperation, LoadRequest, LoadedAsset, LoaderRoute, RequestSource, SoundData,
};
use js_sys::Uint8Array;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::Response;

use crate::diagnostics::Diagnostics;

mod decode_queue;
mod off_thread;
mod origin;

pub(crate) use decode_queue::DecodeScheduler;
pub(crate) use off_thread::OffThreadDecoder;

const MAX_DIAGNOSTIC_FIELD_CHARS: usize = 192;

/// A single decode slower than this is reported: it stalled at least one frame.
const SLOW_DECODE_WARN_MS: f64 = 50.0;

pub(crate) fn spawn_load(
    request: LoadRequest,
    completions: CompletedLoadTx,
    dependency_requester: std::sync::Arc<dyn LoadDependencyRequester>,
    decode_scheduler: DecodeScheduler,
    off_thread: OffThreadDecoder,
    diagnostics: Diagnostics,
    settings: LoadSettings,
) {
    let case = settings.case;
    spawn_local(async move {
        let context = LoadDiagnosticContext::from_request(&request);
        match &request.source {
            RequestSource::Content => {}
            RequestSource::Game(_) => {
                serve_game_source(
                    request,
                    completions,
                    dependency_requester,
                    decode_scheduler,
                    diagnostics,
                );
                return;
            }
            RequestSource::User => {
                let completed = serve_user_content(
                    &request,
                    &settings,
                    dependency_requester,
                    &decode_scheduler,
                    &completions,
                    &diagnostics,
                )
                .await;
                if let Some(completed) = completed {
                    deliver(&completions, completed, &diagnostics);
                }
                return;
            }
        }
        let path = request.source_path.clone();
        let completed = match request.operation.clone() {
            LoadOperation::Read => None,
            LoadOperation::Probe => Some(complete_query(
                &request,
                origin::probe(&path, case).await.map(AssetProbe::new),
            )),
            LoadOperation::List => Some(complete_query(
                &request,
                origin::list(&path, case).await.map(AssetListing::new),
            )),
            LoadOperation::ReadRange(range) => {
                let bytes = match origin::resolve(&path, case).await {
                    Ok(path) => origin::read_range(&path, range).await,
                    Err(error) => Err(error),
                };
                match bytes {
                    Ok(bytes) => Some(decode_load_request_with_deps(
                        &request,
                        bytes,
                        LoadDeps::new(request.path.clone(), dependency_requester.clone()),
                    )),
                    Err(error) => Some(CompletedLoad::failed_error(&request, error)),
                }
            }
        };
        if let Some(completed) = completed {
            if let Err(error) = &completed.result {
                diagnostics.asset_fetch_failed(format_load_stage_failure(
                    &context,
                    "source query",
                    error,
                ));
            }
            deliver(&completions, completed, &diagnostics);
            return;
        }
        let path = match origin::resolve(&path, case).await {
            Ok(path) => path,
            Err(error) => {
                deliver(
                    &completions,
                    CompletedLoad::failed_error(&request, error),
                    &diagnostics,
                );
                return;
            }
        };
        if should_stream_from_url(&request) {
            let completed = match streamed_sound_completion(&request, &path) {
                Ok(completed) => completed,
                Err(error) => {
                    diagnostics.asset_decode_failed(format_load_stage_failure(
                        &context,
                        "streamed URL creation",
                        &error,
                    ));
                    CompletedLoad::failed_error(&request, error)
                }
            };
            deliver(&completions, completed, &diagnostics);
            return;
        }
        match fetch_asset_bytes(&path).await {
            Ok(bytes) => {
                let (request, bytes, completions) = if OffThreadDecoder::handles(&request) {
                    match off_thread.submit(request, bytes, context.clone(), completions) {
                        Ok(()) => return,
                        Err(declined) => declined,
                    }
                } else {
                    (request, bytes, completions)
                };
                decode_on_main_thread(
                    request,
                    bytes,
                    context,
                    completions,
                    dependency_requester,
                    decode_scheduler,
                    diagnostics,
                );
            }
            Err(error) => {
                diagnostics.asset_fetch_failed(format_fetch_failure(&context, &error));
                deliver(
                    &completions,
                    CompletedLoad::failed_error(&request, fetch_failure_error(&request, error)),
                    &diagnostics,
                );
            }
        }
    });
}

/// What every browser load needs from the game's configuration.
#[derive(Clone)]
pub(crate) struct LoadSettings {
    pub(crate) case: AssetPathCase,
    /// Names the game's `user://` directory.
    pub(crate) user_game: std::rc::Rc<str>,
}

/// Answer a `user://` request from the origin private file system. Reads
/// decode on the budgeted queue and return `None`; queries return their
/// completion.
async fn serve_user_content(
    request: &LoadRequest,
    settings: &LoadSettings,
    dependency_requester: std::sync::Arc<dyn LoadDependencyRequester>,
    decode_scheduler: &DecodeScheduler,
    completions: &CompletedLoadTx,
    diagnostics: &Diagnostics,
) -> Option<CompletedLoad> {
    let game = &settings.user_game;
    let path = request.source_path.as_str();
    let case = settings.case;
    let range = match &request.operation {
        LoadOperation::Probe => {
            let answer = crate::user_content::probe(game, path, case).await;
            return Some(complete_query(request, answer.map(AssetProbe::new)));
        }
        LoadOperation::List => {
            let answer = crate::user_content::list(game, path, case).await;
            return Some(complete_query(request, answer.map(AssetListing::new)));
        }
        LoadOperation::Read => None,
        LoadOperation::ReadRange(range) => Some(range.clone()),
    };
    match crate::user_content::read(game, path, range, case).await {
        Ok(bytes) => {
            let request = request.clone();
            let completions = completions.clone();
            let diagnostics = diagnostics.clone();
            decode_scheduler.push(Box::new(move || {
                let deps = LoadDeps::new(request.path.clone(), dependency_requester);
                let completed = decode_load_request_with_deps(&request, bytes, deps);
                deliver(&completions, completed, &diagnostics);
            }));
            None
        }
        Err(error) => Some(CompletedLoad::failed_error(request, error)),
    }
}

/// Answer a request from a game-mounted source on the budgeted queue: its
/// calls are synchronous, like a decode.
fn serve_game_source(
    request: LoadRequest,
    completions: CompletedLoadTx,
    dependency_requester: std::sync::Arc<dyn LoadDependencyRequester>,
    decode_scheduler: DecodeScheduler,
    diagnostics: Diagnostics,
) {
    decode_scheduler.push(Box::new(move || {
        let deps = LoadDeps::new(request.path.clone(), dependency_requester);
        let completed = serve_request(&request, &NoContent, None, deps);
        deliver(&completions, completed, &diagnostics);
    }));
}

/// Stands in for the origin when serving game sources, which never reach it.
struct NoContent;

impl AssetSource for NoContent {
    fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
        anyhow::bail!("{path:?} is not served here")
    }

    fn probe(&self, _: &str) -> anyhow::Result<Option<AssetEntry>> {
        Ok(None)
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<AssetEntry>> {
        anyhow::bail!("{path:?} is not served here")
    }
}

/// Decode on the browser main thread through the time-budgeted queue.
fn decode_on_main_thread(
    request: LoadRequest,
    bytes: Vec<u8>,
    context: LoadDiagnosticContext,
    completions: CompletedLoadTx,
    dependency_requester: std::sync::Arc<dyn LoadDependencyRequester>,
    decode_scheduler: DecodeScheduler,
    diagnostics: Diagnostics,
) {
    decode_scheduler.push(Box::new(move || {
        let started = crate::browser::now_ms();
        let completed = decode_load_request_with_deps(
            &request,
            bytes,
            LoadDeps::new(request.path.clone(), dependency_requester),
        );
        let elapsed = crate::browser::now_ms() - started;
        if elapsed > SLOW_DECODE_WARN_MS {
            diagnostics.slow_asset_decode(format_slow_decode(&context, elapsed));
        }
        diagnose_decode_failure(&diagnostics, &context, &completed);
        deliver(&completions, completed, &diagnostics);
    }));
}

fn deliver(completions: &CompletedLoadTx, completed: CompletedLoad, diagnostics: &Diagnostics) {
    if let Err(error) = completions.send(completed) {
        diagnostics.load_completion_delivery_failed(error);
    }
}

fn format_slow_decode(context: &LoadDiagnosticContext, elapsed_ms: f64) -> String {
    format!(
        "decoding asset {:?} ({}) took {elapsed_ms:.0} ms on the browser main thread and delayed rendering; consider smaller or pre-split assets",
        diagnostic_snippet(&context.path),
        context.asset_type_name,
    )
}

fn should_stream_from_url(request: &LoadRequest) -> bool {
    request.route == LoaderRoute::BuiltInWasmStreamedMp3
        && request
            .path
            .rsplit('.')
            .next()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("mp3"))
}

fn streamed_sound_completion(request: &LoadRequest, path: &str) -> anyhow::Result<CompletedLoad> {
    Ok(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Sound(SoundData::streamed_url(
            asset_url(path)?,
            "audio/mpeg",
        )?)),
    })
}

async fn fetch_asset_bytes(path: &str) -> Result<Vec<u8>, FetchFailure> {
    let url = asset_url(path).map_err(|error| FetchFailure {
        stage: FetchFailureStage::UrlValidation,
        url: None,
        status: None,
        error: error.to_string(),
    })?;
    let window = web_sys::window().ok_or_else(|| FetchFailure {
        stage: FetchFailureStage::FetchPromise,
        url: Some(url.clone()),
        status: None,
        error: "window is unavailable".to_string(),
    })?;
    let response_value = JsFuture::from(window.fetch_with_str(&url))
        .await
        .map_err(|error| FetchFailure {
            stage: FetchFailureStage::FetchPromise,
            url: Some(url.clone()),
            status: None,
            error: format!("{error:?}"),
        })?;
    let response = response_value
        .dyn_into::<Response>()
        .map_err(|_| FetchFailure {
            stage: FetchFailureStage::ResponseType,
            url: Some(url.clone()),
            status: None,
            error: "asset fetch did not return a Response".to_string(),
        })?;

    if !response.ok() {
        return Err(FetchFailure {
            stage: FetchFailureStage::HttpStatus,
            url: Some(url),
            status: Some(response.status()),
            error: format!("HTTP {}", response.status()),
        });
    }

    let buffer = JsFuture::from(response.array_buffer().map_err(|error| FetchFailure {
        stage: FetchFailureStage::ResponseBodyStart,
        url: Some(url.clone()),
        status: Some(response.status()),
        error: format!("{error:?}"),
    })?)
    .await
    .map_err(|error| FetchFailure {
        stage: FetchFailureStage::ResponseBuffer,
        url: Some(url),
        status: Some(response.status()),
        error: format!("{error:?}"),
    })?;
    Ok(Uint8Array::new(&buffer).to_vec())
}

/// Where the game's content is served: `<meta name="rge-asset-base"
/// content="...">` on the page (for a game under a URL subpath or on
/// another host), else the origin root. Read once.
fn asset_base() -> String {
    thread_local! {
        static BASE: String = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| {
                document
                    .query_selector("meta[name=\"rge-asset-base\"]")
                    .ok()
                    .flatten()
            })
            .and_then(|meta| meta.get_attribute("content"))
            .filter(|base| !base.is_empty())
            .map(|base| if base.ends_with('/') { base } else { format!("{base}/") })
            .unwrap_or_else(|| "/".to_string());
    }
    BASE.with(String::clone)
}

fn asset_url(path: &str) -> anyhow::Result<String> {
    asset_url_under(asset_base(), path)
}

fn asset_url_under(base: String, path: &str) -> anyhow::Result<String> {
    if path.starts_with('/') || path.contains("://") {
        anyhow::bail!("asset paths must be workspace-relative, got {path:?}");
    }
    if path.split('/').any(|segment| segment == "..") {
        anyhow::bail!("asset paths may not contain '..', got {path:?}");
    }
    // Virtual names are literal filenames, not pre-escaped URLs. Encode UTF-8
    // bytes while preserving only path separators and URI-unreserved bytes.
    let mut url = base;
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~') {
            url.push(char::from(byte));
        } else {
            use std::fmt::Write;
            write!(&mut url, "%{byte:02X}").expect("writing to String cannot fail");
        }
    }
    Ok(url)
}

#[derive(Debug, Clone)]
pub(crate) struct LoadDiagnosticContext {
    request_id: u64,
    path: String,
    kind: engine_core::AssetKind,
    asset_type_name: &'static str,
    route: LoaderRoute,
}

impl LoadDiagnosticContext {
    fn from_request(request: &LoadRequest) -> Self {
        Self {
            request_id: request.id,
            path: request.path.clone(),
            kind: request.kind,
            asset_type_name: request.asset_type_name,
            route: request.route,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FetchFailureStage {
    UrlValidation,
    FetchPromise,
    ResponseType,
    HttpStatus,
    ResponseBodyStart,
    ResponseBuffer,
}

impl FetchFailureStage {
    fn label(self) -> &'static str {
        match self {
            Self::UrlValidation => "url validation",
            Self::FetchPromise => "fetch promise",
            Self::ResponseType => "response type",
            Self::HttpStatus => "http status",
            Self::ResponseBodyStart => "response body start",
            Self::ResponseBuffer => "response buffer",
        }
    }
}

#[derive(Debug)]
struct FetchFailure {
    stage: FetchFailureStage,
    url: Option<String>,
    status: Option<u16>,
    error: String,
}

impl std::fmt::Display for FetchFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "asset fetch failed at {:?}: {}", self.stage, self.error)
    }
}

impl std::error::Error for FetchFailure {}

/// What a failed fetch fails its load with: `AssetNotFound` when the server
/// says nothing is there (HTTP 404 or 410), the fetch failure otherwise.
fn fetch_failure_error(request: &LoadRequest, failure: FetchFailure) -> anyhow::Error {
    match failure.status {
        Some(status) if origin::is_missing_status(status) => {
            let url = failure.url.as_deref().unwrap_or("its URL");
            AssetNotFound::new(request.source_path.as_str())
                .hint(format_args!("HTTP {status} from {url}"))
                .into()
        }
        _ => failure.into(),
    }
}

fn diagnose_decode_failure(
    diagnostics: &Diagnostics,
    context: &LoadDiagnosticContext,
    completed: &CompletedLoad,
) {
    if let Err(error) = &completed.result {
        diagnostics.asset_decode_failed(format_load_stage_failure(
            context,
            "decode/custom loader",
            error,
        ));
    }
}

fn format_fetch_failure(context: &LoadDiagnosticContext, failure: &FetchFailure) -> String {
    let path = diagnostic_snippet(&context.path);
    let error = diagnostic_snippet(&failure.error);
    let mut message = format!(
        "asset request #{} failed during {}. {} Details: path {:?} ({:?}, {}, route {:?})",
        context.request_id,
        failure.stage.label(),
        fetch_action_hint(failure),
        path,
        context.kind,
        context.asset_type_name,
        context.route,
    );
    if let Some(url) = &failure.url {
        message.push_str(&format!("; URL {}", diagnostic_snippet(url)));
    }
    if let Some(status) = failure.status {
        message.push_str(&format!("; HTTP status {status}"));
    }
    message.push_str(&format!("; error {error}"));
    message
}

fn format_load_stage_failure(
    context: &LoadDiagnosticContext,
    stage: &str,
    error: &dyn std::fmt::Display,
) -> String {
    let path = diagnostic_snippet(&context.path);
    let error = diagnostic_snippet(&error.to_string());
    format!(
        "asset request #{} failed during {stage} for path {:?} ({:?}, {}, route {:?}): {error}",
        context.request_id, path, context.kind, context.asset_type_name, context.route
    )
}

fn diagnostic_snippet(value: &str) -> String {
    let mut chars = value.chars();
    let snippet = chars
        .by_ref()
        .take(MAX_DIAGNOSTIC_FIELD_CHARS)
        .collect::<String>();
    if chars.next().is_some() {
        format!("{snippet}...")
    } else {
        snippet
    }
}

fn fetch_action_hint(failure: &FetchFailure) -> &'static str {
    match (failure.stage, failure.status) {
        (FetchFailureStage::UrlValidation, _) => {
            "Use a workspace-relative logical asset path without a leading slash, URL scheme, or '..'."
        }
        (FetchFailureStage::HttpStatus, Some(404)) => {
            "Asset not found at that URL; serve the workspace root with `python3 -m http.server 3000 --bind 0.0.0.0 --directory .` and verify the committed asset path."
        }
        (FetchFailureStage::FetchPromise, _) => {
            "Check that the page is served from the workspace root and that browser CORS/path restrictions are not blocking the request."
        }
        _ => "Check the serving directory, asset path, and browser console network details.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_urls_preserve_literal_virtual_names() {
        assert_eq!(
            asset_url_under("/".into(), "assets/icon#1?.png").unwrap(),
            "/assets/icon%231%3F.png"
        );
        assert_eq!(
            asset_url_under("/".into(), "assets/100% café.png").unwrap(),
            "/assets/100%25%20caf%C3%A9.png"
        );
        assert_eq!(
            asset_url_under("/".into(), "assets/%2e%2e/x.bin").unwrap(),
            "/assets/%252e%252e/x.bin"
        );
        assert_eq!(
            asset_url_under("/".into(), "assets/a-b_c.~.png").unwrap(),
            "/assets/a-b_c.~.png"
        );
        assert!(asset_url_under("/".into(), "../escape.png").is_err());
        assert_eq!(
            asset_url_under("/games/castle/".into(), "mods/a.json").unwrap(),
            "/games/castle/mods/a.json"
        );
    }

    fn context(path: &str) -> LoadDiagnosticContext {
        LoadDiagnosticContext {
            request_id: 7,
            path: path.to_string(),
            kind: engine_core::AssetKind::Image,
            asset_type_name: "engine_core::ImageData",
            route: LoaderRoute::BuiltIn,
        }
    }

    #[test]
    fn only_404_and_410_mean_a_file_is_missing() {
        for status in [404, 410] {
            assert!(origin::is_missing_status(status), "{status}");
        }
        for status in [0, 200, 403, 500, 503] {
            assert!(!origin::is_missing_status(status), "{status}");
        }
    }

    #[test]
    fn fetch_404_diagnostic_includes_action_hint() {
        let failure = FetchFailure {
            stage: FetchFailureStage::HttpStatus,
            url: Some("/examples/assets/missing.png".to_string()),
            status: Some(404),
            error: "HTTP 404".to_string(),
        };
        let message = format_fetch_failure(&context("examples/assets/missing.png"), &failure);
        assert!(message.contains("request #7"));
        assert!(message.contains("HTTP status 404"));
        assert!(message.contains("serve the workspace root"));
    }

    #[test]
    fn url_validation_diagnostic_teaches_logical_paths() {
        let failure = FetchFailure {
            stage: FetchFailureStage::UrlValidation,
            url: None,
            status: None,
            error: "asset paths must be workspace-relative".to_string(),
        };
        let message = format_fetch_failure(&context("/bad.png"), &failure);
        assert!(message.contains("workspace-relative logical asset path"));
    }

    #[test]
    fn long_fetch_diagnostic_preserves_hint() {
        let long = "x".repeat(2_000);
        let failure = FetchFailure {
            stage: FetchFailureStage::HttpStatus,
            url: Some(format!("/examples/assets/{long}.png")),
            status: Some(404),
            error: long,
        };
        let message = format_fetch_failure(&context("examples/assets/missing.png"), &failure);
        assert!(message.contains("serve the workspace root"));
        assert!(message.len() < 900);
    }

    #[test]
    fn stream_detection_keeps_path_backed_mp3s_on_browser_media_route() {
        let request = LoadRequest {
            id: 1,
            path: "examples/assets/music.mp3".to_string(),
            kind: engine_core::AssetKind::Sound,
            asset_type: std::any::TypeId::of::<SoundData>(),
            asset_type_name: "engine_core::SoundData",
            route: LoaderRoute::BuiltInWasmStreamedMp3,
            loader: None,
            operation: LoadOperation::Read,
            source: RequestSource::Content,
            source_path: "examples/assets/music.mp3".to_string(),
        };
        assert!(should_stream_from_url(&request));
    }
}
