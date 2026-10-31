//! WebAudio backend for the browser host runner.
//!
//! This module adapts the framework `AudioBackend` seam to browser audio.
//! Resident sounds use WebAudio buffers. Streamed sounds use media elements so
//! long MP3 and OGG music can play without `decodeAudioData` whole-file decode,
//! while buffer-backed sources can use temporary Blob URLs.
//!
//! Loop regions in sample frames count at the rate a sound was encoded at.
//! `decodeAudioData` resamples to the context rate, so encoded and streamed
//! sounds keep the source rate their headers report
//! (`engine_core::encoded_audio_sample_rate`). Streamed voices follow their
//! loop region once per frame from `poll_playback_events`.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use engine_core::encoded_audio_sample_rate;
use engine_core::{
    AudioBackend, BackendInstall, BackendPlay, BackendPlaybackEvent, BackendPlaybackId,
    BackendResume, BackendSoundId, BackendStartGate, PlayParams, SoundPayload, StreamedAudioSource,
};
use js_sys::{Array, Uint8Array};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{AudioBuffer, AudioContext, Blob, BlobPropertyBag, HtmlAudioElement, Url};

use crate::browser::js_error;
use crate::diagnostics::Diagnostics;

mod decode;
mod pcm_stream;
mod playback;
mod transport_math;
mod unlock;

use decode::{run_decode_task, DecodeCompletion, PendingDecodeJobs};
use pcm_stream::{PcmPlayback, WebPcmStream};
use playback::{WebAudioPlayback, WebAudioPlaybackCompletion};
pub(crate) use unlock::WebAudioUnlock;

const MAX_PENDING_DECODE_JOBS: usize = 8;
const MAX_PENDING_DECODE_BYTES: usize = 16 * 1024 * 1024;
const MAX_RESIDENT_DECODED_I16_BYTES: usize = 32 * 1024 * 1024;
const MAX_INSTALL_COMPLETIONS_PER_PREPARE: usize = 8;
const MAX_PLAYBACK_EVENTS_PER_PREPARE: usize = 8;
const MAX_PENDING_MEDIA_INSTALLS: usize = 8;
const MAX_STREAMED_SOUNDS: usize = 16;
const MAX_STREAMED_BLOB_BYTES: usize = 16 * 1024 * 1024;
const MEDIA_READY_STATE_HAVE_METADATA: u16 = 1;

pub(crate) struct WebAudioBackend {
    context: AudioContext,
    unlock: WebAudioUnlock,
    diagnostics: Diagnostics,
    pending_decodes: Rc<RefCell<PendingDecodeJobs<AudioBuffer>>>,
    /// Source sample rates of encoded sounds still decoding.
    pending_source_rates: HashMap<u64, u32>,
    pending_media_installs: HashMap<u64, PendingMediaInstall>,
    resident_decoded_i16_bytes: usize,
    streamed_sounds: usize,
    sounds: HashMap<u64, WebAudioSound>,
    playbacks: HashMap<u64, WebAudioPlayback>,
    playback_completions: Rc<RefCell<VecDeque<WebAudioPlaybackCompletion>>>,
    next_playback_id: u64,
    /// Reused while copying PCM stream samples into Web Audio buffers.
    pcm_scratch: Vec<f32>,
}

impl WebAudioBackend {
    pub(crate) fn new(diagnostics: Diagnostics) -> anyhow::Result<Self> {
        let context = AudioContext::new()
            .map_err(|error| js_error("failed to create Web Audio context", error))?;
        let unlock = WebAudioUnlock::new(context.clone(), diagnostics.clone());
        Ok(Self {
            context,
            unlock,
            diagnostics,
            pending_decodes: Rc::new(RefCell::new(PendingDecodeJobs::new(
                MAX_PENDING_DECODE_JOBS,
                MAX_PENDING_DECODE_BYTES,
            ))),
            pending_source_rates: HashMap::new(),
            pending_media_installs: HashMap::new(),
            resident_decoded_i16_bytes: 0,
            streamed_sounds: 0,
            sounds: HashMap::new(),
            playbacks: HashMap::new(),
            playback_completions: Rc::new(RefCell::new(VecDeque::new())),
            next_playback_id: 1,
            pcm_scratch: Vec::new(),
        })
    }

    pub(crate) fn unlock_handle(&self) -> WebAudioUnlock {
        self.unlock.clone()
    }

    fn play_buffer(
        &mut self,
        buffer: &AudioBuffer,
        source_rate: u32,
        params: &PlayParams,
    ) -> anyhow::Result<BackendPlay> {
        let id = self.next_playback_id;
        self.next_playback_id += 1;
        let backend_playback = BackendPlaybackId::new(id);
        let playback = WebAudioPlayback::buffer(
            backend_playback,
            self.context.clone(),
            buffer.clone(),
            source_rate,
            params,
            Rc::clone(&self.playback_completions),
        )?;
        self.playbacks.insert(id, playback);
        Ok(BackendPlay::Started(backend_playback))
    }

