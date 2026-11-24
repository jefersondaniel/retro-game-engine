//! What streamed and resident OGG Vorbis give for loop starts anywhere in a
//! file, and for the ways an Ogg file goes wrong. The rules are in
//! `audio/decoder/ogg_vorbis.rs`.
//!
//! Fixtures: the 3 s excerpt has three audio pages (ending at frames 22,016,
//! 44,544 and 66,150) and blocks of two sizes; the jump sound has a single
//! audio page, which is also its last.

use std::sync::atomic::AtomicBool;

use engine_core::LoopRegion;

use super::{run_pass, try_run_pass, try_run_pass_with, EXCERPT_OGG, JUMP_OGG};
use crate::audio::decoder::decode_ogg;
use crate::audio::decoder::frame_positions::StreamFacts;
use crate::audio::decoder::ogg_vorbis::{page_checksum, OggVorbisReader};
use crate::audio::stream::codecs::stream_ogg_pass;
use crate::audio::stream::worker::DecodePassOutcome;

const EXCERPT_FRAMES: usize = 66_150;
const EXCERPT_LAST_PAGE_START: u64 = 44_544;
const JUMP_FRAMES: usize = 7_054;
const TWO_STREAMS_OGG: &[u8] = include_bytes!(
    "../../../../../../../examples/assets/audio-formats/komiku-adventure-two-streams.ogg"
);

/// Asserts two decodes are equal, saying where they first differ instead of
/// printing both.
#[track_caller]
fn assert_same(decoded: &[i16], expected: &[i16], label: &str) {
    let first = decoded.iter().zip(expected).position(|(a, b)| a != b);
    assert!(
        decoded.len() == expected.len() && first.is_none(),
        "{label}: {} frames against {}, first difference at {first:?}",
        decoded.len(),
        expected.len()
    );
}

fn whole(bytes: &[u8]) -> Vec<i16> {
    run_pass(stream_ogg_pass, bytes, false, None).0
}

fn from_loop_start(bytes: &[u8], region: LoopRegion) -> Vec<i16> {
    let (pcm, outcome) = run_pass(stream_ogg_pass, bytes, true, Some(region));
    assert_eq!(outcome, DecodePassOutcome::EndOfFile { produced_pcm: true });
    pcm
}

fn resident(bytes: &[u8]) -> anyhow::Result<Vec<i16>> {
    decode_ogg(bytes.to_vec(), &AtomicBool::new(false)).map(|pcm| pcm.samples)
}

#[test]
fn whole_passes_and_resident_decodes_give_the_length_the_last_page_states() {
    for (bytes, frames) in [(EXCERPT_OGG, EXCERPT_FRAMES), (JUMP_OGG, JUMP_FRAMES)] {
        let streamed = whole(bytes);
        assert_eq!(streamed.len(), frames);
        assert_same(&resident(bytes).unwrap(), &streamed, "resident");
    }
}

#[test]
fn the_excerpt_has_short_and_long_blocks() {
    // Loop starts below fall inside both kinds of packet.
    let mut reader = OggVorbisReader::open(EXCERPT_OGG.into()).unwrap();
    let mut sizes = std::collections::BTreeSet::new();
    while let Some(packet) = reader.next_frames(None).unwrap() {
        sizes.insert(packet.frames.frames());
    }
    assert!(sizes.len() > 1, "{sizes:?}");
}

