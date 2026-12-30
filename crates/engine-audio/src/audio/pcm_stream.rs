//! Game-fed PCM streams for the software mixer.
//!
//! A stream is a fixed ring with an end for each thread: `push_pcm` fills the
//! [`PcmStreamWriter`] on the game thread, and the mixer holds the
//! [`PcmStreamSound`]. Its one voice drains the ring at the stream's rate,
//! resampled by linear interpolation like every voice, and plays silence
//! while the ring is empty, keeping its place until more samples arrive. Nothing here allocates after
//! the stream is created. The mix reads the ring's front slice in runs, like
//! the resident mixer (see `mixer.rs`), and equals the reference in
//! `pcm_stream/reference.rs`.

use engine_core::{BackendSoundId, PcmStreamConfig, PlayParams};

use super::mix_arithmetic::{ChannelGains, Gain, VoiceGains};
use super::mix_frames::{
    dispatch, mix_boundary_frame, mix_interpolated_frame, AnyShape, FrameShape, VoiceLoop,
};
use super::mixer::MixFormat;
use super::pcm_ring::PcmReader;

use ringbuf::traits::{Observer, Producer, Split};
use ringbuf::{HeapProd, HeapRb};

#[cfg(test)]
mod differential_tests;
#[cfg(test)]
mod reference;

/// The two ends of a new stream.
pub(super) fn pcm_stream(
    id: BackendSoundId,
    config: PcmStreamConfig,
) -> (PcmStreamWriter, PcmStreamSound) {
    let samples = config.buffer_frames as usize * config.channels as usize;
    let (writer, reader) = HeapRb::new(samples).split();
    (
        PcmStreamWriter {
            channels: config.channels as usize,
            ring: writer,
        },
        PcmStreamSound {
            id,
            sample_rate: config.sample_rate,
            channels: config.channels,
            ring: PcmReader::new(reader),
        },
    )
}

/// The game's end of a stream.
pub(super) struct PcmStreamWriter {
    channels: usize,
    ring: HeapProd<i16>,
}

impl PcmStreamWriter {
    /// Appends whole frames from `samples`, as many as fit; returns how many.
    pub(super) fn push(&mut self, samples: &[i16]) -> usize {
        let frames = (samples.len() / self.channels).min(self.free_frames());
        self.ring.push_slice(&samples[..frames * self.channels]);
        frames
    }

    pub(super) fn free_frames(&self) -> usize {
        self.ring.vacant_len() / self.channels
    }
}

/// The mixer's end of a stream.
pub(super) struct PcmStreamSound {
    pub(super) id: BackendSoundId,
    sample_rate: u32,
    channels: u16,
    ring: PcmReader,
}

impl PcmStreamSound {
    fn available_frames(&self) -> usize {
        self.ring.len() / self.channels as usize
    }

    fn read_frame(&self, frame: usize) -> [i16; 2] {
        let channels = self.channels as usize;
        let mut samples = [0; 2];
        for (channel, sample) in samples.iter_mut().enumerate().take(channels) {
            *sample = self.ring.get(frame * channels + channel);
        }
        samples
    }
}

pub(super) struct PcmStreamPlayback {
    pub(super) sound_id: BackendSoundId,
    pub(super) params: PlayParams,
    pub(super) paused: bool,
    /// Position between the ring's first two frames, in `0.0..1.0` after
    /// each output frame consumes whole frames.
    position_frames: f64,
}

impl PcmStreamPlayback {
    pub(super) fn new(sound_id: BackendSoundId, params: PlayParams) -> Self {
        Self {
            sound_id,
            params,
            paused: false,
            position_frames: 0.0,
        }
    }