    fn play_streamed_url(
        &mut self,
        url: &str,
        source_rate: Option<u32>,
        params: &PlayParams,
    ) -> anyhow::Result<BackendPlay> {
        let element = HtmlAudioElement::new_with_src(url)
            .map_err(|error| js_error("failed to create streamed audio element", error))?;
        element.set_preload("auto");
        let source_rate = source_rate.unwrap_or_else(|| {
            if params.loop_region.is_some() {
                self.diagnostics.streamed_loop_region_rate_unknown();
            }
            self.context.sample_rate() as u32
        });
        element.set_loop(params.looping);
        let promise = element
            .play()
            .map_err(|error| js_error("failed to start streamed audio", error))?;

        let id = self.next_playback_id;
        self.next_playback_id += 1;
        let playback = BackendPlaybackId::new(id);
        let completions = Rc::clone(&self.playback_completions);
        spawn_local(async move {
            if JsFuture::from(promise).await.is_err() {
                completions
                    .borrow_mut()
                    .push_back(WebAudioPlaybackCompletion::gated(
                        playback,
                        0,
                        BackendPlaybackEvent::Finished,
                    ));
            }
        });
        self.playbacks.insert(
            id,
            WebAudioPlayback::media(
                playback,
                &self.context,
                element,
                source_rate,
                params,
                Rc::clone(&self.playback_completions),
                self.diagnostics.clone(),
            )?,
        );
        Ok(BackendPlay::Started(BackendPlaybackId::new(id)))
    }

