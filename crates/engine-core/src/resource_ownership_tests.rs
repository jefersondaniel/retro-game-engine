//! Cross-runtime ownership, composition, reservation, and hot-path regressions.
//!
//! These tests keep owner identity observable only through public behavior:
//! foreign operations must not alias equal local IDs, cleanup stays idempotent,
//! and the dependency registry remains absent from steady-state renderer/audio
//! work. Reservation-only counters below are test instrumentation, not API.

use std::cell::RefCell;
use std::rc::Rc;

mod audio_sidecars;
mod reservations;

use crate::host::{self, RuntimeBuilder, RuntimePart, RuntimePartAlreadyTaken};
use crate::resources::{registered_owner_count, reset_weak_lookup_count, weak_lookup_count};
use crate::{
    uvec2, AssetKind, AssetPath, AudioBackend, AudioConfig, AudioGroupId, BackendInstall,
    BackendPlay, BackendPlaybackId, BackendResume, BackendSoundId, BackendStartGate, Color, Font,
    HandleKind, Image, ImageData, IndexedImage, IndexedImageData, ItemId, LayerConfig, LayerId,
    MaskPolicy, Palette, PaletteVariant, PlayParams, PlaybackHandle, RendererConfig,
    ResourceStatus, Sound, SoundPayload, SpriteInit, SpriteMutation, SpriteRegion,
    SpriteRegionRect, SpriteSheet, SpriteSource, StaleHandle, Transform2D, ViewportConfig,
};

#[derive(Default)]
struct BackendCalls {
    installed_sound_ids: Vec<u64>,
    played_sound_ids: Vec<u64>,
    dropped_sound_ids: Vec<u64>,
    stopped_playback_ids: Vec<u64>,
}

struct FixedLocalIdBackend {
    calls: Rc<RefCell<BackendCalls>>,
}

impl AudioBackend for FixedLocalIdBackend {
    fn playback_start_gate(&self) -> BackendStartGate {
        BackendStartGate::Open
    }

    fn install_sound(
        &mut self,
        sound_id: u64,
        _payload: &SoundPayload,
    ) -> crate::Result<BackendInstall> {
        self.calls.borrow_mut().installed_sound_ids.push(sound_id);
        Ok(BackendInstall::Ready(BackendSoundId::new(1)))
    }

    fn play(&mut self, sound: BackendSoundId, _params: &PlayParams) -> crate::Result<BackendPlay> {
        self.calls.borrow_mut().played_sound_ids.push(sound.raw());
        Ok(BackendPlay::Started(BackendPlaybackId::new(1)))
    }

    fn stop(&mut self, playback: BackendPlaybackId) {
        self.calls
            .borrow_mut()
            .stopped_playback_ids
            .push(playback.raw());
    }

    fn pause(&mut self, _playback: BackendPlaybackId) -> crate::Result<()> {
        Ok(())
    }

    fn resume(
        &mut self,
        _playback: BackendPlaybackId,
        _params: &PlayParams,
    ) -> crate::Result<BackendResume> {
        Ok(BackendResume::Resumed)
    }

    fn drop_sound(&mut self, sound: BackendSoundId) {
        self.calls.borrow_mut().dropped_sound_ids.push(sound.raw());
    }
}

fn assert_handle_traits<T: Copy + Send + Sync + 'static>() {}

fn assert_foreign(error: &anyhow::Error, kind: HandleKind) {
    let stale = error
        .downcast_ref::<StaleHandle>()
        .expect("StaleHandle source");
    assert_eq!(stale.kind, kind);
    let message = error.to_string();
    assert!(message.contains("foreign"), "{message}");
    assert!(message.contains("RuntimeBuilder"), "{message}");
}

