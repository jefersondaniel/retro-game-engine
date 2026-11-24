//! Codec decode passes for streamed software audio: MP3 and OGG Vorbis, both
//! through `symphonia`.
//!
//! A pass decodes from the start of the sound, or from its loop start, up to
//! the end of the sound or the loop end. Each codec reports where its decoded
//! PCM sits in the sound, in sample frames, and `PassOutput` trims it to the
//! pass's window and converts it straight into recycled chunks of at most
//! `MAX_STREAM_CHUNK_SAMPLES`. The OGG reader, shared with resident decoding,
//! is `audio/decoder/ogg_vorbis.rs`. Worker ownership, restart, and transport
//! live in [`super::worker`]; nothing here runs on the game or audio thread.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use crate::audio::decoder::mp3::Mp3Reader;
use crate::audio::decoder::ogg_vorbis::OggVorbisReader;
use crate::audio::decoder::planar::PlanarFrames;

use super::worker::{
    wait_for_recycled_buffer, DecodePass, DecodePassOutcome, StreamChunk, StreamMessage,
    MAX_STREAM_CHUNK_SAMPLES,
};

/// Where a pass starts and stops, and the chunking of its output.
struct PassOutput<'p, 'a> {
    pass: &'p DecodePass<'a>,
    sample_rate: u32,
    channels: u16,
    /// First frame to emit: 0, or the loop start on passes after the first.
    start: u64,
    /// Frame to stop before: the loop end, when the region has one.
    end: Option<u64>,
    produced_pcm: bool,
}

enum Emit {
    Continue,
    Stop(DecodePassOutcome),
}

impl<'p, 'a> PassOutput<'p, 'a> {
    fn new(pass: &'p DecodePass<'a>, sample_rate: u32, channels: u16) -> Self {
        let start = if pass.from_loop_start {
            pass.loop_region
                .map_or(0, |region| region.start_frame(sample_rate))
        } else {
            0
        };
        Self {
            pass,
            sample_rate,
            channels,
            start,
            end: pass
                .loop_region
                .and_then(|region| region.end_frame(sample_rate)),
            produced_pcm: false,
        }
    }

    /// Sends the frames of a decoded packet (its first at `position`) that
    /// fall inside the pass, converted straight into recycled chunks, and
    /// stops the pass at the loop end.
    fn emit_planar(&mut self, position: u64, decoded: &PlanarFrames<'_>) -> Emit {
        let frames = decoded.frames() as u64;
        let first = self.start.saturating_sub(position).min(frames) as usize;
        let last = self
            .end
            .map_or(frames, |end| end.saturating_sub(position).min(frames))
            as usize;
        let frames_per_chunk = MAX_STREAM_CHUNK_SAMPLES / usize::from(self.channels);
        let mut chunk_start = first;
        while chunk_start < last {
            let chunk_end = (chunk_start + frames_per_chunk).min(last);
            let Some(mut buffer) = wait_for_recycled_buffer(self.pass.recycle, self.pass.cancelled)
            else {
                return Emit::Stop(DecodePassOutcome::Cancelled);
            };
            buffer.clear();
            decoded.extend_interleaved(&mut buffer, chunk_start..chunk_end);
            let message = StreamMessage::Chunk(StreamChunk {
                generation: self.pass.generation,
                sample_rate: self.sample_rate,
                channels: self.channels,
                samples: buffer,
            });
            if self.pass.messages.send(message).is_err() {
                return Emit::Stop(DecodePassOutcome::OutputDisconnected);
            }
            self.produced_pcm = true;
            chunk_start = chunk_end;
        }
        if self.end.is_some_and(|end| position + frames >= end) {
            return Emit::Stop(self.end_of_pass());
        }
        Emit::Continue
    }

    fn end_of_pass(&self) -> DecodePassOutcome {
        DecodePassOutcome::EndOfFile {
            produced_pcm: self.produced_pcm,
        }
    }
}

fn check_stream_channels(codec: &str, channels: u16) -> anyhow::Result<()> {
    if channels == 0 || channels > 2 {
        anyhow::bail!("streamed {codec} has unsupported channel count {channels}");
    }
    Ok(())
}

