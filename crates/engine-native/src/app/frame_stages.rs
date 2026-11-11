//! The frame-stage recorder: how long each stage of the native host's
//! frames took, for a measurement (`HostEffect::SampleFrameStages`).
//! Compiled in only with the `frame-stages` feature; without it the runtime
//! reads no clock and stores nothing for it.
//!
//! Each frame the runtime fills a [`FrameStageRecord`]: its entry and return
//! times, the time and thread CPU time of each host stage, the renderer's
//! own stages (`engine_glow::frame_stages`), the audio refill, and the render
//! counters of that same render. While sampling, finished records go into
//! storage made once, when the runtime starts, so sampling allocates nothing
//! and logs nothing. A sample with more frames than the storage holds keeps
//! the first ones and is marked invalid, rather than dropping slow frames.
//! When sampling stops, the records are written as CSV to a file, and one
//! log line says where.
//!
//! Durations are kept as nanoseconds in `u32`, which holds 4.29 s: a stage
//! longer than that saturates and is marked. A stage that didn't run, or a
//! clock that couldn't be read, is an empty field in the CSV, never a zero.
//! Child stages don't overlap: the renderer's stages are inside `render`,
//! and the host's stages are inside the frame, with a remainder for what
//! falls between them. Parents and children aren't to be added together.

use std::fmt::Write as _;
use std::path::PathBuf;

use engine_core::{FrameStageSampling, RenderStats};
use engine_glow::frame_stages::{
    RendererStage, RendererStages, StageClock, StageReading, StageSpan,
};

/// The CSV layout's version, written in its first line.
const SCHEMA_VERSION: u32 = 1;

/// Records the storage holds: a minute of frames at 60 Hz, with room to
/// spare for a display that runs faster.
pub(super) const RECORD_CAPACITY: usize = 4096;

/// A `u32` nanosecond field that couldn't be read.
const UNAVAILABLE: u32 = u32::MAX;

/// A `u32` nanosecond field that was longer than it holds.
const SATURATED: u32 = u32::MAX - 1;

/// The host's stages, in the order a frame runs them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HostStage {
    /// From the frame's start to the game's callback: a graphics reset when
    /// one is pending, input, asset, renderer and audio preparation, and
    /// finished worker jobs.
    Preparation,
    /// The game's frame callback: its update and its drawing preparation.
    Application,
    /// Rumble and saved data, after the callback.
    AfterApplication,
    /// Mixing and queueing audio for the output.
    AudioFill,
    /// The renderer's `render`, which holds the renderer's own stages.
    Render,
    /// Swapping buffers.
    Swap,
    /// Host effects the game asked for.
    HostEffects,
}

impl HostStage {
    pub(super) const COUNT: usize = 7;
    const ALL: [Self; Self::COUNT] = [
        Self::Preparation,
        Self::Application,
        Self::AfterApplication,
        Self::AudioFill,
        Self::Render,
        Self::Swap,
        Self::HostEffects,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Preparation => "preparation",
            Self::Application => "application",
            Self::AfterApplication => "after_application",
            Self::AudioFill => "audio_fill",
            Self::Render => "render",
            Self::Swap => "swap",
            Self::HostEffects => "host_effects",
        }
    }
}

/// Facts about a frame that change how to read its times.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct FrameFlags(u8);

impl FrameFlags {
    /// The window had focus.
    pub(super) const FOCUSED: u8 = 1 << 0;
    /// The game was given a zero `dt`: the first frame, or the first after
    /// focus loss or a suspend.
    pub(super) const DT_RESET: u8 = 1 << 1;
    /// The drawable had no area, so nothing was drawn.
    pub(super) const NO_SURFACE: u8 = 1 << 2;
    /// A graphics reset ran at the frame's start.
    pub(super) const GRAPHICS_RESET: u8 = 1 << 3;
    /// The frame was read back for a capture, between render and swap.
    pub(super) const CAPTURED: u8 = 1 << 4;
    /// A stage's time was longer than a field holds.
    pub(super) const SATURATED: u8 = 1 << 5;

    pub(super) fn set(&mut self, flag: u8) {
        self.0 |= flag;
    }
}

/// A stage's time, compact: nanoseconds elapsed and of thread CPU, each
/// [`UNAVAILABLE`] when it couldn't be read. Zero elapsed with no entries
/// means the stage didn't run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct CompactSpan {
    elapsed_ns: u32,
    thread_cpu_ns: u32,
    ran: bool,
}