#[test]
fn loop_passes_match_continuous_decoding_wherever_the_loop_starts() {
    let excerpt = whole(EXCERPT_OGG);
    // The first packets, a page boundary on each side, inside the last page
    // (where a seek that lands on it would be early by the end padding), the
    // last frame.
    let last_page = EXCERPT_LAST_PAGE_START as usize;
    for start in [
        1,
        127,
        128,
        700,
        2_047,
        22_015,
        22_016,
        22_017,
        30_001,
        last_page - 1,
        last_page,
        last_page + 1,
        50_000,
        60_001,
        65_000,
        EXCERPT_FRAMES - 1,
    ] {
        let open = LoopRegion::frames(start as u64..).unwrap();
        assert_same(
            &from_loop_start(EXCERPT_OGG, open),
            &excerpt[start..],
            &format!("excerpt from {start}"),
        );
        let end = (start + 3_000).min(EXCERPT_FRAMES);
        let closed = LoopRegion::frames(start as u64..end as u64).unwrap();
        assert_same(
            &from_loop_start(EXCERPT_OGG, closed),
            &excerpt[start..end],
            &format!("excerpt {start}..{end}"),
        );
    }
    // A single audio page, which is also the last.
    let jump = whole(JUMP_OGG);
    for start in [1, 128, 3_000, JUMP_FRAMES - 1] {
        let open = LoopRegion::frames(start as u64..).unwrap();
        assert_same(
            &from_loop_start(JUMP_OGG, open),
            &jump[start..],
            &format!("jump from {start}"),
        );
    }
}

#[test]
fn a_file_cut_short_plays_to_where_it_was_cut() {
    let excerpt = whole(EXCERPT_OGG);
    // Inside the header pages, inside each audio page, a few bytes short.
    for cut in [
        100,
        3_500,
        5_000,
        8_000,
        11_000,
        14_000,
        EXCERPT_OGG.len() - 3,
    ] {
        let bytes = &EXCERPT_OGG[..cut];
        let (pcm, outcome) = try_run_pass(stream_ogg_pass, bytes, false, None);
        match outcome {
            // A pass whose pages are all cut away plays nothing; the worker
            // fails such a stream rather than looping it.
            Ok(DecodePassOutcome::EndOfFile { .. }) => {}
            // Cut before the first audio page ends (byte 7,187): the reader
            // does not open, as nothing in the file can be played.
            Err(error) => {
                assert!(cut < 7_187, "cut at {cut}: {error:#}");
                assert!(resident(bytes).is_err());
                continue;
            }
            Ok(other) => panic!("cut at {cut}: {other:?}"),
        }
        assert_same(&pcm, &excerpt[..pcm.len()], &format!("cut at {cut}"));
        assert_same(
            &resident(bytes).unwrap(),
            &pcm,
            &format!("resident cut at {cut}"),
        );
        // A loop pass seeks only when the length is known, and else decodes
        // from the start; it never fails on the cut.
        let region = LoopRegion::frames(30_000..).unwrap();
        let (looped, outcome) = try_run_pass(stream_ogg_pass, bytes, true, Some(region));
        assert!(outcome.is_ok(), "cut at {cut}: {outcome:?}");
        assert_eq!(
            looped,
            excerpt[30_000.min(pcm.len())..pcm.len()],
            "cut at {cut}"
        );
    }
}

#[test]
fn a_long_text_after_the_last_page_still_plays_the_whole_file() {
    // 70 KiB: more than the demuxer searches back from the end for the last
    // page (65,307 bytes), so it finds none there.
    let line = b"<b>Warning</b>: text appended by a download<br />\n";
    let mut texted = EXCERPT_OGG.to_vec();
    texted.extend(line.iter().cycle().take(70 * 1024));
    let clean = whole(EXCERPT_OGG);

    let (pcm, outcome) = try_run_pass(stream_ogg_pass, &texted, false, None);

    assert!(outcome.is_ok(), "streamed: {outcome:?}");
    assert_same(&pcm, &clean, "streamed");
    assert_same(&resident(&texted).unwrap(), &clean, "resident");
    // Without the length, a loop pass decodes from the start.
    let region = LoopRegion::frames(30_000..).unwrap();
    assert_same(&from_loop_start(&texted, region), &clean[30_000..], "loop");
}

