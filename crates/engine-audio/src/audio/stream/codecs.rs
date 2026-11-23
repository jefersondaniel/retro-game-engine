//! Codec decode passes for streamed software audio: MP3 through `symphonia`
//! and OGG Vorbis through `lewton`.
//!
//! A pass decodes from the start of the sound, or from its loop start, up to
//! the end of the sound or the loop end. Each codec reports where its decoded
//! PCM sits in the sound, in sample frames, and `PassOutput` trims it to the
//! pass's window and splits it into recycled chunks of at most
//! `MAX_STREAM_CHUNK_SAMPLES`. Worker ownership, restart, and transport live in
//! [`super::worker`]; nothing here runs on the game or audio thread.

use std::io::Cursor;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use lewton::inside_ogg::OggStreamReader;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Timestamp;

use super::worker::{
    wait_for_recycled_buffer, DecodePass, DecodePassOutcome, StreamChunk, StreamMessage,
    MAX_STREAM_CHUNK_SAMPLES,
};

/// How far before a loop start an OGG seek aims. Vorbis spends the first
/// packet after a seek priming its window (up to 4,096 frames of output), and
/// a page seek lands on the page boundary before its target; aiming this far
/// back keeps the loop start inside the decoded output.
const OGG_SEEK_PREROLL_FRAMES: u64 = 8_192;

/// Undecodable MP3 packets in a row a pass skips before failing. Players
/// skip a packet that fails to decode (a frame whose bit reservoir is
/// missing, damaged main data) and play on; this many in a row (about a
/// second) means the stream is not MP3 audio any more.
const MAX_CONSECUTIVE_MP3_DECODE_ERRORS: usize = 38;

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

    /// Sends the part of `samples` (interleaved, first frame at `position`)
    /// that falls inside the pass, and stops the pass at the loop end.
    fn emit(&mut self, position: u64, samples: &[i16]) -> Emit {
        let channels = self.channels as usize;
        let frames = (samples.len() / channels) as u64;
        let first = self.start.saturating_sub(position).min(frames) as usize;
        let last = self
            .end
            .map_or(frames, |end| end.saturating_sub(position).min(frames))
            as usize;
        if first < last {
            for chunk in samples[first * channels..last * channels].chunks(MAX_STREAM_CHUNK_SAMPLES)
            {
                let Some(mut buffer) =
                    wait_for_recycled_buffer(self.pass.recycle, self.pass.cancelled)
                else {
                    return Emit::Stop(DecodePassOutcome::Cancelled);
                };
                buffer.clear();
                buffer.extend_from_slice(chunk);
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
            }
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
    let source = Box::new(Cursor::new(Arc::clone(pass.bytes)));
    let stream = MediaSourceStream::new(source, Default::default());
    let mut hint = Hint::new();
    hint.with_extension("mp3");
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|error| anyhow::anyhow!("failed to probe streamed MP3 audio: {error}"))?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| anyhow::anyhow!("streamed MP3 has no default audio track"))?;
    let codec_params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .ok_or_else(|| anyhow::anyhow!("streamed MP3 track has no audio codec parameters"))?;
    let track_id = track.id;
    let sample_rate = codec_params
        .sample_rate
        .ok_or_else(|| anyhow::anyhow!("streamed MP3 track has no sample rate"))?;
    let channels = codec_params
        .channels
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("streamed MP3 track has no channel layout"))?
        .count() as u16;
    check_stream_channels("MP3", channels)?;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(codec_params, &AudioDecoderOptions::default())
        .map_err(|error| anyhow::anyhow!("failed to create streamed MP3 decoder: {error}"))?;
    let mut output = PassOutput::new(pass, sample_rate, channels);
    if output.start > 0 {
        // An accurate seek lands on the packet holding the start, or a few
        // before it; `PassOutput` drops the frames ahead of the start.
        let ts = Timestamp::try_from(output.start)
            .map_err(|_| anyhow::anyhow!("streamed MP3 loop start is out of range"))?;
        format
            .seek(SeekMode::Accurate, SeekTo::Timestamp { ts, track_id })
            .map_err(|error| {
                anyhow::anyhow!("failed to seek streamed MP3 to its loop start: {error}")
            })?;
        decoder.reset();
    }
    let mut samples = Vec::with_capacity(MAX_STREAM_CHUNK_SAMPLES);
    let mut skipped_packets = 0;
    let mut consecutive_errors = 0;

    loop {
        if pass.cancelled.load(Ordering::Acquire) {
            return Ok(DecodePassOutcome::Cancelled);
        }
        let Some(packet) = format.next_packet()? else {
            break;
        };
        if packet.track_id != track_id {
            continue;
        }
        // Packet timestamps count frames from the start of the stream.
        let position = packet.pts.get().max(0) as u64;
        match decoder.decode(&packet) {
            Ok(buffer) => {
                consecutive_errors = 0;
                if buffer.samples_interleaved() > MAX_STREAM_CHUNK_SAMPLES {
                    anyhow::bail!(
                        "streamed MP3 decoder produced {} samples, exceeding chunk maximum {MAX_STREAM_CHUNK_SAMPLES}",
                        buffer.samples_interleaved()
                    );
                }
                samples.clear();
                samples.resize(buffer.samples_interleaved(), 0);
                buffer.copy_to_slice_interleaved(samples.as_mut_slice());
                if let Emit::Stop(outcome) = output.emit(position, &samples) {
                    return Ok(outcome);
                }
            }
            Err(SymphoniaError::DecodeError(error)) => {
                skipped_packets += 1;
                consecutive_errors += 1;
                if consecutive_errors > MAX_CONSECUTIVE_MP3_DECODE_ERRORS {
                    anyhow::bail!(
                        "failed to decode {consecutive_errors} streamed MP3 packets in a row: {error}"
                    );
                }
            }
            Err(SymphoniaError::ResetRequired) => {
                anyhow::bail!("streamed MP3 decoder reset is not supported in software audio");
            }
            Err(error) => {
                return Err(anyhow::anyhow!(
                    "failed to decode streamed MP3 packet: {error}"
                ));
            }
        }
    }
    if skipped_packets > 0 {
        eprintln!("streamed MP3 audio: skipped {skipped_packets} undecodable packet(s)");
    }
    Ok(output.end_of_pass())
}