impl CompactSpan {
    fn of(span: StageSpan, flags: &mut FrameFlags) -> Self {
        let mut narrow = |value: u64| {
            u32::try_from(value)
                .ok()
                .filter(|value| *value < SATURATED)
                .unwrap_or_else(|| {
                    flags.set(FrameFlags::SATURATED);
                    SATURATED
                })
        };
        Self {
            elapsed_ns: narrow(span.elapsed_ns),
            thread_cpu_ns: span.thread_cpu_ns.map_or(UNAVAILABLE, &mut narrow),
            ran: span.entries > 0,
        }
    }
}

/// The audio refill of a frame. The underrun, drop and error counts are the
/// output's own, as differences since the previous frame's reading, so each
/// belongs to the interval between the two readings, not to one callback.
/// Counts are of samples (each channel's value is one), as the output counts
/// them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct AudioRefill {
    /// Samples queued for the output before the refill; `None` without an
    /// output device.
    pub(super) queued_before: Option<u32>,
    /// Samples mixed and pushed this frame.
    pub(super) requested: u32,
    /// Samples the output played as silence because its ring was empty.
    pub(super) underrun_samples: u32,
    /// Samples the output dropped because its ring was full.
    pub(super) dropped_samples: u32,
    /// Output stream errors.
    pub(super) stream_errors: u32,
    /// Whether the deltas above were read: false without a diagnostics
    /// reader.
    pub(super) deltas_read: bool,
}

/// One frame's record.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct FrameStageRecord {
    pub(super) frame: u64,
    /// Monotonic nanoseconds when the frame's callback began and returned.
    pub(super) started_ns: u64,
    pub(super) returned_ns: u64,
    /// The `dt` handed to the game, in nanoseconds (capped by the host).
    pub(super) dt_ns: u64,
    pub(super) flags: FrameFlags,
    host: [CompactSpan; HostStage::COUNT],
    renderer: [CompactSpan; RendererStage::COUNT],
    /// The scene went to the offscreen image and was presented from it.
    offscreen: bool,
    present_draw_calls: u8,
    present_buffer_uploads: u8,
    present_buffer_upload_bytes: u16,
    pub(super) audio: AudioRefill,
    /// This render's own counters (scene only: the present pass is apart).
    pub(super) render: RenderStats,
}

impl FrameStageRecord {
    /// A record for `frame`, which began at `started`.
    pub(super) fn begin(frame: u64, started: StageReading) -> Self {
        Self {
            frame,
            started_ns: started.monotonic_ns,
            ..Self::default()
        }
    }

    pub(super) fn set_host(&mut self, stage: HostStage, span: StageSpan) {
        self.host[stage as usize] = CompactSpan::of(span, &mut self.flags);
    }

    /// Ends `stage`, which began at `start`, and gives now, when the next
    /// stage begins.
    #[inline]
    pub(super) fn end_host_stage(&mut self, stage: HostStage, start: StageReading) -> StageReading {
        let mut span = StageSpan::default();
        let end = span.add_until_now(start);
        self.set_host(stage, span);
        end
    }

    pub(super) fn set_renderer(&mut self, stages: RendererStages) {
        for stage in RendererStage::ALL {
            self.renderer[stage as usize] = CompactSpan::of(stages.span(stage), &mut self.flags);
        }
        self.offscreen = stages.offscreen;
        self.present_draw_calls = stages.present.draw_calls as u8;
        self.present_buffer_uploads = stages.present.buffer_uploads as u8;
        self.present_buffer_upload_bytes = stages.present.buffer_upload_bytes as u16;
    }
}

/// The recorder: storage for a sample and whether one is being taken.
pub(super) struct FrameStageRecorder {
    records: Vec<FrameStageRecord>,
    /// Records that didn't fit in this sample.
    overflowed: u64,
    recording: bool,
    requested: Option<FrameStageSampling>,
    audio_sample_rate: u32,
    audio_channels: u16,
}

impl FrameStageRecorder {
    pub(super) fn new(audio_sample_rate: u32, audio_channels: u16) -> Self {
        Self {
            records: Vec::with_capacity(RECORD_CAPACITY),
            overflowed: 0,
            recording: false,
            requested: None,
            audio_sample_rate,
            audio_channels,
        }
    }

    /// The game asked to start or stop; takes effect when the frame ends.
    pub(super) fn request(&mut self, sampling: FrameStageSampling) {
        self.requested = Some(sampling);
    }

    #[cfg(test)]
    fn is_recording(&self) -> bool {
        self.recording
    }