    /// Mixes what the ring holds into `output`; the rest stays silent. A
    /// stream voice never finishes on its own, so this never reports done.
    ///
    /// Frames whose source pair lies in the ring's contiguous front slice
    /// are mixed in runs (`PcmStreamRun`); the frames that hold the last
    /// pushed frame, that straddle the ring's wrap, or a partial frame at the
    /// end of the buffer take the reference's per-frame steps.
    pub(super) fn mix_into(
        &mut self,
        output: &mut [i32],
        sound: &mut PcmStreamSound,
        mix_format: MixFormat,
    ) -> bool {
        let output_channels = mix_format.channels as usize;
        let source_step = (sound.sample_rate as f64 / mix_format.sample_rate as f64)
            * self.params.pitch.max(0.0) as f64;
        if source_step == 0.0 || output_channels == 0 {
            return false;
        }
        let gains = VoiceGains::new(self.params, output_channels);
        let shape = AnyShape {
            source_channels: sound.channels as usize,
            output_channels,
        };
        let whole_frames_length = output.len() - output.len() % output_channels;
        let (whole_frames, partial_frame) = output.split_at_mut(whole_frames_length);

        let mut mixed = 0;
        while mixed < whole_frames.len() {
            let run = PcmStreamRun {
                position_frames: &mut self.position_frames,
                ring: &mut sound.ring,
                output: &mut whole_frames[mixed..],
                source_step,
            };
            mixed +=
                dispatch(run, shape.source_channels, output_channels, &gains) * output_channels;
            if mixed == whole_frames.len() {
                break;
            }
            let frame = &mut whole_frames[mixed..mixed + output_channels];
            if !self.mix_boundary_frame(frame, sound, source_step, &gains, shape) {
                return false;
            }
            mixed += output_channels;
        }
        if !partial_frame.is_empty() {
            self.mix_boundary_frame(partial_frame, sound, source_step, &gains, shape);
        }
        false
    }

    /// One output frame exactly as the reference mixed it; returns false when
    /// the ring is empty and the rest of the buffer stays silent.
    fn mix_boundary_frame(
        &mut self,
        frame: &mut [i32],
        sound: &mut PcmStreamSound,
        source_step: f64,
        gains: &VoiceGains,
        shape: AnyShape,
    ) -> bool {
        let available = sound.available_frames();
        if available == 0 {
            return false;
        }
        // Interpolate toward the next frame; hold the last one until the
        // game pushes more.
        let current = sound.read_frame(0);
        let next = sound.read_frame(if available > 1 { 1 } else { 0 });
        let channels = shape.source_channels;
        let fraction = self.position_frames as f32;
        mix_boundary_frame(
            gains,
            shape,
            frame,
            &current[..channels],
            &next[..channels],
            fraction,
        );

        self.position_frames += source_step;
        // `as usize` equals `floor() as usize` for every f64 (see the
        // resident mixer).
        let consumed = (self.position_frames as usize).min(available);
        sound.ring.consume(consumed * channels);
        self.position_frames -= consumed as f64;
        if consumed == available {
            // Ran dry mid-step: start the next push at its first frame.
            self.position_frames = 0.0;
        }
        true
    }
}

/// The runs of a pushed-PCM voice in one buffer, over the ring's front slice;
/// returns the number of output frames mixed.
///
/// The position stays in `0.0..1.0` between frames (each frame consumes the
/// whole frames it passed), so a frame interpolates between the first two
/// queued frames. The run keeps the reference's per-frame bookkeeping in
/// local variables (`base` counts the frames consumed) and consumes the ring
/// once at the end, which leaves it as the per-frame consumes did.
struct PcmStreamRun<'a> {
    position_frames: &'a mut f64,
    ring: &'a mut PcmReader,
    output: &'a mut [i32],
    source_step: f64,
}

