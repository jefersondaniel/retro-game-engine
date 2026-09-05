+++
title = "TextInputSnapshot"
[extra]
generated_by = "docs-generator"
+++

Represent the text-entry portion of the input contract separately from physical controls. Text entry needs characters, composition, and layout-aware behavior; a keyboard key position cannot substitute for those concepts.

Text input and IME are not implemented yet. The current snapshot is always empty, and this type exposes no character iterator or composition events. Its presence keeps that boundary explicit; it does not mean a game can already build a text-entry field through this API.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: text_input_snapshot -->

```rust
pub fn text_input_snapshot(ctx: &FrameContext<'_>) -> bool {
    ctx.input.text().is_empty()
}
```
<!-- END COMPILED: text_input_snapshot -->

This currently returns true. Use the existing player/system/action APIs for game controls, and treat actual text entry as deferred engine work rather than decoding `KeyboardKey` values into text.

<a id="api-engine-3a-3aTextInputSnapshot"></a>

## API: `engine::TextInputSnapshot`

```rust
struct TextInputSnapshot
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L367)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TextInputSnapshot::is_empty](#api-engine-3a-3aTextInputSnapshot-3a-3ais-5fempty) | <code>fn is_empty(&amp;self) -&gt; bool</code> | Return true. The current text-input seam has no delivered characters or composition events; this method is not evidence of implemented text entry. |

<a id="api-engine-3a-3aTextInputSnapshot-3a-3ais-5fempty"></a>

#### `engine::TextInputSnapshot::is_empty`

```rust
fn is_empty(&self) -> bool
```

Implementation bounds:

```rust
impl engine::TextInputSnapshot
```

Return true. The current text-input seam has no delivered characters or composition events; this method is not evidence of implemented text entry.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L374)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::TextInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::TextInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::TextInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::TextInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::TextInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::TextInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::TextInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::TextInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::TextInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::TextInputSnapshot where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::TextInputSnapshot where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::TextInputSnapshot where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::TextInputSnapshot where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::TextInputSnapshot where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::TextInputSnapshot where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::TextInputSnapshot where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::TextInputSnapshot
```

</details>



## Learn More

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