    /// The frame is over: keep its record while sampling, then start or stop
    /// as asked. Gives the finished sample when this frame stopped one.
    pub(super) fn finish_frame(
        &mut self,
        record: FrameStageRecord,
    ) -> Option<FrameStageSample<'_>> {
        if self.recording {
            if self.records.len() < RECORD_CAPACITY {
                self.records.push(record);
            } else {
                self.overflowed += 1;
            }
        }
        match self.requested.take() {
            Some(FrameStageSampling::Start) if !self.recording => {
                self.records.clear();
                self.overflowed = 0;
                self.recording = true;
                None
            }
            Some(FrameStageSampling::Stop) if self.recording => {
                self.recording = false;
                Some(FrameStageSample {
                    records: &self.records,
                    overflowed: self.overflowed,
                    audio_sample_rate: self.audio_sample_rate,
                    audio_channels: self.audio_channels,
                })
            }
            _ => None,
        }
    }
}

/// A finished sample.
pub(super) struct FrameStageSample<'a> {
    pub(super) records: &'a [FrameStageRecord],
    pub(super) overflowed: u64,
    audio_sample_rate: u32,
    audio_channels: u16,
}

impl FrameStageSample<'_> {
    /// Whether every frame of the sample was kept.
    pub(super) fn is_valid(&self) -> bool {
        self.overflowed == 0
    }

    /// The sample as CSV: comment lines describing the clocks, storage and
    /// audio format, a header, then one line per frame.
    pub(super) fn to_csv(&self) -> String {
        let mut text = String::new();
        let clock = if StageClock::MONOTONIC_IS_SYSTEM_CLOCK {
            "CLOCK_MONOTONIC"
        } else {
            "process-relative"
        };
        let resolution =
            |value: Option<u64>| value.map_or("unknown".to_owned(), |value| value.to_string());
        let _ = writeln!(text, "# frame-stages schema {SCHEMA_VERSION}");
        let _ = writeln!(
            text,
            "# monotonic_clock={clock} monotonic_resolution_ns={} thread_cpu_clock={} thread_cpu_resolution_ns={}",
            resolution(StageClock::monotonic_resolution_ns()),
            if cfg!(unix) { "CLOCK_THREAD_CPUTIME_ID" } else { "unavailable" },
            resolution(StageClock::thread_cpu_resolution_ns()),
        );
        let _ = writeln!(
            text,
            "# capacity={RECORD_CAPACITY} records={} overflowed={} valid={}",
            self.records.len(),
            self.overflowed,
            self.is_valid()
        );
        let _ = writeln!(
            text,
            "# audio_sample_rate={} audio_channels={} (audio counts are samples: one value of one channel)",
            self.audio_sample_rate, self.audio_channels
        );
        let _ = writeln!(
            text,
            "# times are nanoseconds; empty means the stage didn't run or the clock couldn't be read; \
             {SATURATED} means longer than a field holds"
        );
        text.push_str("frame,started_ns,returned_ns,interval_ns,outside_previous_ns,dt_ns,flags");
        for stage in HostStage::ALL {
            let _ = write!(text, ",{0}_ns,{0}_cpu_ns", stage.name());
        }
        text.push_str(",host_remainder_ns");
        for stage in RendererStage::ALL {
            let _ = write!(text, ",{0}_ns,{0}_cpu_ns", stage.name());
        }
        text.push_str(
            ",offscreen,audio_queued_before,audio_requested,audio_underrun_samples,audio_dropped_samples,\
             audio_stream_errors,scene_draw_calls,batches,texture_uploads,uploaded_texture_bytes,\
             deferred_texture_uploads,texture_bytes_over_upload_budget,buffer_uploads,uploaded_vertex_bytes,layers_reused,layers_rebuilt,\
             present_draw_calls,present_buffer_uploads,present_buffer_upload_bytes,total_draw_calls\n",
        );
        let mut previous: Option<&FrameStageRecord> = None;
        for record in self.records {
            write_record(&mut text, record, previous);
            previous = Some(record);
        }
        text
    }

    /// Writes the sample next to the host's other files and gives where.
    pub(super) fn write(&self) -> std::io::Result<PathBuf> {
        let first = self.records.first().map_or(0, |record| record.frame);
        let path = report_directory().join(format!("frame-stages-{first}.csv"));
        std::fs::write(&path, self.to_csv())?;
        Ok(path)
    }
}