#[test]
fn a_damaged_page_is_skipped_and_play_goes_on() {
    let excerpt = whole(EXCERPT_OGG);
    // Bytes in the middle of the second audio page: its checksum fails.
    let mut damaged = EXCERPT_OGG.to_vec();
    for byte in &mut damaged[8_000..8_200] {
        *byte ^= 0x5a;
    }

    let (pcm, outcome) = run_pass(stream_ogg_pass, &damaged, false, None);

    assert_eq!(outcome, DecodePassOutcome::EndOfFile { produced_pcm: true });
    // The page's 22,528 frames are gone, the third page's follow on.
    assert!(pcm.len() < EXCERPT_FRAMES - 20_000, "{} frames", pcm.len());
    assert_same(&pcm[..20_000], &excerpt[..20_000], "before the damage");
    assert_same(&resident(&damaged).unwrap(), &pcm, "resident");
}

const COIN_OGG: &[u8] = include_bytes!(
    "../../../../../../../examples/assets/kenney-new-platformer-pack/sounds/sfx_coin.ogg"
);

#[test]
fn a_chained_file_plays_each_link_of_the_same_format_in_turn() {
    // Two 44.1 kHz mono links with their own serial numbers.
    assert_ne!(JUMP_OGG[14..18], COIN_OGG[14..18]);
    let mut chained = JUMP_OGG.to_vec();
    chained.extend_from_slice(COIN_OGG);
    let mut expected = whole(JUMP_OGG);
    let first_link = expected.len();
    expected.extend(whole(COIN_OGG));

    let (pcm, outcome) = run_pass(stream_ogg_pass, &chained, false, None);

    assert_eq!(outcome, DecodePassOutcome::EndOfFile { produced_pcm: true });
    assert_same(&pcm, &expected, "both links");
    assert_same(&resident(&chained).unwrap(), &expected, "resident");
    // Loops inside the second link, and across the join.
    for range in [
        first_link + 100..first_link + 600,
        first_link - 50..first_link + 50,
    ] {
        let region = LoopRegion::frames(range.start as u64..range.end as u64).unwrap();
        assert_same(
            &from_loop_start(&chained, region),
            &expected[range.clone()],
            &format!("chained {range:?}"),
        );
    }
}

#[test]
fn a_chained_link_of_another_format_ends_the_sound() {
    // The excerpt is 22,050 Hz: it can't be mixed at the first link's rate,
    // so the sound is the first link, and it ends cleanly.
    let mut chained = JUMP_OGG.to_vec();
    chained.extend_from_slice(EXCERPT_OGG);

    let (pcm, outcome) = run_pass(stream_ogg_pass, &chained, false, None);

    assert_eq!(outcome, DecodePassOutcome::EndOfFile { produced_pcm: true });
    assert_same(&pcm, &whole(JUMP_OGG), "first link");
    assert_same(&resident(&chained).unwrap(), &pcm, "resident");
}

#[test]
fn a_chained_link_of_more_than_two_channels_ends_the_sound() {
    use crate::audio::decoder::install_tests::with_channels;
    const SIX_CHANNEL_OGG: &[u8] = include_bytes!(
        "../../../../../../../examples/assets/audio-formats/six-channel-tones-48000.ogg"
    );
    // A real six-channel link, and one whose header says nine channels.
    for second in [SIX_CHANNEL_OGG.to_vec(), with_channels(SIX_CHANNEL_OGG, 9)] {
        let mut chained = JUMP_OGG.to_vec();
        chained.extend_from_slice(&second);
        let (pcm, outcome) = run_pass(stream_ogg_pass, &chained, false, None);
        assert_eq!(outcome, DecodePassOutcome::EndOfFile { produced_pcm: true });
        assert_same(&pcm, &whole(JUMP_OGG), "first link");
        assert_same(&resident(&chained).unwrap(), &pcm, "resident");
    }
}

#[test]
fn a_file_with_two_logical_streams_is_refused() {
    // `symphonia`'s seek would loop forever on the other stream's packets,
    // so the file is refused before any seek, streamed or resident.
    let region = LoopRegion::frames(1_000..).unwrap();
    let (pcm, outcome) = try_run_pass(stream_ogg_pass, TWO_STREAMS_OGG, true, Some(region));
    let error = format!("{:#}", outcome.unwrap_err());
    assert!(error.contains("2 logical streams"), "{error}");
    assert!(pcm.is_empty());
    let error = format!("{:#}", resident(TWO_STREAMS_OGG).unwrap_err());
    assert!(error.contains("2 logical streams"), "{error}");
}