pub(super) fn stream_mp3_pass(pass: &DecodePass<'_>) -> anyhow::Result<DecodePassOutcome> {
    let mut reader = Mp3Reader::open_shared(Arc::clone(pass.bytes), "streamed MP3")?;
    check_stream_channels("MP3", reader.channels())?;
    let mut output = PassOutput::new(pass, reader.sample_rate(), reader.channels());
    // An accurate seek lands on the packet holding the start, or a few
    // before it; `PassOutput` drops the frames ahead of the start.
    reader.seek_before(output.start, &pass.facts.timestamps)?;
    loop {
        if pass.cancelled.load(Ordering::Acquire) {
            return Ok(DecodePassOutcome::Cancelled);
        }
        let Some(packet) = reader.next_frames(Some(&pass.facts.timestamps))? else {
            break;
        };
        if packet.frames.channels() != output.channels {
            anyhow::bail!("streamed MP3 changed its channel count");
        }
        if let Emit::Stop(outcome) = output.emit_planar(packet.position, &packet.frames) {
            return Ok(outcome);
        }
    }
    if reader.skipped_packets() > 0 {
        eprintln!(
            "streamed MP3 audio: skipped {} undecodable packet(s)",
            reader.skipped_packets()
        );
    }
    Ok(output.end_of_pass())
}

pub(super) fn stream_ogg_pass(pass: &DecodePass<'_>) -> anyhow::Result<DecodePassOutcome> {
    let mut reader = OggVorbisReader::open(Arc::clone(pass.bytes))
        .map_err(|error| anyhow::anyhow!("failed to open streamed OGG: {error:#}"))?;
    check_stream_channels("OGG", reader.channels())?;
    let mut output = PassOutput::new(pass, reader.sample_rate(), reader.channels());
    reader.seek_before(output.start, pass.facts, pass.cancelled)?;
    loop {
        if pass.cancelled.load(Ordering::Acquire) {
            return Ok(DecodePassOutcome::Cancelled);
        }
        let Some(packet) = reader
            .next_frames(Some(&pass.facts.timestamps))
            .map_err(|error| anyhow::anyhow!("failed to decode streamed OGG: {error:#}"))?
        else {
            break;
        };
        if packet.frames.channels() != output.channels {
            anyhow::bail!("streamed OGG changed its channel count");
        }
        if let Emit::Stop(outcome) = output.emit_planar(packet.position, &packet.frames) {
            return Ok(outcome);
        }
    }
    Ok(output.end_of_pass())
}

#[cfg(test)]
mod tests {
    use crate::audio::decoder::frame_positions::StreamFacts;
    mod fuzz;
    mod ogg;

    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc;

    use engine_core::LoopRegion;

    use super::*;
    use crate::audio::stream::worker::STREAM_CHUNK_BUFFER_COUNT;
    use crate::diagnostics::catch_decoder_panic;

