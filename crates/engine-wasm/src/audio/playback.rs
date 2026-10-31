//! Per-playback WebAudio and media-element transport state.
//!
//! The parent `audio` module owns install/decode/resource maps. This module owns
//! live playback controls: pausing, resuming, stopping, parameter updates, and
//! resident source-node recreation for individual backend playback IDs.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use engine_core::{BackendPlaybackEvent, BackendPlaybackId, BackendResume, PlayParams};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    AudioBuffer, AudioBufferSourceNode, AudioContext, AudioNode, ChannelCountMode,
    ChannelInterpretation, ChannelMergerNode, ChannelSplitterNode, Event, GainNode,
    HtmlAudioElement, MediaElementAudioSourceNode,
};

use super::pcm_stream::PcmPlayback;
use super::transport_math::{
    accumulate_elapsed_offset, normalize_playback_offset, normalize_resume_offset,
    resolve_loop_seconds, stereo_gains, LoopSeconds, ResumeOffset,
};
use crate::browser::js_error;
use crate::diagnostics::Diagnostics;

/// One voice's volume and pan: `input` upmixes the source to stereo (a mono
/// source plays on both sides), a splitter feeds one gain per side, and a
/// merger joins them at the destination. Gains follow `stereo_gains`.
pub(super) struct VoiceOutput {
    input: GainNode,
    splitter: ChannelSplitterNode,
    left: GainNode,
    right: GainNode,
    merger: ChannelMergerNode,
}

impl VoiceOutput {
    pub(super) fn new(context: &AudioContext, params: &PlayParams) -> anyhow::Result<Self> {
        let gain = || {
            context
                .create_gain()
                .map_err(|error| js_error("failed to create Web Audio gain", error))
        };
        let input = gain()?;
        input.set_channel_count(2);
        input.set_channel_count_mode(ChannelCountMode::Explicit);
        input.set_channel_interpretation(ChannelInterpretation::Speakers);
        let splitter = context
            .create_channel_splitter_with_number_of_outputs(2)
            .map_err(|error| js_error("failed to create Web Audio splitter", error))?;
        let merger = context
            .create_channel_merger_with_number_of_inputs(2)
            .map_err(|error| js_error("failed to create Web Audio merger", error))?;
        let (left, right) = (gain()?, gain()?);
        let connect = |result: Result<AudioNode, wasm_bindgen::JsValue>| {
            result.map_err(|error| js_error("failed to connect Web Audio voice", error))
        };
        connect(input.connect_with_audio_node(&splitter))?;
        connect(splitter.connect_with_audio_node_and_output(&left, 0))?;
        connect(splitter.connect_with_audio_node_and_output(&right, 1))?;
        connect(left.connect_with_audio_node_and_output_and_input(&merger, 0, 0))?;
        connect(right.connect_with_audio_node_and_output_and_input(&merger, 0, 1))?;
        connect(merger.connect_with_audio_node(&context.destination()))?;
        let output = Self {
            input,
            splitter,
            left,
            right,
            merger,
        };
        output.set_params(params);
        Ok(output)
    }

    pub(super) fn input(&self) -> &AudioNode {
        &self.input
    }

    pub(super) fn set_params(&self, params: &PlayParams) {
        let (left, right) = stereo_gains(params.volume, params.pan);
        self.left.gain().set_value(left);
        self.right.gain().set_value(right);
    }

    pub(super) fn disconnect(&self) {
        for node in [
            &*self.input as &AudioNode,
            &self.splitter,
            &self.left,
            &self.right,
            &self.merger,
        ] {
            let _ = node.disconnect();
        }
    }
}

pub(super) enum WebAudioPlayback {
    Buffer(BufferPlayback),
    Media(MediaPlayback),
    Pcm(PcmPlayback),
}

impl WebAudioPlayback {
    pub(super) fn buffer(
        playback: BackendPlaybackId,
        context: AudioContext,
        buffer: AudioBuffer,
        source_rate: u32,
        params: &PlayParams,
        completions: Rc<RefCell<VecDeque<WebAudioPlaybackCompletion>>>,
    ) -> anyhow::Result<Self> {
        Ok(Self::Buffer(BufferPlayback::start(
            playback,
            context,
            buffer,
            source_rate,
            params,
            completions,
        )?))
    }

