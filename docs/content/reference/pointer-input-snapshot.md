+++
title = "PointerInputSnapshot"
[extra]
generated_by = "docs-generator"
+++

Read the primary pointer in the game’s logical coordinate space. The host accounts for presentation scaling and letterboxing, allowing the same hit-test coordinates to work in a resized window or browser canvas.

`position` is optional: a pointer outside the presented game area has no logical position. Its outside delta is zero. The current contract tracks a single primary pointer and button; it does not promise multiple touches, wheel input, capture, or an unrestricted desktop hover stream.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: pointer_input_snapshot -->

```rust
pub fn pointer_input_snapshot(ctx: &FrameContext<'_>) -> Option<Vec2> {
    let pointer = ctx.input.pointer();
    if pointer.primary().pressed() {
        pointer.position()
    } else {
        None
    }
}
```
<!-- END COMPILED: pointer_input_snapshot -->

Use the returned position for your game’s hit testing. After changing the logical viewport, the new mapping takes effect when the host samples a later frame; it does not rewrite the snapshot already passed to this callback.

<a id="api-engine-3a-3aPointerInputSnapshot"></a>

## API: `engine::PointerInputSnapshot`

```rust
struct PointerInputSnapshot
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L321)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PointerInputSnapshot::button](#api-engine-3a-3aPointerInputSnapshot-3a-3abutton) | <code>fn button(&amp;self, button: engine::PointerButton) -&gt; engine::ButtonState</code> | Read the selected portable pointer button. Primary is currently the only supported variant. |
| [engine::PointerInputSnapshot::delta](#api-engine-3a-3aPointerInputSnapshot-3a-3adelta) | <code>fn delta(&amp;self) -&gt; engine::Vec2</code> | Return the sampled movement in logical coordinates. Outside the game area it is zero; the API does not promise raw relative mouse motion. |
| [engine::PointerInputSnapshot::is_inside](#api-engine-3a-3aPointerInputSnapshot-3a-3ais-5finside) | <code>fn is_inside(&amp;self) -&gt; bool</code> | Report whether the tracked pointer is inside the presented logical game area. Letterbox bars are outside that area. |
| [engine::PointerInputSnapshot::position](#api-engine-3a-3aPointerInputSnapshot-3a-3aposition) | <code>fn position(&amp;self) -&gt; core::option::Option&lt;engine::Vec2&gt;</code> | Return the pointer’s logical coordinates when inside the game area, otherwise None. These are not browser CSS or framebuffer pixel coordinates. |
| [engine::PointerInputSnapshot::primary](#api-engine-3a-3aPointerInputSnapshot-3a-3aprimary) | <code>fn primary(&amp;self) -&gt; engine::ButtonState</code> | Read the primary pointer ButtonState. Combine it with position for click/touch hit testing. |

<a id="api-engine-3a-3aPointerInputSnapshot-3a-3abutton"></a>

#### `engine::PointerInputSnapshot::button`

```rust
fn button(&self, button: engine::PointerButton) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::PointerInputSnapshot
```

Read the selected portable pointer button. Primary is currently the only supported variant.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L359)

<a id="api-engine-3a-3aPointerInputSnapshot-3a-3adelta"></a>

#### `engine::PointerInputSnapshot::delta`

```rust
fn delta(&self) -> engine::Vec2
```

Implementation bounds:

```rust
impl engine::PointerInputSnapshot
```

Return the sampled movement in logical coordinates. Outside the game area it is zero; the API does not promise raw relative mouse motion.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L351)

<a id="api-engine-3a-3aPointerInputSnapshot-3a-3ais-5finside"></a>

#### `engine::PointerInputSnapshot::is_inside`

```rust
fn is_inside(&self) -> bool
```

Implementation bounds:

```rust
impl engine::PointerInputSnapshot
```

Report whether the tracked pointer is inside the presented logical game area. Letterbox bars are outside that area.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L343)

<a id="api-engine-3a-3aPointerInputSnapshot-3a-3aposition"></a>

#### `engine::PointerInputSnapshot::position`

```rust
fn position(&self) -> core::option::Option<engine::Vec2>
```

Implementation bounds:

```rust
impl engine::PointerInputSnapshot
```

Return the pointer’s logical coordinates when inside the game area, otherwise None. These are not browser CSS or framebuffer pixel coordinates.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L347)

<a id="api-engine-3a-3aPointerInputSnapshot-3a-3aprimary"></a>

#### `engine::PointerInputSnapshot::primary`

```rust
fn primary(&self) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::PointerInputSnapshot
```

Read the primary pointer ButtonState. Combine it with position for click/touch hit testing.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L355)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::PointerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::PointerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::PointerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::PointerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::PointerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::PointerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::PointerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::PointerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::PointerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::PointerInputSnapshot where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::PointerInputSnapshot where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::PointerInputSnapshot where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::PointerInputSnapshot where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::PointerInputSnapshot where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::PointerInputSnapshot where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::PointerInputSnapshot where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::PointerInputSnapshot
```

</details>



## Learn More

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