#[test]
fn resource_ownership_handle_representations_remain_copy_send_sync() {
    assert_handle_traits::<Image>();
    assert_handle_traits::<Sound>();
    assert_handle_traits::<Font>();
    assert_handle_traits::<SpriteSheet>();
    assert_handle_traits::<SpriteRegion>();
    assert_handle_traits::<IndexedImage>();
    assert_handle_traits::<PaletteVariant>();
    assert_handle_traits::<LayerId>();
    assert_handle_traits::<ItemId>();
    assert_handle_traits::<AudioGroupId>();
    assert_handle_traits::<PlaybackHandle>();

    const TWO_U64_WORDS: usize = std::mem::size_of::<u64>() * 2;
    assert!(std::mem::size_of::<Image>() <= TWO_U64_WORDS);
    assert!(std::mem::size_of::<Sound>() <= TWO_U64_WORDS);
    assert!(std::mem::size_of::<Font>() <= TWO_U64_WORDS);
    assert!(std::mem::size_of::<SpriteSheet>() <= TWO_U64_WORDS);
    assert!(std::mem::size_of::<SpriteRegion>() <= TWO_U64_WORDS);
    assert!(std::mem::size_of::<IndexedImage>() <= TWO_U64_WORDS);
    assert!(std::mem::size_of::<PaletteVariant>() <= TWO_U64_WORDS);
    assert!(std::mem::size_of::<LayerId>() <= TWO_U64_WORDS);
    assert!(std::mem::size_of::<ItemId>() <= TWO_U64_WORDS);
    assert!(std::mem::size_of::<AudioGroupId>() <= TWO_U64_WORDS);
    assert!(std::mem::size_of::<PlaybackHandle>() <= TWO_U64_WORDS);
}

#[test]
fn resource_ownership_builder_is_one_shot_and_failed_construction_keeps_slot() -> crate::Result<()>
{
    let mut runtime = RuntimeBuilder::new()?;
    let _assets = runtime.take_assets()?;
    let duplicate = runtime.take_assets().expect_err("assets are one-shot");
    let duplicate = duplicate
        .downcast_ref::<RuntimePartAlreadyTaken>()
        .expect("typed duplicate-part error");
    assert_eq!(duplicate.part, RuntimePart::Assets);

    let invalid_renderer = RendererConfig {
        viewport: ViewportConfig {
            size: uvec2(0, 1),
            ..ViewportConfig::default()
        },
        ..RendererConfig::default()
    };
    assert!(runtime.take_renderer(invalid_renderer).is_err());
    let _renderer = runtime.take_renderer(RendererConfig::default())?;
    let renderer_error = runtime
        .take_renderer(RendererConfig::default())
        .expect_err("renderer is one-shot");
    assert_eq!(
        renderer_error
            .downcast_ref::<RuntimePartAlreadyTaken>()
            .expect("typed renderer error")
            .part,
        RuntimePart::Renderer
    );

    assert!(runtime
        .take_audio(AudioConfig {
            sample_rate: 0,
            channels: 2,
        })
        .is_err());
    let _audio = runtime.take_audio(AudioConfig::default())?;
    let audio_error = runtime
        .take_audio(AudioConfig::default())
        .expect_err("audio methods share one slot");
    assert_eq!(
        audio_error
            .downcast_ref::<RuntimePartAlreadyTaken>()
            .expect("typed audio error")
            .part,
        RuntimePart::Audio
    );
    Ok(())
}

#[test]
fn resource_ownership_audio_builder_methods_share_one_retryable_slot() -> crate::Result<()> {
    let calls = Rc::new(RefCell::new(BackendCalls::default()));
    let mut first = RuntimeBuilder::new()?;
    first.take_audio(AudioConfig::default())?;
    let error = first
        .take_audio_with_backend(
            AudioConfig::default(),
            Box::new(FixedLocalIdBackend {
                calls: Rc::clone(&calls),
            }),
        )
        .expect_err("the backend-taking method shares the audio slot");
    assert_eq!(
        error
            .downcast_ref::<RuntimePartAlreadyTaken>()
            .expect("typed audio slot error")
            .part,
        RuntimePart::Audio
    );

    let mut second = RuntimeBuilder::new()?;
    second.take_audio_with_backend(
        AudioConfig::default(),
        Box::new(FixedLocalIdBackend {
            calls: Rc::clone(&calls),
        }),
    )?;
    assert!(second.take_audio(AudioConfig::default()).is_err());

    let mut retry = RuntimeBuilder::new()?;
    assert!(retry
        .take_audio_with_backend(
            AudioConfig {
                sample_rate: 0,
                channels: 2,
            },
            Box::new(FixedLocalIdBackend {
                calls: Rc::clone(&calls),
            }),
        )
        .is_err());
    retry.take_audio(AudioConfig::default())?;
    Ok(())
}