    pub(super) type PassDriver = fn(&DecodePass<'_>) -> anyhow::Result<DecodePassOutcome>;

    /// Runs one pass on this thread, recycling every chunk it sends, and
    /// returns the PCM it produced.
    pub(super) fn run_pass(
        driver: PassDriver,
        bytes: &[u8],
        from_loop_start: bool,
        loop_region: Option<LoopRegion>,
    ) -> (Vec<i16>, DecodePassOutcome) {
        let (pcm, outcome) = try_run_pass(driver, bytes, from_loop_start, loop_region);
        (pcm, outcome.expect("pass decodes"))
    }

    /// As [`run_pass`], with the pass's error, under the guard the stream
    /// worker runs every pass with, and the PCM sent before it.
    /// As the stream worker runs passes: a loop pass (`from_loop_start`)
    /// follows a first pass from the start over the same region, sharing
    /// what that pass learnt about the file, so the loop pass may seek.
    pub(super) fn try_run_pass(
        driver: PassDriver,
        bytes: &[u8],
        from_loop_start: bool,
        loop_region: Option<LoopRegion>,
    ) -> (Vec<i16>, anyhow::Result<DecodePassOutcome>) {
        let bytes: Arc<[u8]> = Arc::from(bytes);
        let facts = StreamFacts::default();
        if from_loop_start {
            let _ = try_run_pass_with(driver, &bytes, false, loop_region, &facts);
        }
        try_run_pass_with(driver, &bytes, from_loop_start, loop_region, &facts)
    }

    /// One pass over `bytes` with the stream's `facts`.
    pub(super) fn try_run_pass_with(
        driver: PassDriver,
        bytes: &Arc<[u8]>,
        from_loop_start: bool,
        loop_region: Option<LoopRegion>,
        facts: &StreamFacts,
    ) -> (Vec<i16>, anyhow::Result<DecodePassOutcome>) {
        let (messages, received) = mpsc::sync_channel(1);
        let (recycle_tx, recycle) = mpsc::sync_channel(STREAM_CHUNK_BUFFER_COUNT);
        for _ in 0..STREAM_CHUNK_BUFFER_COUNT {
            recycle_tx
                .send(Vec::with_capacity(MAX_STREAM_CHUNK_SAMPLES))
                .unwrap();
        }
        let cancelled = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let collector = scope.spawn(move || {
                let mut pcm = Vec::new();
                while let Ok(StreamMessage::Chunk(chunk)) = received.recv() {
                    assert!(chunk.samples.len() <= MAX_STREAM_CHUNK_SAMPLES);
                    pcm.extend_from_slice(&chunk.samples);
                    let _ = recycle_tx.send(chunk.samples);
                }
                pcm
            });
            let pass = DecodePass {
                bytes,
                generation: 0,
                from_loop_start,
                loop_region,
                cancelled: &cancelled,
                messages: &messages,
                recycle: &recycle,
                facts,
            };
            let outcome = catch_decoder_panic(|| driver(&pass));
            drop(messages);
            (collector.join().unwrap(), outcome)
        })
    }

    pub(super) const JUMP_OGG: &[u8] = include_bytes!(
        "../../../../../examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg"
    );
    pub(super) const EXCERPT_OGG: &[u8] =
        include_bytes!("../../../../../examples/assets/audio-formats/komiku-adventure-excerpt.ogg");
    const ADVENTURE_MP3: &[u8] =
        include_bytes!("../../../../../examples/assets/komiku-poupi-adventures/adventure.mp3");

    #[test]
    fn ogg_passes_decode_the_whole_stream_or_the_loop_window() {
        let (whole, outcome) = run_pass(stream_ogg_pass, JUMP_OGG, false, None);
        assert_eq!(outcome, DecodePassOutcome::EndOfFile { produced_pcm: true });

        let region = LoopRegion::frames(1_000..3_000).unwrap();
        let (intro, _) = run_pass(stream_ogg_pass, JUMP_OGG, false, Some(region));
        assert_eq!(intro, whole[..3_000]);
        let (looped, _) = run_pass(stream_ogg_pass, JUMP_OGG, true, Some(region));
        assert_eq!(looped, whole[1_000..3_000]);
        let open = LoopRegion::frames(2_500..).unwrap();
        let (to_the_end, _) = run_pass(stream_ogg_pass, JUMP_OGG, true, Some(open));
        assert_eq!(to_the_end, whole[2_500..]);
    }

    #[test]
    fn ogg_loop_passes_seek_and_match_continuous_decoding() {
        let (whole, _) = run_pass(stream_ogg_pass, EXCERPT_OGG, false, None);
        assert_eq!(whole.len(), 66_150);
        // Far enough in that the pass seeks instead of decoding from the top.
        let region = LoopRegion::frames(40_000..50_000).unwrap();
        let (looped, _) = run_pass(stream_ogg_pass, EXCERPT_OGG, true, Some(region));
        assert_eq!(looped, whole[40_000..50_000]);
        let open = LoopRegion::frames(60_001..).unwrap();
        let (to_the_end, _) = run_pass(stream_ogg_pass, EXCERPT_OGG, true, Some(open));
        assert_eq!(to_the_end, whole[60_001..]);
    }

    #[test]
    fn mp3_loop_passes_seek_and_match_continuous_decoding() {
        // A short window ten seconds in: the pass seeks, then trims.
        let region = LoopRegion::frames(441_000..445_410).unwrap();
        let (intro, _) = run_pass(stream_mp3_pass, ADVENTURE_MP3, false, Some(region));
        assert_eq!(intro.len(), 445_410 * 2);
        let (looped, outcome) = run_pass(stream_mp3_pass, ADVENTURE_MP3, true, Some(region));
        assert_eq!(outcome, DecodePassOutcome::EndOfFile { produced_pcm: true });
        assert_eq!(looped, intro[441_000 * 2..]);
    }

    #[test]
    fn mp3_passes_decode_as_the_reference_does() {
        use crate::audio::decoder::mp3_reference_tests::{
            assert_matches_reference, read_reference, JOINT_STEREO_MP3, JOINT_STEREO_REFERENCE,
            MPEG2_MONO_MP3, MPEG2_MONO_REFERENCE, UNTAGGED_VBR_MP3, UNTAGGED_VBR_REFERENCE,
        };
        for (name, mp3, reference) in [
            ("joint stereo", JOINT_STEREO_MP3, JOINT_STEREO_REFERENCE),
            ("MPEG-2 mono", MPEG2_MONO_MP3, MPEG2_MONO_REFERENCE),
            // No gapless header: every frame, to the last.
            ("untagged VBR", UNTAGGED_VBR_MP3, UNTAGGED_VBR_REFERENCE),
        ] {
            let expected = read_reference(reference);
            let (decoded, _) = run_pass(stream_mp3_pass, mp3, false, None);
            assert_matches_reference(name, &decoded, expected.channels, &expected);
        }
    }

    #[test]
    fn mp3_passes_decode_every_frame_of_a_file_without_a_gapless_header() {
        use crate::audio::decoder::mp3_tests::{valid_mp3_with_frame_count, SAMPLES_PER_FRAME};
        // A large first frame: a length estimated from the opening frames'
        // average size would be 24 frames.
        let (decoded, _) = run_pass(
            stream_mp3_pass,
            &valid_mp3_with_frame_count(32),
            false,
            None,
        );
        assert_eq!(decoded.len(), 32 * SAMPLES_PER_FRAME);
    }

    #[test]
    fn mp3_loop_windows_count_the_frames_continuous_decoding_emits() {
        use crate::audio::decoder::decode_mp3;
        use crate::audio::decoder::mp3_tests::LOW_BITRATE_FRAME;
        use std::sync::atomic::AtomicBool;
        // The 576-sample frame repeated, the first one's side info all ones
        // past `main_data_begin`: the decoder rejects it and goes on.
        let mut damaged = LOW_BITRATE_FRAME.repeat(32);
        damaged[5..13].fill(0xff);
        let continuous = decode_mp3(damaged.clone(), &AtomicBool::new(false))
            .unwrap()
            .samples;
        assert_eq!(continuous.len(), 31 * 576, "every other frame plays");
        let (whole, _) = run_pass(stream_mp3_pass, &damaged, false, None);
        assert_eq!(whole, continuous, "a pass from the start");
        for range in [1..65, 4_608..5_184] {
            let region = LoopRegion::frames(range.start as u64..range.end as u64).unwrap();
            let (looped, _) = run_pass(stream_mp3_pass, &damaged, true, Some(region));
            assert!(
                looped[..] == continuous[range.clone()],
                "{range:?}: {} samples against {}",
                looped.len(),
                range.len()
            );
        }
        // Damage before the first emitted frame moves no timestamp against
        // the count, so the loop still seeks; damage after it does, and the
        // loop then decodes from the start.
        let mut damaged_later = LOW_BITRATE_FRAME.repeat(32);
        damaged_later[4 * 72 + 5..4 * 72 + 13].fill(0xff);
        let continuous_later = decode_mp3(damaged_later.clone(), &AtomicBool::new(false))
            .unwrap()
            .samples;
        for (bytes, continuous, seeks) in [
            (&damaged, &continuous, true),
            (&damaged_later, &continuous_later, false),
        ] {
            let bytes: Arc<[u8]> = bytes[..].into();
            let facts = StreamFacts::default();
            let region = LoopRegion::frames(4_608..5_184).unwrap();
            let _ = try_run_pass_with(stream_mp3_pass, &bytes, false, Some(region), &facts);
            let (looped, outcome) =
                try_run_pass_with(stream_mp3_pass, &bytes, true, Some(region), &facts);
            outcome.unwrap();
            assert_eq!(facts.seeks() > 0, seeks);
            assert!(looped[..] == continuous[4_608..5_184], "seeks: {seeks}");
        }
    }

    #[test]
    fn mp3_loop_passes_match_continuous_decoding() {
        use crate::audio::decoder::mp3_reference_tests::JOINT_STEREO_MP3;
        use crate::audio::decoder::mp3_tests::LOW_BITRATE_FRAME;
        // One 576-sample frame repeated: the loop starts on frame 8, whose
        // main data begins in itself, so a seek could land right on it.
        let repeated = LOW_BITRATE_FRAME.repeat(32);
        // Real files, a loop start in the middle of a frame, far enough in
        // to seek (past the 10 frames a 44.1 kHz stereo seek lands early).
        for (name, bytes, range) in [
            ("repeated frame", &repeated[..], 4_608..5_184),
            ("joint stereo excerpt", JOINT_STEREO_MP3, 15_000..16_000),
            ("57 s file", ADVENTURE_MP3, 1_234_567..1_235_567),
        ] {
            let (whole, _) = run_pass(stream_mp3_pass, bytes, false, None);
            let region = LoopRegion::frames(range.start as u64..range.end as u64).unwrap();
            let shared: Arc<[u8]> = bytes.into();
            let facts = StreamFacts::default();
            let _ = try_run_pass_with(stream_mp3_pass, &shared, false, Some(region), &facts);
            let (looped, outcome) =
                try_run_pass_with(stream_mp3_pass, &shared, true, Some(region), &facts);
            outcome.unwrap();
            assert_eq!(facts.seeks(), 1, "{name}: the loop seeks");
            let channels = if name == "repeated frame" { 1 } else { 2 };
            let expected = &whole[range.start * channels..range.end * channels];
            let differing = looped
                .iter()
                .zip(expected)
                .filter(|(looped, expected)| looped != expected)
                .count();
            assert!(
                looped.len() == expected.len() && differing == 0,
                "{name}: {} samples against {}, {differing} differ",
                looped.len(),
                expected.len()
            );
        }
    }

    #[test]
    fn mp3_passes_play_a_file_cut_short_to_its_last_whole_frame() {
        let (clean, _) = run_pass(stream_mp3_pass, ADVENTURE_MP3, false, None);
        let cut = &ADVENTURE_MP3[..ADVENTURE_MP3.len() - 200];

        let (decoded, outcome) = run_pass(stream_mp3_pass, cut, false, None);

        assert_eq!(outcome, DecodePassOutcome::EndOfFile { produced_pcm: true });
        assert!(decoded.len() < clean.len() && decoded.len() > clean.len() - 2 * 2 * 1_152);
        assert_eq!(decoded, clean[..decoded.len()]);
    }

    #[test]
    fn mp3_passes_ignore_text_after_the_last_frame() {
        let (clean, _) = run_pass(stream_mp3_pass, ADVENTURE_MP3, false, None);
        let mut damaged = ADVENTURE_MP3.to_vec();
        damaged.extend_from_slice(b"<br />\n<b>Warning</b>: text appended by a download<br />\n");

        let (decoded, outcome) = run_pass(stream_mp3_pass, &damaged, false, None);

        assert_eq!(outcome, DecodePassOutcome::EndOfFile { produced_pcm: true });
        assert_eq!(decoded, clean);
    }

    #[test]
    fn ogg_passes_ignore_text_after_the_last_page() {
        for bytes in [JUMP_OGG, EXCERPT_OGG] {
            let (clean, _) = run_pass(stream_ogg_pass, bytes, false, None);
            let mut tailed = bytes.to_vec();
            tailed
                .extend_from_slice(b"<br />\n<b>Warning</b>: text appended by a download<br />\n");

            let (decoded, outcome) = run_pass(stream_ogg_pass, &tailed, false, None);

            assert_eq!(outcome, DecodePassOutcome::EndOfFile { produced_pcm: true });
            assert_eq!(decoded, clean);
        }
    }

    #[test]
    fn mp3_passes_skip_a_packet_that_fails_to_decode() {
        let (clean, _) = run_pass(stream_mp3_pass, ADVENTURE_MP3, false, None);
        // Damaged main data in the middle: `symphonia` reports a decode
        // error for the packet holding it.
        let mut damaged = ADVENTURE_MP3.to_vec();
        let middle = damaged.len() / 2;
        for (index, byte) in damaged[middle..middle + 3_000].iter_mut().enumerate() {
            if index % 7 != 0 {
                *byte = 0x55 ^ index as u8;
            }
        }

        let (decoded, outcome) = run_pass(stream_mp3_pass, &damaged, false, None);

        assert_eq!(outcome, DecodePassOutcome::EndOfFile { produced_pcm: true });
        assert!(decoded.len() > clean.len() * 9 / 10);
    }
}
