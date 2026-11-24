//! Many resident OGG and MP3 sounds installed at once, through the audio
//! facade and the software backend: the decode worker holds a bounded number
//! of jobs, and a sound that finds it full waits for a place instead of
//! failing.

use std::time::{Duration, Instant};

use engine_core::host::RuntimeBuilder;
use engine_core::{Audio, AudioConfig, ResourceStatus, Sound, SoundPayload};

use super::mp3_tests::{undecodable_mp3, valid_mp3_with_frame_count};
use super::ogg_vorbis::page_checksum;
use super::{MAX_PENDING_DECODE_BYTES, MAX_PENDING_DECODE_JOBS};
use crate::SoftwareAudioBackend;

const EXCERPT_OGG: &[u8] =
    include_bytes!("../../../../../examples/assets/audio-formats/komiku-adventure-excerpt.ogg");
const LONG_OGG: &[u8] = include_bytes!(
    "../../../../../examples/assets/audio-formats/komiku-adventure-31s-8000-mono.ogg"
);
const COIN_OGG: &[u8] =
    include_bytes!("../../../../../examples/assets/kenney-new-platformer-pack/sounds/sfx_coin.ogg");
const JUMP_OGG: &[u8] =
    include_bytes!("../../../../../examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg");
/// How long the decodes of a batch may take on a slow test machine.
const BATCH_DEADLINE: Duration = Duration::from_secs(30);

const CONFIG: AudioConfig = AudioConfig {
    sample_rate: 44_100,
    channels: 2,
};

fn audio() -> Audio {
    RuntimeBuilder::new()
        .unwrap()
        .take_audio_with_backend(CONFIG, Box::new(SoftwareAudioBackend::new(CONFIG).unwrap()))
        .unwrap()
}

/// A distinct short sound of `index`: an MP3 of `index + 1` frames, or the
/// jump OGG.
fn payload(ogg: bool, index: usize) -> SoundPayload {
    if ogg {
        SoundPayload::Encoded {
            bytes: JUMP_OGG.to_vec(),
            mime: "audio/ogg",
        }
    } else {
        SoundPayload::Encoded {
            bytes: valid_mp3_with_frame_count(index + 1),
            mime: "audio/mpeg",
        }
    }
}