    fn reserve_pending_decode(
        &mut self,
        sound_id: u64,
        bytes: usize,
        mime: &'static str,
    ) -> anyhow::Result<()> {
        self.pending_decodes
            .borrow_mut()
            .reserve(sound_id, bytes)
            .map_err(|error| anyhow::anyhow!("{error} for sound #{sound_id} ({mime})"))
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
        source_rate: u32,
    ) -> anyhow::Result<()> {
        self.remove_installed_sound(sound_id);
        self.reserve_resident_bytes(sound_id, i16_bytes)?;
        self.sounds.insert(
            sound_id,
            WebAudioSound::Buffer {
                buffer,
                i16_bytes,
                source_rate,
            },
        );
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
        let streamed = create_streamed_sound(source, mime, self.diagnostics.clone())?;
        let element = HtmlAudioElement::new_with_src(&streamed.url)
            .map_err(|error| js_error("failed to create streamed audio preload element", error))?;
        element.set_preload("auto");
        element.load();
        self.pending_media_installs.insert(
            sound_id,
            PendingMediaInstall {
                sound: Some(streamed),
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
            let Some(mut pending) = self.pending_media_installs.remove(&sound_id) else {
                continue;
            };
            match result {
                Ok(()) => {
                    self.streamed_sounds += 1;
                    self.sounds.insert(
                        sound_id,
                        WebAudioSound::Streamed(
                            pending
                                .sound
                                .take()
                                .expect("pending media sound is present"),
                        ),
                    );
                    results.push((sound_id, Ok(BackendSoundId::new(sound_id))));
                }
                Err(error) => {
                    drop(pending);
                    self.diagnostics
                        .streamed_audio_install_failed(sound_id, &error);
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
            WebAudioSound::PcmStream(_) => {}
        }
    }
}

impl AudioBackend for WebAudioBackend {
    fn playback_start_gate(&self) -> BackendStartGate {
        self.unlock.playback_start_gate()
    }

    fn is_unlocked(&self) -> bool {
        self.unlock.is_unlocked()
    }

    fn install_sound(
        &mut self,
        sound_id: u64,
        payload: &SoundPayload,
    ) -> anyhow::Result<BackendInstall> {
        match payload {
            SoundPayload::Encoded { bytes, mime } => {
                self.reserve_pending_decode(sound_id, bytes.len(), mime)?;
                if let Some(rate) = encoded_audio_sample_rate(bytes, mime) {
                    self.pending_source_rates.insert(sound_id, rate);
                }
                let bytes = bytes.clone();
                let context = self.context.clone();
                let pending = Rc::clone(&self.pending_decodes);
                spawn_local(run_decode_task(pending, sound_id, move || async move {
                    decode_web_audio_buffer(&context, &bytes).await
                }));
                Ok(BackendInstall::Pending)
            }
            SoundPayload::Pcm(pcm) => {
                let i16_bytes = pcm_i16_bytes(pcm);
                let buffer = create_audio_buffer(&self.context, pcm).map_err(|error| {
                    anyhow::anyhow!("failed to create Web Audio buffer: {error:?}")
                })?;
                self.insert_buffer_sound(sound_id, buffer, i16_bytes, pcm.sample_rate)?;
                Ok(BackendInstall::Ready(BackendSoundId::new(sound_id)))
            }
            SoundPayload::Streamed { source, mime } => {
                self.begin_media_install(sound_id, source, mime)?;
                Ok(BackendInstall::Pending)
            }
            SoundPayload::PcmStream(config) => {
                self.remove_installed_sound(sound_id);
                self.sounds.insert(
                    sound_id,
                    WebAudioSound::PcmStream(WebPcmStream::new(*config)),
                );
                Ok(BackendInstall::Ready(BackendSoundId::new(sound_id)))
            }
        }
    }

    fn poll_installs(&mut self) -> Vec<(u64, std::result::Result<BackendSoundId, String>)> {
        let decode_completions = self
            .pending_decodes
            .borrow_mut()
            .take_completions(MAX_INSTALL_COMPLETIONS_PER_PREPARE);
        let mut results = Vec::with_capacity(decode_completions.len());
        for completion in decode_completions {
            results.push(match completion {
                DecodeCompletion::Ready {
                    sound_id,
                    value: buffer,
                } => {
                    let i16_bytes = audio_buffer_i16_bytes(&buffer);
                    let source_rate = self
                        .pending_source_rates
                        .remove(&sound_id)
                        .unwrap_or(buffer.sample_rate() as u32);
                    match self.insert_buffer_sound(sound_id, buffer, i16_bytes, source_rate) {
                        Ok(()) => (sound_id, Ok(BackendSoundId::new(sound_id))),
                        Err(error) => (sound_id, Err(error.to_string())),
                    }
                }
                DecodeCompletion::Failed { sound_id, error } => {
                    self.pending_source_rates.remove(&sound_id);
                    self.diagnostics.web_audio_decode_failed(sound_id, &error);
                    (sound_id, Err(error))
                }
                DecodeCompletion::Cancelled { sound_id } => {
                    self.pending_source_rates.remove(&sound_id);
                    (sound_id, Err("sound was unloaded".to_string()))
                }
            });
        }
        let remaining_capacity = MAX_INSTALL_COMPLETIONS_PER_PREPARE.saturating_sub(results.len());
        results.extend(self.poll_media_installs(remaining_capacity));
        results
    }

    fn cancel_sound_install(&mut self, sound_id: u64) {
        self.pending_decodes.borrow_mut().cancel(sound_id);
        self.pending_source_rates.remove(&sound_id);
        self.pending_media_installs.remove(&sound_id);
    }

    fn poll_playback_events(&mut self) -> Vec<(BackendPlaybackId, BackendPlaybackEvent)> {
        for playback in self.playbacks.values_mut() {
            playback.follow_loop_region();
            if let WebAudioPlayback::Pcm(playback) = playback {
                if let Some(WebAudioSound::PcmStream(stream)) =
                    self.sounds.get_mut(&playback.sound_id)
                {
                    if let Err(error) = playback.pump(stream, &mut self.pcm_scratch) {
                        self.diagnostics.pcm_stream_failed(&error);
                    }
                }
            }
        }
        let mut completions = self.playback_completions.borrow_mut();
        let mut events = Vec::with_capacity(completions.len().min(MAX_PLAYBACK_EVENTS_PER_PREPARE));
        for completion in
            (0..MAX_PLAYBACK_EVENTS_PER_PREPARE).filter_map(|_| completions.pop_front())
        {
            let raw = completion.playback.raw();
            let backend_playback = completion.playback;
            let event = self
                .playbacks
                .get_mut(&raw)
                .and_then(|playback| playback.resolve_completion(completion));
            if let Some(event) = event {
                if matches!(event, BackendPlaybackEvent::Finished) {
                    self.playbacks.remove(&raw);
                }
                events.push((backend_playback, event));
            }
        }
        events
    }

    fn play(&mut self, sound: BackendSoundId, params: &PlayParams) -> anyhow::Result<BackendPlay> {
        if !self.unlock.is_unlocked() {
            self.unlock.playback_start_gate();
            return Ok(BackendPlay::Suppressed);
        }

        let sound_id = sound.raw();
        let sound = self
            .sounds
            .get(&sound_id)
            .ok_or_else(|| anyhow::anyhow!("Web Audio sound {sound_id} is not installed"))?;
        match sound {
            WebAudioSound::Buffer {
                buffer,
                source_rate,
                ..
            } => {
                let (buffer, source_rate) = (buffer.clone(), *source_rate);
                self.play_buffer(&buffer, source_rate, params)
            }
            WebAudioSound::Streamed(streamed) => {
                let (url, source_rate) = (streamed.url.clone(), streamed.source_rate);
                self.play_streamed_url(&url, source_rate, params)
            }
            WebAudioSound::PcmStream(_) => {
                let id = self.next_playback_id;
                self.next_playback_id += 1;
                let playback = PcmPlayback::start(sound_id, self.context.clone(), params)?;
                self.playbacks.insert(id, WebAudioPlayback::Pcm(playback));
                Ok(BackendPlay::Started(BackendPlaybackId::new(id)))
            }
        }
    }

    fn stop(&mut self, playback: BackendPlaybackId) {
        if let Some(playback) = self.playbacks.remove(&playback.raw()) {
            playback.stop();
        }
    }

    fn pause(&mut self, playback: BackendPlaybackId) -> anyhow::Result<()> {
        if let Some(playback) = self.playbacks.get_mut(&playback.raw()) {
            playback.pause()?;
        }
        Ok(())
    }

    fn resume(
        &mut self,
        playback: BackendPlaybackId,
        params: &PlayParams,
    ) -> anyhow::Result<BackendResume> {
        let raw = playback.raw();
        let Some(playback) = self.playbacks.get_mut(&raw) else {
            return Ok(BackendResume::Finished);
        };
        let result = playback.resume(params)?;
        if matches!(result, BackendResume::Finished) {
            if let Some(playback) = self.playbacks.remove(&raw) {
                playback.stop();
            }
        }
        Ok(result)
    }

    fn set_params(
        &mut self,
        playback: BackendPlaybackId,
        params: &PlayParams,
    ) -> anyhow::Result<()> {
        if let Some(playback) = self.playbacks.get_mut(&playback.raw()) {
            playback.set_params(params)?;
        }
        Ok(())
    }

    fn drop_sound(&mut self, sound: BackendSoundId) {
        self.remove_installed_sound(sound.raw());
    }

    fn push_pcm(&mut self, sound: BackendSoundId, samples: &[i16]) -> anyhow::Result<usize> {
        match self.sounds.get_mut(&sound.raw()) {
            Some(WebAudioSound::PcmStream(stream)) => Ok(stream.push(samples)),
            _ => anyhow::bail!("Web Audio sound {} is not a PCM stream", sound.raw()),
        }
    }

    fn pcm_stream_free_frames(&self, sound: BackendSoundId) -> usize {
        match self.sounds.get(&sound.raw()) {
            Some(WebAudioSound::PcmStream(stream)) => stream.free_frames(),
            _ => 0,
        }
    }
}

impl Drop for WebAudioBackend {
    fn drop(&mut self) {
        // Browser sources keep playing independently of RAF and Rust handles.
        for (_, playback) in self.playbacks.drain() {
            playback.stop();
        }
        self.pending_media_installs.clear();
        self.sounds.clear();
        // Closing is asynchronous, but invocation immediately starts teardown.
        // Pending decode promises may still finish; their private job owner is
        // released when those tasks finish and can no longer install resources.
        let _ = self.context.close();
    }
}

enum WebAudioSound {
    Buffer {
        buffer: AudioBuffer,
        i16_bytes: usize,
        /// The rate loop-region frames count at (see the module comment).
        source_rate: u32,
    },
    Streamed(WebStreamedSound),
    PcmStream(WebPcmStream),
}

struct WebStreamedSound {
    url: String,
    object_url: Option<String>,
    /// From the bytes' headers; unknown for URL sources.
    source_rate: Option<u32>,
    diagnostics: Diagnostics,
}

struct PendingMediaInstall {
    sound: Option<WebStreamedSound>,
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

impl Drop for PendingMediaInstall {
    fn drop(&mut self) {
        let _ = self.element.pause();
        self.element.set_src("");
        self.element.load();
    }
}

impl Drop for WebStreamedSound {
    fn drop(&mut self) {
        if let Some(url) = &self.object_url {
            if let Err(error) = Url::revoke_object_url(url) {
                self.diagnostics.streamed_blob_revoke_failed(error);
            }
        }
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

fn create_streamed_sound(
    source: &StreamedAudioSource,
    mime: &'static str,
    diagnostics: Diagnostics,
) -> anyhow::Result<WebStreamedSound> {
    let streamed = match source {
        StreamedAudioSource::Url(url) => WebStreamedSound {
            url: url.clone(),
            object_url: None,
            source_rate: None,
            diagnostics,
        },
        StreamedAudioSource::Bytes(bytes) => {
            let url = create_blob_url(bytes.as_ref(), mime)?;
            WebStreamedSound {
                url: url.clone(),
                object_url: Some(url),
                source_rate: encoded_audio_sample_rate(bytes, mime),
                diagnostics,
            }
        }
    };
    Ok(streamed)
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
}