/// `bytes` with `offset` added to the granule position of every page on
/// which an audio packet ends, page checksums recomputed, packets untouched:
/// a stream whose first audio frame is not timestamp 0, as some encoders
/// and FFmpeg's stream copies write.
fn with_granule_offset(bytes: &[u8], offset: u64) -> Vec<u8> {
    with_granules(bytes, |granule| granule + offset)
}

/// `bytes` with `change` applied to the granule position of every page on
/// which an audio packet ends, page checksums recomputed, packets untouched.
fn with_granules(bytes: &[u8], change: impl Fn(u64) -> u64) -> Vec<u8> {
    with_granules_at(bytes, |_, granule| change(granule))
}

/// As [`with_granules`], `change` also given where the page starts.
fn with_granules_at(bytes: &[u8], change: impl Fn(usize, u64) -> u64) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    let mut at = 0;
    while at + 27 <= bytes.len() {
        let segments = usize::from(bytes[at + 26]);
        let body: usize = bytes[at + 27..at + 27 + segments]
            .iter()
            .map(|size| usize::from(*size))
            .sum();
        let length = 27 + segments + body;
        let granule = u64::from_le_bytes(bytes[at + 6..at + 14].try_into().unwrap());
        // Header pages say 0, pages on which no packet ends say all ones.
        if granule != 0 && granule != u64::MAX {
            bytes[at + 6..at + 14].copy_from_slice(&change(at, granule).to_le_bytes());
            bytes[at + 22..at + 26].fill(0);
            let checksum = page_checksum(&bytes[at..at + length]);
            bytes[at + 22..at + 26].copy_from_slice(&checksum.to_le_bytes());
        }
        at += length;
    }
    bytes
}

#[test]
fn loops_count_frames_from_the_first_audible_frame_whatever_its_timestamp() {
    let shifted = with_granule_offset(EXCERPT_OGG, 4_096);
    let whole = whole(&shifted);
    assert_same(
        &whole,
        &self::whole(EXCERPT_OGG),
        "the shifted file plays the same",
    );
    // A window in the first page (decoded from the start) and one on a later
    // page (reached by a seek, whose target converts back to a timestamp).
    for range in [1..65, 30_001..33_001, 50_000..50_064] {
        let region = LoopRegion::frames(range.start as u64..range.end as u64).unwrap();
        assert_same(
            &from_loop_start(&shifted, region),
            &whole[range.clone()],
            &format!("shifted {range:?}"),
        );
    }
    assert_same(&resident(&shifted).unwrap(), &whole, "resident");
}

/// Asserts the loop pass over `range` gives the same frames as continuous
/// decoding, streamed and resident.
#[track_caller]
fn assert_window(bytes: &[u8], range: std::ops::Range<usize>, label: &str) {
    let continuous = whole(bytes);
    assert_same(
        &resident(bytes).unwrap(),
        &continuous,
        &format!("{label}: resident"),
    );
    let region = LoopRegion::frames(range.start as u64..range.end as u64).unwrap();
    let (looped, _) = run_pass(stream_ogg_pass, bytes, true, Some(region));
    assert_same(
        &looped,
        &continuous[range.clone()],
        &format!("{label} {range:?}"),
    );
}

#[test]
fn frame_zero_is_the_first_frame_continuous_decoding_gives() {
    // A single audio page whose granule position says it ends 4,096 frames
    // later than its packets do.
    assert_window(&with_granule_offset(JUMP_OGG, 4_096), 1..65, "jump +4,096");
    // Audio pages 64 frames earlier: the first packet starts before 0.
    let earlier = with_granules(EXCERPT_OGG, |granule| granule - 64);
    for range in [512..576, 30_001..30_065, 50_000..50_064] {
        assert_window(&earlier, range, "excerpt -64");
    }
}