/// Prepares until every sound is ready; panics on a failed one.
fn prepare_until_ready(audio: &mut Audio, sounds: &[Sound], label: &str) {
    let deadline = Instant::now() + BATCH_DEADLINE;
    loop {
        audio.prepare().unwrap();
        let mut ready = 0;
        for (index, sound) in sounds.iter().enumerate() {
            match audio.sound_status(*sound).unwrap() {
                ResourceStatus::Ready => ready += 1,
                ResourceStatus::Failed => panic!(
                    "{label}: sound {index} failed: {:?}",
                    audio.sound_error(*sound).unwrap()
                ),
                _ => {}
            }
        }
        if ready == sounds.len() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{label}: {ready} of {} ready",
            sounds.len()
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_burst_of_short_sounds_loaded_before_one_prepare_all_become_ready() {
    for ogg in [false, true] {
        for count in [MAX_PENDING_DECODE_JOBS + 1, 40] {
            let label = format!("{count} {}", if ogg { "OGG" } else { "MP3" });
            let mut audio = audio();
            let sounds: Vec<Sound> = (0..count)
                .map(|index| {
                    audio
                        .create_sound(payload(ogg, index))
                        .unwrap_or_else(|error| panic!("{label}: sound {index}: {error:#}"))
                })
                .collect();
            prepare_until_ready(&mut audio, &sounds, &label);
        }
    }
}

#[test]
fn an_unloaded_sound_gives_its_place_to_one_that_waits() {
    let mut audio = audio();
    let sounds: Vec<Sound> = (0..MAX_PENDING_DECODE_JOBS + 1)
        .map(|index| audio.create_sound(payload(false, index)).unwrap())
        .collect();
    // The first eight hold the worker's places; unloading them before any
    // prepare cancels their jobs.
    for sound in &sounds[..MAX_PENDING_DECODE_JOBS] {
        audio.unload_sound(*sound).unwrap();
    }
    prepare_until_ready(&mut audio, &sounds[MAX_PENDING_DECODE_JOBS..], "the ninth");
}

#[test]
fn sounds_that_wait_hold_no_place_or_bytes_in_the_worker() {
    use engine_core::{AudioBackend, BackendInstall};
    let mut backend = SoftwareAudioBackend::new(CONFIG).unwrap();
    let mut waiting = 0;
    for index in 0..40 {
        match backend.install_sound(index, &payload(true, 0)).unwrap() {
            BackendInstall::Pending => {}
            BackendInstall::Deferred => waiting += 1,
            BackendInstall::Ready(_) => panic!("sound {index} was ready at once"),
        }
        let (jobs, bytes) = backend.worker.load();
        assert!(jobs <= MAX_PENDING_DECODE_JOBS, "{jobs} jobs");
        assert!(bytes <= MAX_PENDING_DECODE_BYTES, "{bytes} bytes");
    }
    assert_eq!(waiting, 40 - MAX_PENDING_DECODE_JOBS);
}

#[test]
fn a_resident_mp3_of_which_no_packet_decodes_fails() {
    let mut audio = audio();
    let sound = audio
        .create_sound(SoundPayload::Encoded {
            bytes: undecodable_mp3(),
            mime: "audio/mpeg",
        })
        .unwrap();
    let deadline = Instant::now() + BATCH_DEADLINE;
    while matches!(
        audio.sound_status(sound).unwrap(),
        ResourceStatus::Loading | ResourceStatus::Installing
    ) {
        assert!(Instant::now() < deadline, "the install never settled");
        audio.prepare().unwrap();
        std::thread::sleep(Duration::from_millis(1));
    }

    assert_eq!(audio.sound_status(sound).unwrap(), ResourceStatus::Failed);
    let error = audio.sound_error(sound).unwrap().unwrap_or_default();
    assert!(error.contains("decoded no audio"), "{error}");
}

/// `bytes` with every page's serial number set to `serial`, checksums
/// recomputed: a copy that can follow the original as a chained link.
fn with_serial(bytes: &[u8], serial: u32) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    let mut at = 0;
    while at + 27 <= bytes.len() {
        let segments = usize::from(bytes[at + 26]);
        let body: usize = bytes[at + 27..at + 27 + segments]
            .iter()
            .map(|size| usize::from(*size))
            .sum();
        let length = 27 + segments + body;
        bytes[at + 14..at + 18].copy_from_slice(&serial.to_le_bytes());
        let checksum = page_checksum(&bytes[at..at + length]);
        bytes[at + 22..at + 26].copy_from_slice(&checksum.to_le_bytes());
        at += length;
    }
    bytes
}

/// Loads `bytes` as the built-in loader does and installs the sound through
/// the facade and the software backend; returns whether it streams.
fn load_and_install(name: &str, bytes: Vec<u8>) -> bool {
    let sound_data = engine_core::decode_sound_data(name, bytes)
        .unwrap_or_else(|error| panic!("{name} should route: {error:#}"));
    let streams = matches!(sound_data.payload, SoundPayload::Streamed { .. });
    let mut audio = audio();
    let sound = audio.create_sound(sound_data.payload).unwrap();
    prepare_until_ready(&mut audio, &[sound], name);
    streams
}

#[test]
fn an_ogg_the_loader_cannot_show_fits_streams() {
    // Eleven 3 s links of one format, 33 s in all: over the 30 s budget.
    let mut chain = Vec::new();
    for link in 0..11 {
        chain.extend(with_serial(EXCERPT_OGG, 0x5eed_0000 + link));
    }
    assert!(
        load_and_install("long-chain.ogg", chain),
        "the 33 s chain streams"
    );
    // 31 s in one link, then 70 KiB of text: no last page near the end.
    let mut texted = LONG_OGG.to_vec();
    texted.extend(
        b"<b>Warning</b>: text appended by a download<br />\n"
            .iter()
            .cycle()
            .take(70 * 1024),
    );
    assert!(
        load_and_install("long-texted.ogg", texted),
        "the texted 31 s file streams"
    );
    assert!(
        load_and_install("long.ogg", LONG_OGG.to_vec()),
        "the 31 s file streams"
    );
}

#[test]
fn a_short_chained_ogg_stays_resident() {
    let mut chain = JUMP_OGG.to_vec();
    chain.extend_from_slice(COIN_OGG);
    assert!(!load_and_install("short-chain.ogg", chain));
}

/// Each page of `bytes`: its start, length and granule position.
fn pages(bytes: &[u8]) -> Vec<(usize, usize, i64)> {
    let mut pages = Vec::new();
    let mut at = 0;
    while at + 27 <= bytes.len() && &bytes[at..at + 4] == b"OggS" {
        let segments = usize::from(bytes[at + 26]);
        let body: usize = bytes[at + 27..at + 27 + segments]
            .iter()
            .map(|size| usize::from(*size))
            .sum();
        let granule = i64::from_le_bytes(bytes[at + 6..at + 14].try_into().unwrap());
        pages.push((at, 27 + segments + body, granule));
        at += 27 + segments + body;
    }
    pages
}

/// `bytes` ended after the first page whose granule position passes
/// `frames` (marked last, so its granule ends the sound), then every audio
/// granule moved back so the last says `frames`. The first packet then
/// starts before frame 0, and decoding emits more frames than the last
/// granule says.
fn ending_at(bytes: &[u8], frames: i64) -> Vec<u8> {
    let pages = pages(bytes);
    let index = pages.iter().position(|page| page.2 > frames).unwrap();
    let (start, length, granule) = pages[index];
    let mut cut = bytes[..start + length].to_vec();
    cut[start + 5] |= 0x04;
    let shift = frames - granule;
    for (start, length, granule) in &pages[..=index] {
        if *granule > 0 {
            cut[start + 6..start + 14].copy_from_slice(&(granule + shift).to_le_bytes());
        }
        cut[start + 22..start + 26].fill(0);
        let checksum = page_checksum(&cut[*start..start + length]);
        cut[start + 22..start + 26].copy_from_slice(&checksum.to_le_bytes());
    }
    cut
}

#[test]
fn an_ogg_that_decodes_past_the_budget_its_pages_fit_streams() {
    // 8 kHz mono: the budget is 240,000 frames, and the last page says
    // exactly that, but decoding emits more.
    let boundary = ending_at(LONG_OGG, 240_000);
    assert_eq!(pages(&boundary).last().unwrap().2, 240_000);
    assert!(
        !load_and_install("boundary.ogg", boundary),
        "the loader routes it resident"
    );
}

#[test]
fn a_decode_past_the_budget_hands_on_its_bytes_holding_no_more_than_the_budget() {
    use super::{decode_resident, DecodeOutcome, DecodePayload};
    let boundary: std::sync::Arc<[u8]> = ending_at(LONG_OGG, 240_000).into();
    let (outcome, largest) = crate::allocation_counter::largest_allocation(|| {
        decode_resident(
            DecodePayload::Ogg(std::sync::Arc::clone(&boundary)),
            &std::sync::atomic::AtomicBool::new(false),
        )
    });
    let Ok(DecodeOutcome::Streamed { bytes, .. }) = outcome else {
        panic!("the decode hands the sound on to be streamed: {outcome:?}");
    };
    assert!(
        std::sync::Arc::ptr_eq(&bytes, &boundary),
        "the same bytes, not a copy"
    );
    // The budget at 8 kHz mono: 240,000 `i16` samples.
    assert!(largest <= 240_000 * 2, "largest allocation {largest} bytes");
}

const SIX_CHANNEL_OGG: &[u8] =
    include_bytes!("../../../../../examples/assets/audio-formats/six-channel-tones-48000.ogg");

/// `bytes` with its identification header saying `channels` channels, the
/// first page's checksum recomputed: what the refusal reads, nothing else.
pub(in crate::audio) fn with_channels(bytes: &[u8], channels: u8) -> Vec<u8> {
    with_identification(bytes, |packet| packet[11] = channels)
}

/// `bytes`, an OGG whose first page holds its identification header, with
/// that header's sample rate (bytes 12 to 15) set to `rate`.
pub(in crate::audio) fn with_sample_rate(bytes: &[u8], rate: u32) -> Vec<u8> {
    with_identification(bytes, |packet| {
        packet[12..16].copy_from_slice(&rate.to_le_bytes())
    })
}

/// `bytes` with `change` made to the identification header on the first
/// page, and that page's checksum made again.
fn with_identification(bytes: &[u8], change: impl FnOnce(&mut [u8])) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    let segments = usize::from(bytes[26]);
    let body: usize = bytes[27..27 + segments]
        .iter()
        .map(|size| usize::from(*size))
        .sum();
    let packet = 27 + segments;
    // Type, "vorbis", a 4-byte version, the channel count, the rate.
    assert_eq!(&bytes[packet..packet + 7], b"\x01vorbis");
    change(&mut bytes[packet..packet + body]);
    bytes[22..26].fill(0);
    let checksum = page_checksum(&bytes[..packet + body]);
    bytes[22..26].copy_from_slice(&checksum.to_le_bytes());
    bytes
}

