//! WebAudio backend for the browser host runner.
//!
//! This module adapts the framework `AudioBackend` seam to WebAudio. Browser
//! native handles stay private here; input only receives an unlock handle so
//! user gestures can resume the audio context.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use engine_core::{
    AudioBackend, BackendInstall, BackendPlay, BackendPlaybackId, BackendSoundId, PlayParams,
    SoundPayload,
};
use js_sys::Uint8Array;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{AudioBuffer, AudioBufferSourceNode, AudioContext, GainNode};

use crate::browser::js_error;
use crate::log_error;

pub(crate) struct WebAudioBackend {
    context: AudioContext,
    unlocked: Rc<Cell<bool>>,
    decode_completions: Rc<RefCell<Vec<WebAudioDecodeCompletion>>>,
    buffers: HashMap<u64, AudioBuffer>,
    playbacks: HashMap<u64, WebAudioPlayback>,
    next_playback_id: u64,
}

impl WebAudioBackend {
    pub(crate) fn new() -> anyhow::Result<Self> {
        let context = AudioContext::new()
            .map_err(|error| js_error("failed to create Web Audio context", error))?;
        Ok(Self {
            context,
            unlocked: Rc::new(Cell::new(false)),
            decode_completions: Rc::new(RefCell::new(Vec::new())),
            buffers: HashMap::new(),
            playbacks: HashMap::new(),
            next_playback_id: 1,
        })
    }

    pub(crate) fn unlock_handle(&self) -> WebAudioUnlock {
        WebAudioUnlock {
            context: self.context.clone(),
            unlocked: Rc::clone(&self.unlocked),
        }
    }
}

impl AudioBackend for WebAudioBackend {
    fn install_sound(
        &mut self,
        sound_id: u64,
        payload: &SoundPayload,
    ) -> anyhow::Result<BackendInstall> {
        match payload {
            SoundPayload::Encoded { bytes, .. } => {
                let bytes = bytes.clone();
                let context = self.context.clone();
                let completions = Rc::clone(&self.decode_completions);
                spawn_local(async move {
                    let result = decode_web_audio_buffer(&context, &bytes).await;
                    completions
                        .borrow_mut()
                        .push(WebAudioDecodeCompletion { sound_id, result });
                });
                Ok(BackendInstall::Pending)
            }
            SoundPayload::Pcm(pcm) => {
                let buffer = create_audio_buffer(&self.context, pcm).map_err(|error| {
                    anyhow::anyhow!("failed to create Web Audio buffer: {error:?}")
                })?;
                self.buffers.insert(sound_id, buffer);
                Ok(BackendInstall::Ready(BackendSoundId::new(sound_id)))
            }
        }
    }

    fn poll_installs(&mut self) -> Vec<(u64, std::result::Result<BackendSoundId, String>)> {
        self.decode_completions
            .borrow_mut()
            .drain(..)
            .map(|completion| match completion.result {
                Ok(buffer) => {
                    self.buffers.insert(completion.sound_id, buffer);
                    (
                        completion.sound_id,
                        Ok(BackendSoundId::new(completion.sound_id)),
                    )
                }
                Err(error) => {
                    log_error(&format!(
                        "failed to decode Web Audio sound #{}: {error}",
                        completion.sound_id
                    ));
                    (completion.sound_id, Err(error))
                }
            })
            .collect()
    }

