+++
title = "TextSnap"
[extra]
generated_by = "docs-generator"
+++

`TextSnap` controls whether the renderer rounds each letter's
position to a whole pixel after moving the layer and projecting
the scene. Set it in [`TextOptions`](@/reference/text-options.md).
For a still score, start with `Auto`, currently the same as `Always`.

Choose `Never` to preserve fractional positions when a label travels
with the camera. Snapped letters can make a
[moving layer rebuild](@/concepts/layers-transforms.md#what-a-layer-costs).
`WhenMinified` snaps only when the scene is drawn smaller than the
logical viewport on at least one axis.

## Use it

With `use engine::prelude::*;`, pass `moving_label(font, layer)` to
`ctx.renderer.create_text` in `new`. Keep the ID to change x in
`frame`. Compare `Never` with `Always` while moving by half a pixel
at a time.

<!-- BEGIN COMPILED: moving-label -->

```rust
pub fn moving_label(font: Font, layer: LayerId) -> TextInit {
    let options = TextOptions::default()
        .snap(TextSnap::Never)
        .filter(TextureFilter::Linear);
    TextInit::new(font, layer)
        .text("Bonus")
        .position(vec2(12.5, 40.0))
        .options(options)
}
```
<!-- END COMPILED: moving-label -->

[Filtering](@/reference/texture-filter.md) controls how the letter
picture is sampled. The CPU renderer uses nearest sampling even
when the label requests `Linear`.

<a id="api-engine-3a-3aTextSnap"></a>

## API: `engine::TextSnap`

```rust
enum TextSnap
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L42)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TextSnap::Always](#api-engine-3a-3aTextSnap-3a-3aAlways) | <code>Always</code> | Snap final glyph origins in physical output space after text position, layer transform, and viewport projection. |
| [engine::TextSnap::Auto](#api-engine-3a-3aTextSnap-3a-3aAuto) | <code>Auto</code> | Default HUD-friendly behavior; currently the same as `Always`. |
| [engine::TextSnap::Never](#api-engine-3a-3aTextSnap-3a-3aNever) | <code>Never</code> | Preserve fractional final glyph origins for smooth or tweened text. |
| [engine::TextSnap::WhenMinified](#api-engine-3a-3aTextSnap-3a-3aWhenMinified) | <code>WhenMinified</code> | Snap as `Always` does while the scene is drawn with fewer pixels than the logical viewport on either axis, and keep exact positions, as `Never` does, at the logical size and above. Shrunk, letters left between pixels sample their art at different phases, so the same letter comes out different from one place to the next; at the logical size, text keeps the sub-pixel placement a game may rely on. |

<a id="api-engine-3a-3aTextSnap-3a-3aAlways"></a>

#### `engine::TextSnap::Always`

```rust
Always
```

Snap final glyph origins in physical output space after text position,
layer transform, and viewport projection.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L47)

<a id="api-engine-3a-3aTextSnap-3a-3aAuto"></a>

#### `engine::TextSnap::Auto`

```rust
Auto
```

Default HUD-friendly behavior; currently the same as `Always`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L44)

<a id="api-engine-3a-3aTextSnap-3a-3aNever"></a>

#### `engine::TextSnap::Never`

```rust
Never
```

Preserve fractional final glyph origins for smooth or tweened text.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L49)

<a id="api-engine-3a-3aTextSnap-3a-3aWhenMinified"></a>

#### `engine::TextSnap::WhenMinified`

```rust
WhenMinified
```

Snap as `Always` does while the scene is drawn with fewer pixels
than the logical viewport on either axis, and keep exact positions,
as `Never` does, at the logical size and above. Shrunk, letters
left between pixels sample their art at different phases, so the
same letter comes out different from one place to the next; at the
logical size, text keeps the sub-pixel placement a game may rely on.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L56)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TextSnap::impl::core::default::Default::default](#api-engine-3a-3aTextSnap-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Chooses Auto, currently equivalent to final physical-pixel snapping with Always. |

<a id="api-engine-3a-3aTextSnap-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::TextSnap::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::TextSnap
```

Chooses Auto, currently equivalent to final physical-pixel snapping with Always.

[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L73)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::TextSnap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::TextSnap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::TextSnap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::TextSnap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::TextSnap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::TextSnap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::TextSnap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::TextSnap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::TextSnap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::TextSnap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::TextSnap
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



## Continue

See the [Text HUD example](@/examples/text-hud.md) for a moving label.