/// A first page of the stream `serial` that holds no packet, with a valid
/// checksum: what an encoder may write for a stream it never fills.
pub(in crate::audio) fn empty_first_page(serial: u32) -> Vec<u8> {
    const FIRST_PAGE_FLAG: u8 = 0x02;
    let mut page = b"OggS".to_vec();
    page.extend_from_slice(&[0, FIRST_PAGE_FLAG]);
    page.extend_from_slice(&0_i64.to_le_bytes());
    page.extend_from_slice(&serial.to_le_bytes());
    page.extend_from_slice(&0_u32.to_le_bytes());
    page.extend_from_slice(&[0; 4]);
    page.push(0);
    let checksum = page_checksum(&page);
    page[22..26].copy_from_slice(&checksum.to_le_bytes());
    page
}

/// Where a sound loaded as a game loads it ended up.
#[derive(Debug, PartialEq)]
enum Installed {
    /// The backend refused it at install: `create_sound`'s error here; the
    /// asset loader turns the same error into the sound's `Failed` status
    /// (`engine-core`'s `assets.rs`).
    Refused(String),
    /// It failed later, on the decode worker.
    Failed(String),
    Ready,
}

/// Loads and installs `bytes` as a game does, preparing until the sound is
/// no longer loading.
fn install(name: &str, bytes: Vec<u8>) -> Installed {
    let sound_data = engine_core::decode_sound_data(name, bytes)
        .unwrap_or_else(|error| panic!("{name} should route: {error:#}"));
    let mut audio = audio();
    let sound = match audio.create_sound(sound_data.payload) {
        Ok(sound) => sound,
        Err(error) => return Installed::Refused(format!("{error:#}")),
    };
    let deadline = Instant::now() + BATCH_DEADLINE;
    loop {
        audio.prepare().unwrap();
        match audio.sound_status(sound).unwrap() {
            ResourceStatus::Ready => return Installed::Ready,
            ResourceStatus::Failed => {
                return Installed::Failed(
                    audio
                        .sound_error(sound)
                        .unwrap()
                        .map(|error| error.to_string())
                        .unwrap_or_default(),
                )
            }
            _ => {}
        }
        assert!(Instant::now() < deadline, "{name} still loading");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The error a sound loaded as a game loads it ended with, at install or
/// later; `None` when it became ready.
fn install_error(name: &str, bytes: Vec<u8>) -> Option<String> {
    match install(name, bytes) {
        Installed::Refused(error) | Installed::Failed(error) => Some(error),
        Installed::Ready => None,
    }
}

/// Whether `outcome` is the channel error for `channels`, given at install
/// (`refused`) or by the decode worker.
fn is_channel_error(outcome: &Installed, channels: u8, refused: bool) -> bool {
    let expected = format!("OGG Vorbis with {channels} channels: the engine plays mono and stereo");
    match outcome {
        Installed::Refused(error) => refused && error.contains(&expected),
        Installed::Failed(error) => !refused && error.contains(&expected),
        Installed::Ready => false,
    }
}

#[test]
fn an_ogg_that_begins_with_a_multichannel_identification_page_is_refused_at_install() {
    let mut long = JUMP_OGG.to_vec();
    let last_page = long
        .windows(4)
        .rposition(|window| window == b"OggS")
        .unwrap();
    long[last_page + 6..last_page + 14].copy_from_slice(&(44_100_u64 * 31).to_le_bytes());
    let shapes = [
        ("short", JUMP_OGG.to_vec()),
        (
            "cut short (length unknown)",
            JUMP_OGG[..JUMP_OGG.len() - 10].to_vec(),
        ),
        ("saying 31 s (over the budget)", long),
    ];
    for channels in [3_u8, 6, 9, 255] {
        for (shape, bytes) in &shapes {
            let outcome = install("many.ogg", with_channels(bytes, channels));
            assert!(
                is_channel_error(&outcome, channels, true),
                "{channels} channels, {shape}: {outcome:?}"
            );
        }
    }
    // A real six-channel file, resident and cut short.
    for bytes in [
        SIX_CHANNEL_OGG,
        &SIX_CHANNEL_OGG[..SIX_CHANNEL_OGG.len() - 10],
    ] {
        let outcome = install("six.ogg", bytes.to_vec());
        assert!(is_channel_error(&outcome, 6, true), "{outcome:?}");
    }
    // Mono and stereo still install.
    assert_eq!(install_error("jump.ogg", JUMP_OGG.to_vec()), None);
    assert_eq!(install_error("coin.ogg", COIN_OGG.to_vec()), None);
}

const STEREO_OGG: &[u8] =
    include_bytes!("../../../../../examples/assets/audio-formats/two-channel-tones-48000.ogg");

/// Bytes a file can carry before its first Ogg page: a tag, and zeros.
fn prefixes() -> [Vec<u8>; 2] {
    let mut tag = b"ID3\x03\x00\x00\x00\x00\x00\x10".to_vec();
    tag.extend_from_slice(&[b'.'; 16]);
    [tag, vec![0; 3_000]]
}

/// `bytes`, an OGG, with its last page's granule position set to `frames`
/// and that page's checksum made again.
fn ending_at_frames(bytes: &[u8], frames: u64) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    let last_page = bytes
        .windows(4)
        .rposition(|window| window == b"OggS")
        .unwrap();
    bytes[last_page + 6..last_page + 14].copy_from_slice(&frames.to_le_bytes());
    bytes[last_page + 22..last_page + 26].fill(0);
    let checksum = page_checksum(&bytes[last_page..]);
    bytes[last_page + 22..last_page + 26].copy_from_slice(&checksum.to_le_bytes());
    bytes
}

/// `bytes`, an OGG, with its last page no longer marked last (so the
/// loader's page walk can't show its length) and that page's checksum made
/// again.
fn without_last_page_flag(bytes: &[u8]) -> Vec<u8> {
    const LAST_PAGE_FLAG: u8 = 0x04;
    let mut bytes = bytes.to_vec();
    let last_page = bytes
        .windows(4)
        .rposition(|window| window == b"OggS")
        .unwrap();
    bytes[last_page + 5] &= !LAST_PAGE_FLAG;
    bytes[last_page + 22..last_page + 26].fill(0);
    let checksum = page_checksum(&bytes[last_page..]);
    bytes[last_page + 22..last_page + 26].copy_from_slice(&checksum.to_le_bytes());
    bytes
}

#[test]
fn an_ogg_with_bytes_before_its_first_page_is_judged_by_the_demuxer_that_opens_it() {
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    /// The six-channel fixture's rate.
    const SIX_CHANNEL_RATE: u64 = 48_000;
    let flag = AtomicBool::new(false);
    for prefix in prefixes() {
        let label = format!("{} bytes before", prefix.len());
        // Short: resident, and the decode worker's demuxer refuses it.
        let six = [&prefix[..], SIX_CHANNEL_OGG].concat();
        let outcome = install("prefixed-six.ogg", six);
        assert!(
            is_channel_error(&outcome, 6, false),
            "{label} a six-channel file: {outcome:?}"
        );

        // Over the budget, or of unknown length: streamed, ready, and
        // refused by the demuxer when its first pass opens it.
        let long = ending_at_frames(SIX_CHANNEL_OGG, SIX_CHANNEL_RATE * 31);
        let unended = without_last_page_flag(SIX_CHANNEL_OGG);
        for (shape, file) in [("31 s", &long[..]), ("of unknown length", &unended[..])] {
            let bytes = [&prefix[..], file].concat();
            let routed = engine_core::decode_sound_data("prefixed-six.ogg", bytes.clone()).unwrap();
            assert!(
                matches!(routed.payload, SoundPayload::Streamed { .. }),
                "{label} a six-channel file, {shape}: not streamed"
            );
            assert_eq!(install("prefixed-six.ogg", bytes.clone()), Installed::Ready);
            let error = super::ogg_vorbis::OggVorbisReader::open(Arc::from(bytes))
                .err()
                .map(|error| format!("{error:#}"));
            assert!(
                error
                    .as_deref()
                    .is_some_and(|error| error.contains("with 6 channels")),
                "{label} a six-channel file, {shape}, played: {error:?}"
            );
        }

        // `main` decoded a prefixed OGG resident, as the same file without
        // the prefix; so does this branch.
        let stereo = [&prefix[..], STEREO_OGG].concat();
        let routed = engine_core::decode_sound_data("prefixed-stereo.ogg", stereo.clone()).unwrap();
        assert!(
            matches!(routed.payload, SoundPayload::Encoded { .. }),
            "{label} a short stereo file: routed to streaming"
        );
        assert_eq!(
            install("prefixed-stereo.ogg", stereo.clone()),
            Installed::Ready
        );
        let decoded = super::decode_ogg(stereo, &flag).unwrap();
        let clean = super::decode_ogg(STEREO_OGG, &flag).unwrap();
        assert_eq!(decoded.channels, 2);
        assert_eq!(decoded.samples, clean.samples);
    }
}

#[test]
fn an_empty_first_page_of_another_stream_before_a_stereo_file_plays_it() {
    let flag = std::sync::atomic::AtomicBool::new(false);
    let bytes = [&empty_first_page(0x0bad_cafe)[..], STEREO_OGG].concat();
    let routed = engine_core::decode_sound_data("empty-first.ogg", bytes.clone()).unwrap();
    assert!(
        matches!(routed.payload, SoundPayload::Encoded { .. }),
        "resident, as on `main`"
    );
    assert_eq!(install("empty-first.ogg", bytes.clone()), Installed::Ready);
    let decoded = super::decode_ogg(bytes, &flag).unwrap();
    let clean = super::decode_ogg(STEREO_OGG, &flag).unwrap();
    assert_eq!(decoded.channels, 2);
    assert_eq!(decoded.samples, clean.samples);

    // A six-channel file after the same page is not judged at install,
    // since the page at byte 0 is not its header: the worker's demuxer
    // refuses it.
    let six = [&empty_first_page(0x0bad_cafe)[..], SIX_CHANNEL_OGG].concat();
    let outcome = install("empty-first-six.ogg", six);
    assert!(is_channel_error(&outcome, 6, false), "{outcome:?}");
}

#[test]
fn a_stereo_header_with_a_zero_sample_rate_fails_on_the_decode_worker() {
    // `main` routed it resident too (its probe reads no header with a zero
    // rate) and failed it when `lewton` read the header.
    let bytes = with_sample_rate(STEREO_OGG, 0);
    let routed = engine_core::decode_sound_data("zero-rate.ogg", bytes.clone()).unwrap();
    assert!(matches!(routed.payload, SoundPayload::Encoded { .. }));
    let outcome = install("zero-rate.ogg", bytes);
    assert!(matches!(outcome, Installed::Failed(_)), "{outcome:?}");
}

#[test]
fn a_sound_waiting_for_the_decode_worker_is_not_read_again() {
    use super::ogg_vorbis::leading_page_reads;
    use engine_core::{AudioBackend, BackendInstall};
    let mut backend = SoftwareAudioBackend::new(CONFIG).unwrap();
    // Undrained, the completions keep the worker's places taken.
    for index in 0..MAX_PENDING_DECODE_JOBS as u64 {
        assert!(matches!(
            backend.install_sound(index, &payload(true, 0)).unwrap(),
            BackendInstall::Pending
        ));
    }
    let tagged = SoundPayload::Encoded {
        bytes: [&vec![0; 1 << 20][..], STEREO_OGG].concat(),
        mime: "audio/ogg",
    };
    let before = leading_page_reads::count();
    // What the facade does on every `prepare` while the sound waits.
    for _ in 0..10 {
        assert!(matches!(
            backend.install_sound(99, &tagged).unwrap(),
            BackendInstall::Deferred
        ));
    }
    assert_eq!(
        leading_page_reads::count(),
        before,
        "a deferred sound was read"
    );
}