pub(super) fn stream_ogg_pass(pass: &DecodePass<'_>) -> anyhow::Result<DecodePassOutcome> {
    let open = || {
        OggStreamReader::new(Cursor::new(Arc::clone(pass.bytes)))
            .map_err(|error| anyhow::anyhow!("failed to read streamed OGG headers: {error}"))
    };
    let reader = open()?;
    let sample_rate = reader.ident_hdr.audio_sample_rate;
    let channels = reader.ident_hdr.audio_channels as u16;
    check_stream_channels("OGG", channels)?;
    let mut output = PassOutput::new(pass, sample_rate, channels);
    let (mut reader, mut position) = if output.start > OGG_SEEK_PREROLL_FRAMES {
        let seeked = seek_ogg(open, output.start, channels)?;
        let at = seeked.position;
        if let Emit::Stop(outcome) = output.emit(at, &seeked.samples) {
            return Ok(outcome);
        }
        (
            seeked.reader,
            at + (seeked.samples.len() / channels as usize) as u64,
        )
    } else {
        (reader, 0)
    };

    loop {
        if pass.cancelled.load(Ordering::Acquire) {
            return Ok(DecodePassOutcome::Cancelled);
        }
        let Some(packet) = read_ogg_packet(&mut reader)? else {
            break;
        };
        let at = position;
        position += (packet.len() / channels as usize) as u64;
        if let Emit::Stop(outcome) = output.emit(at, &packet) {
            return Ok(outcome);
        }
    }
    Ok(output.end_of_pass())
}

type OggReader = OggStreamReader<Cursor<Arc<[u8]>>>;

fn read_ogg_packet(reader: &mut OggReader) -> anyhow::Result<Option<Vec<i16>>> {
    reader
        .read_dec_packet_itl()
        .map_err(|error| anyhow::anyhow!("failed to decode streamed OGG packet: {error}"))
}

/// A reader positioned after a seek, with the PCM decoded since the seek and
/// the frame where that PCM starts.
struct OggSeek {
    reader: OggReader,
    position: u64,
    samples: Vec<i16>,
}

/// Seeks ahead of `start` and decodes until the output can be placed.
///
/// A page seek lands at an unknown frame. The first page that ends after it
/// reports its granule position, the frame where that page's output ends,
/// which places everything decoded since the seek. The stream's final page is
/// the exception: lewton trims the final packet to the stream's length only
/// when it knew the position before that page, so a placement there can be
/// off by the encoder's padding. Then the seek retries from further back.
fn seek_ogg(
    open: impl Fn() -> anyhow::Result<OggReader>,
    start: u64,
    channels: u16,
) -> anyhow::Result<OggSeek> {
    let mut preroll = OGG_SEEK_PREROLL_FRAMES;
    while preroll < start {
        let mut reader = open()?;
        reader
            .seek_absgp_pg(start - preroll)
            .map_err(|error| anyhow::anyhow!("failed to seek streamed OGG: {error}"))?;
        let mut samples = Vec::new();
        while let Some(packet) = read_ogg_packet(&mut reader)? {
            samples.extend_from_slice(&packet);
            let Some(page_end) = reader.get_last_absgp() else {
                continue;
            };
            // Placed unless that was the final packet.
            let Some(next) = read_ogg_packet(&mut reader)? else {
                break;
            };
            let position = page_end.saturating_sub((samples.len() / channels as usize) as u64);
            samples.extend_from_slice(&next);
            return Ok(OggSeek {
                reader,
                position,
                samples,
            });
        }
        preroll = preroll.saturating_mul(4);
    }
    // Close to the start of the stream: decode from the top.
    Ok(OggSeek {
        reader: open()?,
        position: 0,
        samples: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc;

    use engine_core::LoopRegion;

    use super::*;
    use crate::audio::stream::worker::STREAM_CHUNK_BUFFER_COUNT;

    /// Runs one pass on this thread, recycling every chunk it sends, and
    /// returns the PCM it produced.
    fn run_pass(
        driver: fn(&DecodePass<'_>) -> anyhow::Result<DecodePassOutcome>,
        bytes: &[u8],
        from_loop_start: bool,
        loop_region: Option<LoopRegion>,
    ) -> (Vec<i16>, DecodePassOutcome) {
        let bytes: Arc<[u8]> = Arc::from(bytes);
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
                bytes: &bytes,
                generation: 0,
                from_loop_start,
                loop_region,
                cancelled: &cancelled,
                messages: &messages,
                recycle: &recycle,
            };
            let outcome = driver(&pass).expect("pass decodes");
            drop(messages);
            (collector.join().unwrap(), outcome)
        })
    }

    const JUMP_OGG: &[u8] = include_bytes!(
        "../../../../../examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg"
    );
    const EXCERPT_OGG: &[u8] =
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
