//! Audio-sidecar ownership and backend-object lifecycle regressions.
//!
//! Backend sound IDs must remain inside one `Audio` facade while pure sound
//! payload/readiness state stays in the shared resource store. These tests cover
//! synchronous and asynchronous installation, generation reuse, and facade drop.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;

#[derive(Default)]
struct AsyncBackendCalls {
    requested_sound_ids: Vec<u64>,
    cancelled_sound_ids: Vec<u64>,
    completions: Vec<(u64, std::result::Result<BackendSoundId, String>)>,
    played_sound_ids: Vec<u64>,
    dropped_sound_ids: Vec<u64>,
}

struct AsyncBackend {
    calls: Rc<RefCell<AsyncBackendCalls>>,
}

impl AudioBackend for AsyncBackend {
    fn playback_start_gate(&self) -> BackendStartGate {
        BackendStartGate::Open
    }

    fn install_sound(
        &mut self,
        sound_id: u64,
        _payload: &SoundPayload,
    ) -> crate::Result<BackendInstall> {
        self.calls.borrow_mut().requested_sound_ids.push(sound_id);
        Ok(BackendInstall::Pending)
    }

    fn poll_installs(&mut self) -> Vec<(u64, std::result::Result<BackendSoundId, String>)> {
        std::mem::take(&mut self.calls.borrow_mut().completions)
    }

    fn cancel_sound_install(&mut self, sound_id: u64) {
        self.calls.borrow_mut().cancelled_sound_ids.push(sound_id);
    }

    fn play(&mut self, sound: BackendSoundId, _params: &PlayParams) -> crate::Result<BackendPlay> {
        self.calls.borrow_mut().played_sound_ids.push(sound.raw());
        Ok(BackendPlay::Started(BackendPlaybackId::new(1)))
    }

    fn stop(&mut self, _playback: BackendPlaybackId) {}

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

#[test]
fn asynchronous_backend_ids_stay_in_audio_sidecars_across_unload_and_reuse() -> crate::Result<()> {
    let calls = Rc::new(RefCell::new(AsyncBackendCalls::default()));
    let mut runtime = RuntimeBuilder::new()?;
    let mut audio = runtime.take_audio_with_backend(
        AudioConfig::default(),
        Box::new(AsyncBackend {
            calls: Rc::clone(&calls),
        }),
    )?;

    let stale = audio.create_sound(SoundPayload::Encoded {
        bytes: vec![1],
        mime: "audio/ogg",
    })?;
    assert_eq!(audio.sound_status(stale)?, ResourceStatus::Loading);
    audio.unload_sound(stale)?;
    assert_eq!(calls.borrow().cancelled_sound_ids, vec![stale.debug_id()]);

    let replacement = audio.create_sound(SoundPayload::Encoded {
        bytes: vec![2],
        mime: "audio/ogg",
    })?;
    assert_ne!(stale.debug_id(), replacement.debug_id());
    calls.borrow_mut().completions.extend([
        (stale.debug_id(), Ok(BackendSoundId::new(41))),
        (replacement.debug_id(), Ok(BackendSoundId::new(42))),
    ]);

    audio.prepare()?;
    assert_eq!(audio.sound_status(replacement)?, ResourceStatus::Ready);
    assert!(audio.play(stale, PlayParams::default()).is_err());
    audio.play(replacement, PlayParams::default())?;
    assert_eq!(calls.borrow().played_sound_ids, vec![42]);
    assert_eq!(calls.borrow().dropped_sound_ids, vec![41]);

    audio.unload_sound(replacement)?;
    assert_eq!(calls.borrow().dropped_sound_ids, vec![41, 42]);
    Ok(())
}

#[test]
fn dropping_audio_cancels_pending_installs() -> crate::Result<()> {
    let calls = Rc::new(RefCell::new(AsyncBackendCalls::default()));
    let mut runtime = RuntimeBuilder::new()?;
    let mut audio = runtime.take_audio_with_backend(
        AudioConfig::default(),
        Box::new(AsyncBackend {
            calls: Rc::clone(&calls),
        }),
    )?;
    let pending = audio.create_sound(SoundPayload::Encoded {
        bytes: vec![1],
        mime: "audio/ogg",
    })?;

    drop(audio);

    assert_eq!(calls.borrow().cancelled_sound_ids, vec![pending.debug_id()]);
    assert!(calls.borrow().dropped_sound_ids.is_empty());
    Ok(())
}

#[test]
fn dropping_audio_retires_sync_sidecars_without_dropping_shared_resources() -> crate::Result<()> {
    let calls = Rc::new(RefCell::new(BackendCalls::default()));
    let mut runtime = RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let mut audio = runtime.take_audio_with_backend(
        AudioConfig::default(),
        Box::new(FixedLocalIdBackend {
            calls: Rc::clone(&calls),
        }),
    )?;
    let image = renderer.create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
    audio.create_sound(SoundPayload::Encoded {
        bytes: vec![1],
        mime: "audio/ogg",
    })?;

    drop(audio);
    assert_eq!(calls.borrow().dropped_sound_ids, vec![1]);
    assert_eq!(renderer.image_status(image)?, ResourceStatus::Ready);

    let pending = assets.load_image("still-shared.png");
    assert_eq!(renderer.image_status(pending)?, ResourceStatus::Loading);
    Ok(())
}
