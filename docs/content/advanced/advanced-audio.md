+++
title = "Advanced Audio"
weight = 30
+++

## Choose A Start Policy

There are two valid policies, and the choice should follow gameplay intent.

| Policy | Use it for | Trade-off |
|---|---|---|
| Play while loading | Casual SFX, ambience, non-critical startup music | Voice can begin late; browser pre-unlock request is suppressed |
| Wait for `is_ready()` | Avoiding load-late starts, authored intro/loop fixtures | Game owns a pending state and must surface failure; start is not sample-scheduled |

```rust
if !self.music_started {
    if let Some(error) = self.music.error() {
        anyhow::bail!("music failed: {error}");
    }
    if self.music.is_ready() {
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

Resident PCM/decoded sounds support pitch and authored intro-to-loop regions,
but `play` starts as soon as the backend can accept it; there is no scheduled or
sample-accurate start API. Resident data consumes memory proportional to decoded
duration. Streamed media keeps long compressed sources memory-bounded but
follows host media capabilities and has fewer precise controls.

Wasm can route supported encoded/resident content through WebAudio and streamed
browser media through media elements. Native supports audible PCM/resident
WAV/OGG and memory-bounded streamed MP3 byte sources. Mobile/libretro currently
have no audible runtime.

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

Validate the authored range in seconds and pass it to the original `play` call.
The backend also checks the decoded duration when known. `set_params` updates
supported live parameters, but backend parity varies: resident wasm supports
volume and pitch but currently no pan path; streamed wasm media applies volume
and whole-file looping only. A captured loop region is preserved and keeps that
playback looping, so `set_params` cannot replace, clear, or disable it.

Streamed paths can loop the whole source but do not promise precise region
boundaries. Choose resident content when the authored loop seam is visible.

## Pause, Resume, Stop, And Groups

Pausing a queued voice keeps it from starting when installation completes.
Resuming an active streamed browser voice can finish asynchronously even after
the browser accepted the request. Stopped/finished/failed/suppressed handles are
no-op transport targets and cannot be resurrected.

Use groups for ownership domains such as one character's voice lines or a screen
of UI sounds. `stop_group` keeps the group available; `destroy_group` stops it
and invalidates the group ID.

## Browser Unlock

The browser requires a user gesture before reliable audible output. The host
reports unlock state through console diagnostics but does not add engine-owned
UI or a game-facing callback. Present an instruction in your own screen when
audio is important, then trigger playback from/after configured input.

Future work includes seek, fades/crossfades, completion callbacks,
initial-paused constructors, broader streaming codecs/sources, browser
automation, and mobile/libretro output. [Platform Scene](/examples/platform-scene/)
is the current integrated proof for resident and streamed controls.
