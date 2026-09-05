+++
title = "InvalidLogicalViewport"
[extra]
generated_by = "docs-generator"
+++

`InvalidLogicalViewport` reports a rejected logical size: zero dimensions or dimensions beyond the renderer's supported maximum. It makes bad viewport configuration distinguishable from unrelated renderer failures.

A rejected runtime change leaves the existing viewport active. Correct the requested logical dimensions rather than attempting to drive physical window resizing through this error. The displayed method details identify the exact payload fields for each cause.

## Use it

The example propagates an error with ?. A settings menu can instead downcast it and retain its previous viewport selection.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-viewport -->

```rust
pub fn resize_logical(ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    ctx.renderer
        .set_logical_viewport(ViewportConfig::integer_scale(uvec2(320, 180)))?;
    // Input was sampled before this callback; the next frame uses the new fit.
    Ok(())
}
```
<!-- END COMPILED: reference-viewport -->

<a id="api-engine-3a-3aInvalidLogicalViewport"></a>

## API: `engine::InvalidLogicalViewport`

```rust
enum InvalidLogicalViewport
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L129)

Available in the checked configurations: android, libretro, native, wasm.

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L135)

<a id="api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum-3a-3afield-3a-3aheight"></a>

#### `engine::InvalidLogicalViewport::ExceedsMaximum::field::height`

```rust
height: u32
```

Rejected requested logical height. This is a logical coordinate extent rather than physical window size.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L137)

<a id="api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum-3a-3afield-3a-3amax-5fheight"></a>

#### `engine::InvalidLogicalViewport::ExceedsMaximum::field::max_height`

```rust
max_height: u32
```

Maximum logical height allowed by the current renderer backend caps.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L139)

<a id="api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum-3a-3afield-3a-3amax-5fwidth"></a>

#### `engine::InvalidLogicalViewport::ExceedsMaximum::field::max_width`

```rust
max_width: u32
```

Maximum logical width allowed by the current renderer backend caps.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L138)

<a id="api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum-3a-3afield-3a-3awidth"></a>

#### `engine::InvalidLogicalViewport::ExceedsMaximum::field::width`

```rust
width: u32
```

Rejected requested logical width. A failed viewport change leaves the previous configuration active.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L136)

<a id="api-engine-3a-3aInvalidLogicalViewport-3a-3aZeroSize"></a>

#### `engine::InvalidLogicalViewport::ZeroSize`

```rust
ZeroSize { width: u32, height: u32 }
```

Reports a logical width or height of zero. The existing runtime viewport is preserved when a change is rejected.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L131)

<a id="api-engine-3a-3aInvalidLogicalViewport-3a-3aZeroSize-3a-3afield-3a-3aheight"></a>

#### `engine::InvalidLogicalViewport::ZeroSize::field::height`

```rust
height: u32
```

Rejected requested logical height. This is a logical coordinate extent rather than physical window size.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L131)

<a id="api-engine-3a-3aInvalidLogicalViewport-3a-3aZeroSize-3a-3afield-3a-3awidth"></a>

#### `engine::InvalidLogicalViewport::ZeroSize::field::width`

```rust
width: u32
```

Rejected requested logical width. A failed viewport change leaves the previous configuration active.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L131)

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
impl<'a, T> thiserror::aserror::AsDynError<'a> for engine::InvalidLogicalViewport where T: core::error::Error + 'a
```

```rust
impl<E> anyhow::kind::TraitKind for engine::InvalidLogicalViewport where E: core::convert::Into<anyhow::Error>
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::InvalidLogicalViewport where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::InvalidLogicalViewport where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::InvalidLogicalViewport where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::InvalidLogicalViewport where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::InvalidLogicalViewport where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/string/trait.ToString.html)

```rust
impl<T> alloc::string::ToString for engine::InvalidLogicalViewport where T: core::fmt::Display + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::InvalidLogicalViewport where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::InvalidLogicalViewport where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::InvalidLogicalViewport where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::InvalidLogicalViewport
```

```rust
impl<T> thiserror::provide::ThiserrorProvide for engine::InvalidLogicalViewport where T: core::error::Error + ?core::marker::Sized
```

</details>



## Continue

Related types: [ViewportConfig](/reference/viewport-config/), [Projection](/reference/projection/), [Renderer](/reference/renderer/).

[Viewport and projection](/concepts/viewport-projection/) explains fitting and pointer mapping. [Logical Viewport](/examples/logical-viewport/) demonstrates runtime changes.