#[test]
fn a_link_ending_in_padding_is_followed_at_once_by_the_next() {
    // The jump sound's last granule moved back so its final packets are all
    // padding, then the coin sound.
    let padded = with_granules(JUMP_OGG, |granule| granule - 1_500);
    let mut chained = padded.clone();
    chained.extend_from_slice(COIN_OGG);
    let join = whole(&padded).len();
    assert_window(&chained, join - 50..join + 50, "across the join");
    assert_window(&chained, join + 10..join + 74, "after the join");
}

/// A first pass from the start, then a loop pass over `range`, sharing the
/// stream's facts as the worker does: the loop pass's frames, and whether it
/// seeked.
fn loop_pass_seeks(bytes: &[u8], range: std::ops::Range<usize>) -> (Vec<i16>, bool) {
    let bytes: std::sync::Arc<[u8]> = bytes.into();
    let facts = StreamFacts::default();
    let region = LoopRegion::frames(range.start as u64..range.end as u64).unwrap();
    let (_, first) = try_run_pass_with(stream_ogg_pass, &bytes, false, Some(region), &facts);
    first.unwrap();
    let (looped, outcome) = try_run_pass_with(stream_ogg_pass, &bytes, true, Some(region), &facts);
    outcome.unwrap();
    (looped, facts.seeks() > 0)
}

#[test]
fn a_loop_seeks_only_where_the_file_shows_a_seek_is_exact() {
    let excerpt = whole(EXCERPT_OGG);
    // One plain link: the loop seeks, and lands exactly.
    let (looped, seeked) = loop_pass_seeks(EXCERPT_OGG, 30_001..30_065);
    assert!(seeked, "a plain file seeks");
    assert_same(&looped, &excerpt[30_001..30_065], "plain");

    // A damaged second page: the frames after it no longer match their
    // timestamps, so a loop after it decodes from the start.
    let mut damaged = EXCERPT_OGG.to_vec();
    for byte in &mut damaged[8_000..8_200] {
        *byte ^= 0x5a;
    }
    let recovered = whole(&damaged);
    let (looped, seeked) = loop_pass_seeks(&damaged, 30_001..30_065);
    assert!(!seeked, "a damaged file does not seek past the damage");
    assert_same(&looped, &recovered[30_001..30_065], "damaged");

    // A chain: the second link's timestamps start again.
    let mut chained = JUMP_OGG.to_vec();
    chained.extend_from_slice(COIN_OGG);
    let continuous = whole(&chained);
    let (looped, seeked) = loop_pass_seeks(&chained, 9_000..9_064);
    assert!(!seeked, "a chain does not seek into its second link");
    assert_same(&looped, &continuous[9_000..9_064], "chained");
}

/// One link holding `bytes`' audio pages twice: the second copy's granule
/// positions are the first's plus `offset`, so with an offset smaller than
/// the first copy's length, the second copy's pages say they hold frames
/// the first copy's later pages hold, with other audio. Pages renumbered,
/// checksums recomputed.
fn audio_twice(bytes: &[u8], offset: u64) -> Vec<u8> {
    let mut pages = Vec::new();
    let mut at = 0;
    while at + 27 <= bytes.len() {
        let segments = usize::from(bytes[at + 26]);
        let body: usize = bytes[at + 27..at + 27 + segments]
            .iter()
            .map(|size| usize::from(*size))
            .sum();
        pages.push(at..at + 27 + segments + body);
        at += 27 + segments + body;
    }
    // The identification, comment and setup headers end on the second page.
    let (headers, audio) = pages.split_at(2);
    let mut output = Vec::new();
    let copies = [(0, false), (offset, true)];
    let mut sequence = 0_u32;
    for range in headers {
        output.extend_from_slice(&bytes[range.clone()]);
        sequence += 1;
    }
    for (offset, last_copy) in copies {
        for (index, range) in audio.iter().enumerate() {
            let start = output.len();
            output.extend_from_slice(&bytes[range.clone()]);
            let page = &mut output[start..];
            let granule = u64::from_le_bytes(page[6..14].try_into().unwrap());
            if granule != u64::MAX {
                page[6..14].copy_from_slice(&(granule + offset).to_le_bytes());
            }
            let last_page = last_copy && index == audio.len() - 1;
            page[5] = if last_page {
                page[5] | 0x04
            } else {
                page[5] & !0x04
            };
            page[18..22].copy_from_slice(&sequence.to_le_bytes());
            sequence += 1;
            page[22..26].fill(0);
            let checksum = page_checksum(page);
            page[22..26].copy_from_slice(&checksum.to_le_bytes());
        }
    }
    output
}