#[test]
fn resource_ownership_builder_releases_owner_after_all_parts_are_taken() -> crate::Result<()> {
    let baseline = registered_owner_count();
    let mut runtime = RuntimeBuilder::new()?;
    let mut assets = Some(runtime.take_assets()?);
    let mut renderer = Some(runtime.take_renderer(RendererConfig::default())?);
    let mut audio = Some(runtime.take_audio(AudioConfig::default())?);

    assets.as_mut().unwrap().load_image("retained.png");
    renderer
        .as_mut()
        .unwrap()
        .create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
    audio
        .as_mut()
        .unwrap()
        .create_sound(SoundPayload::Encoded {
            bytes: vec![1],
            mime: "audio/ogg",
        })?;

    assert_eq!(registered_owner_count(), baseline + 1);
    drop(renderer.take());
    drop(assets.take());
    assert_eq!(registered_owner_count(), baseline + 1);
    drop(audio.take());
    assert_eq!(registered_owner_count(), baseline);
    drop(runtime);
    Ok(())
}

#[test]
fn resource_ownership_builder_can_drop_before_remaining_facades() -> crate::Result<()> {
    let baseline = registered_owner_count();
    let mut runtime = RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let renderer = runtime.take_renderer(RendererConfig::default())?;
    let image = assets.load_image("builder-dropped.png");

    drop(runtime);
    drop(assets);
    assert_eq!(renderer.image_status(image)?, ResourceStatus::Loading);
    assert_eq!(registered_owner_count(), baseline + 1);
    drop(renderer);
    assert_eq!(registered_owner_count(), baseline);
    Ok(())
}

#[test]
fn resource_ownership_equal_local_keys_never_alias_and_generations_stay_stale() -> crate::Result<()>
{
    let mut first = RuntimeBuilder::new()?.take_renderer(RendererConfig::default())?;
    let mut second = RuntimeBuilder::new()?.take_renderer(RendererConfig::default())?;
    let first_image = first.create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
    let second_image = second.create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;

    assert_eq!(first_image.debug_id(), second_image.debug_id());
    assert_ne!(first_image, second_image);
    let error = second
        .image_status(first_image)
        .expect_err("equal local key from another runtime is foreign");
    assert_foreign(&error, HandleKind::Image);
    assert!(error.to_string().contains("Image"));
    assert!(error.to_string().contains("Renderer"));

    first.unload_image(first_image)?;
    let replacement = first.create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
    assert_ne!(first_image.debug_id(), replacement.debug_id());
    assert!(first.image_status(first_image).is_err());
    assert_eq!(first.image_status(replacement)?, ResourceStatus::Ready);
    Ok(())
}

#[test]
fn resource_ownership_texture_ids_are_process_unique_and_survive_reset() -> crate::Result<()> {
    let mut first = RuntimeBuilder::new()?.take_renderer(RendererConfig::default())?;
    let mut second = RuntimeBuilder::new()?.take_renderer(RendererConfig::default())?;

    let image = first.create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
    let second_image = second.create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
    let before_reset = first.image_ready_snapshot(image).expect("ready image").id;
    let second_id = second
        .image_ready_snapshot(second_image)
        .expect("ready image")
        .id;
    assert_ne!(before_reset, second_id);
    host::refresh_renderer_backend_caps_for_reset(&mut first, Default::default())?;
    let after_reset = first.image_ready_snapshot(image).expect("ready image").id;
    assert_eq!(before_reset, after_reset);
    Ok(())
}

