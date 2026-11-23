//! Resident OGG Vorbis with more than two channels, decoded with `lewton`
//! as before ADR 0090.
//!
//! `symphonia-codec-vorbis` 0.6.0 decodes such streams wrongly: every
//! channel past the first of a test file with one tone per channel came out
//! as other tones or silence, for three to eight channels, where FFmpeg and
//! `lewton` give each channel its tone (`install_tests.rs`). One cause is
//! that it applies a mapping's coupling steps in order where the Vorbis
//! specification (section 4.3.5) applies them in reverse, which matters
//! only with more than one step. Mono and stereo are unaffected and stay
//! with `symphonia`. `lewton` gives the channels interleaved in the order
//! the Vorbis specification defines, which the resident mixer plays as it
//! did before; streamed OGG takes one or two channels, as before.

use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};

use engine_core::DecodedPcm;
use lewton::inside_ogg::OggStreamReader;

use super::{reserve_resident_samples, resident_sample_limit};

/// Decodes a resident OGG Vorbis of any channel count to interleaved
/// samples, within the resident budget.
pub(super) fn decode_ogg_with_lewton(
    bytes: &[u8],
    cancelled: &AtomicBool,
) -> anyhow::Result<DecodedPcm> {
    let mut reader = OggStreamReader::new(Cursor::new(bytes))
        .map_err(|error| anyhow::anyhow!("failed to decode OGG audio: {error}"))?;
    let sample_rate = reader.ident_hdr.audio_sample_rate;
    let channels = u16::from(reader.ident_hdr.audio_channels);
    let limit = resident_sample_limit(sample_rate, channels);
    let mut samples = Vec::new();
    loop {
        if cancelled.load(Ordering::Acquire) {
            anyhow::bail!("software audio decode was cancelled");
        }
        let Some(packet) = reader
            .read_dec_packet_itl()
            .map_err(|error| anyhow::anyhow!("failed to read OGG audio packet: {error}"))?
        else {
            break;
        };
        reserve_resident_samples(&mut samples, packet.len(), limit)?;
        samples.extend_from_slice(&packet);
    }
    if samples.is_empty() {
        anyhow::bail!("OGG decoded no audio");
    }
    DecodedPcm::new(sample_rate, channels, samples)
}
