//! Damaged and hostile OGG and MP3 files through the engine's real decode
//! paths, from a fixed seed so that a failure reproduces.
//!
//! Each case flips bits (anywhere, or in the header pages and frames where a
//! decoder reads sizes and tables), cuts the file short, overwrites a run of
//! bytes, or replaces the file with random bytes. Bit flips are made with and
//! without repairing the container's checksums, so that hostile headers reach
//! the decoder instead of being dropped by the demuxer. Then the case runs a streamed pass
//! from the start, a loop pass that seeks, and the resident decode, under the
//! guard the workers run decodes with. A case passes when no panic escapes,
//! nothing hangs, the output stays within a bound of the sound's length, and
//! no single allocation exceeds [`LARGEST_ALLOCATION_BYTES`]. A panic the
//! guard catches is a failed sound, which is allowed; the test prints how
//! many there were.

use std::sync::atomic::AtomicBool;

use engine_core::LoopRegion;

use super::{try_run_pass, PassDriver, EXCERPT_OGG, JUMP_OGG};
use crate::allocation_counter::largest_allocation;
use crate::audio::decoder::mp3_reference_tests::{JOINT_STEREO_MP3, MPEG2_MONO_MP3};
use crate::audio::decoder::ogg_vorbis::page_checksum;
use crate::audio::decoder::{decode_mp3, decode_ogg};
use crate::audio::stream::codecs::{stream_mp3_pass, stream_ogg_pass};
use crate::diagnostics::catch_decoder_panic;

/// Cases per fixture.
const CASES: usize = 400;
/// The largest single allocation a damaged file may make a decode ask for:
/// what `symphonia`'s Vorbis setup reserves up front for one codebook whose
/// header declares the most entries a 24-bit count holds (2^24 code values
/// of 4 bytes). `symphonia` has no limit to set, and a crafted codebook can
/// ask for more than this (its lookup table is entries × dimensions floats);
/// see ADR 0090. 5,000 cases per fixture (release build) asked for at most
/// 32 MiB for OGG and 144 KiB for MP3, and hit 39 panics in
/// `symphonia-format-ogg`'s Vorbis mapping (`lookup1_values`), each caught
/// as a failed sound, and none in MP3. Before the engine skipped leading
/// ID3v2 tags itself, `symphonia`'s tag reader asked for 16 MiB on a damaged
/// tag (`decoder/mp3.rs`).
const LARGEST_ALLOCATION_BYTES: usize = 64 * 1024 * 1024;
/// How far a damaged file's output may exceed the clean file's, in frames:
/// damaged headers can change the block sizes, and with them each packet's
/// length.
const OUTPUT_GROWTH: usize = 8;

/// A small deterministic generator (xorshift64*), so cases are the same on
/// every run and every target.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound.max(1) as u64) as usize
    }
}

/// The `index`th damaged copy of `clean`; `header_len` bytes at the start
/// hold what the decoder sets itself up from; `repair` makes the container's
/// checksums match the damaged bytes again.
fn damaged(
    clean: &[u8],
    header_len: usize,
    repair: fn(&mut [u8]),
    index: usize,
    random: &mut Seeded,
) -> Vec<u8> {
    let mut bytes = clean.to_vec();
    // Every other bit-flip case keeps the checksums right.
    let repaired = index % 10 < 5;
    match index % 5 {
        0 => {
            for _ in 0..1 + random.below(8) {
                let bit = random.below(bytes.len() * 8);
                bytes[bit / 8] ^= 1 << (bit % 8);
            }
            if repaired {
                repair(&mut bytes);
            }
        }
        1 => {
            for _ in 0..1 + random.below(4) {
                let bit = random.below(header_len * 8);
                bytes[bit / 8] ^= 1 << (bit % 8);
            }
            if repaired {
                repair(&mut bytes);
            }
        }
        2 => bytes.truncate(random.below(bytes.len())),
        3 => {
            let start = random.below(bytes.len());
            let end = (start + 1 + random.below(512)).min(bytes.len());
            for byte in &mut bytes[start..end] {
                *byte = random.next() as u8;
            }
        }
        _ => {
            let length = random.below(clean.len());
            bytes = (0..length).map(|_| random.next() as u8).collect();
            // Half of them start as the format does, to get past the probe.
            if index.is_multiple_of(2) && length >= 4 {
                bytes[..4].copy_from_slice(&clean[..4]);
            }
        }
    }
    bytes
}

/// What the damaged copies of one fixture made the decoders do.
#[derive(Default)]
struct Findings {
    /// Panics the guard caught, each a failed sound.
    panics: usize,
    /// The largest single allocation any decode asked for, in bytes.
    largest_allocation: usize,
}

impl Findings {
    fn record(&mut self, result: &anyhow::Result<()>, largest: usize, label: &str) {
        assert!(
            largest <= LARGEST_ALLOCATION_BYTES,
            "{label}: {largest} bytes"
        );
        self.largest_allocation = self.largest_allocation.max(largest);
        if let Err(error) = result {
            if format!("{error:#}").contains("panicked") {
                self.panics += 1;
            }
        }
    }
}

