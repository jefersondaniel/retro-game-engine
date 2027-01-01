+++
title = "TextAlign"
[extra]
generated_by = "docs-generator"
+++

`TextAlign` tells the renderer which point of each line goes at the
item's x coordinate. The default, `Left`, starts the line there.
`Center` puts its midpoint there. `Right` puts its end there, handy
for a score that gains digits.

Alignment works with or without a wrapping width. It leaves y at
the top of the first line. For vertical centering, measure the
height with `text_size`.

## Use it

In `new` in the [score menu](@/concepts/text-fonts.md#showing-text),
`ADD` contains two lines, `"[ Add a point ]\nReset"`. Use the same
font and HUD layer as the score.

<!-- BEGIN COMPILED: menu-label -->

```rust
        let centered = TextOptions::default().align(TextAlign::Center);
        let menu = ctx.renderer.create_text(
            TextInit::new(font, hud)
                .text(ADD)
                .font_size_px(48)
                .options(centered)
                .visible(false),
        )?;
```
<!-- END COMPILED: menu-label -->

[`center_menu`](@/concepts/text-layout.md#center-each-row) places
this hidden label at half the screen width and shows it. Both rows
center on that x. Subtracting half the line width again would move
the menu too far left.

<a id="api-engine-3a-3aTextAlign"></a>

## API: `engine::TextAlign`

```rust
enum TextAlign
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L29)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TextAlign::Center](#api-engine-3a-3aTextAlign-3a-3aCenter) | <code>Center</code> | Centers each line on the item's x coordinate using that line's own width. |
| [engine::TextAlign::Left](#api-engine-3a-3aTextAlign-3a-3aLeft) | <code>Left</code> | Starts each line at the item's x coordinate. This is the default. |
| [engine::TextAlign::Right](#api-engine-3a-3aTextAlign-3a-3aRight) | <code>Right</code> | Ends each line at the item's x coordinate. Characters keep their order. |

<a id="api-engine-3a-3aTextAlign-3a-3aCenter"></a>

#### `engine::TextAlign::Center`

```rust
Center
```

Centers each line on the item's x coordinate using that line's own width.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L31)

<a id="api-engine-3a-3aTextAlign-3a-3aLeft"></a>

#### `engine::TextAlign::Left`

```rust
Left
```

Starts each line at the item's x coordinate. This is the default.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L30)

<a id="api-engine-3a-3aTextAlign-3a-3aRight"></a>

#### `engine::TextAlign::Right`

```rust
Right
```

Ends each line at the item's x coordinate. Characters keep their order.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L32)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TextAlign::impl::core::default::Default::default](#api-engine-3a-3aTextAlign-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Chooses Left alignment without changing the text position or font metrics. |

<a id="api-engine-3a-3aTextAlign-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::TextAlign::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::TextAlign
```

Chooses Left alignment without changing the text position or font metrics.

[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L36)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::TextAlign
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::TextAlign
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::TextAlign
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::TextAlign
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::TextAlign
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::TextAlign
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::TextAlign
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::TextAlign
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::TextAlign
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::TextAlign
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::TextAlign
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

[Set a wrap width](@/reference/text-options.md)
or [place a baseline](@/reference/font-metrics.md).
