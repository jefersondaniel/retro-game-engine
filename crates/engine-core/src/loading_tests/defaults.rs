//! Registry defaults, typed payload routing, and dependency parity regressions.

use super::*;
use crate::{
    BinaryAssetData, DecoderRegistry, DuplicateLoaderRegistration, LoaderRoute, TtfFontData,
};

struct PayloadImage;
impl Loader for PayloadImage {
    type Output = ImageData;
    fn extensions(&self) -> &'static [&'static str] {
        &["rawimage"]
    }
    fn load(&self, _: StreamPayload, _: &LoadDeps) -> crate::Result<ImageData> {
        ImageData::rgba8(1, 1, vec![7; 4])
    }
}

struct PayloadSound;
impl Loader for PayloadSound {
    type Output = SoundData;
    fn extensions(&self) -> &'static [&'static str] {
        &["rawsound"]
    }
    fn load(&self, _: StreamPayload, _: &LoadDeps) -> crate::Result<SoundData> {
        SoundData::encoded(vec![7], "audio/ogg")
    }
}

struct PayloadFont;
impl Loader for PayloadFont {
    type Output = TtfFontData;
    fn extensions(&self) -> &'static [&'static str] {
        &["rawfont"]
    }
    fn load(&self, _: StreamPayload, _: &LoadDeps) -> crate::Result<TtfFontData> {
        Ok(crate::tests::kenney_ttf())
    }
}

struct CustomBinary;
impl Loader for CustomBinary {
    type Output = BinaryAssetData;
    fn extensions(&self) -> &'static [&'static str] {
        &["packed"]
    }
    fn load(&self, _: StreamPayload, _: &LoadDeps) -> crate::Result<BinaryAssetData> {
        Ok(BinaryAssetData::new(vec![9]))
    }
}

struct CustomMp3;
impl Loader for CustomMp3 {
    type Output = TestAsset;
    fn extensions(&self) -> &'static [&'static str] {
        &["mp3"]
    }
    fn load(&self, stream: StreamPayload, deps: &LoadDeps) -> crate::Result<TestAsset> {
        TextLoader.load(stream, deps)
    }
}

#[test]
fn binary_fallback_yields_to_a_registered_typed_loader() {
    let mut assets = test_assets();
    assets.register_loader(CustomBinary).unwrap();
    let channels = assets.load_channels().unwrap();
    let binary = assets.load_binary("data.packed");
    let request = channels.requests.try_recv().unwrap();
    assert_eq!(request.route, LoaderRoute::Custom);
    channels
        .completions
        .send(decode_load_request(&request, vec![1]))
        .unwrap();
    assets.prepare().unwrap();
    let mut result = Vec::new();
    assets
        .take_binary(binary)
        .unwrap()
        .read_to_end(&mut result)
        .unwrap();
    assert_eq!(result, [9]);
}

#[test]
fn default_registry_resolves_all_payloads_and_rejects_builtin_collisions() {
    let registry = DecoderRegistry::default();
    for path in ["image.png", "image.JPG", "image.jpeg"] {
        assert_eq!(
            registry
                .loader_for::<ImageData>(path)
                .unwrap()
                .route(AssetKind::Image),
            LoaderRoute::BuiltIn
        );
    }
    for path in ["sound.wav", "sound.wave", "sound.ogg", "sound.mp3"] {
        assert!(registry.loader_for::<SoundData>(path).is_ok());
    }
    assert!(registry.loader_for::<TtfFontData>("font.ttf").is_ok());
    assert!(registry.loader_for::<BinaryAssetData>("README").is_ok());
    let default = registry.loader_for::<ImageData>("image.png").unwrap();
    assert!(registry
        .register_boxed(default)
        .unwrap_err()
        .is::<DuplicateLoaderRegistration>());
}

#[test]
fn generic_defaults_settle_pure_data_without_subsystem_installation() {
    let mut assets = test_assets();
    let channels = assets.load_channels().unwrap();
    let image = assets.load::<ImageData>("image.png");
    let sound = assets.load::<SoundData>("sound.wav");
    let font = assets.load::<TtfFontData>("font.ttf");
    let fixtures: [&[u8]; 3] = [
        include_bytes!("../../../../examples/assets/kenney-new-platformer-pack/spritesheets/spritesheet-backgrounds-default.png"),
        include_bytes!("../../../../examples/assets/audio-formats/kenney-sfx-coin.wav"),
        include_bytes!("../../../../examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf"),
    ];
    for bytes in fixtures {
        let request = channels.requests.try_recv().unwrap();
        assert_eq!(request.kind, AssetKind::Custom);
        channels
            .completions
            .send(decode_load_request(&request, bytes.to_vec()))
            .unwrap();
    }
    assets.prepare().unwrap();
    assert!(assets.get(image).unwrap().is_some());
    assert!(assets.get(sound).unwrap().is_some());
    assert!(assets.get(font).unwrap().is_some());
    assert_eq!(assets.built_in_request_counts(), (0, 0, 0));
}

