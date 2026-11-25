# 0090. `symphonia` decodes MP3 and OGG Vorbis, resident and streamed

- Status: Superseded by [0095](0095-the-cpu-renderer-draws-desktop-and-libretro-games.md) (its dependency set only)
- Date: 2026-11-23
- Supersedes: [0035](0035-audio-formats-streaming-and-pcm-streams.md) (its decoders only; formats, budget, streaming and PCM streams stand), [0068](0068-atlases-reuse-freed-space-and-free-what-nothing-draws.md) and [0072](0072-truetype-outlines-read-when-drawn.md) (their dependency set only)

## Context

Three decoders served the software audio backend: `puremp3` decoded resident
MP3 in `engine-core`, `symphonia` streamed MP3, and `lewton` decoded OGG
Vorbis, resident and streamed, in `engine-audio`. Two of them were wrong or
fragile, and the slowest targets pay for decoding on every streamed frame:

- `puremp3` gave the wrong samples. Against FFmpeg 7.1 on a 0.4 s 128 kbit/s
  joint-stereo excerpt it kept the encoder's delay and padding (19,584 frames
  against 17,640) and, aligned, 6,950 of 35,280 samples were off by more than
  1, the largest by 5,158; on a 22.05 kHz mono (MPEG-2) excerpt, 13,215 of
  13,230. Both excerpts are committed with FFmpeg's decode
  (`examples/assets/audio-formats/`); the test that showed it is
  `decoder/mp3_reference_tests.rs`.
- `lewton` failed a file with text after its last page (a short OGG failed to
  install, a looping stream failed at its first loop), stopped at a damaged
  page, and errored on a file cut short, where players play on.
- A panic inside any decoder killed its worker: the resident sound hung and
  a stream reported a disconnected worker.

Measured on the three ARMv7 devices of
[`arm-cpus.md`](../references/arm-cpus.md) (Fire TV Stick 2nd gen, Moto E5
Play, Samsung SM-J260M), with a decode bench built for
`armv7-linux-androideabi` that alternates each candidate with the engine's own
path over 4 rounds in one process (not in this repository): streaming a 57 s
q4 OGG took 3.67 / 3.39 / 3.05 % of one core with `lewton` and 2.00 / 1.27 /
1.25 % with `symphonia`'s Vorbis (−45.5, −62.5, −59.0 %); loading a 25 s OGG
931 / 875 / 773 ms against 512 / 342 / 329 ms; loading a 25 s MP3 with
`puremp3` 2.9 s on the Fire TV Stick, 0.80 s with `symphonia` (−72.5 to
−73.6 % on every device). Streaming a 128 kbit/s MP3 with `symphonia` took
3.19 / 2.04 / 1.99 %.

## Decision

- `symphonia` 0.6.0 (`mpa`, `ogg` and `vorbis` features, no others, no
  `opt-simd`) decodes MP3 and OGG Vorbis on the native, Android and libretro
  hosts, resident and streamed. `lewton`, `ogg`, `puremp3` and
  `bitstream-io` leave. The browser still decodes on the web.