fn write_record(text: &mut String, record: &FrameStageRecord, previous: Option<&FrameStageRecord>) {
    let optional = |value: Option<u64>| value.map_or(String::new(), |value| value.to_string());
    let interval = previous.map(|previous| record.started_ns.saturating_sub(previous.started_ns));
    let outside = previous.map(|previous| record.started_ns.saturating_sub(previous.returned_ns));
    let _ = write!(
        text,
        "{},{},{},{},{},{},{}",
        record.frame,
        record.started_ns,
        record.returned_ns,
        optional(interval),
        optional(outside),
        record.dt_ns,
        record.flags.0
    );
    let mut host_total: u64 = 0;
    let mut host_complete = true;
    for span in record.host {
        write_span(text, span);
        if span.ran {
            if span.elapsed_ns >= SATURATED {
                host_complete = false;
            }
            host_total += u64::from(span.elapsed_ns);
        }
    }
    let frame_total = record.returned_ns.saturating_sub(record.started_ns);
    let remainder = host_complete.then(|| frame_total.saturating_sub(host_total));
    let _ = write!(text, ",{}", optional(remainder));
    for span in record.renderer {
        write_span(text, span);
    }
    let audio = record.audio;
    let deltas = |value: u32| {
        if audio.deltas_read {
            value.to_string()
        } else {
            String::new()
        }
    };
    let render = record.render;
    let _ = writeln!(
        text,
        ",{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
        u8::from(record.offscreen),
        optional(audio.queued_before.map(u64::from)),
        audio.requested,
        deltas(audio.underrun_samples),
        deltas(audio.dropped_samples),
        deltas(audio.stream_errors),
        render.draw_calls,
        render.batches,
        render.texture_uploads,
        render.uploaded_texture_bytes,
        render.deferred_texture_uploads,
        render.texture_bytes_over_upload_budget,
        render.buffer_uploads,
        render.uploaded_vertex_bytes,
        render.layers_reused,
        render.layers_rebuilt,
        record.present_draw_calls,
        record.present_buffer_uploads,
        record.present_buffer_upload_bytes,
        render.draw_calls + u32::from(record.present_draw_calls),
    );
}

fn write_span(text: &mut String, span: CompactSpan) {
    if !span.ran {
        text.push_str(",,");
        return;
    }
    let _ = write!(text, ",{}", span.elapsed_ns);
    if span.thread_cpu_ns == UNAVAILABLE {
        text.push(',');
    } else {
        let _ = write!(text, ",{}", span.thread_cpu_ns);
    }
}