#[test]
fn resource_ownership_foreign_resources_fail_before_side_effects_and_cleanup_is_safe(
) -> crate::Result<()> {
    let mut first_runtime = RuntimeBuilder::new()?;
    let mut first_assets = first_runtime.take_assets()?;
    let mut first_renderer = first_runtime.take_renderer(RendererConfig::default())?;
    let mut first_audio = first_runtime.take_audio(AudioConfig::default())?;
    let mut second_runtime = RuntimeBuilder::new()?;
    let mut second_renderer = second_runtime.take_renderer(RendererConfig::default())?;
    let mut second_audio = second_runtime.take_audio(AudioConfig::default())?;

    let image = first_renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let sheet = first_renderer.create_sprite_sheet(image)?;
    let region = first_renderer.sprite_region(&sheet, SpriteRegionRect::new(0, 0, 1, 1)?)?;
    let indexed = first_renderer.create_indexed_image(IndexedImageData::new(1, 1, vec![0])?)?;
    let variant = first_renderer.palette_variant(
        indexed,
        Palette::from_colors(vec![Color::WHITE])?,
        MaskPolicy::Opaque,
    )?;
    let font = first_assets.load_ttf("font.ttf");
    let sound = first_audio.create_sound(SoundPayload::Encoded {
        bytes: vec![1, 2, 3],
        mime: "audio/ogg",
    })?;

    assert_foreign(
        &second_renderer
            .image_status(image)
            .expect_err("foreign image"),
        HandleKind::Image,
    );
    assert_foreign(
        &second_renderer
            .sprite_sheet_image(sheet)
            .expect_err("foreign sprite sheet"),
        HandleKind::SpriteSheet,
    );
    assert_foreign(
        &second_renderer
            .sprite_region_status(region)
            .expect_err("foreign region"),
        HandleKind::SpriteRegion,
    );
    assert_foreign(
        &second_renderer.font_status(font).expect_err("foreign font"),
        HandleKind::Font,
    );
    assert_foreign(
        &second_renderer
            .palette_variant(
                indexed,
                Palette::from_colors(vec![Color::WHITE])?,
                MaskPolicy::Opaque,
            )
            .expect_err("foreign indexed image"),
        HandleKind::IndexedImage,
    );
    let second_layer = second_renderer.create_layer(LayerConfig::default())?;
    assert_foreign(
        &second_renderer
            .create_sprite(
                SpriteSource::SpriteRegion(region),
                SpriteInit::new(second_layer),
            )
            .expect_err("foreign sprite region"),
        HandleKind::SpriteRegion,
    );
    assert_foreign(
        &second_renderer
            .create_sprite(
                SpriteSource::PaletteVariant(variant),
                SpriteInit::new(second_layer),
            )
            .expect_err("foreign palette variant"),
        HandleKind::PaletteVariant,
    );
    assert_foreign(
        &second_audio.sound_status(sound).expect_err("foreign sound"),
        HandleKind::Sound,
    );
    assert_foreign(
        &second_audio
            .play(sound, PlayParams::default())
            .expect_err("foreign sound playback"),
        HandleKind::Sound,
    );

    second_renderer.unload_image(image)?;
    second_renderer.unload_indexed_image(indexed)?;
    second_renderer.destroy_palette_variant(variant)?;
    second_renderer.unload_font(font)?;
    second_renderer.destroy_sprite_region(region)?;
    second_renderer.destroy_sprite_sheet(sheet)?;
    second_audio.unload_sound(sound)?;

    assert_eq!(first_renderer.image_status(image)?, ResourceStatus::Ready);
    assert_eq!(first_renderer.sprite_sheet_image(sheet)?, image);
    assert_eq!(
        first_renderer.sprite_region_status(region)?,
        ResourceStatus::Ready
    );
    assert_eq!(first_renderer.font_status(font)?, ResourceStatus::Loading);
    assert_eq!(first_audio.sound_status(sound)?, ResourceStatus::Ready);
    let first_layer = first_renderer.create_layer(LayerConfig::default())?;
    first_renderer.create_sprite(
        SpriteSource::PaletteVariant(variant),
        SpriteInit::new(first_layer),
    )?;
    Ok(())
}

