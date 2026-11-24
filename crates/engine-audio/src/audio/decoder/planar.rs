//! Decoded `symphonia` buffers as planar `f32`, and their conversion to the
//! engine's interleaved `i16` in one pass into the buffer that keeps them.
//!
//! Both of `symphonia`'s decoders the engine uses (MP3 and Vorbis) give
//! planar `f32`. Converting straight into a recycled stream chunk or the
//! resident sound's vector writes each sample once, where
//! `copy_to_slice_interleaved` into a scratch vector and a copy after it
//! wrote it twice. The conversion is `symphonia`'s own
//! (`i16::from_sample`: clamped to [-1, 1], scaled by 32,768, truncated
//! toward zero), so the samples are the ones `copy_to_slice_interleaved`
//! gives.

use std::ops::Range;

use symphonia::core::audio::conv::FromSample;
use symphonia::core::audio::{Audio, GenericAudioBufferRef};

/// A decoded packet and the frame of the sound its first frame is.
pub(in crate::audio) struct PlacedFrames<'a> {
    pub(in crate::audio) position: u64,
    pub(in crate::audio) frames: PlanarFrames<'a>,
}

/// One decoded buffer: up to two planes of `frames` samples.
pub(in crate::audio) struct PlanarFrames<'a> {
    planes: [&'a [f32]; 2],
    channels: u16,
    frames: usize,
}

impl<'a> PlanarFrames<'a> {
    /// The planes of a decoded buffer; mono or stereo `f32` only.
    pub(in crate::audio) fn from_buffer(
        buffer: &GenericAudioBufferRef<'a>,
    ) -> anyhow::Result<Self> {
        let GenericAudioBufferRef::F32(buffer) = buffer else {
            anyhow::bail!("audio decoder gave samples that are not 32-bit floats");
        };
        let frames = buffer.frames();
        let plane = |index| buffer.plane(index).unwrap_or_default();
        let (planes, channels) = match buffer.num_planes() {
            1 => ([plane(0), &[][..]], 1),
            2 => ([plane(0), plane(1)], 2),
            planes => {
                anyhow::bail!("audio decoder gave {planes} channels; the engine plays 1 or 2")
            }
        };
        Ok(Self {
            planes,
            channels,
            frames,
        })
    }

    pub(in crate::audio) fn channels(&self) -> u16 {
        self.channels
    }

    pub(in crate::audio) fn frames(&self) -> usize {
        self.frames
    }

    /// Appends `frames` (a range of this buffer's frames) to `destination`,
    /// interleaved.
    pub(in crate::audio) fn extend_interleaved(
        &self,
        destination: &mut Vec<i16>,
        frames: Range<usize>,
    ) {
        let [left, right] = self.planes;
        if self.channels == 1 {
            destination.extend(left[frames].iter().map(|sample| i16::from_sample(*sample)));
        } else {
            destination.extend(
                left[frames.clone()]
                    .iter()
                    .zip(&right[frames])
                    .flat_map(|(left, right)| [i16::from_sample(*left), i16::from_sample(*right)]),
            );
        }
    }
}