    pub(super) fn media(
        playback: BackendPlaybackId,
        context: &AudioContext,
        element: HtmlAudioElement,
        source_rate: u32,
        params: &PlayParams,
        completions: Rc<RefCell<VecDeque<WebAudioPlaybackCompletion>>>,
        diagnostics: Diagnostics,
    ) -> anyhow::Result<Self> {
        element.set_loop(params.looping);
        // Volume and pan come from the voice's gains; the element plays at
        // full volume into the graph.
        element.set_volume(1.0);
        let source = context
            .create_media_element_source(&element)
            .map_err(|error| js_error("failed to route streamed audio into Web Audio", error))?;
        let output = VoiceOutput::new(context, params)?;
        source
            .connect_with_audio_node(output.input())
            .map_err(|error| js_error("failed to connect streamed audio", error))?;
        let ended_listener = media_finished_listener(playback, Rc::clone(&completions));
        element
            .add_event_listener_with_callback("ended", ended_listener.as_ref().unchecked_ref())
            .map_err(|error| js_error("failed to attach streamed audio ended listener", error))?;
        let error_listener = media_finished_listener(playback, Rc::clone(&completions));
        element
            .add_event_listener_with_callback("error", error_listener.as_ref().unchecked_ref())
            .map_err(|error| js_error("failed to attach streamed audio error listener", error))?;
        Ok(Self::Media(MediaPlayback {
            playback,
            element,
            source,
            output,
            generation: 0,
            resume_pending: false,
            loop_window: params.loop_region.map(|region| MediaLoop {
                start: region.start_seconds(source_rate),
                end: region.end_seconds(source_rate),
                last_time: 0.0,
            }),
            completions,
            diagnostics,
            _ended_listener: ended_listener,
            _error_listener: error_listener,
        }))
    }

    pub(super) fn stop(self) {
        match self {
            Self::Buffer(mut playback) => playback.stop(),
            Self::Media(mut playback) => playback.stop(),
            Self::Pcm(mut playback) => playback.stop(),
        }
    }

    pub(super) fn pause(&mut self) -> anyhow::Result<()> {
        match self {
            Self::Buffer(playback) => playback.pause(),
            Self::Media(playback) => {
                playback.pause();
                Ok(())
            }
            Self::Pcm(playback) => {
                playback.pause();
                Ok(())
            }
        }
    }

    pub(super) fn resume(&mut self, params: &PlayParams) -> anyhow::Result<BackendResume> {
        match self {
            Self::Buffer(playback) => playback.resume(params),
            Self::Media(playback) => playback.resume(),
            Self::Pcm(playback) => Ok(playback.resume(params)),
        }
    }

    pub(super) fn set_params(&mut self, params: &PlayParams) -> anyhow::Result<()> {
        match self {
            Self::Buffer(playback) => playback.set_params(params),
            Self::Media(playback) => {
                playback.set_params(params);
                Ok(())
            }
            Self::Pcm(playback) => {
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
            Self::Buffer(playback) => playback.resolve_completion(completion),
            Self::Media(playback) => playback.resolve_completion(completion),
            // Stream voices never finish on their own.
            Self::Pcm(_) => None,
        }
    }

    /// Once per frame: moves a streamed voice with a loop region back to its
    /// loop start. Resident voices loop in the audio graph and need nothing.
    pub(super) fn follow_loop_region(&mut self) {
        if let Self::Media(playback) = self {
            playback.follow_loop_region();
        }
    }
}

pub(super) struct BufferPlayback {
    playback: BackendPlaybackId,
    context: AudioContext,
    buffer: AudioBuffer,
    source: Option<AudioBufferSourceNode>,
    source_ended: Option<Closure<dyn FnMut(Event)>>,
    output: VoiceOutput,
    params: PlayParams,
    /// The loop region resolved for this buffer, fixed at play time.
    loop_seconds: Option<LoopSeconds>,
    started_at: f64,
    accumulated_offset: f64,
    paused: bool,
    generation: u64,
    completions: Rc<RefCell<VecDeque<WebAudioPlaybackCompletion>>>,
}

impl BufferPlayback {
    fn start(
        playback: BackendPlaybackId,
        context: AudioContext,
        buffer: AudioBuffer,
        source_rate: u32,
        params: &PlayParams,
        completions: Rc<RefCell<VecDeque<WebAudioPlaybackCompletion>>>,
    ) -> anyhow::Result<Self> {
        let loop_seconds = params
            .loop_region
            .map(|region| resolve_loop_seconds(region, source_rate, buffer.duration()))
            .transpose()?;
        let output = VoiceOutput::new(&context, params)?;
        let mut playback = Self {
            playback,
            context,
            buffer,
            source: None,
            source_ended: None,
            output,
            params: *params,
            loop_seconds,
            started_at: 0.0,
            accumulated_offset: 0.0,
            paused: false,
            generation: 0,
            completions,
        };
        playback.start_source(0.0)?;
        Ok(playback)
    }