- The software backend plays OGG Vorbis in mono and stereo, and the
  demuxer is the only judge of what a file holds. Where it opens a file
  (`OggVorbisReader::open`: on the decode worker for a resident sound,
  at a streamed sound's first pass), a track of more than two channels is
  refused with "OGG Vorbis with N channels: the engine plays mono and
  stereo" before any decoder is made, on every path; a resident sound then
  ends `Failed`, and a streamed one fails when played, as on `main`. One
  check runs earlier, at install, because for a well-formed file it
  cannot disagree with the demuxer (the one exception found is not
  well-formed: a second beginning-of-stream page reusing the first one's
  serial replaces the first stream in the demuxer, so a file whose first
  identification says six channels and whose second, same serial, says
  two is refused here though the demuxer would play it; only that sound
  fails): when the first bytes are a valid first page whose first packet
  is a complete identification header passing every check of the
  demuxer's own (type, signature, version 0, channels and rate not zero,
  block sizes, framing bit), the demuxer must make that stream a track,
  and a file whose track has more channels, or which has more than one
  track, never plays; such a file is refused at install. Anything else
  (bytes before the first page, an empty first page, another stream
  first, a header that check does not vouch for) is not judged at install.
  The check reads the first page only, and only once the decode worker
  has room, so a sound waiting for a place is not read again. A chained
  link with more channels ends the sound at the join, as a link of another
  format does. The route probes from the first `OggS` in the file, once at
  load, so a short OGG after a tag stays resident, as on `main`; a file
  with no Vorbis header there stays resident as on `main`, and the decode
  worker fails it or streams it once it decodes past the budget.
  This is a regression from `main` for a short multichannel OGG: `main`
  decoded it with `lewton` and its mixer played source channels 0 and 1
  (in Vorbis order front left and centre) and dropped the others; a
  streamed one was refused there too. `symphonia-codec-vorbis` 0.6.0
  decodes more than two channels wrongly (below), and proper support needs
  a correct decoder and a real downmix. A path that decoded them with
  `lewton` again is kept on the local branch
  `experiment/multichannel-ogg-through-lewton` (919e962); it drew three
  review findings and kept a second Vorbis decoder for what `main` did.
- `engine-core` carries no compressed-audio decoder. It routes an OGG by
  the rule of the decoder that will play it: on the web host, unchanged, by
  the first stream's last page near the end of the file (streamed when it
  says the sound is longer than the budget); on the software backend's
  hosts, by walking its page headers and summing each chained link's last
  granule position, resident only when every link ends with a
  last-of-stream page and the sum fits the budget (a length it can't
  establish streams). The browsers' sample-rate query reads the first page
  only. It routes an MP3
  by its first frame's bitrate and then by counting its frames (every Layer
  III frame is the same number of samples). A resident MP3 becomes
  `SoundPayload::Encoded` with `audio/mpeg`, holding its Info/Xing/VBRI
  frame (side info zeroed, its frame count made the scan's, and the LAME
  end padding dropped when that count was wrong) and the frames
  `audio_decode/mp3_frames.rs` kept, back to back, under the damage rules
  that file states. `engine-audio`'s decode worker decodes it as it decodes
  resident OGG, so a resident MP3 installs `Pending`. A resident decode
  that reaches the budget anyway (granule positions are not an exact
  length) hands its payload, shared and not copied, to a streamed sound
  instead of failing; it has held at most the budget's samples, then
  dropped them, and the payload stays charged to the worker's 16 MiB until
  the backend takes it. When a sound becomes ready, `Audio` drops the
  encoded bytes it kept (the backend holds its own decoded or streamed
  copy); `main` kept them for as long as the sound lived.
- Both decoders are opened directly (`OggReader` with `VorbisDecoder`,
  `MpaReader` with `MpaDecoder`), not through `symphonia`'s probe, in
  `engine-audio/src/audio/decoder/{ogg_vorbis,mp3}.rs`, which the resident
  decode and the streamed passes share. Leading ID3v2 tags are skipped by
  the engine, so the `id3v2` feature is off. The MPEG audio reader is
  never told the file's length: given it and no Xing, Info or VBRI header,
  `symphonia` estimates the frame count from the first frames and trims
  every packet after the estimate (20 of 36 frames of an untagged VBR
  excerpt, streamed as well before this decision). Only a gapless header
  trims an MP3; an untagged one plays to its last whole frame, as FFmpeg
  decodes it.
