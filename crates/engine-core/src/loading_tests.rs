//! Focused tests for generic assets and custom loader dispatch.

mod defaults;

use std::{io::Read, thread};

use crate::{
    decode_load_request, decode_load_request_with_deps, host, test_assets, Asset, AssetKind,
    AssetPath, AssetReadiness, BinaryAssetTaken, BoxedLoader, CompletedLoad, ImageData, LoadDeps,
    LoadedAsset, Loader, RendererConfig, ResourceStatus, SoundData, StaleHandle, StreamPayload,
};

#[derive(Debug, PartialEq, Eq)]
struct TestAsset {
    text: String,
}

impl Asset for TestAsset {}

#[derive(Clone, Copy)]
struct TextLoader;

impl Loader for TextLoader {
    type Output = TestAsset;

    fn extensions(&self) -> &'static [&'static str] {
        &["txt"]
    }

    fn load(&self, mut stream: StreamPayload, _deps: &LoadDeps) -> anyhow::Result<TestAsset> {
        let mut text = String::new();
        stream.read_to_string(&mut text)?;
        Ok(TestAsset { text })
    }
}

#[derive(Clone, Copy)]
struct MultiExtensionLoader;

impl Loader for MultiExtensionLoader {
    type Output = TestAsset;

    fn extensions(&self) -> &'static [&'static str] {
        &["multi", "txt"]
    }

    fn load(&self, stream: StreamPayload, deps: &LoadDeps) -> anyhow::Result<TestAsset> {
        TextLoader.load(stream, deps)
    }
}

#[derive(Clone, Copy)]
struct DepLoader;

impl Loader for DepLoader {
    type Output = TestAsset;

    fn extensions(&self) -> &'static [&'static str] {
        &["dep"]
    }

    fn load(&self, mut stream: StreamPayload, deps: &LoadDeps) -> anyhow::Result<TestAsset> {
        let _child = deps.load_image(AssetPath::relative("child.png"))?;
        let mut text = String::new();
        stream.read_to_string(&mut text)?;
        Ok(TestAsset { text })
    }
}

#[test]
fn load_channels_are_one_shot() {
    let mut assets = test_assets();
    assert!(assets.load_channels().is_some());
    assert!(assets.load_channels().is_none());
}

#[test]
fn built_in_loads_are_deduplicated_by_path_and_kind() {
    let mut assets = test_assets();
    let channels = assets.load_channels().expect("channels");
    let first_image = assets.load_image("sprite.png");
    let second_image = assets.load_image("sprite.png");
    let first_sound = assets.load_audio("jump.ogg");
    let second_sound = assets.load_audio("jump.ogg");
    let first_font = assets.load_ttf("hud.ttf");
    let second_font = assets.load_ttf("hud.ttf");

    assert_eq!(first_image.debug_id(), second_image.debug_id());
    assert_eq!(first_sound.debug_id(), second_sound.debug_id());
    assert_eq!(first_font.debug_id(), second_font.debug_id());

    let requests = channels.requests.try_iter().collect::<Vec<_>>();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0].path, "sprite.png");
    assert_eq!(requests[0].kind, AssetKind::Image);
    assert_eq!(requests[1].path, "jump.ogg");
    assert_eq!(requests[1].kind, AssetKind::Sound);
    assert_eq!(requests[2].path, "hud.ttf");
    assert_eq!(requests[2].kind, AssetKind::Font);
}

#[test]
fn built_in_loader_selection_is_sensitive_to_output_type() {
    let mut assets = test_assets();
    let channels = assets.load_channels().expect("channels");
    let _image = assets.load_image("shared.ttf");
    let _sound = assets.load_audio("shared.ttf");
    let _font = assets.load_ttf("shared.ttf");

    let requests = channels.requests.try_iter().collect::<Vec<_>>();
    // Only TTF's output type is registered for this extension. The other
    // helpers reserve failed handles without submitting unresolvable work.
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].kind, AssetKind::Font);
    assert_eq!(assets.built_in_request_counts(), (0, 0, 1));
}

