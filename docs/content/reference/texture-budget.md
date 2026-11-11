+++
title = "TextureBudget"
[extra]
generated_by = "docs-generator"
+++

`TextureBudget` sets how much picture data the host copies to the GPU each
frame (`upload_bytes_per_frame`, 8 MiB by default) and how much it keeps
there (`resident_bytes`, 64 MiB by default). Both count real bytes: a
1024 x 1024 RGBA picture is 4 MiB, an indexed one 1 MiB.

`GameConfig::texture_budget` sets it at startup, and
`Renderer::set_texture_budget` changes it from the next frame. What a
frame draws always uploads that frame, over the upload budget if it must,
so nothing drawn is missing; the budget paces prewarm requests, whose
uploads that don't fit wait for a later frame, and the first upload of
every frame always goes through.
Beyond the resident budget, the pictures drawn least recently are freed and
upload again when next drawn. `RenderStats` shows the effect:
`deferred_texture_uploads`, `texture_bytes_over_upload_budget`,
`texture_uploads`, and `resident_texture_bytes`.

## Use it

Raise both for a desktop game with large pictures:

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-texture-budget-config -->

```rust
/// A desktop game with large backgrounds: upload more per frame and keep
/// more on the GPU than the defaults.
pub fn large_content_config() -> GameConfig {
    GameConfig {
        texture_budget: TextureBudget {
            upload_bytes_per_frame: 16 * 1024 * 1024,
            resident_bytes: 256 * 1024 * 1024,
        },
        ..GameConfig::default()
    }
}
```
<!-- END COMPILED: reference-texture-budget-config -->

Or upload faster only behind a loading screen, where a slow frame is not
noticed:

<!-- BEGIN COMPILED: reference-texture-budget-loading -->

```rust
/// One frame of a loading screen. Nothing moves behind it, so slow frames
/// go unnoticed: upload up to 64 MiB per frame until the next scene's
/// pictures are on the GPU, then go back to the game's usual budget.
/// Returns true when the scene can start.
pub fn loading_screen_frame(
    ctx: &mut FrameContext<'_>,
    next_scene: &[SpriteSource],
    usual: TextureBudget,
) -> bool {
    for source in next_scene {
        ctx.renderer.prewarm(source);
    }
    let ready = !ctx.renderer.has_pending_work();
    let budget = if ready {
        usual
    } else {
        TextureBudget {
            upload_bytes_per_frame: 64 * 1024 * 1024,
            ..usual
        }
    };
    ctx.renderer.set_texture_budget(budget);
    ready
}
```
<!-- END COMPILED: reference-texture-budget-loading -->

<a id="api-engine-3a-3aTextureBudget"></a>

## API: `engine::TextureBudget`