- What the engine does with a damaged file, pinned by tests in
  `stream/codecs/tests/ogg.rs`, `decoder/mp3_tests.rs` and `stream/codecs.rs`:
  text after the end (an OGG the demuxer can't open for want of a last page
  near its end is opened again without its length), a file cut short and a
  damaged OGG page play every whole frame and end cleanly; a chained OGG
  plays its links in turn while they keep the first link's rate and
  channels, and ends cleanly at a link of another format (`lewton` played
  such a link at the wrong rate); an OGG with more than one logical stream
  is refused (the seek would loop on the other stream's packets); more
  than 38 undecodable packets in a row fail the sound, and a resident sound
  that decodes to nothing fails its install.
- Positions (`decoder/frame_positions.rs`, for both codecs): frame N is
  the N-th frame continuous decoding emits; the resident decode, a
  streamed pass and the loop window all count emitted frames, and a
  timestamp places only the first packet after a seek. A stream's worker
  keeps `StreamFacts` across its passes, learnt while a pass decodes from
  the start: the timestamp of the first emitted frame and how far from the
  start every packet's timestamp agrees with the frames emitted before it;
  for OGG also where the first audio page ends (from the header pages and
  that page) and where the first link's last page starts (from one checked
  walk over its pages, which stops when the pass is cancelled and is made
  only for a target past the first audio page). A loop seeks only to a
  target inside the agreeing stretch; otherwise it decodes the pass from
  the start. An OGG also needs its length known, a walk that finds no
  damage and no granule position going back, and a target past its first
  audio page and before its last page. An MP3 seeks far enough back to
  rebuild what the decoder carries: 2 frames of overlap and synthesis
  history plus the frames the bit reservoir can reach at the format's
  smallest frames (10 for 44.1 kHz stereo, 7 for 8 kHz mono), or decodes
  from the start past 32.
- A full decode worker defers an install (`BackendInstall::Deferred`):
  `Audio` keeps the sound `Loading` with the data it holds and offers it
  again each `prepare`, every waiting sound in turn (one the backend can't
  take yet holds back none behind it), so a burst of short sounds all
  become ready; the
  worker's 8 jobs and 16 MiB stay its bound. Resident OGG failed the ninth
  sound of a burst before this decision.
- Every decode runs under `catch_decoder_panic`: a panic fails that sound,
  resident or streamed, and the worker goes on. That needs unwinding: no
  profile in the workspace sets `panic = "abort"`, so the desktop, Android,
  iOS and libretro builds of the engine unwind today, and a game or host
  built with `panic = "abort"` still ends the process on a decoder panic.
  The web does not decode with `symphonia`.
- Dependency set, by crate (as in 0072, with the audio rows changed):
  - `engine-core`: `anyhow`, `thiserror`, `glam` (public, with its `serde`
    feature), `thunderdome`, `skrifa` and `ab_glyph_rasterizer`, `hound`,
    `image` (PNG/JPEG), `serde` (public through `WorkerMessage`), `postcard`
    (private), `log` (public as `engine::log`), `etagere`. No dependency is
    native-only any more.
  - `engine-audio`: `symphonia` (MP3 and OGG Vorbis).
  - `engine-glow` and every host: as in 0050.

## Consequences

- Correct resident MP3: within 1 of FFmpeg, same length, resident and
  streamed, on both excerpts and a 57 s file. A short looping MP3 now starts
  where players start it (after the encoder delay) and is shorter by the
  padding it no longer keeps.
- OGG samples change by at most 1 (26 of 66,150 in the 3 s excerpt, 1,435 of
  5,080,320 in a 57 s file, against `lewton`); every sample of both stays
  within 1 of FFmpeg. A streamed single-page OGG is now the length its last
  page states (7,054 frames for the jump sound; `lewton`'s pass kept 818
  frames of padding). `symphonia`'s Vorbis gives the same samples on the
  devices as on the desktop (`lewton`: 150 differed).
- Desktop, release, through the engine's own paths, best of 7, two rounds
  alternated: streamed 57 s OGG 88–98 ms → 51–56 ms; resident 25 s OGG
  37.5 → 20.5 ms; resident 25 s MP3 71.5 → 17.4 ms (routing plus decode);
  streamed MP3 unchanged (43–55 ms, the same decoder). The devices were not
  run on this branch; the bench figures above are the evidence for them.
- Size: the stripped ARMv7 bench binary grew by 260,232 bytes with
  `symphonia`'s Ogg and Vorbis crates, against 64,296 + 13,460 bytes of
  `lewton` and `ogg` symbols and 26,520 of `puremp3` removed (inferred from
  symbol sizes). Measured on the libretro example core (`clear-color`,
  release, x86-64, stripped), which links the whole software backend:
  4,088,200 bytes on `main`, 3,946,680 with this decision
  (−141,520), with `lewton`, `ogg`, `puremp3`, `bitstream-io`,
  `byteorder` and `symphonia`'s ID3v2 reader gone.