impl VoiceLoop for PcmStreamRun<'_> {
    type Output = usize;

    fn run<S: FrameShape, G: Gain>(self, shape: S, gains: &ChannelGains<G>) -> usize {
        let source_channels = shape.source_channels();
        let output_channels = shape.output_channels();
        let front = self.ring.front();
        let front_frames = front.len() / source_channels;
        let available = self.ring.len() / source_channels;
        let mut position = *self.position_frames;
        let mut base = 0;
        let mut mixed = 0;

        if self.source_step == 1.0 && position == 0.0 {
            // Equal rates at pitch 1 from the start of a frame: the reference
            // mixed the first queued frame with fraction 0 (that frame
            // itself), stepped to 1.0 and consumed exactly that frame, back
            // at 0.0, for as long as frames were queued.
            let frames = (self.output.len() / output_channels).min(front_frames);
            shape.accumulate_aligned(
                &mut self.output[..frames * output_channels],
                &front[..frames * source_channels],
                gains,
            );
            if frames > 0 {
                base = frames;
                mixed = frames;
                position = 0.0;
            }
        } else {
            for frame in self.output.chunks_exact_mut(output_channels) {
                // Both frames of the pair in the front slice (so at least two
                // are queued, and the reference read frames 0 and 1).
                if base + 1 >= front_frames {
                    break;
                }
                let pair = &front[base * source_channels..(base + 2) * source_channels];
                let (current, next) = pair.split_at(source_channels);
                mix_interpolated_frame(shape, frame, current, next, position as f32, gains);
                position += self.source_step;
                let remaining = available - base;
                let consumed = (position as usize).min(remaining);
                base += consumed;
                position -= consumed as f64;
                if consumed == remaining {
                    position = 0.0;
                }
                mixed += 1;
            }
        }
        if base > 0 {
            self.ring.consume(base * source_channels);
        }
        *self.position_frames = position;
        mixed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mono(rate: u32) -> MixFormat {
        MixFormat {
            sample_rate: rate,
            channels: 1,
        }
    }

    fn mix(
        playback: &mut PcmStreamPlayback,
        sound: &mut PcmStreamSound,
        frames: usize,
    ) -> Vec<i32> {
        let mut output = vec![0; frames];
        assert!(!playback.mix_into(&mut output, sound, mono(4)));
        output
    }

    #[test]
    fn pushes_fill_the_ring_up_to_its_capacity() {
        let (mut writer, _sound) = pcm_stream(
            BackendSoundId::new(1),
            PcmStreamConfig::new(4, 2).buffer_frames(3),
        );
        assert_eq!(writer.free_frames(), 3);
        assert_eq!(writer.push(&[1, 1, 2, 2]), 2);
        assert_eq!(writer.push(&[3, 3, 4, 4]), 1);
        assert_eq!(writer.free_frames(), 0);
        assert_eq!(writer.push(&[5, 5]), 0);
    }

    #[test]
    fn voices_play_pushed_frames_then_silence_and_resume_with_new_pushes() {
        let (mut writer, mut sound) = pcm_stream(
            BackendSoundId::new(1),
            PcmStreamConfig::new(4, 1).buffer_frames(8),
        );
        let mut playback = PcmStreamPlayback::new(BackendSoundId::new(1), PlayParams::default());
        writer.push(&[10, 20, 30]);
        assert_eq!(mix(&mut playback, &mut sound, 5), vec![10, 20, 30, 0, 0]);
        assert_eq!(writer.free_frames(), 8);
        writer.push(&[40, 50]);
        assert_eq!(mix(&mut playback, &mut sound, 3), vec![40, 50, 0]);
    }

    #[test]
    fn slower_streams_interpolate_and_hold_their_last_frame() {
        // A 2 Hz stream into a 4 Hz mix: midpoints between frames.
        let (mut writer, mut sound) = pcm_stream(
            BackendSoundId::new(1),
            PcmStreamConfig::new(2, 1).buffer_frames(8),
        );
        let mut playback = PcmStreamPlayback::new(BackendSoundId::new(1), PlayParams::default());
        writer.push(&[0, 100]);
        assert_eq!(mix(&mut playback, &mut sound, 4), vec![0, 50, 100, 100]);
    }

    #[test]
    fn the_mix_path_does_not_allocate() {
        let (mut writer, mut sound) = pcm_stream(
            BackendSoundId::new(1),
            PcmStreamConfig::new(4, 2).buffer_frames(64),
        );
        let mut playback = PcmStreamPlayback::new(BackendSoundId::new(1), PlayParams::default());
        let samples = [7_i16; 64];
        let mut output = vec![0_i32; 32];
        let format = MixFormat {
            sample_rate: 4,
            channels: 2,
        };
        let allocations = crate::allocation_counter::count_allocations(|| {
            writer.push(&samples);
            playback.mix_into(&mut output, &mut sound, format);
        });
        assert_eq!(allocations, 0);
    }
}
