+++
title = "PlayParams"
[extra]
generated_by = "docs-generator"
+++

Choose the volume, stereo position, pitch, looping, and group for one playback. Start with `PlayParams::default()` and use fluent methods to express the differences you want. These values describe a voice, not the underlying `Sound` asset.

Defaults are volume 1, centered pan 0, pitch 1, one-shot playback, no loop region, and no group. Pan conventionally runs from −1 at the left to +1 at the right; pitch 2 plays at twice the source rate. Prefer finite values and positive pitch for portable playback.

The current native backend applies pan and pitch. The reference browser backend
does not apply pan; resident browser audio applies pitch, but streamed browser
media does not. These parameters therefore describe the shared request without
guaranteeing identical audible effects on every backend. See the
[audio limitations](/advanced/advanced-audio/) when choosing a content route.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: play_params -->

```rust
pub fn play_params() -> PlayParams {
    PlayParams::default().volume(0.6).pan(-0.25).pitch(1.05)
}
```
<!-- END COMPILED: play_params -->

When updating an existing voice, supply the complete desired parameters to `Audio::set_params`. Starting again from defaults also resets fields you did not reapply, including group membership. Loop-region capture is the exception: its original bounds remain attached to that voice.

<a id="api-engine-3a-3aPlayParams"></a>

## API: `engine::PlayParams`