- `opt-simd` stays off: it swaps `symphonia-core`'s FFT for `rustfft`, whose
  NEON code is AArch64-only; on the ARMv7 devices it bought 1.2 to 2.3 % on
  a stream, cost up to 5.3 % on a short sound, and added 192,216 bytes.
- Known wrong in `symphonia-codec-vorbis` 0.6.0, and how far it reaches:
  - The inverse coupling (`lib.rs`, the loop after residue decode) runs a
    mapping's coupling steps first to last; the Vorbis I specification
    (section 4.3.5) runs them last to first. With no step or one, the order
    can't matter. A stereo mapping with two steps, (0, 1) then (1, 0),
    decodes to the wrong samples, resident and streamed, without an error.
    No encoder we could find writes it: the coupling steps of every file we
    have, dumped from a scratch copy of the decoder, were none for mono and
    the single step (0, 1) for stereo, in the engine's 13 mono fixtures, 8
    bench files (6 stereo), fresh encodes by libvorbis 1.3.7 through FFmpeg
    7.1.2 (mono and stereo, `-q:a` −1, 0, 3, 6 and 10, 64 and 160 kbit/s,
    22,050 Hz at `-q:a` 2), FFmpeg's own `vorbis` encoder (stereo; it
    encodes no other channel count), and 153 files of community content
    (151 stereo). The engine can't detect the shape cheaply: the mapping
    comes after the codebooks, floors and residues in the setup header.
    Backlog: Vorbis Coupling Order In `symphonia`.
  - Channels past the first of a 3- to 8-channel stream decode wrongly (the
    reason the engine refuses them). Reversing the coupling order fixed a
    six-channel file in a scratch copy, not the others. A second defect,
    in the type-2 residue deinterleave of a submap holding two channels
    (`residue.rs`, which indexes the second channel from a slice that
    already starts at the first), only touches a pair that doesn't start
    at channel 0: stereo's pair is channels 0 and 1, which it gets right.
  - `symphonia` 0.6.1 (August 2026) fixes neither: its coupling loop and
    residue indexing are unchanged. It does bound codebook sizes (16 MiB
    for a vector codebook) and removes the `lookup1_values` assertion that
    the fuzz test hits; moving to it is its own change (835 lines of
    `symphonia-core` change too) and is noted under Bounded Decoder
    Allocations.
- `symphonia` has no limit on what a header makes it allocate. Its Vorbis
  setup reserves each codebook's code values up front from the declared
  entry count (up to 2^24 entries, 64 MiB) and a lookup table of entries ×
  dimensions floats, which a crafted file can make large enough to abort the
  process on a failed allocation; no guard catches that. A seeded fuzz test
  (`stream/codecs/tests/fuzz.rs`, 400 damaged copies of each of four
  fixtures through every path) asserts no allocation over 64 MiB; 5,000
  copies each asked for at most 32 MiB (OGG) and 144 KiB (MP3), and hit 39
  panics in `symphonia-format-ogg`'s Vorbis mapping (`lookup1_values`), each
  a failed sound. Backlog: Bounded Decoder Allocations.
- Resident MP3 decoding moved from the loader thread to the decode worker,
  like OGG: it no longer blocks a load, and it waits behind other resident
  decodes (8 jobs, 16 MiB in the worker, the rest deferred).
- The resident-or-streamed choice errs toward streaming: the first frame's
  bitrate can overstate a VBR file's length, the frame count includes the
  encoder delay and padding that decoding trims, and an OGG whose length
  the page walk can't establish streams. A sound over the budget is never
  made resident, and the decode checks the budget again before the vector
  grows.
- A loop that starts where a seek can't be exact decodes from the start on
  every wrap, slower and right: in an OGG, a start in a later chained link,
  a start past a granule position that disagrees with its packets, or any
  start when the first link has a damaged page or granule positions that go
  back, or when bytes come before the first page (the page walk starts at
  byte 0); in an MP3, a start after a
  packet the decoder rejected. A loop that starts in an intact first link
  seeks, even when other links follow. A plain file seeks as before; the page walk is made once per
  stream, not once per wrap, and not at all for a loop in the first audio
  page.
