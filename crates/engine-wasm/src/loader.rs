//! Browser asset fetching for the wasm host runner.
//!
//! The framework owns load channels and decoding contracts. This module fetches
//! workspace-relative asset bytes through browser APIs, then returns decoded
//! completions to `Assets` without blocking the game frame.

use engine_core::{
    decode_load_request_with_deps, CompletedLoad, CompletedLoadTx, LoadDependencyRequester,
    LoadDeps, LoadRequest, LoadedAsset, LoaderRoute, SoundData,
};
use js_sys::Uint8Array;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::Response;

use crate::browser::js_error;
use crate::log_error;

pub(crate) fn spawn_load(
    request: LoadRequest,
    completions: CompletedLoadTx,
    dependency_requester: std::sync::Arc<dyn LoadDependencyRequester>,
) {
    spawn_local(async move {
        let completed = if should_stream_from_url(&request) {
            match streamed_sound_completion(&request) {
                Ok(completed) => completed,
                Err(error) => CompletedLoad::failed_error(&request, error),
            }
        } else {
            match fetch_asset_bytes(&request.path).await {
                Ok(bytes) => decode_load_request_with_deps(
                    &request,
                    bytes,
                    LoadDeps::new(request.path.clone(), dependency_requester),
                ),
                Err(error) => {
                    log_error(&format!(
                        "failed to fetch asset {:?} for request #{}: {error:#}",
                        request.path, request.id
                    ));
                    CompletedLoad::failed_error(&request, error)
                }
            }
        };

        if let Err(error) = completions.send(completed) {
            log_error(&format!("failed to deliver asset load completion: {error}"));
        }
    });
}

fn should_stream_from_url(request: &LoadRequest) -> bool {
    request.route == LoaderRoute::BuiltInWasmStreamedMp3
        && request
            .path
            .rsplit('.')
            .next()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("mp3"))
}

fn streamed_sound_completion(request: &LoadRequest) -> anyhow::Result<CompletedLoad> {
    Ok(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Sound(SoundData::streamed_url(
            asset_url(&request.path)?,
            "audio/mpeg",
        )?)),
    })
}

async fn fetch_asset_bytes(path: &str) -> anyhow::Result<Vec<u8>> {
    let url = asset_url(path)?;
    let window = web_sys::window().ok_or_else(|| anyhow::anyhow!("window is unavailable"))?;
    let response_value = JsFuture::from(window.fetch_with_str(&url))
        .await
        .map_err(|error| js_error("asset fetch failed", error))?;
    let response = response_value
        .dyn_into::<Response>()
        .map_err(|_| anyhow::anyhow!("asset fetch did not return a Response"))?;

    if !response.ok() {
        anyhow::bail!("asset fetch failed for {url}: HTTP {}", response.status());
    }

    let buffer = JsFuture::from(
        response
            .array_buffer()
            .map_err(|error| js_error("failed to read asset response", error))?,
    )
    .await
    .map_err(|error| js_error("failed to resolve asset response buffer", error))?;
    Ok(Uint8Array::new(&buffer).to_vec())
}

fn asset_url(path: &str) -> anyhow::Result<String> {
    if path.starts_with('/') || path.contains("://") {
        anyhow::bail!("asset paths must be workspace-relative, got {path:?}");
    }
    if path.split('/').any(|segment| segment == "..") {
        anyhow::bail!("asset paths may not contain '..', got {path:?}");
    }
    Ok(format!("/{path}"))
}
