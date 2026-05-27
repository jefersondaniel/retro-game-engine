//! WebAudio backend for the browser host runner.
//!
//! This module adapts the framework `AudioBackend` seam to browser audio.
//! Resident sounds use WebAudio buffers. Streamed sounds use media elements so
//! path-backed MP3 music can play without `decodeAudioData` whole-file decode,
//! while buffer-backed sources can use temporary Blob URLs.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use engine_core::{
    AudioBackend, BackendInstall, BackendPlay, BackendPlaybackId, BackendSoundId, PlayParams,
    SoundPayload, StreamedAudioSource,
};
use js_sys::{Array, Uint8Array};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    AudioBuffer, AudioBufferSourceNode, AudioContext, Blob, BlobPropertyBag, GainNode,
    HtmlAudioElement, Url,
};

use crate::browser::js_error;
use crate::log_error;

pub(crate) struct WebAudioBackend {
    context: AudioContext,
    unlocked: Rc<Cell<bool>>,
    decode_completions: Rc<RefCell<Vec<WebAudioDecodeCompletion>>>,
    sounds: HashMap<u64, WebAudioSound>,
    cancelled_sounds: HashSet<u64>,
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
            sounds: HashMap::new(),
            cancelled_sounds: HashSet::new(),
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

    fn play_buffer(
        &mut self,
        buffer: &AudioBuffer,
        params: &PlayParams,
    ) -> anyhow::Result<BackendPlay> {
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
        self.playbacks
            .insert(id, WebAudioPlayback::Buffer { source, gain });
        Ok(BackendPlay::Started(BackendPlaybackId::new(id)))
    }

    fn play_streamed(
        &mut self,
        streamed: &WebStreamedSound,
        params: &PlayParams,
    ) -> anyhow::Result<BackendPlay> {
        let element = HtmlAudioElement::new_with_src(&streamed.url)
            .map_err(|error| js_error("failed to create streamed audio element", error))?;
        element.set_preload("auto");
        element.set_loop(params.looping);
        element.set_volume(params.volume.max(0.0) as f64);
        let _ = element
            .play()
            .map_err(|error| js_error("failed to start streamed audio", error))?;

        let id = self.next_playback_id;
        self.next_playback_id += 1;
        self.playbacks
            .insert(id, WebAudioPlayback::Media { element });
        Ok(BackendPlay::Started(BackendPlaybackId::new(id)))
    }
}

impl AudioBackend for WebAudioBackend {
    fn install_sound(
        &mut self,
        sound_id: u64,
        payload: &SoundPayload,
    ) -> anyhow::Result<BackendInstall> {
        self.cancelled_sounds.remove(&sound_id);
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
                self.sounds.insert(sound_id, WebAudioSound::Buffer(buffer));
                Ok(BackendInstall::Ready(BackendSoundId::new(sound_id)))
            }
            SoundPayload::Streamed { source, mime } => {
                let sound = create_streamed_sound(source, mime)?;
                self.sounds.insert(sound_id, sound);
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
                    if self.cancelled_sounds.remove(&completion.sound_id) {
                        return (completion.sound_id, Err("sound was unloaded".to_string()));
                    }
                    self.sounds
                        .insert(completion.sound_id, WebAudioSound::Buffer(buffer));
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

        let sound = self
            .sounds
            .get(&sound.raw())
            .ok_or_else(|| anyhow::anyhow!("Web Audio sound {} is not installed", sound.raw()))?;
        match sound {
            WebAudioSound::Buffer(buffer) => {
                let buffer = buffer.clone();
                self.play_buffer(&buffer, params)
            }
            WebAudioSound::Streamed(streamed) => {
                let streamed = streamed.clone();
                self.play_streamed(&streamed, params)
            }
        }
    }

    fn stop(&mut self, playback: BackendPlaybackId) {
        if let Some(playback) = self.playbacks.remove(&playback.raw()) {
            match playback {
                WebAudioPlayback::Buffer { source, .. } => {
                    #[allow(deprecated)]
                    let _ = source.stop_with_when(0.0);
                }
                WebAudioPlayback::Media { element } => {
                    let _ = element.pause();
                    element.set_current_time(0.0);
                }
            }
        }
    }

    fn set_params(
        &mut self,
        playback: BackendPlaybackId,
        params: &PlayParams,
    ) -> anyhow::Result<()> {
        if let Some(playback) = self.playbacks.get(&playback.raw()) {
            match playback {
                WebAudioPlayback::Buffer { source, gain } => {
                    gain.gain().set_value(params.volume.max(0.0));
                    source.set_loop(params.looping);
                    source.playback_rate().set_value(params.pitch.max(0.01));
                }
                WebAudioPlayback::Media { element } => {
                    element.set_volume(params.volume.max(0.0) as f64);
                    element.set_loop(params.looping);
                }
            }
        }
        Ok(())
    }

    fn drop_sound(&mut self, sound: BackendSoundId) {
        self.sounds.remove(&sound.raw());
        self.cancelled_sounds.insert(sound.raw());
    }
}

enum WebAudioSound {
    Buffer(AudioBuffer),
    Streamed(WebStreamedSound),
}

#[derive(Clone)]
struct WebStreamedSound {
    url: String,
    object_url: Option<String>,
}

impl Drop for WebStreamedSound {
    fn drop(&mut self) {
        if let Some(url) = &self.object_url {
            if let Err(error) = Url::revoke_object_url(url) {
                log_error(&format!(
                    "failed to revoke streamed audio Blob URL: {error:?}"
                ));
            }
        }
    }
}

enum WebAudioPlayback {
    Buffer {
        source: AudioBufferSourceNode,
        gain: GainNode,
    },
    Media {
        element: HtmlAudioElement,
    },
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

fn create_streamed_sound(
    source: &StreamedAudioSource,
    mime: &'static str,
) -> anyhow::Result<WebAudioSound> {
    let streamed = match source {
        StreamedAudioSource::Url(url) => WebStreamedSound {
            url: url.clone(),
            object_url: None,
        },
        StreamedAudioSource::Bytes(bytes) => {
            let url = create_blob_url(bytes, mime)?;
            WebStreamedSound {
                url: url.clone(),
                object_url: Some(url),
            }
        }
    };
    Ok(WebAudioSound::Streamed(streamed))
}

fn create_blob_url(bytes: &[u8], mime: &'static str) -> anyhow::Result<String> {
    let array = Uint8Array::new_with_length(bytes.len() as u32);
    array.copy_from(bytes);
    let parts = Array::new();
    parts.push(&array);
    let options = BlobPropertyBag::new();
    options.set_type(mime);
    let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &options)
        .map_err(|error| js_error("failed to create streamed audio Blob", error))?;
    Url::create_object_url_with_blob(&blob)
        .map_err(|error| js_error("failed to create streamed audio Blob URL", error))
}