- The web host is unchanged: it routes OGG as before, and decodes in the
  browser.
- A streamed MP3 still trusts a gapless header's frame count: a file the
  loader estimates long is never scanned, so a count written short still
  cuts it.
- A sound that falls back to streaming plays as a stream in one more way
  than a resident sound: a loop end past the sound's end is rejected for a
  resident sound and wraps at the end of the stream (both before this
  decision). Only an OGG whose pages say it fits the budget and whose
  decode passes it (within about a packet of 30 s, or of 8 MiB of samples)
  falls back; an MP3's scanned frame count is never below what it decodes.
- Left as found (before this decision): a second `create_sound` install
  on a handle that is already live in the software backend reuses its
  backend ID, and the facade then drops that ID as the previous sound,
  leaving a ready handle with no backend sound.
- Layer I and II files still fail to load as resident sounds, as before;
  the `mpa` feature keeps their decoders, which a stream of them would use.

### Alternatives not chosen

- **`nanomp3` 0.2.0 for MP3** (a safe port of minimp3, `no_std`, usable from
  `engine-core`). Measured on the devices: streaming the 128 kbit/s MP3 took
  1.66 % of the Fire TV Stick's core against `symphonia`'s 3.19 % (−47.9 to
  −52.7 % on every file and device), and loading the 25 s MP3 415 ms against
  `symphonia`'s 800 ms; +68,752 bytes. Not adopted now, for what review and
  tests found in it:
  - an index out of bounds in `l3_reorder`
    (`nanomp3-core-0.2.0/src/minimp3.rs:877`, "the len is 504 but the index
    is 504") for an 8 kHz MPEG-2.5 frame with a short block and the mixed
    flag: reproduced with bit flips seeded into the side info of an FFmpeg
    8 kHz mono file, 59 panics in the 92 of 20,000 tries that reached such
    a frame, and every time when the flag was set in every frame;
  - text after the last frame fails the decode ("the stream's format changed
    mid-stream") and loses the last frames: measured on both committed
    excerpts;
  - the intensity-stereo test reads only the mode-extension bit
    (`minimp3.rs:324`, `hdr[3] & 0x10`), not the joint-stereo mode: read,
    the same test as upstream minimp3;
  - no VBRI header support: read (no VBRI in its sources);
  - corrupt frames are skipped silently and free-format streams are scanned
    quadratically: raised in review, not verified.
  Backlog: `nanomp3` For MP3.
- **C decoders** (`minimp3`, `minimp3_fixed` and `rmp3`, which bundle
  minimp3's C, and `vorbis_rs`): a C toolchain for every target, including wasm and the
  Android NDK builds, and C parsing hostile files.
- **Decoding OGG with more than two channels with `lewton`**, as `main`
  did: kept a short multichannel OGG loading, but `main`'s mixer played
  only its front left and centre channels, the path drew three findings in
  one review (a nine-channel file failing before reaching it, a sound of
  unknown length or over the budget becoming ready and unplayable, a chain
  changing rate mid-sound), and it kept a second Vorbis decoder and 154,432
  bytes of the stripped libretro core (4,101,112 with it) for that. On the local branch
  `experiment/multichannel-ogg-through-lewton`.
- **Keeping `lewton`** with a fix for trailing bytes: still 45–63 % slower on
  the devices and stopping at a damaged page.
- **`rusty_mp3` 1.2.2 and `rusty_vorbis` 0.1.5**: `rusty_mp3` was 70–89 %
  slower than `symphonia` on ARMv7 and keeps the encoder delay; `rusty_vorbis`
  was slower than `symphonia`'s Vorbis on every device and needs the `ogg`
  demuxer; both are weeks old.
- **Not run**: `mp3dec` 0.1.0, `oxideav-mp3`/`-vorbis` (0.0.x/0.1.x),
  `rustb-vorbis` 0.2.0 (needs a newer Rust than the workspace's), and crates
  days or weeks old with few users.