#[test]
fn resource_ownership_renderer_and_audio_ids_do_not_alias() -> crate::Result<()> {
    let mut first_renderer = RuntimeBuilder::new()?.take_renderer(RendererConfig::default())?;
    let mut second_renderer = RuntimeBuilder::new()?.take_renderer(RendererConfig::default())?;
    let first_layer = first_renderer.create_layer(LayerConfig::default())?;
    let second_layer = second_renderer.create_layer(LayerConfig::default())?;
    assert_eq!(first_layer.raw(), second_layer.raw());
    assert_ne!(first_layer, second_layer);
    let layer_error = second_renderer
        .set_layer_transform(first_layer, Transform2D::identity())
        .expect_err("foreign layer");
    assert_foreign(&layer_error, HandleKind::Layer);
    second_renderer.destroy_layer(first_layer)?;
    first_renderer.set_layer_transform(first_layer, Transform2D::identity())?;

    let first_image = first_renderer.create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
    let second_image = second_renderer.create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
    let first_item = first_renderer.create_sprite(
        SpriteSource::Image(first_image),
        SpriteInit::new(first_layer),
    )?;
    let second_item = second_renderer.create_sprite(
        SpriteSource::Image(second_image),
        SpriteInit::new(second_layer),
    )?;
    assert_eq!(first_item.raw(), second_item.raw());
    assert_ne!(first_item, second_item);
    let item_error = second_renderer
        .update_sprite(first_item, SpriteMutation::new())
        .expect_err("foreign item");
    assert_foreign(&item_error, HandleKind::Item);
    second_renderer.destroy_item(first_item)?;
    first_renderer.update_sprite(first_item, SpriteMutation::new())?;

    let mut first_audio = RuntimeBuilder::new()?.take_audio(AudioConfig::default())?;
    let mut second_audio = RuntimeBuilder::new()?.take_audio(AudioConfig::default())?;
    let first_group = first_audio.create_group()?;
    let second_group = second_audio.create_group()?;
    assert_eq!(first_group.raw(), second_group.raw());
    assert_ne!(first_group, second_group);
    let group_error = second_audio
        .stop_group(first_group)
        .expect_err("foreign group");
    assert_foreign(&group_error, HandleKind::AudioGroup);
    second_audio.destroy_group(first_group)?;

    let first_sound = first_audio.create_sound(SoundPayload::Encoded {
        bytes: vec![1],
        mime: "audio/ogg",
    })?;
    let second_sound = second_audio.create_sound(SoundPayload::Encoded {
        bytes: vec![2],
        mime: "audio/ogg",
    })?;
    let first_playback = first_audio.play(first_sound, PlayParams::default().group(first_group))?;
    let second_playback =
        second_audio.play(second_sound, PlayParams::default().group(second_group))?;
    assert_eq!(first_playback.raw(), second_playback.raw());
    assert_ne!(first_playback, second_playback);
    second_audio.stop(first_playback);
    second_audio.pause(first_playback)?;
    second_audio.resume(first_playback)?;
    second_audio.set_params(first_playback, PlayParams::default().volume(0.25))?;
    assert_eq!(first_audio.playback_count(), 1);
    assert_eq!(second_audio.playback_count(), 1);
    Ok(())
}