```rust
struct TextureBudget
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/texture_budget.rs#L14)

Available in the checked configurations: libretro, native, wasm.

How much texture data the host uploads to the GPU per frame and keeps
there. Both count real bytes per format: an RGBA pixel is 4 bytes, an
indexed pixel 1.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TextureBudget::DEFAULT_RESIDENT_BYTES](#api-engine-3a-3aTextureBudget-3a-3aDEFAULT-5fRESIDENT-5fBYTES) | <code>const DEFAULT_RESIDENT_BYTES: u64</code> | Default resident budget: a busy 2D scene with room to spare on phones with 1 GB of memory. |
| [engine::TextureBudget::DEFAULT_UPLOAD_BYTES_PER_FRAME](#api-engine-3a-3aTextureBudget-3a-3aDEFAULT-5fUPLOAD-5fBYTES-5fPER-5fFRAME) | <code>const DEFAULT_UPLOAD_BYTES_PER_FRAME: u64</code> | Default upload budget: two 1024 x 1024 RGBA pictures per frame. |
| [engine::TextureBudget::field::resident_bytes](#api-engine-3a-3aTextureBudget-3a-3afield-3a-3aresident-5fbytes) | <code>resident_bytes: u64</code> | Most texture bytes kept on the GPU. Beyond it, the textures drawn least recently are freed and upload again the next time they are drawn; textures drawn this frame are never freed. Higher values avoid re-uploads but use more GPU memory, which phones have little of. Default 64 MiB. |
| [engine::TextureBudget::field::upload_bytes_per_frame](#api-engine-3a-3aTextureBudget-3a-3afield-3a-3aupload-5fbytes-5fper-5fframe) | <code>upload_bytes_per_frame: u64</code> | Texture bytes uploaded in one frame for prewarm requests, after what the frame draws. What a frame draws always uploads that frame, over this if it must, so nothing drawn is ever missing; the frame takes longer instead, and `RenderStats::texture_bytes_over_upload_budget` counts the excess (ADR 0069). Prewarm uploads that don't fit wait for a later frame, but the first upload of a frame always goes through, so a prewarmed picture larger than the budget still uploads. Higher values load scenes in fewer frames but make the frames that upload slower. Default 8 MiB. |

<a id="api-engine-3a-3aTextureBudget-3a-3aDEFAULT-5fRESIDENT-5fBYTES"></a>

#### `engine::TextureBudget::DEFAULT_RESIDENT_BYTES`

```rust
const DEFAULT_RESIDENT_BYTES: u64
```

Implementation bounds:

```rust
impl engine::TextureBudget
```

Default resident budget: a busy 2D scene with room to spare on
phones with 1 GB of memory.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/texture_budget.rs#L38)

<a id="api-engine-3a-3aTextureBudget-3a-3aDEFAULT-5fUPLOAD-5fBYTES-5fPER-5fFRAME"></a>

#### `engine::TextureBudget::DEFAULT_UPLOAD_BYTES_PER_FRAME`

```rust
const DEFAULT_UPLOAD_BYTES_PER_FRAME: u64
```

Implementation bounds:

```rust
impl engine::TextureBudget
```

Default upload budget: two 1024 x 1024 RGBA pictures per frame.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/texture_budget.rs#L35)

<a id="api-engine-3a-3aTextureBudget-3a-3afield-3a-3aresident-5fbytes"></a>

#### `engine::TextureBudget::field::resident_bytes`

```rust
resident_bytes: u64
```

Most texture bytes kept on the GPU. Beyond it, the textures drawn
least recently are freed and upload again the next time they are
drawn; textures drawn this frame are never freed. Higher values avoid
re-uploads but use more GPU memory, which phones have little of.
Default 64 MiB.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/texture_budget.rs#L30)

<a id="api-engine-3a-3aTextureBudget-3a-3afield-3a-3aupload-5fbytes-5fper-5fframe"></a>

#### `engine::TextureBudget::field::upload_bytes_per_frame`

```rust
upload_bytes_per_frame: u64
```

Texture bytes uploaded in one frame for prewarm requests, after what
the frame draws. What a frame draws always uploads that frame, over
this if it must, so nothing drawn is ever missing; the frame takes
longer instead, and `RenderStats::texture_bytes_over_upload_budget`
counts the excess (ADR 0069). Prewarm uploads that don't fit wait for
a later frame, but the first upload of a frame always goes through, so
a prewarmed picture larger than the budget still uploads. Higher values
load scenes in fewer frames but make the frames that upload slower.
Default 8 MiB.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/texture_budget.rs#L24)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TextureBudget::impl::core::default::Default::default](#api-engine-3a-3aTextureBudget-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Implementation of [core::default::Default](https://doc.rust-lang.org/stable/core/default/trait.Default.html). |

<a id="api-engine-3a-3aTextureBudget-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::TextureBudget::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::TextureBudget
```



[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/texture_budget.rs#L42)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::TextureBudget
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::TextureBudget
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::TextureBudget
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::TextureBudget
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::TextureBudget
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::TextureBudget
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::TextureBudget
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::TextureBudget
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::TextureBudget
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::TextureBudget
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::TextureBudget
```

```rust
impl<Q, K> equivalent::Equivalent<K> for Q where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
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

Related types: [RenderStats](/reference/render-stats/), [Renderer](/reference/renderer/), [GameConfig](/reference/game-config/).

[Performance](/advanced/batching-performance/#texture-budgets) explains when
to change each number and how to measure the result.