#[test]
fn settled_built_in_requests_do_not_retain_request_ids() {
    let mut assets = test_assets();
    let channels = assets.load_channels().expect("channels");
    let _image = assets.load_image("sprite.png");
    let _sound = assets.load_audio("jump.ogg");
    let _font = assets.load_ttf("missing.ttf");
    let image_request = channels.requests.recv().expect("image request");
    let sound_request = channels.requests.recv().expect("sound request");
    let font_request = channels.requests.recv().expect("font request");

    assert_eq!(assets.built_in_request_counts(), (1, 1, 1));
    channels
        .completions
        .send(CompletedLoad {
            id: image_request.id,
            result: Ok(LoadedAsset::Image(
                ImageData::rgba8(1, 1, vec![255; 4]).expect("image data"),
            )),
        })
        .expect("image completion");
    channels
        .completions
        .send(CompletedLoad {
            id: sound_request.id,
            result: Ok(LoadedAsset::Sound(
                SoundData::encoded(vec![1, 2, 3], "audio/ogg").expect("sound data"),
            )),
        })
        .expect("sound completion");
    channels
        .completions
        .send(CompletedLoad::failed(&font_request, "missing"))
        .expect("font completion");

    assets.prepare().expect("prepare");

    assert_eq!(assets.built_in_request_counts(), (0, 0, 0));
}

#[test]
fn failed_load_marks_image_failed() {
    let mut runtime = host::RuntimeBuilder::new().expect("test runtime");
    let mut assets = runtime.take_assets().expect("test assets");
    let renderer = runtime
        .take_renderer(RendererConfig::default())
        .expect("test renderer");
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("missing.png");
    let request = channels.requests.recv().expect("request");
    channels
        .completions
        .send(crate::CompletedLoad::failed(&request, "missing"))
        .expect("completion");
    assets.prepare().expect("prepare");
    let error = renderer
        .image_error(image)
        .expect("image lookup")
        .expect("image should be failed");
    assert!(error.contains("missing.png"));
    assert!(error.contains("missing"));
}

#[test]
fn invalid_png_completion_marks_image_failed() {
    let mut runtime = host::RuntimeBuilder::new().expect("test runtime");
    let mut assets = runtime.take_assets().expect("test assets");
    let renderer = runtime
        .take_renderer(RendererConfig::default())
        .expect("test renderer");
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("bad.png");
    let request = channels.requests.recv().expect("request");
    channels
        .completions
        .send(decode_load_request(&request, b"not a png".to_vec()))
        .expect("completion");
    assets.prepare().expect("prepare");
    assert!(renderer
        .image_error(image)
        .expect("image lookup")
        .expect("image should be failed")
        .contains("failed to decode PNG"));
}

#[test]
fn missing_font_loader_marks_font_failed_without_enqueueing() {
    let mut runtime = host::RuntimeBuilder::new().expect("test runtime");
    let mut assets = runtime.take_assets().expect("test assets");
    let renderer = runtime
        .take_renderer(RendererConfig::default())
        .expect("test renderer");
    let channels = assets.load_channels().expect("channels");
    let font = assets.load_ttf("bad.otf");
    assert!(channels.requests.try_recv().is_err());
    assets.prepare().expect("prepare");
    assert!(renderer
        .font_error(font)
        .expect("font lookup")
        .expect("font should be failed")
        .contains("no loader registered"));
}

#[test]
fn duplicate_loader_registration_is_rejected() {
    let mut assets = test_assets();
    assets.register_loader(TextLoader).expect("first loader");
    let error = assets
        .register_loader(TextLoader)
        .expect_err("duplicate should fail");
    assert!(error.to_string().contains("loader already registered"));
}

#[test]
fn duplicate_loader_registration_is_atomic() {
    let mut assets = test_assets();
    assets.register_loader(TextLoader).expect("first loader");
    assets
        .register_loader(MultiExtensionLoader)
        .expect_err("second extension collides");

    let handle = assets.load::<TestAsset>("examples/assets/file.multi");
    assert_eq!(
        assets.status(handle).expect("status"),
        ResourceStatus::Failed
    );
}

#[test]
fn custom_loader_settles_generic_handle() {
    let mut assets = test_assets();
    assets.register_loader(TextLoader).expect("loader");
    let channels = assets.load_channels().expect("channels");
    let handle = assets.load::<TestAsset>("examples/assets/test.txt");
    let request = channels.requests.try_recv().expect("request");
    assert_eq!(request.kind, AssetKind::Custom);

    let deps = LoadDeps::new(request.path.clone(), assets.dependency_requester());
    channels
        .completions
        .send(decode_load_request_with_deps(
            &request,
            b"hello".to_vec(),
            deps,
        ))
        .expect("completion");
    assets.prepare().expect("prepare");

    assert_eq!(
        assets.status(handle).expect("status"),
        ResourceStatus::Ready
    );
    assert_eq!(assets.get(handle).unwrap().unwrap().text.as_str(), "hello");
}