#[test]
fn custom_payload_loaders_feed_dedicated_and_generic_routes() {
    let mut runtime = host::RuntimeBuilder::new().unwrap();
    let mut assets = runtime.take_assets().unwrap();
    let renderer = runtime.take_renderer(RendererConfig::default()).unwrap();
    assets.register_loader(PayloadImage).unwrap();
    assets.register_loader(PayloadSound).unwrap();
    assets.register_loader(PayloadFont).unwrap();
    let channels = assets.load_channels().unwrap();
    let image = assets.load_image("picture.rawimage");
    assert_eq!(image, assets.load_image("picture.rawimage"));
    let _sound = assets.load_audio("effect.rawsound");
    let font = assets.load_ttf("text.rawfont");
    let pure_image = assets.load::<ImageData>("picture.rawimage");
    assert_eq!(pure_image, assets.load::<ImageData>("picture.rawimage"));
    let pure_sound = assets.load::<SoundData>("effect.rawsound");
    let pure_font = assets.load::<TtfFontData>("text.rawfont");
    let requests: Vec<_> = channels.requests.try_iter().collect();
    assert_eq!(requests.len(), 6);
    for request in requests {
        assert_eq!(request.route, LoaderRoute::Custom);
        let completion = decode_load_request(&request, Vec::new());
        assert!(matches!(
            (&request.kind, &completion.result),
            (AssetKind::Image, Ok(LoadedAsset::Image(_)))
                | (AssetKind::Sound, Ok(LoadedAsset::Sound(_)))
                | (AssetKind::Font, Ok(LoadedAsset::Font(_)))
                | (AssetKind::Custom, Ok(LoadedAsset::Custom { .. }))
        ));
        channels.completions.send(completion).unwrap();
    }
    assets.prepare().unwrap();
    assert_eq!(
        renderer.image_status(image).unwrap(),
        ResourceStatus::Installing
    );
    assert_eq!(
        renderer.font_status(font).unwrap(),
        ResourceStatus::Installing
    );
    assert!(assets.get(pure_image).unwrap().is_some());
    assert!(assets.get(pure_sound).unwrap().is_some());
    assert!(assets.get(pure_font).unwrap().is_some());
    assert_eq!(assets.built_in_request_counts(), (0, 0, 0));
}

#[test]
fn generic_dependencies_share_root_reservations_and_cache_missing_loaders() {
    let mut assets = test_assets();
    let channels = assets.load_channels().unwrap();
    let deps = LoadDeps::new("folder/parent.txt".into(), assets.dependency_requester());
    let image = deps
        .load::<ImageData>(AssetPath::relative("child.png"))
        .unwrap();
    assert_eq!(image, assets.load::<ImageData>("folder/child.png"));
    let sound = deps
        .load::<SoundData>(AssetPath::relative("child.wav"))
        .unwrap();
    assert_eq!(sound, assets.load::<SoundData>("folder/child.wav"));
    let font = deps
        .load::<TtfFontData>(AssetPath::relative("child.ttf"))
        .unwrap();
    assert_eq!(font, assets.load::<TtfFontData>("folder/child.ttf"));
    let missing = deps
        .load::<TestAsset>(AssetPath::relative("child.unknown"))
        .unwrap();
    assert_eq!(missing, assets.load::<TestAsset>("folder/child.unknown"));
    assert_eq!(assets.status(missing).unwrap(), ResourceStatus::Failed);
    assert!(assets
        .error(missing)
        .unwrap()
        .unwrap()
        .is::<crate::MissingLoader>());
    assert_eq!(channels.requests.try_iter().count(), 3);
}

#[test]
fn binary_dependency_and_both_root_facades_share_one_takeable_value() {
    let mut assets = test_assets();
    let channels = assets.load_channels().unwrap();
    let deps = LoadDeps::new("folder/parent.txt".into(), assets.dependency_requester());
    let generic = deps
        .load::<BinaryAssetData>(AssetPath::relative("README"))
        .unwrap();
    assert_eq!(generic, assets.load::<BinaryAssetData>("folder/README"));
    let binary = assets.load_binary("folder/README");
    assert_eq!(
        binary,
        deps.load_binary(AssetPath::relative("README")).unwrap()
    );
    let request = channels.requests.try_recv().unwrap();
    assert!(channels.requests.try_recv().is_err());
    let bytes = vec![1, 2, 3];
    channels
        .completions
        .send(decode_load_request(&request, bytes))
        .unwrap();
    assets.prepare().unwrap();
    let mut stream = assets.take_binary(binary).unwrap();
    let mut read = Vec::new();
    stream.read_to_end(&mut read).unwrap();
    assert_eq!(read, [1, 2, 3]);
    assert!(assets.get(generic).unwrap().is_some());
    assert!(assets.take_binary(binary).is_err());
}

#[test]
fn only_dedicated_selected_builtin_mp3_requests_enable_url_streaming() {
    let mut assets = test_assets();
    assets.register_loader(CustomMp3).unwrap();
    let channels = assets.load_channels().unwrap();
    assets.load_audio("music.MP3");
    assets.load::<SoundData>("music.MP3");
    let custom = assets.load::<TestAsset>("music.MP3");
    let dedicated = channels.requests.try_recv().unwrap();
    let generic = channels.requests.try_recv().unwrap();
    let custom_request = channels.requests.try_recv().unwrap();
    assert_eq!(dedicated.route, LoaderRoute::BuiltInWasmStreamedMp3);
    assert_eq!(generic.route, LoaderRoute::BuiltIn);
    assert_eq!(custom_request.route, LoaderRoute::Custom);
    channels
        .completions
        .send(decode_load_request(&custom_request, b"custom".to_vec()))
        .unwrap();
    assets.prepare().unwrap();
    assert_eq!(assets.get(custom).unwrap().unwrap().text, "custom");
    assert_eq!(
        dedicated.loader.unwrap().loader_name(),
        generic.loader.unwrap().loader_name()
    );
}
