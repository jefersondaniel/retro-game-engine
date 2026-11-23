# 0035. Audio formats, resident budget, streaming, and game-fed PCM streams

- Status: Superseded by [0090](0090-symphonia-decodes-mp3-and-ogg-vorbis.md) (the decoders only; formats, budget, streaming and PCM streams stand)
- Date: 2026-10-31
- Supersedes: [0015](0015-audio-formats-and-budgets.md)

## Context

ADR 0015 let the loader and backend alone decide whether audio streams, so a
game could only play formats the engine decodes. Synthesized audio, tracker
and MIDI music, and codecs the engine does not ship had no route short of
decoding a whole song into a resident `DecodedPcm` capped at 30 s. Games need
to feed samples they make themselves, on every host, without callbacks into
game code.

## Decision

- `ctx.assets.load_audio(path)` handles WAV, OGG, and MP3 by default and
  always returns a `Sound`; the loader and backend decide whether it is
  resident or streamed. Resident sounds are capped at 30 s or 8 MiB of i16 PCM
  (`RESIDENT_MAX_SECONDS` / `RESIDENT_MAX_I16_BYTES`). Longer MP3 and OGG
  stream (an OGG's length comes from its last page's granule position);
  longer WAV is an error.
- Decoders: `hound` (WAV), `puremp3` (resident MP3 off wasm), `symphonia`
  (streamed MP3) and `lewton` (OGG) in `engine-audio` on bounded workers; the
  browser decodes on wasm, with media elements for streams. Streamed bytes are
  one shared `Arc<[u8]>`.
- Games may also make their own samples: `Audio::create_pcm_stream(
  PcmStreamConfig)` returns a `Sound` (mono or stereo `i16`, a buffer of at
  most 4 s), and `push_pcm` / `pcm_stream_free_frames` feed it from game code,
  typically once per frame. This is the one case where game code chooses
  streaming. The engine never calls back into the game: it is a push model,
  like the direct-call audio API ([0034](0034-loop-regions-in-frames-on-every-sound.md)).
- A stream sound plays one voice at a time, takes no loop region, never ends
  on its own, and plays silence while empty. Backends own its buffer through
  `SoundPayload::PcmStream` and `AudioBackend::push_pcm`: the software mixer
  drains a fixed ring with the same interpolation as every voice; the web
  backend schedules short `AudioBuffer`s about 0.15 s ahead of the audio clock
  each frame.

## Consequences

- Tracker, MIDI, synthesizer, and custom-codec music live in game or helper
  crates and play everywhere; the engine ships no extra codecs.
- Latency is the stream buffer plus, on the web, the scheduling lookahead.
  A game-thread stall longer than the buffer leaves a gap; a browser stall
  longer than the lookahead does too, and pausing a web stream drops what was
  already scheduled. An AudioWorklet would remove the lookahead (backlog
  "Audio Playback API Extensions").
- Whether loaded audio streams stays implicit and visible only through
  diagnostics. Other codecs remain custom loaders (backlog "Full Default
  Loader Coverage").