#[test]
fn generic_asset_readiness_reports_loading_ready_failed_and_stale() {
    let mut assets = test_assets();
    assets.register_loader(TextLoader).expect("loader");
    let channels = assets.load_channels().expect("channels");
    let ready = assets.load::<TestAsset>("examples/assets/ready.txt");
    let ready_request = channels.requests.try_recv().expect("ready request");

    assert!(matches!(
        assets.readiness(ready).expect("loading readiness"),
        AssetReadiness::Loading
    ));

    channels
        .completions
        .send(decode_load_request_with_deps(
            &ready_request,
            b"hello".to_vec(),
            LoadDeps::new(ready_request.path.clone(), assets.dependency_requester()),
        ))
        .expect("ready completion");
    assets.prepare().expect("prepare ready");
    match assets.readiness(ready).expect("ready readiness") {
        AssetReadiness::Ready(data) => assert_eq!(data.text.as_str(), "hello"),
        AssetReadiness::Loading | AssetReadiness::Failed(_) => panic!("asset should be ready"),
    }

    let failed = assets.load::<TestAsset>("examples/assets/failed.txt");
    let failed_request = channels.requests.try_recv().expect("failed request");
    channels
        .completions
        .send(crate::CompletedLoad::failed(&failed_request, "boom"))
        .expect("failed completion");
    assets.prepare().expect("prepare failed");
    let first = match assets.readiness(failed).expect("failed readiness") {
        AssetReadiness::Failed(error) => error,
        AssetReadiness::Loading | AssetReadiness::Ready(_) => panic!("asset should be failed"),
    };
    let second = match assets.readiness(failed).expect("failed readiness again") {
        AssetReadiness::Failed(error) => error,
        AssetReadiness::Loading | AssetReadiness::Ready(_) => panic!("asset should be failed"),
    };
    assert!(std::sync::Arc::ptr_eq(&first, &second));
    assert!(first.downcast_ref::<crate::AssetLoadFailed>().is_some());

    assets.unload(failed).expect("unload failed handle");
    let error = assets.readiness(failed).expect_err("stale readiness");
    assert!(error.downcast_ref::<StaleHandle>().is_some());
}

#[test]
fn generic_asset_read_does_not_block_nested_assets_queries() {
    let mut assets = test_assets();
    assets.register_loader(TextLoader).expect("loader");
    let channels = assets.load_channels().expect("channels");
    let handle = assets.load::<TestAsset>("examples/assets/ready.txt");
    let request = channels.requests.recv().expect("request");

    let deps = LoadDeps::new(request.path.clone(), assets.dependency_requester());
    channels
        .completions
        .send(decode_load_request_with_deps(
            &request,
            b"hello".to_vec(),
            deps,
        ))
        .expect("completion");
    assets.prepare().expect("prepare");

    let read = assets
        .get(handle)
        .expect("get should succeed")
        .expect("asset should be ready");
    assert_eq!(read.text, "hello");
    assert_eq!(
        assets.status(handle).expect("nested status"),
        ResourceStatus::Ready
    );
    assert!(assets.error(handle).expect("nested error").is_none());
}

#[test]
fn load_deps_resolve_parent_relative_child_requests() {
    let mut assets = test_assets();
    assets.register_loader(DepLoader).expect("loader");
    let channels = assets.load_channels().expect("channels");
    let _handle = assets.load::<TestAsset>("examples/assets/parent/main.dep");
    let request = channels.requests.try_recv().expect("parent request");
    let deps = LoadDeps::new(request.path.clone(), assets.dependency_requester());
    let completed = decode_load_request_with_deps(&request, b"parent".to_vec(), deps);
    channels.completions.send(completed).expect("completion");

    let child = channels.requests.try_recv().expect("child request");
    assert_eq!(child.path, "examples/assets/parent/child.png");
    assert_eq!(child.kind, AssetKind::Image);
}

#[test]
fn worker_dependency_reservations_are_settled_on_assets_owner_thread() {
    let mut runtime = host::RuntimeBuilder::new().expect("test runtime");
    let mut assets = runtime.take_assets().expect("test assets");
    let renderer = runtime
        .take_renderer(RendererConfig::default())
        .expect("test renderer");
    let channels = assets.load_channels().expect("channels");
    let requester = assets.dependency_requester();
    let worker = thread::spawn(move || {
        requester.load_image_dependency(
            "examples/assets/parent/main.dep",
            AssetPath::relative("child.png"),
        )
    });

    while !worker.is_finished() {
        assets.prepare().expect("prepare reservations");
        thread::yield_now();
    }

    let image = worker.join().expect("worker result").expect("image handle");
    let child = channels.requests.try_recv().expect("child request");
    assert_eq!(child.path, "examples/assets/parent/child.png");
    assert_eq!(child.kind, AssetKind::Image);
    assert_ne!(
        renderer.image_status(image).expect("image status"),
        ResourceStatus::Ready
    );
}

