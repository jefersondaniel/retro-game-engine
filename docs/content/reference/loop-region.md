+++
title = "LoopRegion"
[extra]
generated_by = "docs-generator"
+++

Describe music with an introduction followed by a repeating section. Playback begins at the start of the sound, reaches the region end, then returns to the region start. Bounds are seconds or sample frames from the beginning of the sound; frames count at the sound's own sample rate, the way music tools and loop tags report loop points. An open end (`start..`) loops through the end of the sound.

Choose the region in the original `Audio::play` request. The constructors reject empty or reversed ranges, and seconds that are non-finite or negative; keep the region inside the sound, since streamed playback may not reject an out-of-range end. Regions work on resident and streamed sounds. The browser checks streamed media once per frame and may take longer to seek. Use seconds for a URL-backed MP3 whose source rate is unknown, and a resident sound for a precise seam.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: loop_region -->

```rust
pub fn loop_region() -> anyhow::Result<PlayParams> {
    // Loop points in sample frames; `LoopRegion::seconds(4.2..38.6)` is the
    // same region in seconds for a 44.1 kHz sound, and `185_220..` would loop
    // through the end of the sound.
    let region = LoopRegion::frames(185_220..1_702_260)?;
    Ok(PlayParams::default().loop_region(region))
}
```
<!-- END COMPILED: loop_region -->

Pass these parameters to `Audio::play` with a sound long enough to contain the range. Later `set_params` calls cannot add, replace, clear, or disable the region captured at the original play. Stop this voice and start another to change that playback policy.

<a id="api-engine-3a-3aLoopRegion"></a>

## API: `engine::LoopRegion`

