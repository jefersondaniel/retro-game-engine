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
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    AudioBuffer, AudioBufferSourceNode, AudioContext, Blob, BlobPropertyBag, GainNode,
    HtmlAudioElement, Url,
};

use crate::browser::js_error;
use crate::log_error;

const MAX_PENDING_DECODE_JOBS: usize = 8;
const MAX_PENDING_DECODE_BYTES: usize = 16 * 1024 * 1024;
const MAX_RESIDENT_DECODED_I16_BYTES: usize = 32 * 1024 * 1024;
const MAX_INSTALL_COMPLETIONS_PER_PREPARE: usize = 8;
const MAX_PENDING_MEDIA_INSTALLS: usize = 8;
const MAX_STREAMED_SOUNDS: usize = 16;
const MAX_STREAMED_BLOB_BYTES: usize = 16 * 1024 * 1024;
const MEDIA_READY_STATE_HAVE_METADATA: u16 = 1;

pub(crate) struct WebAudioBackend {
    context: AudioContext,
    unlocked: Rc<Cell<bool>>,
    decode_completions: Rc<RefCell<Vec<WebAudioDecodeCompletion>>>,
    pending_decodes: HashMap<u64, usize>,
    pending_decode_bytes: usize,
    pending_media_installs: HashMap<u64, PendingMediaInstall>,
    resident_decoded_i16_bytes: usize,
    streamed_sounds: usize,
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
            pending_decodes: HashMap::new(),
            pending_decode_bytes: 0,
            pending_media_installs: HashMap::new(),
            resident_decoded_i16_bytes: 0,
            streamed_sounds: 0,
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
        configure_source_looping(&source, buffer.duration(), params)?;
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
        self.playbacks.insert(
            id,
            WebAudioPlayback::Buffer {
                source,
                gain,
                loop_region: params.loop_region,
            },
        );
        Ok(BackendPlay::Started(BackendPlaybackId::new(id)))
    }

    fn play_streamed_url(&mut self, url: &str, params: &PlayParams) -> anyhow::Result<BackendPlay> {
        let element = HtmlAudioElement::new_with_src(url)
            .map_err(|error| js_error("failed to create streamed audio element", error))?;
        element.set_preload("auto");
        if params.loop_region.is_some() {
            log_warning(
                "wasm streamed audio ignores loop regions; falling back to whole-file looping",
            );
        }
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

    fn reserve_pending_decode(
        &mut self,
        sound_id: u64,
        bytes: usize,
        mime: &'static str,
    ) -> anyhow::Result<()> {
        self.release_pending_decode(sound_id);
        if self.pending_decodes.len() >= MAX_PENDING_DECODE_JOBS {
            anyhow::bail!(
                "WebAudio resident decode queue is full for sound #{sound_id} ({mime}); max pending jobs: {MAX_PENDING_DECODE_JOBS}"
            );
        }
        let pending_bytes = checked_resource_total(
            self.pending_decode_bytes,
            bytes,
            MAX_PENDING_DECODE_BYTES,
            "WebAudio pending encoded decode bytes",
        )
        .map_err(|error| anyhow::anyhow!("{error} for sound #{sound_id} ({mime})"))?;
        self.pending_decodes.insert(sound_id, bytes);
        self.pending_decode_bytes = pending_bytes;
        Ok(())
    }

    fn release_pending_decode(&mut self, sound_id: u64) {
        if let Some(bytes) = self.pending_decodes.remove(&sound_id) {
            self.pending_decode_bytes = self.pending_decode_bytes.saturating_sub(bytes);
        }
    }

    fn reserve_resident_bytes(&mut self, sound_id: u64, bytes: usize) -> anyhow::Result<()> {
        self.resident_decoded_i16_bytes = checked_resource_total(
            self.resident_decoded_i16_bytes,
            bytes,
            MAX_RESIDENT_DECODED_I16_BYTES,
            "WebAudio decoded resident sound bytes",
        )
        .map_err(|error| anyhow::anyhow!("{error} for sound #{sound_id}"))?;
        Ok(())
    }

    fn insert_buffer_sound(
        &mut self,
        sound_id: u64,
        buffer: AudioBuffer,
        i16_bytes: usize,
    ) -> anyhow::Result<()> {
        self.remove_installed_sound(sound_id);
        self.reserve_resident_bytes(sound_id, i16_bytes)?;
        self.sounds
            .insert(sound_id, WebAudioSound::Buffer { buffer, i16_bytes });
        Ok(())
    }

    fn begin_media_install(
        &mut self,
        sound_id: u64,
        source: &StreamedAudioSource,
        mime: &'static str,
    ) -> anyhow::Result<()> {
        self.remove_installed_sound(sound_id);
        self.pending_media_installs.remove(&sound_id);
        if self.pending_media_installs.len() >= MAX_PENDING_MEDIA_INSTALLS {
            anyhow::bail!(
                "WebAudio streamed media install queue is full for sound #{sound_id} ({mime}); max pending installs: {MAX_PENDING_MEDIA_INSTALLS}"
            );
        }
        if self.streamed_sounds + self.pending_media_installs.len() >= MAX_STREAMED_SOUNDS {
            anyhow::bail!(
                "WebAudio streamed sound budget is full for sound #{sound_id} ({mime}); max streamed sounds: {MAX_STREAMED_SOUNDS}"
            );
        }
        let streamed = create_streamed_sound(source, mime)?;
        let element = HtmlAudioElement::new_with_src(&streamed.url)
            .map_err(|error| js_error("failed to create streamed audio preload element", error))?;
        element.set_preload("auto");
        element.load();
        self.pending_media_installs.insert(
            sound_id,
            PendingMediaInstall {
                sound: streamed,
                element,
                mime,
            },
        );
        Ok(())
    }

    fn poll_media_installs(
        &mut self,
        capacity: usize,
    ) -> Vec<(u64, std::result::Result<BackendSoundId, String>)> {
        if capacity == 0 || self.pending_media_installs.is_empty() {
            return Vec::new();
        }

        let completed = self
            .pending_media_installs
            .iter()
            .filter_map(|(&sound_id, pending)| pending.result(sound_id))
            .take(capacity)
            .collect::<Vec<_>>();
        let mut results = Vec::with_capacity(completed.len());
        for (sound_id, result) in completed {
            let Some(pending) = self.pending_media_installs.remove(&sound_id) else {
                continue;
            };
            match result {
                Ok(()) => {
                    self.streamed_sounds += 1;
                    self.sounds
                        .insert(sound_id, WebAudioSound::Streamed(pending.sound));
                    results.push((sound_id, Ok(BackendSoundId::new(sound_id))));
                }
                Err(error) => {
                    drop(pending);
                    log_error(&format!(
                        "failed to install streamed audio #{sound_id}: {error}"
                    ));
                    results.push((sound_id, Err(error)));
                }
            }
        }
        results
    }

    fn remove_installed_sound(&mut self, sound_id: u64) {
        if let Some(sound) = self.sounds.remove(&sound_id) {
            self.release_sound_resources(&sound);
        }
    }

    fn release_sound_resources(&mut self, sound: &WebAudioSound) {
        match sound {
            WebAudioSound::Buffer { i16_bytes, .. } => {
                self.resident_decoded_i16_bytes =
                    self.resident_decoded_i16_bytes.saturating_sub(*i16_bytes);
            }
            WebAudioSound::Streamed(_) => {
                self.streamed_sounds = self.streamed_sounds.saturating_sub(1);
            }
        }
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
            SoundPayload::Encoded { bytes, mime } => {
                self.reserve_pending_decode(sound_id, bytes.len(), mime)?;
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
                let i16_bytes = pcm_i16_bytes(pcm);
                let buffer = create_audio_buffer(&self.context, pcm).map_err(|error| {
                    anyhow::anyhow!("failed to create Web Audio buffer: {error:?}")
                })?;
                self.insert_buffer_sound(sound_id, buffer, i16_bytes)?;
                Ok(BackendInstall::Ready(BackendSoundId::new(sound_id)))
            }
            SoundPayload::Streamed { source, mime } => {
                self.begin_media_install(sound_id, source, mime)?;
                Ok(BackendInstall::Pending)
            }
        }
    }

    fn poll_installs(&mut self) -> Vec<(u64, std::result::Result<BackendSoundId, String>)> {
        let decode_completions = {
            let mut completions = self.decode_completions.borrow_mut();
            let count = completions.len().min(MAX_INSTALL_COMPLETIONS_PER_PREPARE);
            completions.drain(0..count).collect::<Vec<_>>()
        };
        let mut results = Vec::with_capacity(decode_completions.len());
        for completion in decode_completions {
            self.release_pending_decode(completion.sound_id);
            results.push(match completion.result {
                Ok(buffer) => {
                    if self.cancelled_sounds.remove(&completion.sound_id) {
                        (completion.sound_id, Err("sound was unloaded".to_string()))
                    } else {
                        let i16_bytes = audio_buffer_i16_bytes(&buffer);
                        match self.insert_buffer_sound(completion.sound_id, buffer, i16_bytes) {
                            Ok(()) => (
                                completion.sound_id,
                                Ok(BackendSoundId::new(completion.sound_id)),
                            ),
                            Err(error) => (completion.sound_id, Err(error.to_string())),
                        }
                    }
                }
                Err(error) => {
                    log_error(&format!(
                        "failed to decode Web Audio sound #{}: {error}",
                        completion.sound_id
                    ));
                    (completion.sound_id, Err(error))
                }
            });
        }
        let remaining_capacity = MAX_INSTALL_COMPLETIONS_PER_PREPARE.saturating_sub(results.len());
        results.extend(self.poll_media_installs(remaining_capacity));
        results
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
            WebAudioSound::Buffer { buffer, .. } => {
                let buffer = buffer.clone();
                self.play_buffer(&buffer, params)
            }
            WebAudioSound::Streamed(streamed) => {
                let url = streamed.url.clone();
                self.play_streamed_url(&url, params)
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
                WebAudioPlayback::Buffer {
                    source,
                    gain,
                    loop_region,
                } => {
                    gain.gain().set_value(params.volume.max(0.0));
                    if loop_region.is_none() {
                        source.set_loop(params.looping);
                    }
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
        self.remove_installed_sound(sound.raw());
        self.pending_media_installs.remove(&sound.raw());
        self.release_pending_decode(sound.raw());
        self.cancelled_sounds.insert(sound.raw());
    }
}

enum WebAudioSound {
    Buffer {
        buffer: AudioBuffer,
        i16_bytes: usize,
    },
    Streamed(WebStreamedSound),
}

struct WebStreamedSound {
    url: String,
    object_url: Option<String>,
}

struct PendingMediaInstall {
    sound: WebStreamedSound,
    element: HtmlAudioElement,
    mime: &'static str,
}

impl PendingMediaInstall {
    fn result(&self, sound_id: u64) -> Option<(u64, std::result::Result<(), String>)> {
        if let Some(error) = self.element.error() {
            return Some((
                sound_id,
                Err(format!(
                    "streamed media decode/load failed for sound #{sound_id} ({}): media error code {}",
                    self.mime,
                    error.code()
                )),
            ));
        }
        (self.element.ready_state() >= MEDIA_READY_STATE_HAVE_METADATA)
            .then_some((sound_id, Ok(())))
    }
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
        loop_region: Option<engine_core::LoopRegion>,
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

fn pcm_i16_bytes(pcm: &engine_core::DecodedPcm) -> usize {
    pcm.samples.len().saturating_mul(std::mem::size_of::<i16>())
}

fn audio_buffer_i16_bytes(buffer: &AudioBuffer) -> usize {
    buffer.length().saturating_mul(buffer.number_of_channels()) as usize
        * std::mem::size_of::<i16>()
}

fn configure_source_looping(
    source: &AudioBufferSourceNode,
    duration_seconds: f64,
    params: &PlayParams,
) -> anyhow::Result<()> {
    let Some(region) = params.loop_region else {
        source.set_loop(params.looping);
        return Ok(());
    };

    let (start, end) = validate_loop_region_duration(region, duration_seconds)?;

    source.set_loop(true);
    source.set_loop_start(start);
    source.set_loop_end(end);
    Ok(())
}

fn validate_loop_region_duration(
    region: engine_core::LoopRegion,
    duration_seconds: f64,
) -> anyhow::Result<(f64, f64)> {
    let start = region.start_seconds() as f64;
    let end = region.end_seconds() as f64;
    if start >= duration_seconds || end > duration_seconds {
        anyhow::bail!(
            "loop region {:.3}..{:.3}s exceeds resident sound duration {:.3}s",
            start,
            end,
            duration_seconds
        );
    }
    Ok((start, end))
}

fn create_streamed_sound(
    source: &StreamedAudioSource,
    mime: &'static str,
) -> anyhow::Result<WebStreamedSound> {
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
    Ok(streamed)
}

fn log_warning(message: &str) {
    web_sys::console::warn_1(&JsValue::from_str(message));
}

fn create_blob_url(bytes: &[u8], mime: &'static str) -> anyhow::Result<String> {
    if bytes.len() > MAX_STREAMED_BLOB_BYTES {
        anyhow::bail!(
            "streamed audio Blob source ({mime}) is {} bytes, exceeding the {} byte budget",
            bytes.len(),
            MAX_STREAMED_BLOB_BYTES
        );
    }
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

fn checked_resource_total(
    current: usize,
    additional: usize,
    max: usize,
    label: &str,
) -> std::result::Result<usize, String> {
    let total = current
        .checked_add(additional)
        .ok_or_else(|| format!("{label} overflowed while adding {additional} bytes"))?;
    if total > max {
        return Err(format!(
            "{label} would exceed budget: current {current} + requested {additional} > max {max}"
        ));
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_resource_total_accepts_within_budget() {
        assert_eq!(checked_resource_total(10, 5, 20, "bytes").unwrap(), 15);
    }

    #[test]
    fn checked_resource_total_rejects_over_budget() {
        let error = checked_resource_total(10, 11, 20, "bytes").unwrap_err();
        assert!(error.contains("would exceed budget"));
    }

    #[test]
    fn checked_resource_total_rejects_overflow() {
        let error = checked_resource_total(usize::MAX, 1, usize::MAX, "bytes").unwrap_err();
        assert!(error.contains("overflowed"));
    }

    #[test]
    fn validates_loop_region_against_resident_duration() {
        let region = engine_core::LoopRegion::seconds(0.05..0.24).unwrap();
        assert_eq!(
            validate_loop_region_duration(region, 0.277).unwrap(),
            (0.05000000074505806, 0.23999999463558197)
        );

        let start_past_duration = engine_core::LoopRegion::seconds(0.3..0.4).unwrap();
        let error = validate_loop_region_duration(start_past_duration, 0.277).unwrap_err();
        assert!(error
            .to_string()
            .contains("exceeds resident sound duration"));

        let end_past_duration = engine_core::LoopRegion::seconds(0.05..0.4).unwrap();
        let error = validate_loop_region_duration(end_past_duration, 0.277).unwrap_err();
        assert!(error
            .to_string()
            .contains("exceeds resident sound duration"));
    }
}