```rust
struct PlayParams
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L129)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PlayParams::field::group](#api-engine-3a-3aPlayParams-3a-3afield-3a-3agroup) | <code>group: core::option::Option&lt;engine::AudioGroupId&gt;</code> | Optional live group membership, default None. Later set_params replaces membership, so preserve this field when changing only gain or pitch. |
| [engine::PlayParams::field::loop_region](#api-engine-3a-3aPlayParams-3a-3afield-3a-3aloop-5fregion) | <code>loop_region: core::option::Option&lt;engine::LoopRegion&gt;</code> | Optional resident intro-to-loop bounds, default None. Captured only at the original Audio::play; subsequent parameter updates cannot alter or disable a captured region. |
| [engine::PlayParams::field::looping](#api-engine-3a-3aPlayParams-3a-3afield-3a-3alooping) | <code>looping: bool</code> | Whole-sound looping flag, default false. A region captured by the original play request forces looping regardless of later replacements. |
| [engine::PlayParams::field::pan](#api-engine-3a-3aPlayParams-3a-3afield-3a-3apan) | <code>pan: f32</code> | Stereo position, default 0 (center). Conventional range is −1 left through +1 right. The current reference browser backend does not apply pan. |
| [engine::PlayParams::field::pitch](#api-engine-3a-3aPlayParams-3a-3afield-3a-3apitch) | <code>pitch: f32</code> | Playback-rate multiplier, default 1. Increasing it raises pitch and shortens playback duration. Native and resident browser playback apply pitch; streamed browser media currently does not. |
| [engine::PlayParams::field::volume](#api-engine-3a-3aPlayParams-3a-3afield-3a-3avolume) | <code>volume: f32</code> | Linear per-voice gain, default 1. A complete set_params replacement also replaces this value. |
| [engine::PlayParams::group](#api-engine-3a-3aPlayParams-3a-3agroup) | <code>fn group(self, group: engine::AudioGroupId) -&gt; Self</code> | Assign this parameter set to a live audio group. Audio validates group ownership when the parameters are submitted; constructing this value alone does not change an existing voice’s membership. |
| [engine::PlayParams::loop_region](#api-engine-3a-3aPlayParams-3a-3aloop-5fregion) | <code>fn loop_region(self, region: engine::LoopRegion) -&gt; Self</code> | Selects a resident intro-to-loop region and implies looping. |
| [engine::PlayParams::looped](#api-engine-3a-3aPlayParams-3a-3alooped) | <code>fn looped(self) -&gt; Self</code> | Loops the whole sound and clears any previously selected loop region. |
| [engine::PlayParams::one_shot](#api-engine-3a-3aPlayParams-3a-3aone-5fshot) | <code>fn one_shot(self) -&gt; Self</code> | Plays the sound once and clears any previously selected loop region. |
| [engine::PlayParams::pan](#api-engine-3a-3aPlayParams-3a-3apan) | <code>fn pan(self, pan: f32) -&gt; Self</code> | Return parameters with a new stereo position: −1 left, 0 center, +1 right. This changes one value in the parameter set; submit the resulting set through play or set_params. The current reference browser backend does not apply pan. |
| [engine::PlayParams::pitch](#api-engine-3a-3aPlayParams-3a-3apitch) | <code>fn pitch(self, pitch: f32) -&gt; Self</code> | Return parameters with a new playback-rate ratio. One is normal, two is twice the source rate; use finite positive values for portable playback. This changes duration as well as pitch, not independent time stretching. Native and resident browser playback apply pitch; streamed browser media currently does not. |
| [engine::PlayParams::volume](#api-engine-3a-3aPlayParams-3a-3avolume) | <code>fn volume(self, volume: f32) -&gt; Self</code> | Return parameters with a new linear gain. One preserves source level, zero is silent; use finite nonnegative gains for ordinary playback. This builder does not mutate an already-playing voice until passed to Audio::set_params. |

<a id="api-engine-3a-3aPlayParams-3a-3afield-3a-3agroup"></a>

#### `engine::PlayParams::field::group`

```rust
group: core::option::Option<engine::AudioGroupId>
```

Optional live group membership, default None. Later set_params replaces membership, so preserve this field when changing only gain or pitch.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L135)

<a id="api-engine-3a-3aPlayParams-3a-3afield-3a-3aloop-5fregion"></a>

#### `engine::PlayParams::field::loop_region`

```rust
loop_region: core::option::Option<engine::LoopRegion>
```

Optional resident intro-to-loop bounds, default None. Captured only at the original Audio::play; subsequent parameter updates cannot alter or disable a captured region.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L134)

<a id="api-engine-3a-3aPlayParams-3a-3afield-3a-3alooping"></a>

#### `engine::PlayParams::field::looping`

```rust
looping: bool
```

Whole-sound looping flag, default false. A region captured by the original play request forces looping regardless of later replacements.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L133)

<a id="api-engine-3a-3aPlayParams-3a-3afield-3a-3apan"></a>

#### `engine::PlayParams::field::pan`

```rust
pan: f32
```

Stereo position, default 0 (center). Conventional range is −1 left through +1 right. The current reference browser backend does not apply pan.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L131)

<a id="api-engine-3a-3aPlayParams-3a-3afield-3a-3apitch"></a>

#### `engine::PlayParams::field::pitch`

```rust
pitch: f32
```

Playback-rate multiplier, default 1. Increasing it raises pitch and shortens playback duration. Native and resident browser playback apply pitch; streamed browser media currently does not.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L132)

<a id="api-engine-3a-3aPlayParams-3a-3afield-3a-3avolume"></a>

#### `engine::PlayParams::field::volume`

```rust
volume: f32
```

Linear per-voice gain, default 1. A complete set_params replacement also replaces this value.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L130)

<a id="api-engine-3a-3aPlayParams-3a-3agroup"></a>

#### `engine::PlayParams::group`

```rust
fn group(self, group: engine::AudioGroupId) -> Self
```

Implementation bounds:

```rust
impl engine::PlayParams
```

Assign this parameter set to a live audio group. Audio validates group ownership when the parameters are submitted; constructing this value alone does not change an existing voice’s membership.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L167)

<a id="api-engine-3a-3aPlayParams-3a-3aloop-5fregion"></a>

#### `engine::PlayParams::loop_region`

```rust
fn loop_region(self, region: engine::LoopRegion) -> Self
```

Implementation bounds:

```rust
impl engine::PlayParams
```

Selects a resident intro-to-loop region and implies looping.

The region is captured only by `Audio::play`. Calling
`Audio::set_params(handle, params.loop_region(...))` on an existing
voice cannot add or replace the region; use this builder in the original
`play` call.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L185)

<a id="api-engine-3a-3aPlayParams-3a-3alooped"></a>

#### `engine::PlayParams::looped`

```rust
fn looped(self) -> Self
```

Implementation bounds:

```rust
impl engine::PlayParams
```

Loops the whole sound and clears any previously selected loop region.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L173)

<a id="api-engine-3a-3aPlayParams-3a-3aone-5fshot"></a>

#### `engine::PlayParams::one_shot`

```rust
fn one_shot(self) -> Self
```

Implementation bounds:

```rust
impl engine::PlayParams
```

Plays the sound once and clears any previously selected loop region.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L192)

<a id="api-engine-3a-3aPlayParams-3a-3apan"></a>

#### `engine::PlayParams::pan`

```rust
fn pan(self, pan: f32) -> Self
```

Implementation bounds:

```rust
impl engine::PlayParams
```

Return parameters with a new stereo position: −1 left, 0 center, +1 right. This changes one value in the parameter set; submit the resulting set through play or set_params. The current reference browser backend does not apply pan.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L157)

<a id="api-engine-3a-3aPlayParams-3a-3apitch"></a>

#### `engine::PlayParams::pitch`

```rust
fn pitch(self, pitch: f32) -> Self
```

Implementation bounds:

```rust
impl engine::PlayParams
```

Return parameters with a new playback-rate ratio. One is normal, two is twice the source rate; use finite positive values for portable playback. This changes duration as well as pitch, not independent time stretching. Native and resident browser playback apply pitch; streamed browser media currently does not.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L162)

<a id="api-engine-3a-3aPlayParams-3a-3avolume"></a>

#### `engine::PlayParams::volume`

```rust
fn volume(self, volume: f32) -> Self
```

Implementation bounds:

```rust
impl engine::PlayParams
```

Return parameters with a new linear gain. One preserves source level, zero is silent; use finite nonnegative gains for ordinary playback. This builder does not mutate an already-playing voice until passed to Audio::set_params.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L152)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PlayParams::impl::core::default::Default::default](#api-engine-3a-3aPlayParams-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Implementation of [core::default::Default](https://doc.rust-lang.org/stable/core/default/trait.Default.html). |

<a id="api-engine-3a-3aPlayParams-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::PlayParams::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::PlayParams
```



[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L139)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::PlayParams
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::PlayParams
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::PlayParams
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::PlayParams
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::PlayParams
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::PlayParams
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::PlayParams
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::PlayParams
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::PlayParams
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::PlayParams
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::PlayParams where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::PlayParams where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::PlayParams where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::PlayParams where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::PlayParams where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::PlayParams where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::PlayParams where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::PlayParams
```

</details>



## Learn More

Read the [audio guide](/concepts/audio/) for the complete workflow. Follow [Add text and sound](/tutorials/add-text-and-sound/) to connect playback to game input.