/// Where reports go: on Android, the app's external files directory, which
/// `adb` can read; elsewhere the system's temporary directory.
fn report_directory() -> PathBuf {
    #[cfg(target_os = "android")]
    if let Some(directory) = super::android::external_files_root() {
        return directory;
    }
    std::env::temp_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(monotonic_ns: u64, thread_cpu_ns: u64) -> StageReading {
        StageReading {
            monotonic_ns,
            thread_cpu_ns: Some(thread_cpu_ns),
        }
    }

    fn span(start: u64, end: u64, cpu: u64) -> StageSpan {
        let mut span = StageSpan::default();
        span.add(reading(start, 0), reading(end, cpu));
        span
    }

    fn record(frame: u64, started_ns: u64, returned_ns: u64) -> FrameStageRecord {
        let mut record = FrameStageRecord::begin(frame, reading(started_ns, 0));
        record.returned_ns = returned_ns;
        record
    }

    fn data_lines(csv: &str) -> Vec<Vec<String>> {
        csv.lines()
            .filter(|line| !line.starts_with('#'))
            .skip(1)
            .map(|line| line.split(',').map(str::to_owned).collect())
            .collect()
    }

    fn header(csv: &str) -> Vec<String> {
        csv.lines()
            .find(|line| !line.starts_with('#'))
            .unwrap()
            .split(',')
            .map(str::to_owned)
            .collect()
    }

    fn field<'a>(csv: &str, line: &'a [String], name: &str) -> &'a str {
        let index = header(csv)
            .iter()
            .position(|column| column == name)
            .unwrap();
        &line[index]
    }

    #[test]
    fn sampling_starts_with_the_next_frame_and_stops_after_the_asking_one() {
        let mut recorder = FrameStageRecorder::new(48_000, 2);
        assert!(recorder.finish_frame(record(0, 0, 1)).is_none());
        recorder.request(FrameStageSampling::Start);
        assert!(
            recorder.finish_frame(record(1, 10, 11)).is_none(),
            "the asking frame isn't kept"
        );
        assert!(recorder.is_recording());
        assert!(recorder.finish_frame(record(2, 20, 21)).is_none());
        recorder.request(FrameStageSampling::Stop);
        let sample = recorder.finish_frame(record(3, 30, 31)).expect("stopped");
        let frames: Vec<u64> = sample.records.iter().map(|record| record.frame).collect();
        assert_eq!(frames, [2, 3]);
        assert!(sample.is_valid());
        assert!(!recorder.is_recording());
    }

    #[test]
    fn a_sample_longer_than_the_storage_keeps_its_start_and_is_invalid() {
        let mut recorder = FrameStageRecorder::new(48_000, 2);
        let capacity = recorder.records.capacity();
        recorder.request(FrameStageSampling::Start);
        recorder.finish_frame(record(0, 0, 1));
        for frame in 1..=(RECORD_CAPACITY as u64 + 5) {
            recorder.finish_frame(record(frame, frame * 10, frame * 10 + 1));
        }
        assert_eq!(
            recorder.records.capacity(),
            capacity,
            "sampling never grows the storage"
        );
        recorder.request(FrameStageSampling::Stop);
        let sample = recorder.finish_frame(record(9999, 0, 0)).unwrap();
        assert_eq!(sample.records.len(), RECORD_CAPACITY);
        assert_eq!(sample.records[0].frame, 1);
        assert_eq!(sample.overflowed, 6);
        assert!(!sample.is_valid());
        assert!(sample.to_csv().contains("valid=false"));
    }

    #[test]
    fn intervals_join_each_frame_to_the_one_before_and_children_leave_a_remainder() {
        let mut recorder = FrameStageRecorder::new(48_000, 2);
        recorder.request(FrameStageSampling::Start);
        recorder.finish_frame(record(0, 0, 0));
        let mut first = record(1, 1_000, 9_000);
        first.set_host(HostStage::Application, span(1_000, 3_000, 1_500));
        first.set_host(HostStage::Render, span(3_000, 8_000, 500));
        recorder.finish_frame(first);
        let mut second = record(2, 17_000, 20_000);
        second.audio = AudioRefill {
            queued_before: Some(4_800),
            requested: 1_600,
            underrun_samples: 0,
            dropped_samples: 0,
            stream_errors: 0,
            deltas_read: true,
        };
        recorder.request(FrameStageSampling::Stop);
        let sample = recorder.finish_frame(second).unwrap();
        let csv = sample.to_csv();
        let lines = data_lines(&csv);
        assert_eq!(lines.len(), 2);
        assert_eq!(
            field(&csv, &lines[0], "interval_ns"),
            "",
            "nothing before the first"
        );
        assert_eq!(field(&csv, &lines[1], "interval_ns"), "16000");
        assert_eq!(field(&csv, &lines[1], "outside_previous_ns"), "8000");
        assert_eq!(field(&csv, &lines[0], "application_ns"), "2000");
        assert_eq!(field(&csv, &lines[0], "application_cpu_ns"), "1500");
        assert_eq!(
            field(&csv, &lines[0], "swap_ns"),
            "",
            "a stage that didn't run is empty"
        );
        assert_eq!(
            field(&csv, &lines[0], "host_remainder_ns"),
            "1000",
            "8000 of 7000 in stages"
        );
        assert_eq!(field(&csv, &lines[1], "audio_queued_before"), "4800");
        assert_eq!(field(&csv, &lines[1], "audio_underrun_samples"), "0");
        assert_eq!(
            field(&csv, &lines[0], "audio_underrun_samples"),
            "",
            "not read is not zero"
        );
        assert_eq!(
            header(&csv).len(),
            lines[0].len(),
            "every line has every column"
        );
    }

    #[test]
    fn present_counts_are_apart_from_the_scene_and_add_to_the_total() {
        let mut record = record(4, 0, 10);
        record.render.draw_calls = 22;
        let stages = RendererStages {
            offscreen: true,
            present: engine_gl::PresentPass::drawn(engine_gl::PRESENT_QUAD_BYTES),
            ..RendererStages::default()
        };
        record.set_renderer(stages);
        let mut recorder = FrameStageRecorder::new(48_000, 2);
        recorder.request(FrameStageSampling::Start);
        recorder.finish_frame(super::FrameStageRecord::default());
        recorder.request(FrameStageSampling::Stop);
        let sample = recorder.finish_frame(record).unwrap();
        let csv = sample.to_csv();
        let line = &data_lines(&csv)[0];
        assert_eq!(field(&csv, line, "scene_draw_calls"), "22");
        assert_eq!(field(&csv, line, "present_draw_calls"), "1");
        assert_eq!(field(&csv, line, "present_buffer_upload_bytes"), "64");
        assert_eq!(field(&csv, line, "total_draw_calls"), "23");
    }

    #[test]
    fn a_stage_longer_than_a_field_holds_is_marked_not_wrapped() {
        let mut record = record(0, 0, 10);
        record.set_host(HostStage::Swap, span(0, 5_000_000_000, 0));
        assert_ne!(record.flags.0 & FrameFlags::SATURATED, 0);
        assert_eq!(record.host[HostStage::Swap as usize].elapsed_ns, SATURATED);
    }
}
