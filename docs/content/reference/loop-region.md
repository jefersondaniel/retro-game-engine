+++
title = "LoopRegion"
[extra]
generated_by = "docs-generator"
+++

Describe music with an introduction followed by a repeating section. Playback begins at the start of the resident sound, reaches the region end, then returns to the region start. Bounds are seconds from the beginning of the sound.

Choose the region in the original `Audio::play` request. The constructor rejects non-finite, negative, empty, or reversed ranges; the backend checks the end against the decoded duration. This precise resident-audio region is different from whole-file looping on streamed browser media.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: loop_region -->

```rust
pub fn loop_region() -> anyhow::Result<PlayParams> {
    let region = LoopRegion::seconds(0.25..2.40)?;
    Ok(PlayParams::default().loop_region(region))
}
```
<!-- END COMPILED: loop_region -->

Pass these parameters to `Audio::play` with a resident sound long enough to contain the range. Later `set_params` calls cannot add, replace, clear, or disable the region captured at the original play. Stop this voice and start another to change that playback policy.

<a id="api-engine-3a-3aLoopRegion"></a>

## API: `engine::LoopRegion`

```rust
struct LoopRegion
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L85)

Available in the checked configurations: android, libretro, native, wasm.

A playback loop region expressed in seconds from the start of a resident sound.

Loop regions are chosen when `Audio::play` is called. Later
`Audio::set_params` calls can adjust live parameters, but cannot add,
replace, or clear a loop region for an existing queued or active voice.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::LoopRegion::duration_seconds](#api-engine-3a-3aLoopRegion-3a-3aduration-5fseconds) | <code>fn duration_seconds(self) -&gt; f32</code> | Returns `end_seconds - start_seconds`. |
| [engine::LoopRegion::end_seconds](#api-engine-3a-3aLoopRegion-3a-3aend-5fseconds) | <code>fn end_seconds(self) -&gt; f32</code> | Returns the loop end in seconds from the beginning of the sound. |
| [engine::LoopRegion::seconds](#api-engine-3a-3aLoopRegion-3a-3aseconds) | <code>fn seconds(range: core::ops::Range&lt;f32&gt;) -&gt; engine::Result&lt;Self&gt;</code> | Builds a loop region from `start..end` seconds. |
| [engine::LoopRegion::start_seconds](#api-engine-3a-3aLoopRegion-3a-3astart-5fseconds) | <code>fn start_seconds(self) -&gt; f32</code> | Returns the loop start in seconds from the beginning of the sound. |

<a id="api-engine-3a-3aLoopRegion-3a-3aduration-5fseconds"></a>

#### `engine::LoopRegion::duration_seconds`

```rust
fn duration_seconds(self) -> f32
```

Implementation bounds:

```rust
impl engine::LoopRegion
```

Returns `end_seconds - start_seconds`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L123)

<a id="api-engine-3a-3aLoopRegion-3a-3aend-5fseconds"></a>

#### `engine::LoopRegion::end_seconds`

```rust
fn end_seconds(self) -> f32
```

Implementation bounds:

```rust
impl engine::LoopRegion
```

Returns the loop end in seconds from the beginning of the sound.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L118)

<a id="api-engine-3a-3aLoopRegion-3a-3aseconds"></a>

#### `engine::LoopRegion::seconds`

```rust
fn seconds(range: core::ops::Range<f32>) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::LoopRegion
```

Builds a loop region from `start..end` seconds.

Both bounds must be finite, `start` must be non-negative, and `start`
must be less than `end`. Duration-relative checks happen in the backend
when the resident sound's decoded duration is known.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L96)

<a id="api-engine-3a-3aLoopRegion-3a-3astart-5fseconds"></a>

#### `engine::LoopRegion::start_seconds`

```rust
fn start_seconds(self) -> f32
```

Implementation bounds:

```rust
impl engine::LoopRegion
```

Returns the loop start in seconds from the beginning of the sound.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L113)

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
impl<T, U> core::convert::Into<U> for engine::LoopRegion where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::LoopRegion where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::LoopRegion where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::LoopRegion where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::LoopRegion where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::LoopRegion where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::LoopRegion where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::LoopRegion
```

</details>



## Learn More

Read the [audio guide](/concepts/audio/) for the complete workflow. Follow [Add text and sound](/tutorials/add-text-and-sound/) to connect playback to game input.