#[test]
fn binary_asset_take_is_one_shot() {
    let mut assets = test_assets();
    let channels = assets.load_channels().expect("channels");
    let binary = assets.load_binary("examples/assets/blob.bin");
    let request = channels.requests.try_recv().expect("request");
    channels
        .completions
        .send(decode_load_request_with_deps(
            &request,
            b"bytes".to_vec(),
            LoadDeps::new(request.path.clone(), assets.dependency_requester()),
        ))
        .expect("completion");
    assets.prepare().expect("prepare");

    assert_eq!(
        assets.binary_status(binary).expect("binary status"),
        ResourceStatus::Ready
    );
    assert!(assets.binary_error(binary).expect("binary error").is_none());

    let mut stream = assets.take_binary(binary).expect("first take");
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).expect("read");
    assert_eq!(bytes, b"bytes");

    let error = match assets.take_binary(binary) {
        Ok(_) => panic!("second take should fail"),
        Err(error) => error,
    };
    assert!(error.downcast_ref::<BinaryAssetTaken>().is_some());
}

#[test]
fn binary_unload_releases_every_state_and_allows_reload() {
    let mut assets = test_assets();
    let channels = assets.load_channels().unwrap();
    let pending = assets.load_binary("pending.bin");
    let pending_request = channels.requests.recv().unwrap();
    assets.unload_binary(pending).unwrap();
    channels
        .completions
        .send(decode_load_request(&pending_request, vec![1]))
        .unwrap();
    assets.prepare().unwrap();
    assert!(assets
        .binary_status(pending)
        .unwrap_err()
        .is::<StaleHandle>());

    let binary = assets.load_binary("ready.bin");
    let request = channels.requests.recv().unwrap();
    channels
        .completions
        .send(decode_load_request(&request, vec![1, 2]))
        .unwrap();
    assets.prepare().unwrap();
    let copied = binary;
    let mut foreign = test_assets();
    foreign.unload_binary(binary).unwrap();
    assert_eq!(assets.binary_status(binary).unwrap(), ResourceStatus::Ready);
    drop(assets.take_binary(binary).unwrap());
    assets.unload_binary(binary).unwrap();
    assets.unload_binary(copied).unwrap();
    assert!(assets
        .binary_status(copied)
        .unwrap_err()
        .is::<StaleHandle>());
    let reloaded = assets.load_binary("ready.bin");
    assert_ne!(reloaded, copied);
    let reloaded_request = channels.requests.recv().unwrap();
    assert_eq!(reloaded_request.path, "ready.bin");
    channels
        .completions
        .send(decode_load_request(&reloaded_request, vec![3, 4]))
        .unwrap();
    assets.prepare().unwrap();
    assets.unload_binary(reloaded).unwrap();
    assert!(assets
        .binary_status(reloaded)
        .unwrap_err()
        .is::<StaleHandle>());

    let failed = assets.load_binary("bad\\path");
    assets.unload_binary(failed).unwrap();
    assert!(assets
        .binary_status(failed)
        .unwrap_err()
        .is::<StaleHandle>());
}

#[test]
fn missing_custom_loader_is_deduplicated_until_explicit_unload() {
    let mut assets = test_assets();
    let channels = assets.load_channels().unwrap();
    let first = assets.load::<TestAsset>("missing.txt");
    let first_error = assets.error(first).unwrap().unwrap();
    for _ in 0..128 {
        let repeated = assets.load::<TestAsset>("./missing.txt");
        assert_eq!(first, repeated);
        assert!(std::sync::Arc::ptr_eq(
            &first_error,
            &assets.error(repeated).unwrap().unwrap()
        ));
    }
    assets.register_loader(TextLoader).unwrap();
    assert_eq!(first, assets.load::<TestAsset>("missing.txt"));
    assert!(channels.requests.try_recv().is_err());
    assets.unload(first).unwrap();
    let retry = assets.load::<TestAsset>("missing.txt");
    assert_ne!(retry, first);
    assert_eq!(assets.status(retry).unwrap(), ResourceStatus::Loading);
    assert_eq!(channels.requests.recv().unwrap().path, "missing.txt");
}

#[test]
fn invalid_binary_path_reports_owner_side_error() {
    let mut assets = test_assets();
    let binary = assets.load_binary("bad\\path.bin");
    assert_eq!(
        assets.binary_status(binary).expect("binary status"),
        ResourceStatus::Failed
    );
    assert!(assets
        .binary_error(binary)
        .expect("binary error")
        .expect("error")
        .to_string()
        .contains("'/' separators"));
}

