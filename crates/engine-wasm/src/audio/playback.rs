//! Per-playback WebAudio and media-element transport state.
//!
//! The parent `audio` module owns install/decode/resource maps. This module owns
//! live playback controls: pausing, resuming, stopping, parameter updates, and
//! resident source-node recreation for individual backend playback IDs.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use engine_core::{BackendPlaybackEvent, BackendPlaybackId, BackendResume, LoopRegion, PlayParams};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{AudioBuffer, AudioBufferSourceNode, AudioContext, GainNode, HtmlAudioElement};

use super::transport_math::{accumulate_elapsed_offset, normalize_resume_offset, ResumeOffset};
use crate::browser::js_error;
use crate::diagnostics::Diagnostics;

pub(super) enum WebAudioPlayback {
    Buffer(BufferPlayback),
    Media(MediaPlayback),
}

impl WebAudioPlayback {
    pub(super) fn buffer(
        context: AudioContext,
        buffer: AudioBuffer,
        params: &PlayParams,
    ) -> anyhow::Result<Self> {
        Ok(Self::Buffer(BufferPlayback::start(
            context, buffer, params,
        )?))
    }

    pub(super) fn media(
        playback: BackendPlaybackId,
        element: HtmlAudioElement,
        params: &PlayParams,
        completions: Rc<RefCell<VecDeque<WebAudioPlaybackCompletion>>>,
        diagnostics: Diagnostics,
    ) -> Self {
        element.set_loop(params.looping);
        element.set_volume(params.volume.max(0.0) as f64);
        Self::Media(MediaPlayback {
            playback,
            element,
            generation: 0,
            resume_pending: false,
            completions,
            diagnostics,
        })
    }

    pub(super) fn stop(self) {
        match self {
            Self::Buffer(mut playback) => playback.stop(),
            Self::Media(mut playback) => playback.stop(),
        }
    }

    pub(super) fn pause(&mut self) -> anyhow::Result<()> {
        match self {
            Self::Buffer(playback) => playback.pause(),
            Self::Media(playback) => {
                playback.pause();
                Ok(())
            }
        }
    }

    pub(super) fn resume(&mut self, params: &PlayParams) -> anyhow::Result<BackendResume> {
        match self {
            Self::Buffer(playback) => playback.resume(params),
            Self::Media(playback) => playback.resume(),
        }
    }

    pub(super) fn set_params(&mut self, params: &PlayParams) -> anyhow::Result<()> {
        match self {
            Self::Buffer(playback) => playback.set_params(params),
            Self::Media(playback) => {
                playback.set_params(params);
                Ok(())
            }
        }
    }

    pub(super) fn resolve_completion(
        &mut self,
        completion: WebAudioPlaybackCompletion,
    ) -> Option<BackendPlaybackEvent> {
        match self {
            Self::Buffer(_) => None,
            Self::Media(playback) => playback.resolve_completion(completion),
        }
    }
}

pub(super) struct BufferPlayback {
    context: AudioContext,
    buffer: AudioBuffer,
    source: Option<AudioBufferSourceNode>,
    gain: GainNode,
    params: PlayParams,
    started_at: f64,
    accumulated_offset: f64,
    paused: bool,
}

impl BufferPlayback {
    fn start(
        context: AudioContext,
        buffer: AudioBuffer,
        params: &PlayParams,
    ) -> anyhow::Result<Self> {
        let gain = context
            .create_gain()
            .map_err(|error| js_error("failed to create Web Audio gain", error))?;
        gain.gain().set_value(params.volume.max(0.0));
        gain.connect_with_audio_node(&context.destination())
            .map_err(|error| js_error("failed to connect Web Audio gain", error))?;

        let mut playback = Self {
            context,
            buffer,
            source: None,
            gain,
            params: *params,
            started_at: 0.0,
            accumulated_offset: 0.0,
            paused: false,
        };
        playback.start_source(0.0)?;
        Ok(playback)
    }

    fn stop(&mut self) {
        self.stop_source();
    }

    fn pause(&mut self) -> anyhow::Result<()> {
        if self.paused {
            return Ok(());
        }
        self.fold_elapsed_offset();
        self.stop_source();
        self.paused = true;
        Ok(())
    }

    fn resume(&mut self, params: &PlayParams) -> anyhow::Result<BackendResume> {
        self.params = *params;
        self.gain.gain().set_value(params.volume.max(0.0));
        if !self.paused {
            return Ok(BackendResume::Resumed);
        }

        match normalize_resume_offset(
            self.accumulated_offset,
            self.buffer.duration(),
            self.params.loop_region,
            self.params.looping,
        ) {
            ResumeOffset::Finished => Ok(BackendResume::Finished),
            ResumeOffset::Start(offset) => {
                self.accumulated_offset = offset;
                self.start_source(offset)?;
                self.paused = false;
                Ok(BackendResume::Resumed)
            }
        }
    }

