+++
title = "Audio"
[extra]
generated_by = "docs-generator"
+++

Play sound effects and music through the audio service in `FrameContext`. `Audio` owns installed sounds, playback instances, and groups; your game decides when a sound should start or stop. One loaded sound can be played several times at once, with a separate `PlaybackHandle` for each voice.

Request content through `Assets::load_audio`, then pass the returned `Sound` to `Audio::play`. A loading sound can queue until ready. On the browser, sound waits for the player's first click, tap, or key press: `is_unlocked` reports it, looping voices and game-fed PCM streams wait for unlock, and earlier one-shots are dropped. Keep the playback handle if you need transport control.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: audio_voice -->

```rust
pub fn audio_voice(ctx: &mut FrameContext<'_>, sound: Sound) -> anyhow::Result<PlaybackHandle> {
    ctx.audio.play(sound, PlayParams::default().volume(0.7))
}
```
<!-- END COMPILED: audio_voice -->

Call this helper from a game callback with a `Sound` you previously obtained
from `Assets::load_audio`. It returns one playback handle; keep the original
sound handle in the scene that owns its eventual unload.

A failed sound can return a playback handle without producing sound.
While browser audio is locked, even a looping request for a failed sound
can remain queued until unlock.
Inspect `sound_status` and `sound_error` when your game needs to report a load
failure; a successful `play` call alone is not proof of audible playback.

`set_params` replaces live parameters rather than patching them. Keep your chosen `PlayParams` in game state when changing one field. A loop region is captured by the original `play` call and cannot be replaced later. Use `unload_sound` when the sound is no longer needed; it also stops its playbacks.

<a id="api-engine-3a-3aAudio"></a>

## API: `engine::Audio`