#[test]
fn unloaded_generic_handle_reports_stale() {
    let mut assets = test_assets();
    assets.register_loader(TextLoader).expect("loader");
    let handle = assets.load::<TestAsset>("examples/assets/test.txt");
    assets.unload(handle).expect("unload");

    let error = assets.status(handle).expect_err("stale");
    assert!(error.downcast_ref::<StaleHandle>().is_some());
}

#[test]
fn generic_handles_are_scoped_to_the_assets_owner() {
    let mut owner = test_assets();
    owner.register_loader(TextLoader).expect("loader");
    let handle = owner.load::<TestAsset>("examples/assets/test.txt");
    let mut other_owner = test_assets();
    other_owner.register_loader(TextLoader).expect("loader");
    let other_handle = other_owner.load::<TestAsset>("examples/assets/test.txt");
    assert_eq!(handle.debug_id(), other_handle.debug_id());

    let error = other_owner.status(handle).expect_err("foreign handle");
    assert!(error.downcast_ref::<StaleHandle>().is_some());
    assert_eq!(
        other_owner.status(other_handle).expect("local handle"),
        ResourceStatus::Loading
    );
}

#[test]
fn unloading_foreign_generic_handle_does_not_remove_local_alias() {
    let mut owner = test_assets();
    owner.register_loader(TextLoader).expect("loader");
    let handle = owner.load::<TestAsset>("examples/assets/test.txt");
    let mut other_owner = test_assets();
    other_owner.register_loader(TextLoader).expect("loader");
    let other_handle = other_owner.load::<TestAsset>("examples/assets/test.txt");
    assert_eq!(handle.debug_id(), other_handle.debug_id());

    other_owner
        .unload(handle)
        .expect("foreign unload is idempotent");

    assert_eq!(
        other_owner
            .status(other_handle)
            .expect("local handle survives"),
        ResourceStatus::Loading
    );
}

#[test]
fn binary_handles_are_scoped_to_the_assets_owner() {
    let mut owner = test_assets();
    let binary = owner.load_binary("examples/assets/blob.bin");
    let mut other_owner = test_assets();
    let other_binary = other_owner.load_binary("examples/assets/blob.bin");
    assert_eq!(binary.debug_id(), other_binary.debug_id());

    let error = match other_owner.take_binary(binary) {
        Ok(_) => panic!("foreign binary should be stale"),
        Err(error) => error,
    };
    assert!(error.downcast_ref::<StaleHandle>().is_some());
}

#[test]
fn invalid_dependency_path_fails_parent_loader() {
    let assets = test_assets();
    let deps = LoadDeps::new(
        "examples/assets/parent/main.dep".to_string(),
        assets.dependency_requester(),
    );
    let error = deps
        .load_image(AssetPath::relative("../../../../escape.png"))
        .expect_err("invalid path");
    assert!(error.to_string().contains("leaves the source's root"));
}

#[test]
fn dependency_paths_reject_empty_components_and_backslashes() {
    let assets = test_assets();
    let deps = LoadDeps::new(
        "examples/assets/parent/main.dep".to_string(),
        assets.dependency_requester(),
    );
    let slash_error = deps
        .load_image(AssetPath::relative("bad//path.png"))
        .expect_err("empty component");
    assert!(slash_error.to_string().contains("empty components"));

    let backslash_error = deps
        .load_image(AssetPath::relative("bad\\path.png"))
        .expect_err("host separator");
    assert!(backslash_error.to_string().contains("'/' separators"));
}

#[test]
fn unloaded_generic_path_reloads_with_fresh_request() {
    let mut assets = test_assets();
    assets.register_loader(TextLoader).expect("loader");
    let channels = assets.load_channels().expect("channels");
    let first = assets.load::<TestAsset>("examples/assets/reload.txt");
    let first_request = channels.requests.try_recv().expect("first request");
    channels
        .completions
        .send(decode_load_request_with_deps(
            &first_request,
            b"first".to_vec(),
            LoadDeps::new(first_request.path.clone(), assets.dependency_requester()),
        ))
        .expect("first completion");
    assets.prepare().expect("prepare first");
    assets.unload(first).expect("unload");

    let second = assets.load::<TestAsset>("examples/assets/reload.txt");
    assert_ne!(first.debug_id(), second.debug_id());
    let second_request = channels.requests.try_recv().expect("second request");
    assert_ne!(first_request.id, second_request.id);
}

#[test]
fn boxed_loader_records_identity() {
    let loader = BoxedLoader::new(TextLoader);
    assert_eq!(loader.extensions(), &["txt"]);
    assert!(loader.loader_name().contains("TextLoader"));
    assert!(loader.output_name().contains("TestAsset"));
}