/// Runs every path on `bytes` and checks the bounds.
fn decode_every_way(
    target: &Target,
    bytes: &[u8],
    clean_samples: usize,
    label: &str,
    findings: &mut Findings,
) {
    let bound = clean_samples * OUTPUT_GROWTH;
    let ((whole, outcome), largest) =
        largest_allocation(|| try_run_pass(target.driver, bytes, false, None));
    assert!(whole.len() <= bound, "{label}: {} samples", whole.len());
    findings.record(&outcome.map(|_| ()), largest, label);

    let region = LoopRegion::frames(1_000..).unwrap();
    let ((looped, outcome), largest) =
        largest_allocation(|| try_run_pass(target.driver, bytes, true, Some(region)));
    assert!(
        looped.len() <= bound,
        "{label}: loop {} samples",
        looped.len()
    );
    findings.record(&outcome.map(|_| ()), largest, label);

    let (decoded, largest) =
        largest_allocation(|| catch_decoder_panic(|| (target.resident)(bytes.to_vec())));
    if let Ok(samples) = &decoded {
        assert!(
            samples.len() <= bound,
            "{label}: resident {} samples",
            samples.len()
        );
    }
    findings.record(&decoded.map(|_| ()), largest, label);
}

/// A format's clean fixture and the engine's paths for it.
struct Target {
    name: &'static str,
    clean: &'static [u8],
    /// Bytes at the start that hold what the decoder sets itself up from.
    header_len: usize,
    repair: fn(&mut [u8]),
    driver: PassDriver,
    resident: fn(Vec<u8>) -> anyhow::Result<Vec<i16>>,
}

fn fuzz(target: Target, seed: u64) {
    let clean_samples = (target.resident)(target.clean.to_vec())
        .expect("clean fixture decodes")
        .len();
    let mut random = Seeded(seed);
    let mut findings = Findings::default();
    for index in 0..CASES {
        let bytes = damaged(
            target.clean,
            target.header_len,
            target.repair,
            index,
            &mut random,
        );
        let label = format!("{} case {index}", target.name);
        decode_every_way(&target, &bytes, clean_samples, &label, &mut findings);
    }
    eprintln!(
        "{}: {CASES} damaged copies, {} decoder panics caught as failed sounds, largest allocation {} bytes",
        target.name, findings.panics, findings.largest_allocation
    );
}

/// Recomputes the checksum of every Ogg page whose header and segment
/// table still describe a page within the file.
fn repair_ogg_checksums(bytes: &mut [u8]) {
    let mut at = 0;
    while at + 27 <= bytes.len() && &bytes[at..at + 4] == b"OggS" {
        let segments = usize::from(bytes[at + 26]);
        let Some(table) = bytes.get(at + 27..at + 27 + segments) else {
            return;
        };
        let length = 27 + segments + table.iter().map(|size| usize::from(*size)).sum::<usize>();
        let Some(page) = bytes.get_mut(at..at + length) else {
            return;
        };
        let checksum = page_checksum(page);
        page[22..26].copy_from_slice(&checksum.to_le_bytes());
        at += length;
    }
}

fn resident_ogg(bytes: Vec<u8>) -> anyhow::Result<Vec<i16>> {
    decode_ogg(bytes, &AtomicBool::new(false)).map(|pcm| pcm.samples)
}

#[test]
fn damaged_ogg_files_fail_or_play_without_panics_or_runaway_memory() {
    // The identification, comment and setup pages end at byte 3,376 in the
    // excerpt and 3,931 in the jump sound.
    let ogg = |name, clean, header_len| Target {
        name,
        clean,
        header_len,
        repair: repair_ogg_checksums,
        driver: stream_ogg_pass,
        resident: resident_ogg,
    };
    fuzz(ogg("excerpt OGG", EXCERPT_OGG, 3_376), 0x0dd5_eed1);
    fuzz(ogg("jump OGG", JUMP_OGG, 3_931), 0x0dd5_eed2);
}

/// MP3 frames carry no checksum the decoders check.
fn keep_as_is(_bytes: &mut [u8]) {}

/// A resident MP3 as the engine loads it: the loader finds the frames, and
/// the backend decodes them.
fn resident_mp3(bytes: Vec<u8>) -> anyhow::Result<Vec<i16>> {
    let sound = engine_core::decode_sound_data("fuzz.mp3", bytes)?;
    match sound.payload {
        engine_core::SoundPayload::Encoded { bytes, .. } => {
            decode_mp3(bytes, &AtomicBool::new(false)).map(|pcm| pcm.samples)
        }
        // Damage that makes the first frame claim a low bitrate can route a
        // short file to streaming; the streamed passes cover that.
        _ => Ok(Vec::new()),
    }
}

#[test]
fn damaged_mp3_files_fail_or_play_without_panics_or_runaway_memory() {
    // The Info frame and the first audio frames: 1,000 bytes of each.
    let mp3 = |name, clean| Target {
        name,
        clean,
        header_len: 1_000,
        repair: keep_as_is,
        driver: stream_mp3_pass,
        resident: resident_mp3,
    };
    fuzz(mp3("joint stereo MP3", JOINT_STEREO_MP3), 0x0dd5_eed3);
    fuzz(mp3("MPEG-2 mono MP3", MPEG2_MONO_MP3), 0x0dd5_eed4);
}