#[test]
fn resource_ownership_backend_ids_remain_local_to_each_audio() -> crate::Result<()> {
    let first_calls = Rc::new(RefCell::new(BackendCalls::default()));
    let second_calls = Rc::new(RefCell::new(BackendCalls::default()));
    let mut first_runtime = RuntimeBuilder::new()?;
    let mut first_audio = first_runtime.take_audio_with_backend(
        AudioConfig::default(),
        Box::new(FixedLocalIdBackend {
            calls: Rc::clone(&first_calls),
        }),
    )?;
    let mut second_runtime = RuntimeBuilder::new()?;
    let mut second_audio = second_runtime.take_audio_with_backend(
        AudioConfig::default(),
        Box::new(FixedLocalIdBackend {
            calls: Rc::clone(&second_calls),
        }),
    )?;
    let first_sound = first_audio.create_sound(SoundPayload::Encoded {
        bytes: vec![1],
        mime: "audio/ogg",
    })?;
    let second_sound = second_audio.create_sound(SoundPayload::Encoded {
        bytes: vec![2],
        mime: "audio/ogg",
    })?;
    let first_playback = first_audio.play(first_sound, PlayParams::default())?;
    let second_playback = second_audio.play(second_sound, PlayParams::default())?;

    assert_eq!(
        first_calls.borrow().installed_sound_ids,
        vec![first_sound.debug_id()]
    );
    assert_eq!(
        second_calls.borrow().installed_sound_ids,
        vec![second_sound.debug_id()]
    );
    assert_eq!(first_playback.raw(), second_playback.raw());
    second_audio.stop(first_playback);
    assert!(second_calls.borrow().stopped_playback_ids.is_empty());
    first_audio.stop(first_playback);
    second_audio.stop(second_playback);
    assert_eq!(first_calls.borrow().stopped_playback_ids, vec![1]);
    assert_eq!(second_calls.borrow().stopped_playback_ids, vec![1]);
    Ok(())
}

#[test]
fn resource_ownership_wrong_owner_prepare_does_not_consume_install_queue() -> crate::Result<()> {
    let mut first_runtime = RuntimeBuilder::new()?;
    let mut assets = first_runtime.take_assets()?;
    let mut first_renderer = first_runtime.take_renderer(RendererConfig::default())?;
    let mut first_audio = first_runtime.take_audio(AudioConfig::default())?;
    let mut second_runtime = RuntimeBuilder::new()?;
    let mut second_renderer = second_runtime.take_renderer(RendererConfig::default())?;
    let mut second_audio = second_runtime.take_audio(AudioConfig::default())?;
    assets.prepare_renderer(&mut second_renderer)?;
    assets.prepare_audio(&mut second_audio)?;
    let channels = assets.load_channels().expect("load channels");
    let image = assets.load_image("sprite.png");
    let request = channels.requests.recv()?;
    channels.completions.send(crate::CompletedLoad {
        id: request.id,
        result: Ok(crate::LoadedAsset::Image(ImageData::rgba8(
            1,
            1,
            vec![255; 4],
        )?)),
    })?;
    assets.prepare()?;

    let error = assets
        .prepare_renderer(&mut second_renderer)
        .expect_err("foreign renderer");
    assert_foreign(&error, HandleKind::Image);
    let stale = error.downcast_ref::<StaleHandle>().expect("stale source");
    assert_eq!(stale.id, image.debug_id());
    assert_ne!(stale.id, first_renderer.owner().id().debug_fingerprint());
    assert_ne!(stale.id, second_renderer.owner().id().debug_fingerprint());
    assert!(error.to_string().contains("Assets"));
    assert!(error.to_string().contains("Renderer"));
    assert_eq!(
        first_renderer.image_status(image)?,
        ResourceStatus::Installing
    );
    assets.prepare_renderer(&mut first_renderer)?;
    assert_eq!(first_renderer.image_status(image)?, ResourceStatus::Ready);

    let font = assets.load_ttf("font.ttf");
    let request = channels.requests.recv()?;
    channels.completions.send(crate::CompletedLoad {
        id: request.id,
        result: Ok(crate::LoadedAsset::Font(crate::TtfFontData::from_bytes(
            include_bytes!("../../../examples/assets/kenney-fonts/Fonts/Kenney Future.ttf"),
        )?)),
    })?;
    assets.prepare()?;
    let error = assets
        .prepare_renderer(&mut second_renderer)
        .expect_err("foreign renderer with pending font");
    assert_foreign(&error, HandleKind::Font);
    assert_eq!(
        error
            .downcast_ref::<StaleHandle>()
            .expect("stale source")
            .id,
        font.debug_id()
    );
    assert_eq!(
        first_renderer.font_status(font)?,
        ResourceStatus::Installing
    );
    assets.prepare_renderer(&mut first_renderer)?;
    assert_eq!(first_renderer.font_status(font)?, ResourceStatus::Ready);

    let sound = assets.load_audio("cue.ogg");
    let request = channels.requests.recv()?;
    channels.completions.send(crate::CompletedLoad {
        id: request.id,
        result: Ok(crate::LoadedAsset::Sound(crate::SoundData::encoded(
            vec![1, 2, 3],
            "audio/ogg",
        )?)),
    })?;
    assets.prepare()?;
    let error = assets
        .prepare_audio(&mut second_audio)
        .expect_err("foreign audio");
    assert_foreign(&error, HandleKind::Sound);
    let stale = error.downcast_ref::<StaleHandle>().expect("stale source");
    assert_eq!(stale.id, sound.debug_id());
    assert!(error.to_string().contains("Assets"));
    assert!(error.to_string().contains("Audio"));
    assert_eq!(first_audio.sound_status(sound)?, ResourceStatus::Installing);
    assets.prepare_audio(&mut first_audio)?;
    assert_eq!(first_audio.sound_status(sound)?, ResourceStatus::Ready);
    Ok(())
}

