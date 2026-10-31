+++
title = "Advanced Audio"
weight = 30
+++

## Choose A Start Policy

There are two valid policies, and the choice should follow gameplay intent.

| Policy | Use it for | Trade-off |
|---|---|---|
| Play while loading | Casual SFX, ambience, non-critical startup music | Voice can begin late; before a browser unlock, looping voices wait and one-shots are dropped |
| Wait for `Audio::sound_status` | Avoiding load-late starts, authored intro/loop fixtures | Game owns a pending state and must surface failure; start is not sample-scheduled |

```rust
if !self.music_started {
    if let Some(error) = ctx.audio.sound_error(self.music)? {
        anyhow::bail!("music failed: {error}");
    }
    if ctx.audio.sound_status(self.music)? == ResourceStatus::Ready {
        self.music_handle = Some(ctx.audio.play(
            self.music,
            PlayParams::default().volume(0.55).looped(),
        )?);
        self.music_started = true;
    }
}
```

Do not use `play(); pause();` as an initial-paused constructor for a ready sound;
it may start briefly before pause reaches the backend.

## Resident And Streamed Sources

Resident PCM/decoded sounds support pitch, but `play` starts as soon as the backend can accept it; there is no scheduled or
sample-accurate start API. Resident data consumes memory proportional to decoded
duration. Byte-backed streamed media shares one immutable compressed allocation
between framework and backend state, keeping long sources memory-bounded without
file-sized install copies; it still follows host media capabilities and has
fewer precise controls.

Built-in loading streams MP3 and OGG Vorbis longer than 30 seconds (or 8 MiB
of decoded samples); an OGG's length comes from its last page. Graph backends
route resident content through decoded buffers and long sources through
environment media elements. The software mixer decodes streams on a bounded
worker per voice. Treat pitch on streamed browser media and loop precision as
capability questions; choose a conservative content path for behavior that must
be consistent across hosts.

Native desktop permits at most 16 active-or-retiring streamed decoder workers.
A direct `Audio::play` for a ready stream returns a contextual error at capacity.
A stream accepted while loading instead remains queued and retries automatically
after a worker join is acknowledged and frees a slot; host preparation does not
fail for this temporary condition. Cancellation is cooperative at codec-operation
and bounded transport-wait boundaries, not a hard wall-clock shutdown guarantee.

## Game-Fed PCM Streams

`Audio::create_pcm_stream` gives the game a sound it fills with `push_pcm`.
Size each push with `pcm_stream_free_frames` so the stream stays full; a game
that pushes once per frame needs a buffer longer than its slowest frame. The
software mixer (native, Android, iOS, libretro) drains a fixed ring with the
same interpolation as other voices. The browser backend moves pushed samples
into short `AudioBuffer`s scheduled about 0.15 s ahead of the audio clock each
frame: a main-thread stall longer than that leaves a gap, and pausing drops
what was already scheduled. Render on a worker if generating the samples is
expensive, and push the results from the game thread.

## Intro-To-Loop Playback

```rust
let loop_region = LoopRegion::seconds(0.05..0.24)?;
let handle = ctx.audio.play(
    self.loop_fixture,
    PlayParams::default()
        .volume(0.12)
        .loop_region(loop_region),
)?;
```

Give the authored range in seconds, or in sample frames with
`LoopRegion::frames(start..end)` (`start..` loops through the end), and pass it
to the original `play` call. Frames count at the rate the sound was encoded at,
on every host. The backend checks the range against the decoded duration when
it knows it. `set_params` updates
supported live parameters. Volume and pan follow the same balance law on every
host (panning right attenuates the left channel linearly, and the reverse);
streamed wasm media applies volume, pan, and whole-file looping, but not pitch. A captured loop region is preserved and keeps that
playback looping, so `set_params` cannot replace, clear, or disable it.

Streamed sounds loop their region too. The software mixer (native, Android,
iOS, libretro) ends each decode pass at the loop end and seeks to the loop
start, so the seam is sample-exact. Browser media elements only loop whole
files: the web host checks a streamed voice once per frame and seeks back, so
the seam can be off by about a frame. Choose resident content when a browser
seam must be exact.

## Pause, Resume, Stop, And Groups

Pausing a queued voice keeps it from starting when installation completes.
Resuming an active streamed browser voice can finish asynchronously even after
the browser accepted the request. Stopped/finished/failed/suppressed handles are
no-op transport targets and cannot be resurrected.

Use groups for ownership domains such as one character's voice lines or a screen
of UI sounds, and for volume settings: `set_group_volume` scales every member,
including voices started later. `stop_group` keeps the group available;
`destroy_group` stops it and invalidates the group ID. `stop_all` stops every
playback, for example when leaving a match.

## Build Channel Policy In A Helper

Some games need authored channel numbers, priority replacement, per-entity voice
ownership, or “only one cue of this class” rules. Store a table from your domain
channel key to `PlaybackHandle`. Before starting a new cue, compare priorities
and stop/replace the previous handle according to game rules. Use
`AudioGroupId` for bulk lifetime, not as a substitute for that policy.

Do not make simulation depend on when a backend reports playback completion.
Authoritative cue decisions happen on a game tick; playback is a side effect.
If a snapshot is restored, rebuild long-lived audio deliberately and suppress
historical one-shots.

## Browser Unlock

The browser requires a user gesture before reliable audible output.
`ctx.audio.is_unlocked()` reports it (always true off the web). Before the
unlock, `play` keeps looping voices queued, so title music started on the
first screen begins with the player's first click, tap, or key press. One-shot
voices are dropped instead, since a sound effect that plays late would be
wrong. The engine adds no UI: present an instruction in your own screen when
audio is important.

The public API does not currently include seek, fades/crossfades, completion
callbacks (poll `playback_status` instead), or initial-paused constructors. Build channel priority, replacement,
and cue semantics in helper code over `PlaybackHandle` and `AudioGroupId` rather
than relying on backend completion order. [Platform Scene](/examples/platform-scene/)
demonstrates resident and streamed controls.