    fn stop(&mut self) {
        self.stop_source();
        self.output.disconnect();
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
        self.output.set_params(params);
        if !self.paused {
            return Ok(BackendResume::Resumed);
        }

        match normalize_resume_offset(
            self.accumulated_offset,
            self.buffer.duration(),
            self.loop_seconds,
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
        // Preserve the actual cursor before replacing the old loop mode, even
        // when this update arrives while the source is paused.
        self.accumulated_offset = normalize_playback_offset(
            self.accumulated_offset,
            self.buffer.duration(),
            self.loop_seconds,
            self.params.looping,
        );
        self.params = *params;
        self.output.set_params(params);
        if let Some(source) = &self.source {
            if self.loop_seconds.is_none() {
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
        self.accumulated_offset = normalize_playback_offset(
            self.accumulated_offset,
            self.buffer.duration(),
            self.loop_seconds,
            self.params.looping,
        );
        self.started_at = self.context.current_time();
    }

    fn stop_source(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if let Some(source) = self.source.take() {
            self.remove_source_listener(&source);
            #[allow(deprecated)]
            let _ = source.stop_with_when(0.0);
            let _ = source.disconnect();
        }
    }

    fn start_source(&mut self, offset: f64) -> anyhow::Result<()> {
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let source = self
            .context
            .create_buffer_source()
            .map_err(|error| js_error("failed to create Web Audio source", error))?;
        source.set_buffer(Some(&self.buffer));
        configure_source_looping(&source, self.loop_seconds, self.params.looping);
        source
            .playback_rate()
            .set_value(self.params.pitch.max(0.01));
        source
            .connect_with_audio_node(self.output.input())
            .map_err(|error| js_error("failed to connect Web Audio source", error))?;
        let completion =
            source_finished_listener(self.playback, generation, Rc::clone(&self.completions));
        source
            .add_event_listener_with_callback("ended", completion.as_ref().unchecked_ref())
            .map_err(|error| js_error("failed to attach Web Audio ended listener", error))?;
        source
            .start_with_when_and_grain_offset(0.0, offset)
            .map_err(|error| js_error("failed to start Web Audio source", error))?;
        self.started_at = self.context.current_time();
        self.source_ended = Some(completion);
        self.source = Some(source);
        Ok(())
    }

    fn resolve_completion(
        &mut self,
        completion: WebAudioPlaybackCompletion,
    ) -> Option<BackendPlaybackEvent> {
        if completion.playback != self.playback || completion.generation != Some(self.generation) {
            return None;
        }
        if matches!(completion.event, BackendPlaybackEvent::Finished) {
            if let Some(source) = self.source.take() {
                self.remove_source_listener(&source);
            }
        }
        Some(completion.event)
    }

    fn remove_source_listener(&mut self, source: &AudioBufferSourceNode) {
        if let Some(listener) = self.source_ended.take() {
            let _ = source
                .remove_event_listener_with_callback("ended", listener.as_ref().unchecked_ref());
        }
    }
}

impl Drop for BufferPlayback {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(super) struct MediaPlayback {
    playback: BackendPlaybackId,
    element: HtmlAudioElement,
    /// The element's route into the graph; kept so it can be disconnected.
    source: MediaElementAudioSourceNode,
    output: VoiceOutput,
    generation: u64,
    resume_pending: bool,
    loop_window: Option<MediaLoop>,
    completions: Rc<RefCell<VecDeque<WebAudioPlaybackCompletion>>>,
    diagnostics: Diagnostics,
    _ended_listener: Closure<dyn FnMut(Event)>,
    _error_listener: Closure<dyn FnMut(Event)>,
}

/// A streamed voice's loop region in seconds. Media elements can only loop
/// the whole file, so the backend checks the element's time once per frame
/// and seeks back: best effort, accurate to a frame or so.
struct MediaLoop {
    start: f64,
    /// `None` loops through the end of the file.
    end: Option<f64>,
    last_time: f64,
}

/// A backwards jump bigger than this means the element wrapped to 0.
const MEDIA_WRAP_THRESHOLD_SECONDS: f64 = 0.25;

impl MediaPlayback {
    fn follow_loop_region(&mut self) {
        let Some(window) = &mut self.loop_window else {
            return;
        };
        if self.element.paused() {
            return;
        }
        let time = self.element.current_time();
        let past_end = window.end.filter(|end| time >= *end);
        // Without an end, or with one past the end of the file, the element
        // loops the whole file: catch the wrap to 0 and skip the intro.
        let wrapped = time + MEDIA_WRAP_THRESHOLD_SECONDS < window.last_time && time < window.start;
        let target = match (past_end, wrapped) {
            (Some(end), _) => Some(window.start + (time - end)),
            (None, true) => Some(window.start + time),
            (None, false) => None,
        };
        if let Some(target) = target {
            self.element.set_current_time(target);
            window.last_time = target;
        } else {
            window.last_time = time;
        }
    }

    fn stop(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.resume_pending = false;
        self.remove_listeners();
        let _ = self.element.pause();
        self.element.set_src("");
        self.element.load();
        let _ = self.source.disconnect();
        self.output.disconnect();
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
                .push_back(WebAudioPlaybackCompletion::gated(
                    playback, generation, event,
                ));
        });
        Ok(BackendResume::Pending)
    }

    fn set_params(&self, params: &PlayParams) {
        self.output.set_params(params);
        self.element.set_loop(params.looping);
    }

    fn resolve_completion(
        &mut self,
        completion: WebAudioPlaybackCompletion,
    ) -> Option<BackendPlaybackEvent> {
        if completion.playback != self.playback {
            return None;
        }
        if let Some(generation) = completion.generation {
            if generation != self.generation {
                return None;
            }
            match &completion.event {
                BackendPlaybackEvent::ResumeCompleted | BackendPlaybackEvent::ResumeFailed(_) => {
                    if !self.resume_pending {
                        return None;
                    }
                    self.resume_pending = false;
                }
                BackendPlaybackEvent::Finished => {}
            }
        }
        if matches!(completion.event, BackendPlaybackEvent::Finished) {
            self.remove_listeners();
        }
        Some(completion.event)
    }

    fn remove_listeners(&self) {
        let _ = self.element.remove_event_listener_with_callback(
            "ended",
            self._ended_listener.as_ref().unchecked_ref(),
        );
        let _ = self.element.remove_event_listener_with_callback(
            "error",
            self._error_listener.as_ref().unchecked_ref(),
        );
    }
}

impl Drop for MediaPlayback {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(super) struct WebAudioPlaybackCompletion {
    pub(super) playback: BackendPlaybackId,
    generation: Option<u64>,
    event: BackendPlaybackEvent,
}

impl WebAudioPlaybackCompletion {
    pub(super) fn gated(
        playback: BackendPlaybackId,
        generation: u64,
        event: BackendPlaybackEvent,
    ) -> Self {
        Self {
            playback,
            generation: Some(generation),
            event,
        }
    }

    pub(super) fn ungated(playback: BackendPlaybackId, event: BackendPlaybackEvent) -> Self {
        Self {
            playback,
            generation: None,
            event,
        }
    }
}

fn source_finished_listener(
    playback: BackendPlaybackId,
    generation: u64,
    completions: Rc<RefCell<VecDeque<WebAudioPlaybackCompletion>>>,
) -> Closure<dyn FnMut(Event)> {
    Closure::wrap(Box::new(move |_event: Event| {
        completions
            .borrow_mut()
            .push_back(WebAudioPlaybackCompletion::gated(
                playback,
                generation,
                BackendPlaybackEvent::Finished,
            ));
    }) as Box<dyn FnMut(Event)>)
}

fn media_finished_listener(
    playback: BackendPlaybackId,
    completions: Rc<RefCell<VecDeque<WebAudioPlaybackCompletion>>>,
) -> Closure<dyn FnMut(Event)> {
    Closure::wrap(Box::new(move |_event: Event| {
        completions
            .borrow_mut()
            .push_back(WebAudioPlaybackCompletion::ungated(
                playback,
                BackendPlaybackEvent::Finished,
            ));
    }) as Box<dyn FnMut(Event)>)
}

fn configure_source_looping(
    source: &AudioBufferSourceNode,
    loop_seconds: Option<LoopSeconds>,
    looping: bool,
) {
    let Some(LoopSeconds { start, end }) = loop_seconds else {
        source.set_loop(looping);
        return;
    };
    source.set_loop(true);
    source.set_loop_start(start);
    source.set_loop_end(end);
}