```rust
struct LoopRegion
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/loop_region.rs#L34)

Available in the checked configurations: libretro, native, wasm.

The section of a sound that repeats after an intro: everything before the
start plays once, then `start..end` loops until the voice stops.

Bounds are seconds or sample frames from the beginning of the sound. Frames
count at the sound's own sample rate, which is how music tools and loop
tags usually express loop points. Leave the end open to loop through the
end of the sound:

```
# use engine_core::LoopRegion;
# fn main() -> anyhow::Result<()> {
let seconds = LoopRegion::seconds(4.2..38.6)?;
let frames = LoopRegion::frames(185_220..1_702_260)?;
let to_the_end = LoopRegion::frames(185_220..)?;
# Ok(())
# }
```

Loop regions are chosen when `Audio::play` is called. Later
`Audio::set_params` calls can adjust live parameters, but cannot add,
replace, or clear a loop region for an existing queued or active voice.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::LoopRegion::end_frame](#api-engine-3a-3aLoopRegion-3a-3aend-5fframe) | <code>fn end_frame(self, sample_rate: u32) -&gt; core::option::Option&lt;u64&gt;</code> | The loop end as a sample frame at `sample_rate`, or `None` when the loop runs through the end of the sound. |
| [engine::LoopRegion::end_seconds](#api-engine-3a-3aLoopRegion-3a-3aend-5fseconds) | <code>fn end_seconds(self, sample_rate: u32) -&gt; core::option::Option&lt;f64&gt;</code> | The loop end in seconds, for a sound at `sample_rate`, or `None` when the loop runs through the end of the sound. |
| [engine::LoopRegion::frame_range](#api-engine-3a-3aLoopRegion-3a-3aframe-5frange) | <code>fn frame_range(self, sample_rate: u32, total_frames: u64) -&gt; engine::Result&lt;core::ops::Range&lt;u64&gt;&gt;</code> | Resolves the region against a sound of `total_frames` at `sample_rate`: an open end becomes `total_frames`. Fails when the region is empty or reaches past the sound. Seconds compare with the sound's duration at `f32` precision, so an end written as the duration (such as `0.1` for a 0.1 s sound) is the end of the sound. |
| [engine::LoopRegion::frames](#api-engine-3a-3aLoopRegion-3a-3aframes) | <code>fn frames(range: impl core::ops::RangeBounds&lt;u64&gt;) -&gt; engine::Result&lt;Self&gt;</code> | Builds a loop region from sample frames: `start..end` (end exclusive), `start..=last`, or `start..` through the end of the sound. An omitted start is frame 0. Frames use the sound's sample rate when known. For a URL-backed browser MP3, use `seconds` to avoid interpreting frames at the audio context's rate. |
| [engine::LoopRegion::seconds](#api-engine-3a-3aLoopRegion-3a-3aseconds) | <code>fn seconds(range: impl core::ops::RangeBounds&lt;f32&gt;) -&gt; engine::Result&lt;Self&gt;</code> | Builds a loop region from seconds: `start..end`, or `start..` to loop through the end of the sound. An omitted start is 0. |
| [engine::LoopRegion::start_frame](#api-engine-3a-3aLoopRegion-3a-3astart-5fframe) | <code>fn start_frame(self, sample_rate: u32) -&gt; u64</code> | The loop start as a sample frame at `sample_rate` (seconds round to the nearest frame). |
| [engine::LoopRegion::start_seconds](#api-engine-3a-3aLoopRegion-3a-3astart-5fseconds) | <code>fn start_seconds(self, sample_rate: u32) -&gt; f64</code> | The loop start in seconds, for a sound at `sample_rate`. |

<a id="api-engine-3a-3aLoopRegion-3a-3aend-5fframe"></a>

#### `engine::LoopRegion::end_frame`

```rust
fn end_frame(self, sample_rate: u32) -> core::option::Option<u64>
```

Implementation bounds:

```rust
impl engine::LoopRegion
```

The loop end as a sample frame at `sample_rate`, or `None` when the
loop runs through the end of the sound.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/loop_region.rs#L110)

<a id="api-engine-3a-3aLoopRegion-3a-3aend-5fseconds"></a>

#### `engine::LoopRegion::end_seconds`

```rust
fn end_seconds(self, sample_rate: u32) -> core::option::Option<f64>
```

Implementation bounds:

```rust
impl engine::LoopRegion
```

The loop end in seconds, for a sound at `sample_rate`, or `None` when
the loop runs through the end of the sound.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/loop_region.rs#L127)

<a id="api-engine-3a-3aLoopRegion-3a-3aframe-5frange"></a>

#### `engine::LoopRegion::frame_range`

```rust
fn frame_range(self, sample_rate: u32, total_frames: u64) -> engine::Result<core::ops::Range<u64>>
```

Implementation bounds:

```rust
impl engine::LoopRegion
```

Resolves the region against a sound of `total_frames` at
`sample_rate`: an open end becomes `total_frames`. Fails when the
region is empty or reaches past the sound. Seconds compare with the
sound's duration at `f32` precision, so an end written as the duration
(such as `0.1` for a 0.1 s sound) is the end of the sound.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/loop_region.rs#L139)

<a id="api-engine-3a-3aLoopRegion-3a-3aframes"></a>

#### `engine::LoopRegion::frames`

```rust
fn frames(range: impl core::ops::RangeBounds<u64>) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::LoopRegion
```

Builds a loop region from sample frames: `start..end` (end exclusive),
`start..=last`, or `start..` through the end of the sound. An omitted
start is frame 0. Frames use the sound's sample rate when known.
For a URL-backed browser MP3, use `seconds` to avoid interpreting
frames at the audio context's rate.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/loop_region.rs#L80)

<a id="api-engine-3a-3aLoopRegion-3a-3aseconds"></a>

#### `engine::LoopRegion::seconds`

```rust
fn seconds(range: impl core::ops::RangeBounds<f32>) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::LoopRegion
```

Builds a loop region from seconds: `start..end`, or `start..` to loop
through the end of the sound. An omitted start is 0.

Bounds must be finite, `start` must be non-negative, and `start` must
be less than `end`. The constructor does not know the duration.
Keep the bounds inside the sound. A streaming backend may not
reject a region outside it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/loop_region.rs#L52)

<a id="api-engine-3a-3aLoopRegion-3a-3astart-5fframe"></a>

#### `engine::LoopRegion::start_frame`

```rust
fn start_frame(self, sample_rate: u32) -> u64
```

Implementation bounds:

```rust
impl engine::LoopRegion
```

The loop start as a sample frame at `sample_rate` (seconds round to
the nearest frame).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/loop_region.rs#L101)

<a id="api-engine-3a-3aLoopRegion-3a-3astart-5fseconds"></a>

#### `engine::LoopRegion::start_seconds`

```rust
fn start_seconds(self, sample_rate: u32) -> f64
```

Implementation bounds:

```rust
impl engine::LoopRegion
```

The loop start in seconds, for a sound at `sample_rate`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/loop_region.rs#L118)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::LoopRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::LoopRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::LoopRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::LoopRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::LoopRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::LoopRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::LoopRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::LoopRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::LoopRegion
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

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for T where T: core::clone::Clone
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
