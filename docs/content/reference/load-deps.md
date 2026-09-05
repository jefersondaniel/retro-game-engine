+++
title = "LoadDeps"
[extra]
generated_by = "docs-generator"
+++

`LoadDeps` is a loader's portable dependency-request interface. It resolves a child path relative to the current metadata file or from the asset root and reserves an appropriate handle without exposing the host's filesystem or network client.

Reservation is not a blocking wait for decoding. Generic child failures appear on their handles; invalid paths can fail the request itself. Dedicated image/audio/font requests retain their owner installation semantics when the game later uses the handles.

## Use it

This helper requests sheet.png beside the metadata being decoded. Store the resulting Image in your parsed asset and materialize atlas regions on the game thread.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-dependency -->

```rust
pub fn child_image(deps: &LoadDeps) -> anyhow::Result<Image> {
    // Relative to the parent metadata file; this reserves, rather than waits.
    deps.load_image(AssetPath::relative("sheet.png"))
}
```
<!-- END COMPILED: reference-dependency -->

<a id="api-engine-3a-3aLoadDeps"></a>

## API: `engine::LoadDeps`

```rust
struct LoadDeps
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading.rs#L194)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::LoadDeps::load](#api-engine-3a-3aLoadDeps-3a-3aload) | <code>fn load&lt;T: engine::Asset&gt;(&amp;self, path: engine::AssetPath) -&gt; engine::Result&lt;engine::Handle&lt;T&gt;&gt;</code> | Resolves the supplied root/relative path and reserves a typed pure-data handle. It does not wait for child bytes or decoding; retain the returned handle in parsed data and inspect readiness on the owner thread. Invalid paths return an error. |
| [engine::LoadDeps::load_audio](#api-engine-3a-3aLoadDeps-3a-3aload-5faudio) | <code>fn load_audio(&amp;self, path: engine::AssetPath) -&gt; engine::Result&lt;engine::Sound&gt;</code> | Resolves the supplied root/relative path and reserves a audio Sound. It does not wait for child bytes or decoding; retain the returned handle in parsed data and inspect readiness on the owner thread. Invalid paths return an error. |
| [engine::LoadDeps::load_binary](#api-engine-3a-3aLoadDeps-3a-3aload-5fbinary) | <code>fn load_binary(&amp;self, path: engine::AssetPath) -&gt; engine::Result&lt;engine::BinaryAsset&gt;</code> | Resolves the supplied root/relative path and reserves a one-shot BinaryAsset. It does not wait for child bytes or decoding; retain the returned handle in parsed data and inspect readiness on the owner thread. Invalid paths return an error. |
| [engine::LoadDeps::load_image](#api-engine-3a-3aLoadDeps-3a-3aload-5fimage) | <code>fn load_image(&amp;self, path: engine::AssetPath) -&gt; engine::Result&lt;engine::Image&gt;</code> | Resolves the supplied root/relative path and reserves a renderer Image. It does not wait for child bytes or decoding; retain the returned handle in parsed data and inspect readiness on the owner thread. Invalid paths return an error. |
| [engine::LoadDeps::load_ttf](#api-engine-3a-3aLoadDeps-3a-3aload-5fttf) | <code>fn load_ttf(&amp;self, path: engine::AssetPath) -&gt; engine::Result&lt;engine::Font&gt;</code> | Resolves the supplied root/relative path and reserves a renderer Font. It does not wait for child bytes or decoding; retain the returned handle in parsed data and inspect readiness on the owner thread. Invalid paths return an error. |

<a id="api-engine-3a-3aLoadDeps-3a-3aload"></a>

#### `engine::LoadDeps::load`

```rust
fn load<T: engine::Asset>(&self, path: engine::AssetPath) -> engine::Result<engine::Handle<T>>
```

Implementation bounds:

```rust
impl engine::LoadDeps
```

Resolves the supplied root/relative path and reserves a typed pure-data handle. It does not wait for child bytes or decoding; retain the returned handle in parsed data and inspect readiness on the owner thread. Invalid paths return an error.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading.rs#L215)

<a id="api-engine-3a-3aLoadDeps-3a-3aload-5faudio"></a>

#### `engine::LoadDeps::load_audio`

```rust
fn load_audio(&self, path: engine::AssetPath) -> engine::Result<engine::Sound>
```

Implementation bounds:

```rust
impl engine::LoadDeps
```

Resolves the supplied root/relative path and reserves a audio Sound. It does not wait for child bytes or decoding; retain the returned handle in parsed data and inspect readiness on the owner thread. Invalid paths return an error.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading.rs#L235)

<a id="api-engine-3a-3aLoadDeps-3a-3aload-5fbinary"></a>

#### `engine::LoadDeps::load_binary`

```rust
fn load_binary(&self, path: engine::AssetPath) -> engine::Result<engine::BinaryAsset>
```

Implementation bounds:

```rust
impl engine::LoadDeps
```

Resolves the supplied root/relative path and reserves a one-shot BinaryAsset. It does not wait for child bytes or decoding; retain the returned handle in parsed data and inspect readiness on the owner thread. Invalid paths return an error.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading.rs#L249)

<a id="api-engine-3a-3aLoadDeps-3a-3aload-5fimage"></a>

#### `engine::LoadDeps::load_image`

```rust
fn load_image(&self, path: engine::AssetPath) -> engine::Result<engine::Image>
```

Implementation bounds:

```rust
impl engine::LoadDeps
```

Resolves the supplied root/relative path and reserves a renderer Image. It does not wait for child bytes or decoding; retain the returned handle in parsed data and inspect readiness on the owner thread. Invalid paths return an error.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading.rs#L228)

<a id="api-engine-3a-3aLoadDeps-3a-3aload-5fttf"></a>

#### `engine::LoadDeps::load_ttf`

```rust
fn load_ttf(&self, path: engine::AssetPath) -> engine::Result<engine::Font>
```

Implementation bounds:

```rust
impl engine::LoadDeps
```

Resolves the supplied root/relative path and reserves a renderer Font. It does not wait for child bytes or decoding; retain the returned handle in parsed data and inspect readiness on the owner thread. Invalid paths return an error.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading.rs#L242)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl !core::panic::RefUnwindSafe for engine::LoadDeps
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl !core::panic::UnwindSafe for engine::LoadDeps
```

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::LoadDeps
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::LoadDeps
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::LoadDeps
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::LoadDeps
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::LoadDeps where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::LoadDeps where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::LoadDeps where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::LoadDeps where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::LoadDeps where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::LoadDeps where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::LoadDeps where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::LoadDeps
```

</details>



## Continue

Related types: [Assets](/reference/assets/), [Handle](/reference/handle/), [AssetReadiness](/reference/asset-readiness/), [Loader](/reference/loader/).

[Assets and loading](/concepts/assets-loading/) connects requests to readiness. [Custom asset pipelines](/advanced/custom-asset-pipelines/) covers application formats and dependencies.