```rust
struct Audio
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L207)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Audio::config](#api-engine-3a-3aAudio-3a-3aconfig) | <code>fn config(&amp;self) -&gt; engine::AudioConfig</code> | Return the configured software-mixer output format. This is the requested AudioConfig, not a query of the physical device or browser AudioContext format. |
| [engine::Audio::create_group](#api-engine-3a-3aAudio-3a-3acreate-5fgroup) | <code>fn create_group(&amp;mut self) -&gt; engine::Result&lt;engine::AudioGroupId&gt;</code> | Create an empty playback-membership group. Assign voices with PlayParams::group. A group supplies shared volume control. It does not own the sounds or add panning or effects. |
| [engine::Audio::create_pcm_stream](#api-engine-3a-3aAudio-3a-3acreate-5fpcm-5fstream) | <code>fn create_pcm_stream(&amp;mut self, config: engine::PcmStreamConfig) -&gt; engine::Result&lt;engine::Sound&gt;</code> | Creates a sound the game feeds with samples it makes itself, ready to play at once. Play it like any sound: one voice at a time, with no loop region. Its voice never ends on its own; it plays silence while the stream is empty and continues as soon as more samples arrive. |
| [engine::Audio::create_sound](#api-engine-3a-3aAudio-3a-3acreate-5fsound) | <code>fn create_sound(&amp;mut self, payload: engine::SoundPayload) -&gt; engine::Result&lt;engine::Sound&gt;</code> | Install a pure sound payload and return its owner-scoped handle. Invalid PCM or backend installation failure returns an error without retaining a failed reservation. Some backend installs complete asynchronously; query sound_status before timing-critical use. |
| [engine::Audio::destroy_group](#api-engine-3a-3aAudio-3a-3adestroy-5fgroup) | <code>fn destroy_group(&amp;mut self, group: engine::AudioGroupId) -&gt; engine::Result&lt;()&gt;</code> | Stop this group’s current members and release the group. Repeated destruction and foreign groups are accepted no-ops; later non-cleanup operations on the released group return StaleHandle. |
| [engine::Audio::group_volume](#api-engine-3a-3aAudio-3a-3agroup-5fvolume) | <code>fn group_volume(&amp;self, group: engine::AudioGroupId) -&gt; engine::Result&lt;f32&gt;</code> | The volume set with `set_group_volume`; 1 by default. |
| [engine::Audio::is_unlocked](#api-engine-3a-3aAudio-3a-3ais-5funlocked) | <code>fn is_unlocked(&amp;self) -&gt; bool</code> | Whether the host lets sound play yet. Browsers block audio until the player's first click, tap, or key press; every other host is always unlocked. While locked, `play` queues looping voices and game-fed PCM streams for another start attempt on unlock. It drops one-shot effects so they do not play late. Games decide whether to prompt. |
| [engine::Audio::pause](#api-engine-3a-3aAudio-3a-3apause) | <code>fn pause(&amp;mut self, handle: engine::PlaybackHandle) -&gt; engine::Result&lt;()&gt;</code> | Pauses a playback handle without destroying its playback position. |
| [engine::Audio::pcm_stream_free_frames](#api-engine-3a-3aAudio-3a-3apcm-5fstream-5ffree-5fframes) | <code>fn pcm_stream_free_frames(&amp;self, stream: engine::Sound) -&gt; engine::Result&lt;usize&gt;</code> | How many frames `stream` can take now. |
| [engine::Audio::play](#api-engine-3a-3aAudio-3a-3aplay) | <code>fn play(&amp;mut self, sound: engine::Sound, params: engine::PlayParams) -&gt; engine::Result&lt;engine::PlaybackHandle&gt;</code> | Start an independent voice, or queue it while its sound is loading when the host permits starts. Returns a separate playback handle for each call. Before browser audio unlock, one-shot effects are dropped. Looping voices and game-fed PCM streams wait for unlock. Stale sounds/groups and synchronous backend rejection return errors; later loading failure removes a queued voice. A loop region is captured only by this original request. A successful call does not guarantee audible playback. Check sound_status and sound_error for load failure. A locked looping request can remain queued until unlock. |
| [engine::Audio::playback_status](#api-engine-3a-3aAudio-3a-3aplayback-5fstatus) | <code>fn playback_status(&amp;self, handle: engine::PlaybackHandle) -&gt; engine::PlaybackStatus</code> | Where a playback is in its life, as of the last `prepare` (which the host runs before every frame). A non-looping voice becomes [`PlaybackStatus::Stopped`](@/reference/playback-status.md#api-engine-3a-3aPlaybackStatus-3a-3aStopped) on every backend once it has played to its end; so does a stopped, failed, or suppressed voice, and a handle from another `Audio`. Use it to sequence music, keep a sound from interrupting itself, or reuse a limited set of voices. |
| [engine::Audio::push_pcm](#api-engine-3a-3aAudio-3a-3apush-5fpcm) | <code>fn push_pcm(&amp;mut self, stream: engine::Sound, samples: &amp;[i16]) -&gt; engine::Result&lt;usize&gt;</code> | Appends interleaved samples (`frames × channels` values) to `stream` and returns how many frames it took: all of them, or as many as fit. Push every frame, sized with [`Audio::pcm_stream_free_frames`](@/reference/audio.md#api-engine-3a-3aAudio-3a-3apcm-5fstream-5ffree-5fframes), to keep the stream ahead of playback. Samples pushed before `play` wait for it. |
| [engine::Audio::resume](#api-engine-3a-3aAudio-3a-3aresume) | <code>fn resume(&amp;mut self, handle: engine::PlaybackHandle) -&gt; engine::Result&lt;()&gt;</code> | Resumes a paused playback handle from its preserved playback position. |
| [engine::Audio::set_group_volume](#api-engine-3a-3aAudio-3a-3aset-5fgroup-5fvolume) | <code>fn set_group_volume(&amp;mut self, group: engine::AudioGroupId, volume: f32) -&gt; engine::Result&lt;()&gt;</code> | Sets the volume of every playback in `group`, now and for later `play` calls: each voice plays at its own volume times the group's. The default is 1. Use one group for music and one for sound effects to give players separate volume settings. |
| [engine::Audio::set_params](#api-engine-3a-3aAudio-3a-3aset-5fparams) | <code>fn set_params(&amp;mut self, handle: engine::PlaybackHandle, params: engine::PlayParams) -&gt; engine::Result&lt;()&gt;</code> | Replace the live playback parameters, including group membership, after backend acceptance. Retain your PlayParams and change only intended values before calling. A captured loop region cannot be added, replaced, cleared, or disabled. Stopped or foreign playbacks are no-ops; invalid groups or backend rejection leave the previous parameters in place. |
| [engine::Audio::sound_error](#api-engine-3a-3aAudio-3a-3asound-5ferror) | <code>fn sound_error(&amp;self, sound: engine::Sound) -&gt; engine::Result&lt;core::option::Option&lt;alloc::string::String&gt;&gt;</code> | Return the stored failure description for a failed sound, or None while loading, installing, or ready. A stale or foreign sound is an error rather than a failed resource state. |
| [engine::Audio::sound_status](#api-engine-3a-3aAudio-3a-3asound-5fstatus) | <code>fn sound_status(&amp;self, sound: engine::Sound) -&gt; engine::Result&lt;engine::ResourceStatus&gt;</code> | Inspect Loading, Installing, Ready, or Failed through the owning audio service. A stale or foreign sound returns StaleHandle. Ready means the payload is installed; browser permission to start playback is a separate condition. |
| [engine::Audio::stop](#api-engine-3a-3aAudio-3a-3astop) | <code>fn stop(&amp;mut self, handle: engine::PlaybackHandle)</code> | End one queued or active playback without unloading its Sound. Stopped, completed, failed, suppressed, or foreign handles are accepted no-ops. Resume does not resurrect a stopped voice; call play to start again. |
| [engine::Audio::stop_all](#api-engine-3a-3aAudio-3a-3astop-5fall) | <code>fn stop_all(&amp;mut self)</code> | Stops every playback, queued, playing, or paused. Groups keep their volume. |
| [engine::Audio::stop_group](#api-engine-3a-3aAudio-3a-3astop-5fgroup) | <code>fn stop_group(&amp;mut self, group: engine::AudioGroupId) -&gt; engine::Result&lt;()&gt;</code> | Stop every current playback assigned to a live group while retaining the group for later voices. A stale or foreign group returns StaleHandle; use destroy_group when the group itself is no longer needed. |
| [engine::Audio::unload_sound](#api-engine-3a-3aAudio-3a-3aunload-5fsound) | <code>fn unload_sound(&amp;mut self, sound: engine::Sound) -&gt; engine::Result&lt;()&gt;</code> | Release the sound and its backend data, stop queued and active playbacks, and invalidate copied aliases. Repeated or foreign unloads are accepted no-ops. Stop an individual PlaybackHandle instead when the asset will be reused. |

<a id="api-engine-3a-3aAudio-3a-3aconfig"></a>

#### `engine::Audio::config`

```rust
fn config(&self) -> engine::AudioConfig
```

Implementation bounds:

```rust
impl engine::Audio
```

Return the configured software-mixer output format. This is the requested AudioConfig, not a query of the physical device or browser AudioContext format.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L263)

<a id="api-engine-3a-3aAudio-3a-3acreate-5fgroup"></a>

#### `engine::Audio::create_group`

```rust
fn create_group(&mut self) -> engine::Result<engine::AudioGroupId>
```

Implementation bounds:

```rust
impl engine::Audio
```

Create an empty playback-membership group. Assign voices with PlayParams::group. A group supplies shared volume control. It does not own the sounds or add panning or effects.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/groups.rs#L30)

<a id="api-engine-3a-3aAudio-3a-3acreate-5fpcm-5fstream"></a>

#### `engine::Audio::create_pcm_stream`

```rust
fn create_pcm_stream(&mut self, config: engine::PcmStreamConfig) -> engine::Result<engine::Sound>
```

Implementation bounds:

```rust
impl engine::Audio
```

Creates a sound the game feeds with samples it makes itself, ready to
play at once. Play it like any sound: one voice at a time, with no
loop region. Its voice never ends on its own; it plays silence while
the stream is empty and continues as soon as more samples arrive.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/pcm_stream.rs#L85)

<a id="api-engine-3a-3aAudio-3a-3acreate-5fsound"></a>

#### `engine::Audio::create_sound`

```rust
fn create_sound(&mut self, payload: engine::SoundPayload) -> engine::Result<engine::Sound>
```

Implementation bounds:

```rust
impl engine::Audio
```

Install a pure sound payload and return its owner-scoped handle. Invalid PCM or backend installation failure returns an error without retaining a failed reservation. Some backend installs complete asynchronously; query sound_status before timing-critical use.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L144)

<a id="api-engine-3a-3aAudio-3a-3adestroy-5fgroup"></a>

#### `engine::Audio::destroy_group`

```rust
fn destroy_group(&mut self, group: engine::AudioGroupId) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Audio
```

Stop this group’s current members and release the group. Repeated destruction and foreign groups are accepted no-ops; later non-cleanup operations on the released group return StaleHandle.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/groups.rs#L37)

<a id="api-engine-3a-3aAudio-3a-3agroup-5fvolume"></a>

#### `engine::Audio::group_volume`

```rust
fn group_volume(&self, group: engine::AudioGroupId) -> engine::Result<f32>
```

Implementation bounds:

```rust
impl engine::Audio
```

The volume set with `set_group_volume`; 1 by default.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/groups.rs#L117)

<a id="api-engine-3a-3aAudio-3a-3ais-5funlocked"></a>

#### `engine::Audio::is_unlocked`

```rust
fn is_unlocked(&self) -> bool
```

Implementation bounds:

```rust
impl engine::Audio
```

Whether the host lets sound play yet. Browsers block audio until the
player's first click, tap, or key press; every other host is always
unlocked. While locked, `play` queues looping voices and game-fed PCM
streams for another start attempt on unlock. It drops one-shot effects
so they do not play late. Games decide whether to prompt.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L309)

<a id="api-engine-3a-3aAudio-3a-3apause"></a>

#### `engine::Audio::pause`

```rust
fn pause(&mut self, handle: engine::PlaybackHandle) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Audio
```

Pauses a playback handle without destroying its playback position.

Missing, stopped, failed, or host-suppressed handles are accepted no-ops.
Pausing a queued playback gates backend start until `resume` is called.
This is a runtime control, not a guaranteed initial-paused constructor:
`play(); pause();` can briefly start an already-ready sound.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L427)

<a id="api-engine-3a-3aAudio-3a-3apcm-5fstream-5ffree-5fframes"></a>

#### `engine::Audio::pcm_stream_free_frames`

```rust
fn pcm_stream_free_frames(&self, stream: engine::Sound) -> engine::Result<usize>
```

Implementation bounds:

```rust
impl engine::Audio
```

How many frames `stream` can take now.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/pcm_stream.rs#L105)

<a id="api-engine-3a-3aAudio-3a-3aplay"></a>

#### `engine::Audio::play`

```rust
fn play(&mut self, sound: engine::Sound, params: engine::PlayParams) -> engine::Result<engine::PlaybackHandle>
```

Implementation bounds:

```rust
impl engine::Audio
```

Start an independent voice, or queue it while its sound is loading when the host permits starts. Returns a separate playback handle for each call. Before browser audio unlock, one-shot effects are dropped. Looping voices and game-fed PCM streams wait for unlock. Stale sounds/groups and synchronous backend rejection return errors; later loading failure removes a queued voice. A loop region is captured only by this original request. A successful call does not guarantee audible playback. Check sound_status and sound_error for load failure. A locked looping request can remain queued until unlock.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L322)

<a id="api-engine-3a-3aAudio-3a-3aplayback-5fstatus"></a>

#### `engine::Audio::playback_status`

```rust
fn playback_status(&self, handle: engine::PlaybackHandle) -> engine::PlaybackStatus
```

Implementation bounds:

```rust
impl engine::Audio
```

Where a playback is in its life, as of the last `prepare` (which the
host runs before every frame). A non-looping voice becomes
[`PlaybackStatus::Stopped`](@/reference/playback-status.md#api-engine-3a-3aPlaybackStatus-3a-3aStopped) on every backend once it has played to
its end; so does a stopped, failed, or suppressed voice, and a handle
from another `Audio`. Use it to sequence music, keep a sound from
interrupting itself, or reuse a limited set of voices.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L390)

<a id="api-engine-3a-3aAudio-3a-3apush-5fpcm"></a>

#### `engine::Audio::push_pcm`

```rust
fn push_pcm(&mut self, stream: engine::Sound, samples: &[i16]) -> engine::Result<usize>
```

Implementation bounds:

```rust
impl engine::Audio
```

Appends interleaved samples (`frames × channels` values) to `stream`
and returns how many frames it took: all of them, or as many as fit.
Push every frame, sized with [`Audio::pcm_stream_free_frames`](@/reference/audio.md#api-engine-3a-3aAudio-3a-3apcm-5fstream-5ffree-5fframes), to keep
the stream ahead of playback. Samples pushed before `play` wait for it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/pcm_stream.rs#L93)

<a id="api-engine-3a-3aAudio-3a-3aresume"></a>

#### `engine::Audio::resume`

```rust
fn resume(&mut self, handle: engine::PlaybackHandle) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Audio
```

Resumes a paused playback handle from its preserved playback position.

Missing, stopped, failed, or host-suppressed handles are accepted no-ops.
Resuming a queued playback allows it to start once the sound is ready;
resuming after `stop` does not resurrect the stopped voice.
For streamed wasm media, `Ok(())` means the browser resume request was
accepted; audible playback can still resolve asynchronously.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L461)

<a id="api-engine-3a-3aAudio-3a-3aset-5fgroup-5fvolume"></a>

#### `engine::Audio::set_group_volume`

```rust
fn set_group_volume(&mut self, group: engine::AudioGroupId, volume: f32) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Audio
```

Sets the volume of every playback in `group`, now and for later
`play` calls: each voice plays at its own volume times the group's.
The default is 1. Use one group for music and one for sound effects to
give players separate volume settings.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/groups.rs#L99)

<a id="api-engine-3a-3aAudio-3a-3aset-5fparams"></a>

#### `engine::Audio::set_params`

```rust
fn set_params(&mut self, handle: engine::PlaybackHandle, params: engine::PlayParams) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Audio
```

Replace the live playback parameters, including group membership, after backend acceptance. Retain your PlayParams and change only intended values before calling. A captured loop region cannot be added, replaced, cleared, or disabled. Stopped or foreign playbacks are no-ops; invalid groups or backend rejection leave the previous parameters in place.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L404)

<a id="api-engine-3a-3aAudio-3a-3asound-5ferror"></a>

#### `engine::Audio::sound_error`

```rust
fn sound_error(&self, sound: engine::Sound) -> engine::Result<core::option::Option<alloc::string::String>>
```

Implementation bounds:

```rust
impl engine::Audio
```

Return the stored failure description for a failed sound, or None while loading, installing, or ready. A stale or foreign sound is an error rather than a failed resource state.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L174)

<a id="api-engine-3a-3aAudio-3a-3asound-5fstatus"></a>

#### `engine::Audio::sound_status`

```rust
fn sound_status(&self, sound: engine::Sound) -> engine::Result<engine::ResourceStatus>
```

Implementation bounds:

```rust
impl engine::Audio
```

Inspect Loading, Installing, Ready, or Failed through the owning audio service. A stale or foreign sound returns StaleHandle. Ready means the payload is installed; browser permission to start playback is a separate condition.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L159)

<a id="api-engine-3a-3aAudio-3a-3astop"></a>

#### `engine::Audio::stop`

```rust
fn stop(&mut self, handle: engine::PlaybackHandle)
```

Implementation bounds:

```rust
impl engine::Audio
```

End one queued or active playback without unloading its Sound. Stopped, completed, failed, suppressed, or foreign handles are accepted no-ops. Resume does not resurrect a stopped voice; call play to start again.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L377)

<a id="api-engine-3a-3aAudio-3a-3astop-5fall"></a>

#### `engine::Audio::stop_all`

```rust
fn stop_all(&mut self)
```

Implementation bounds:

```rust
impl engine::Audio
```

Stops every playback, queued, playing, or paused. Groups keep their
volume.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L315)

<a id="api-engine-3a-3aAudio-3a-3astop-5fgroup"></a>

#### `engine::Audio::stop_group`

```rust
fn stop_group(&mut self, group: engine::AudioGroupId) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Audio
```

Stop every current playback assigned to a live group while retaining the group for later voices. A stale or foreign group returns StaleHandle; use destroy_group when the group itself is no longer needed.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/groups.rs#L50)

<a id="api-engine-3a-3aAudio-3a-3aunload-5fsound"></a>

#### `engine::Audio::unload_sound`

```rust
fn unload_sound(&mut self, sound: engine::Sound) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Audio
```

Release the sound and its backend data, stop queued and active playbacks, and invalidate copied aliases. Repeated or foreign unloads are accepted no-ops. Stop an individual PlaybackHandle instead when the asset will be reused.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L189)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Audio::impl::core::fmt::Debug::fmt](#api-engine-3a-3aAudio-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership. |
| [engine::Audio::impl::core::ops::Drop::drop](#api-engine-3a-3aAudio-3a-3aimpl-3a-3acore-3a-3aops-3a-3aDrop-3a-3adrop) | <code>fn drop(&amp;mut self)</code> | Releases backend playback sidecars when the owning audio facade is dropped. A copied Sound or PlaybackHandle does not own the backend device. |

<a id="api-engine-3a-3aAudio-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::Audio::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::Audio
```

Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership.

[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L663)

<a id="api-engine-3a-3aAudio-3a-3aimpl-3a-3acore-3a-3aops-3a-3aDrop-3a-3adrop"></a>

#### `engine::Audio::impl::core::ops::Drop::drop`

```rust
fn drop(&mut self)
```

Implementation bounds:

```rust
impl core::ops::Drop for engine::Audio
```

Releases backend playback sidecars when the owning audio facade is dropped. A copied Sound or PlaybackHandle does not own the backend device.

[Trait documentation: `core::ops::Drop`](https://doc.rust-lang.org/stable/core/ops/trait.Drop.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L651)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl !core::marker::Send for engine::Audio
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl !core::marker::Sync for engine::Audio
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl !core::panic::RefUnwindSafe for engine::Audio
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl !core::panic::UnwindSafe for engine::Audio
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::Audio
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::Audio
```

[Trait documentation](https://doc.rust-lang.org/stable/core/ops/trait.Drop.html)

```rust
impl core::ops::Drop for engine::Audio
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for T where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for T where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for T where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for T where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for T
```

</details>



## Learn More

Read the [audio guide](@/concepts/audio.md) for the complete workflow. Follow [Add text and sound](@/tutorials/add-text-and-sound.md) to connect playback to game input.