#[test]
fn a_seek_never_lands_on_a_later_page_that_repeats_a_timestamp() {
    const LONG_OGG: &[u8] = include_bytes!(
        "../../../../../../../examples/assets/audio-formats/komiku-adventure-31s-8000-mono.ogg"
    );
    // The 31 s file's audio twice in one 61 s link (large enough for the
    // demuxer to bisect), the second copy's pages saying they hold frames
    // from 150,000 on: frame 200,000 of the first copy, and the second
    // copy's frame 50,000, both claim timestamp 200,000.
    const OFFSET: usize = 150_000;
    let repeated = audio_twice(LONG_OGG, OFFSET as u64);
    let continuous = whole(&repeated);
    let window = 200_000..200_064;
    assert_ne!(
        continuous[window.clone()],
        continuous[window.start - OFFSET..window.end - OFFSET],
        "the two stretches hold different audio"
    );
    let (looped, _) = loop_pass_seeks(&repeated, window.clone());
    assert_same(&looped, &continuous[window], "repeated timestamps");
}

#[test]
fn a_cancelled_page_walk_stops_and_is_walked_again_later() {
    use crate::audio::decoder::ogg_vorbis::{page_walks, OggVorbisReader};
    use std::sync::atomic::AtomicBool;
    const LONG_OGG: &[u8] = include_bytes!(
        "../../../../../../../examples/assets/audio-formats/komiku-adventure-31s-8000-mono.ogg"
    );
    let bytes: std::sync::Arc<[u8]> = LONG_OGG.into();
    page_walks::reset(&bytes);
    let facts = StreamFacts::default();
    let region = LoopRegion::frames(100_000..100_064).unwrap();
    // A first pass learns the facts; it seeks nowhere, so walks nothing.
    let (_, outcome) = try_run_pass_with(stream_ogg_pass, &bytes, false, Some(region), &facts);
    outcome.unwrap();
    let before = page_walks::bytes_checked(&bytes);

    let mut reader = OggVorbisReader::open(std::sync::Arc::clone(&bytes)).unwrap();
    reader
        .seek_before(100_000, &facts, &AtomicBool::new(true))
        .unwrap();
    let header_pages = page_walks::bytes_checked(&bytes) - before;
    assert!(
        header_pages < 8 * 1024,
        "a cancelled seek checked {header_pages} bytes"
    );
    assert_eq!(facts.seeks(), 0, "a cancelled walk does not seek");

    // Not remembered as odd: the next seek walks and seeks.
    reader
        .seek_before(100_000, &facts, &AtomicBool::new(false))
        .unwrap();
    assert_eq!(facts.seeks(), 1);
    assert!(page_walks::bytes_checked(&bytes) - before > LONG_OGG.len() / 2);
}

#[test]
fn an_empty_first_page_of_another_stream_before_a_stereo_file_streams_it() {
    use crate::audio::decoder::install_tests::empty_first_page;
    const STEREO_OGG: &[u8] = include_bytes!(
        "../../../../../../../examples/assets/audio-formats/two-channel-tones-48000.ogg"
    );
    let bytes = [&empty_first_page(0x0bad_cafe)[..], STEREO_OGG].concat();
    let (pcm, outcome) = run_pass(stream_ogg_pass, &bytes, false, None);
    assert_eq!(outcome, DecodePassOutcome::EndOfFile { produced_pcm: true });
    let (clean, _) = run_pass(stream_ogg_pass, STEREO_OGG, false, None);
    assert_same(&pcm, &clean, "streamed after an empty first page");
}
