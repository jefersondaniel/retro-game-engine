+++
title = "RenderPrimitiveStats"
[extra]
generated_by = "docs-generator"
+++

`RenderPrimitiveStats` separates extracted quad and mesh counts from the total. Text can contribute multiple quads, so primitive counts are not the same as the number of retained items your game created.

The total currently equals quads plus meshes, but remains the all-primitives field if more kinds appear later. Read it through RenderStats alongside upload and draw-call counts to distinguish scene complexity from batching effects.

## Use it

Read the owner's actual status or previous-frame statistics. Handle query errors separately from a resource's stored failure state.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-stats -->

```rust
pub fn previous_render(ctx: &FrameContext<'_>) -> engine::RenderStats {
    let stats = ctx.render_stats;
    let primitives: engine::RenderPrimitiveStats = stats.primitive_counts;
    match stats.path {
        engine::RenderPath::DynamicVertex => println!(
            "{} primitives, {} draws",
            primitives.total, stats.draw_calls
        ),
        engine::RenderPath::Advanced => println!("host selected another render path"),
    }
    stats
}
```
<!-- END COMPILED: reference-stats -->

<a id="api-engine-3a-3aRenderPrimitiveStats"></a>

## API: `engine::RenderPrimitiveStats`

```rust
struct RenderPrimitiveStats
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L9)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::RenderPrimitiveStats::field::meshes](#api-engine-3a-3aRenderPrimitiveStats-3a-3afield-3a-3ameshes) | <code>meshes: u32</code> | Extracted mesh primitives observed for the render attempt. |
| [engine::RenderPrimitiveStats::field::quads](#api-engine-3a-3aRenderPrimitiveStats-3a-3afield-3a-3aquads) | <code>quads: u32</code> | Extracted quad primitives observed for the render attempt. |
| [engine::RenderPrimitiveStats::field::total](#api-engine-3a-3aRenderPrimitiveStats-3a-3afield-3a-3atotal) | <code>total: u32</code> | Total extracted primitives observed for the render attempt. |

<a id="api-engine-3a-3aRenderPrimitiveStats-3a-3afield-3a-3ameshes"></a>

#### `engine::RenderPrimitiveStats::field::meshes`

```rust
meshes: u32
```

Extracted mesh primitives observed for the render attempt.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L13)

<a id="api-engine-3a-3aRenderPrimitiveStats-3a-3afield-3a-3aquads"></a>

#### `engine::RenderPrimitiveStats::field::quads`

```rust
quads: u32
```

Extracted quad primitives observed for the render attempt.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L11)

<a id="api-engine-3a-3aRenderPrimitiveStats-3a-3afield-3a-3atotal"></a>

#### `engine::RenderPrimitiveStats::field::total`

```rust
total: u32
```

Total extracted primitives observed for the render attempt.

Engine-produced values currently equal `quads + meshes`. If future
primitive kinds are added, `total` remains the all-primitives count while
named fields continue to report their individual categories.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L19)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::RenderPrimitiveStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::RenderPrimitiveStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::RenderPrimitiveStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::RenderPrimitiveStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::RenderPrimitiveStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::RenderPrimitiveStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::RenderPrimitiveStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::RenderPrimitiveStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::RenderPrimitiveStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::RenderPrimitiveStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::RenderPrimitiveStats
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::RenderPrimitiveStats where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::RenderPrimitiveStats where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::RenderPrimitiveStats where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::RenderPrimitiveStats where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::RenderPrimitiveStats where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::RenderPrimitiveStats where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::RenderPrimitiveStats where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::RenderPrimitiveStats where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::RenderPrimitiveStats
```

</details>



## Continue

Related types: [ResourceStatus](/reference/resource-status/), [StaleHandle](/reference/stale-handle/), [HandleKind](/reference/handle-kind/), [RenderStats](/reference/render-stats/).

[Mutations and diagnostics](/concepts/typed-mutations-diagnostics/) explains counters. [Resource lifetime](/concepts/resource-lifetime/) explains stale handles and cleanup.
