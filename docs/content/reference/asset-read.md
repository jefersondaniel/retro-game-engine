+++
title = "AssetRead"
[extra]
generated_by = "docs-generator"
+++

`AssetRead` is the temporary read view returned when a generic asset is ready. It dereferences to the stored payload without holding the generic store's mutex, so nested asset queries do not require releasing a lock first.

The view retains the payload allocation, but its borrow is still tied to the Assets facade. Copy the metadata needed by a mutating helper or end the read's scope before borrowing that facade mutably. The view is not a substitute for owning a reusable Handle.

## Use it

The Ready branch reads dimensions through its AssetRead. A larger scene builder can copy setup data there and perform mutations after the match.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-assets -->

```rust
pub fn inspect_pixels(ctx: &mut FrameContext<'_>, pixels: Handle<ImageData>) -> anyhow::Result<()> {
    match ctx.assets.readiness(pixels)? {
        AssetReadiness::Loading => {}
        AssetReadiness::Ready(data) => {
            println!("{:?}", data.dimensions());
        }
        AssetReadiness::Failed(error) => {
            eprintln!("{error}");
        }
    }
    Ok(())
}
pub fn request_pixels(ctx: &mut FrameContext<'_>) -> Handle<ImageData> {
    // Pure decoded data; load_image returns a different, renderer-installed handle.
    ctx.assets.load::<ImageData>("game/flag.png")
}
```
<!-- END COMPILED: reference-assets -->

<a id="api-engine-3a-3aAssetRead"></a>

## API: `engine::AssetRead`

```rust
struct AssetRead<'a, T: engine::Asset>
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L82)

Available in the checked configurations: android, libretro, native, wasm.

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AssetRead::impl::core::ops::Deref::Target](#api-engine-3a-3aAssetRead-3a-3aimpl-3a-3acore-3a-3aops-3a-3aDeref-3a-3aTarget) | <code>type Target = T</code> | The loaded asset type T viewed through this read guard. Dereferencing does not acquire a long-lived store mutex. |
| [engine::AssetRead::impl::core::ops::Deref::deref](#api-engine-3a-3aAssetRead-3a-3aimpl-3a-3acore-3a-3aops-3a-3aDeref-3a-3aderef) | <code>fn deref(&amp;self) -&gt; &amp;&lt;Self as core::ops::Deref&gt;::Target</code> | Borrows the retained ready payload. End the facade borrow or copy needed metadata before mutable asset operations that conflict with it. |

<a id="api-engine-3a-3aAssetRead-3a-3aimpl-3a-3acore-3a-3aops-3a-3aDeref-3a-3aTarget"></a>

#### `engine::AssetRead::impl::core::ops::Deref::Target`

```rust
type Target = T
```

Implementation bounds:

```rust
impl<T: engine::Asset> core::ops::Deref for engine::AssetRead<'_, T>
```

The loaded asset type T viewed through this read guard. Dereferencing does not acquire a long-lived store mutex.

[Trait documentation: `core::ops::Deref`](https://doc.rust-lang.org/stable/core/ops/trait.Deref.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L122)

<a id="api-engine-3a-3aAssetRead-3a-3aimpl-3a-3acore-3a-3aops-3a-3aDeref-3a-3aderef"></a>

#### `engine::AssetRead::impl::core::ops::Deref::deref`

```rust
fn deref(&self) -> &<Self as core::ops::Deref>::Target
```

Implementation bounds:

```rust
impl<T: engine::Asset> core::ops::Deref for engine::AssetRead<'_, T>
```

Borrows the retained ready payload. End the facade borrow or copy needed metadata before mutable asset operations that conflict with it.

[Trait documentation: `core::ops::Deref`](https://doc.rust-lang.org/stable/core/ops/trait.Deref.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L124)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl<'a, T> core::marker::Send for engine::AssetRead<'a, T> where alloc::sync::Arc<T>: core::marker::Send, core::marker::PhantomData<&'a T>: core::marker::Send
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl<'a, T> core::marker::Sync for engine::AssetRead<'a, T> where alloc::sync::Arc<T>: core::marker::Sync, core::marker::PhantomData<&'a T>: core::marker::Sync
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl<'a, T> core::marker::Unpin for engine::AssetRead<'a, T> where alloc::sync::Arc<T>: core::marker::Unpin, core::marker::PhantomData<&'a T>: core::marker::Unpin
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl<'a, T> core::panic::RefUnwindSafe for engine::AssetRead<'a, T> where alloc::sync::Arc<T>: core::panic::RefUnwindSafe, core::marker::PhantomData<&'a T>: core::panic::RefUnwindSafe
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl<'a, T> core::panic::UnwindSafe for engine::AssetRead<'a, T> where alloc::sync::Arc<T>: core::panic::UnwindSafe, core::marker::PhantomData<&'a T>: core::panic::UnwindSafe
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::AssetRead<'a, T> where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::AssetRead<'a, T> where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::AssetRead<'a, T> where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/ops/trait.Deref.html)

```rust
impl<T: engine::Asset> core::ops::Deref for engine::AssetRead<'_, T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::AssetRead<'a, T> where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::AssetRead<'a, T> where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::AssetRead<'a, T> where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::AssetRead<'a, T>
```

</details>



## Continue

Related types: [Assets](/reference/assets/), [Handle](/reference/handle/), [AssetReadiness](/reference/asset-readiness/), [Loader](/reference/loader/).

[Assets and loading](/concepts/assets-loading/) connects requests to readiness. [Custom asset pipelines](/advanced/custom-asset-pipelines/) covers application formats and dependencies.