    fn play(&mut self, sound: BackendSoundId, params: &PlayParams) -> anyhow::Result<BackendPlay> {
        if !self.unlocked.get() {
            return Ok(BackendPlay::Suppressed);
        }

        let buffer = self
            .buffers
            .get(&sound.raw())
            .ok_or_else(|| anyhow::anyhow!("Web Audio buffer {} is not installed", sound.raw()))?;
        let source = self
            .context
            .create_buffer_source()
            .map_err(|error| js_error("failed to create Web Audio source", error))?;
        source.set_buffer(Some(buffer));
        source.set_loop(params.looping);
        source.playback_rate().set_value(params.pitch.max(0.01));

        let gain = self
            .context
            .create_gain()
            .map_err(|error| js_error("failed to create Web Audio gain", error))?;
        gain.gain().set_value(params.volume.max(0.0));
        source
            .connect_with_audio_node(&gain)
            .map_err(|error| js_error("failed to connect Web Audio source", error))?;
        gain.connect_with_audio_node(&self.context.destination())
            .map_err(|error| js_error("failed to connect Web Audio gain", error))?;
        source
            .start()
            .map_err(|error| js_error("failed to start Web Audio source", error))?;

        let id = self.next_playback_id;
        self.next_playback_id += 1;
        self.playbacks.insert(id, WebAudioPlayback { source, gain });
        Ok(BackendPlay::Started(BackendPlaybackId::new(id)))
    }

    fn stop(&mut self, playback: BackendPlaybackId) {
        if let Some(playback) = self.playbacks.remove(&playback.raw()) {
            #[allow(deprecated)]
            let _ = playback.source.stop_with_when(0.0);
        }
    }

    fn set_params(
        &mut self,
        playback: BackendPlaybackId,
        params: &PlayParams,
    ) -> anyhow::Result<()> {
        if let Some(playback) = self.playbacks.get(&playback.raw()) {
            playback.gain.gain().set_value(params.volume.max(0.0));
            playback.source.set_loop(params.looping);
            playback
                .source
                .playback_rate()
                .set_value(params.pitch.max(0.01));
        }
        Ok(())
    }
}

struct WebAudioPlayback {
    source: AudioBufferSourceNode,
    gain: GainNode,
}

struct WebAudioDecodeCompletion {
    sound_id: u64,
    result: std::result::Result<AudioBuffer, String>,
}

#[derive(Clone)]
pub(crate) struct WebAudioUnlock {
    context: AudioContext,
    unlocked: Rc<Cell<bool>>,
}

impl WebAudioUnlock {
    pub(crate) fn resume(&self) {
        if self.unlocked.get() {
            return;
        }
        let context = self.context.clone();
        let unlocked = Rc::clone(&self.unlocked);
        spawn_local(async move {
            match context.resume() {
                Ok(promise) => match JsFuture::from(promise).await {
                    Ok(_) => unlocked.set(true),
                    Err(error) => log_error(&format!("failed to resume Web Audio: {error:?}")),
                },
                Err(error) => log_error(&format!("failed to request Web Audio resume: {error:?}")),
            }
        });
    }
}

async fn decode_web_audio_buffer(
    context: &AudioContext,
    bytes: &[u8],
) -> std::result::Result<AudioBuffer, String> {
    let array = Uint8Array::new_with_length(bytes.len() as u32);
    array.copy_from(bytes);
    let promise = context
        .decode_audio_data(&array.buffer())
        .map_err(|error| format!("decodeAudioData failed to start: {error:?}"))?;
    let decoded = JsFuture::from(promise)
        .await
        .map_err(|error| format!("decodeAudioData failed: {error:?}"))?;
    decoded
        .dyn_into::<AudioBuffer>()
        .map_err(|_| "decodeAudioData returned a non-AudioBuffer value".to_string())
}

fn create_audio_buffer(
    context: &AudioContext,
    pcm: &engine_core::DecodedPcm,
) -> std::result::Result<AudioBuffer, wasm_bindgen::JsValue> {
    let frames = pcm.samples.len() / pcm.channels as usize;
    let buffer =
        context.create_buffer(pcm.channels as u32, frames as u32, pcm.sample_rate as f32)?;
    for channel in 0..pcm.channels as usize {
        let mut samples = Vec::with_capacity(frames);
        for frame in 0..frames {
            let sample =
                pcm.samples[frame * pcm.channels as usize + channel] as f32 / i16::MAX as f32;
            samples.push(sample);
        }
        buffer.copy_to_channel(&mut samples, channel as i32)?;
    }
    Ok(buffer)
}