#[test]
fn resource_ownership_steady_state_never_uses_weak_registry() -> crate::Result<()> {
    let mut runtime = RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let mut audio = runtime.take_audio(AudioConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    let sound = audio.create_sound(SoundPayload::Encoded {
        bytes: vec![1, 2, 3],
        mime: "audio/ogg",
    })?;

    reset_weak_lookup_count();
    let loading_image = assets.load_image("direct.png");
    assert_eq!(
        renderer.image_status(loading_image)?,
        ResourceStatus::Loading
    );
    assert_eq!(renderer.image_status(image)?, ResourceStatus::Ready);
    let _ = renderer.render_primitives();
    audio.play(sound, PlayParams::default())?;
    audio.prepare()?;
    let mut samples = [0; 8];
    audio.fill(&mut samples);
    assert_eq!(weak_lookup_count(), 0);
    Ok(())
}

#[test]
fn resource_ownership_graphics_reset_preserves_owner_identity() -> crate::Result<()> {
    let mut renderer = RuntimeBuilder::new()?.take_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
    host::refresh_renderer_backend_caps_for_reset(&mut renderer, Default::default())?;
    assert_eq!(renderer.image_status(image)?, ResourceStatus::Ready);
    Ok(())
}

#[test]
fn resource_ownership_registry_teardown_is_deterministic() -> crate::Result<()> {
    let baseline = registered_owner_count();
    for _ in 0..2_000 {
        let runtime = RuntimeBuilder::new()?;
        assert_eq!(registered_owner_count(), baseline + 1);
        drop(runtime);
        assert_eq!(registered_owner_count(), baseline);
    }
    Ok(())
}

#[test]
fn resource_ownership_paths_and_requests_are_isolated_per_runtime() -> crate::Result<()> {
    let mut first = RuntimeBuilder::new()?.take_assets()?;
    let mut second = RuntimeBuilder::new()?.take_assets()?;
    let first_channels = first.load_channels().expect("first channels");
    let second_channels = second.load_channels().expect("second channels");
    let first_image = first.load_image("shared.png");
    let second_image = second.load_image("shared.png");

    assert_ne!(first_image, second_image);
    assert_eq!(first_channels.requests.recv()?.kind, AssetKind::Image);
    assert_eq!(second_channels.requests.recv()?.kind, AssetKind::Image);
    Ok(())
}