    fn set_params(&mut self, params: &PlayParams) -> anyhow::Result<()> {
        if !self.paused {
            self.fold_elapsed_offset();
        }
        self.params = *params;
        self.gain.gain().set_value(params.volume.max(0.0));
        if let Some(source) = &self.source {
            if self.params.loop_region.is_none() {
                source.set_loop(self.params.looping);
            }
            source
                .playback_rate()
                .set_value(self.params.pitch.max(0.01));
            self.started_at = self.context.current_time();
        }
        Ok(())
    }

    fn fold_elapsed_offset(&mut self) {
        self.accumulated_offset = accumulate_elapsed_offset(
            self.accumulated_offset,
            self.started_at,
            self.context.current_time(),
            self.params.pitch,
        );
        self.started_at = self.context.current_time();
    }

    fn stop_source(&mut self) {
        if let Some(source) = self.source.take() {
            #[allow(deprecated)]
            let _ = source.stop_with_when(0.0);
        }
    }

    fn start_source(&mut self, offset: f64) -> anyhow::Result<()> {
        let source = self
            .context
            .create_buffer_source()
            .map_err(|error| js_error("failed to create Web Audio source", error))?;
        source.set_buffer(Some(&self.buffer));
        configure_source_looping(&source, self.buffer.duration(), &self.params)?;
        source
            .playback_rate()
            .set_value(self.params.pitch.max(0.01));
        source
            .connect_with_audio_node(&self.gain)
            .map_err(|error| js_error("failed to connect Web Audio source", error))?;
        source
            .start_with_when_and_grain_offset(0.0, offset)
            .map_err(|error| js_error("failed to start Web Audio source", error))?;
        self.started_at = self.context.current_time();
        self.source = Some(source);
        Ok(())
    }
}

pub(super) struct MediaPlayback {
    playback: BackendPlaybackId,
    element: HtmlAudioElement,
    generation: u64,
    resume_pending: bool,
    completions: Rc<RefCell<VecDeque<WebAudioPlaybackCompletion>>>,
    diagnostics: Diagnostics,
}

impl MediaPlayback {
    fn stop(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.resume_pending = false;
        let _ = self.element.pause();
        self.element.set_current_time(0.0);
    }

    fn pause(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.resume_pending = false;
        let _ = self.element.pause();
    }

    fn resume(&mut self) -> anyhow::Result<BackendResume> {
        if self.resume_pending {
            return Ok(BackendResume::Pending);
        }

        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let playback = self.playback;
        let completions = Rc::clone(&self.completions);
        let diagnostics = self.diagnostics.clone();
        let promise = self
            .element
            .play()
            .map_err(|error| js_error("failed to resume streamed audio", error))?;
        self.resume_pending = true;
        spawn_local(async move {
            let event = match JsFuture::from(promise).await {
                Ok(_) => BackendPlaybackEvent::ResumeCompleted,
                Err(error) => {
                    let detail = format!("{error:?}");
                    diagnostics.streamed_audio_resume_failed(&detail);
                    BackendPlaybackEvent::ResumeFailed(format!(
                        "streamed audio resume failed: {detail}"
                    ))
                }
            };
            completions
                .borrow_mut()
                .push_back(WebAudioPlaybackCompletion {
                    playback,
                    generation,
                    event,
                });
        });
        Ok(BackendResume::Pending)
    }

    fn set_params(&self, params: &PlayParams) {
        self.element.set_volume(params.volume.max(0.0) as f64);
        self.element.set_loop(params.looping);
    }

    fn resolve_completion(
        &mut self,
        completion: WebAudioPlaybackCompletion,
    ) -> Option<BackendPlaybackEvent> {
        if completion.playback != self.playback
            || completion.generation != self.generation
            || !self.resume_pending
        {
            return None;
        }
        self.resume_pending = false;
        Some(completion.event)
    }
}

pub(super) struct WebAudioPlaybackCompletion {
    pub(super) playback: BackendPlaybackId,
    generation: u64,
    event: BackendPlaybackEvent,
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
    region: LoopRegion,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_loop_region_against_resident_duration() {
        let region = LoopRegion::seconds(0.05..0.24).unwrap();
        assert_eq!(
            validate_loop_region_duration(region, 0.277).unwrap(),
            (0.05000000074505806, 0.23999999463558197)
        );

        let start_past_duration = LoopRegion::seconds(0.3..0.4).unwrap();
        let error = validate_loop_region_duration(start_past_duration, 0.277).unwrap_err();
        assert!(error
            .to_string()
            .contains("exceeds resident sound duration"));

        let end_past_duration = LoopRegion::seconds(0.05..0.4).unwrap();
        let error = validate_loop_region_duration(end_past_duration, 0.277).unwrap_err();
        assert!(error
            .to_string()
            .contains("exceeds resident sound duration"));
    }
}
