+++
title = "InvalidLogicalViewport"
[extra]
generated_by = "docs-generator"
+++

Use `InvalidLogicalViewport` to explain why the renderer refused a
size chosen in a settings menu. The renderer checks both dimensions
before changing anything. A failed request leaves both the old size
and the old [projection](@/reference/projection.md) in place.

- `ZeroSize` means the width or height was zero. Ask for at least one
  unit on each axis.
- `ExceedsMaximum` includes the requested dimensions and the host's
  limits. Read `ctx.renderer.max_logical_viewport_size()` for the current
  limits when offering choices.

## Keep the menu open on a bad size {#use-it}

Import `engine::prelude::*` and call `try_size` from `Game::frame`.
Try `uvec2(0, 180)` to exercise the rejection path. After `?`, a
`false` result means the menu should keep its previous selection.
A `true` result installs the new size with letterboxing. Other errors
go back to the caller.

<!-- BEGIN COMPILED: try-viewport -->

```rust
pub fn try_size(ctx: &mut FrameContext<'_>, size: UVec2) -> engine::Result<bool> {
    match ctx
        .renderer
        .set_logical_viewport(ViewportConfig::letterbox(size))
    {
        Ok(()) => Ok(true),
        Err(error) if error.is::<InvalidLogicalViewport>() => Ok(false),
        Err(error) => Err(error),
    }
}
```
<!-- END COMPILED: try-viewport -->

<a id="api-engine-3a-3aInvalidLogicalViewport"></a>

## API: `engine::InvalidLogicalViewport`

```rust
enum InvalidLogicalViewport
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L309)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::InvalidLogicalViewport::ExceedsMaximum](#api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum) | <code>ExceedsMaximum { width: u32, height: u32, max_width: u32, max_height: u32 }</code> | Reports dimensions beyond the supported logical limit. Compare the requested and maximum payloads to choose an acceptable size. |
| [engine::InvalidLogicalViewport::ExceedsMaximum::field::height](#api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum-3a-3afield-3a-3aheight) | <code>height: u32</code> | Rejected requested logical height. This is a logical coordinate extent rather than physical window size. |
| [engine::InvalidLogicalViewport::ExceedsMaximum::field::max_height](#api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum-3a-3afield-3a-3amax-5fheight) | <code>max_height: u32</code> | Maximum logical height allowed by the current renderer backend caps. |
| [engine::InvalidLogicalViewport::ExceedsMaximum::field::max_width](#api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum-3a-3afield-3a-3amax-5fwidth) | <code>max_width: u32</code> | Maximum logical width allowed by the current renderer backend caps. |
| [engine::InvalidLogicalViewport::ExceedsMaximum::field::width](#api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum-3a-3afield-3a-3awidth) | <code>width: u32</code> | Rejected requested logical width. A failed viewport change leaves the previous configuration active. |
| [engine::InvalidLogicalViewport::ZeroSize](#api-engine-3a-3aInvalidLogicalViewport-3a-3aZeroSize) | <code>ZeroSize { width: u32, height: u32 }</code> | Reports a logical width or height of zero. The existing runtime viewport is preserved when a change is rejected. |
| [engine::InvalidLogicalViewport::ZeroSize::field::height](#api-engine-3a-3aInvalidLogicalViewport-3a-3aZeroSize-3a-3afield-3a-3aheight) | <code>height: u32</code> | Rejected requested logical height. This is a logical coordinate extent rather than physical window size. |
| [engine::InvalidLogicalViewport::ZeroSize::field::width](#api-engine-3a-3aInvalidLogicalViewport-3a-3aZeroSize-3a-3afield-3a-3awidth) | <code>width: u32</code> | Rejected requested logical width. A failed viewport change leaves the previous configuration active. |

<a id="api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum"></a>

#### `engine::InvalidLogicalViewport::ExceedsMaximum`

```rust
ExceedsMaximum { width: u32, height: u32, max_width: u32, max_height: u32 }
```

Reports dimensions beyond the supported logical limit. Compare the requested and maximum payloads to choose an acceptable size.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L315)

<a id="api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum-3a-3afield-3a-3aheight"></a>

#### `engine::InvalidLogicalViewport::ExceedsMaximum::field::height`

```rust
height: u32
```

Rejected requested logical height. This is a logical coordinate extent rather than physical window size.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L317)

<a id="api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum-3a-3afield-3a-3amax-5fheight"></a>

#### `engine::InvalidLogicalViewport::ExceedsMaximum::field::max_height`

```rust
max_height: u32
```

Maximum logical height allowed by the current renderer backend caps.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L319)

<a id="api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum-3a-3afield-3a-3amax-5fwidth"></a>

#### `engine::InvalidLogicalViewport::ExceedsMaximum::field::max_width`

```rust
max_width: u32
```

Maximum logical width allowed by the current renderer backend caps.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L318)

<a id="api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum-3a-3afield-3a-3awidth"></a>

#### `engine::InvalidLogicalViewport::ExceedsMaximum::field::width`

```rust
width: u32
```

Rejected requested logical width. A failed viewport change leaves the previous configuration active.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L316)

<a id="api-engine-3a-3aInvalidLogicalViewport-3a-3aZeroSize"></a>

#### `engine::InvalidLogicalViewport::ZeroSize`

```rust
ZeroSize { width: u32, height: u32 }
```

Reports a logical width or height of zero. The existing runtime viewport is preserved when a change is rejected.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L311)

<a id="api-engine-3a-3aInvalidLogicalViewport-3a-3aZeroSize-3a-3afield-3a-3aheight"></a>

#### `engine::InvalidLogicalViewport::ZeroSize::field::height`

```rust
height: u32
```

Rejected requested logical height. This is a logical coordinate extent rather than physical window size.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L311)

<a id="api-engine-3a-3aInvalidLogicalViewport-3a-3aZeroSize-3a-3afield-3a-3awidth"></a>

#### `engine::InvalidLogicalViewport::ZeroSize::field::width`

```rust
width: u32
```

Rejected requested logical width. A failed viewport change leaves the previous configuration active.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L311)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::InvalidLogicalViewport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::InvalidLogicalViewport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::InvalidLogicalViewport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/error/trait.Error.html)

```rust
impl core::error::Error for engine::InvalidLogicalViewport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::InvalidLogicalViewport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Display.html)

```rust
impl core::fmt::Display for engine::InvalidLogicalViewport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::InvalidLogicalViewport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::InvalidLogicalViewport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::InvalidLogicalViewport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::InvalidLogicalViewport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::InvalidLogicalViewport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::InvalidLogicalViewport
```

```rust
impl<'a, T> thiserror::aserror::AsDynError<'a> for T where T: core::error::Error + 'a
```

```rust
impl<E> anyhow::kind::TraitKind for E where E: core::convert::Into<anyhow::Error>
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

[Trait documentation](https://doc.rust-lang.org/stable/alloc/string/trait.ToString.html)

```rust
impl<T> alloc::string::ToString for T where T: core::fmt::Display + ?core::marker::Sized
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

```rust
impl<T> thiserror::provide::ThiserrorProvide for T where T: core::error::Error + ?core::marker::Sized
```

</details>



## Continue

Related types: [ViewportConfig](@/reference/viewport-config.md), [Projection](@/reference/projection.md), [Renderer](@/reference/renderer.md).

[Viewport and projection](@/concepts/viewport-projection.md) explains fitting and pointer mapping. [Logical Viewport](@/examples/logical-viewport.md) demonstrates runtime changes.
