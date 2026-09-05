+++
title = "AssetPath"
[extra]
generated_by = "docs-generator"
+++

`AssetPath` makes the base of a loader dependency explicit: Relative means beside the parent asset; Root means inside the mounted game-content root. It separates portable naming from whichever storage mechanism the host uses.

Use forward slashes. Absolute paths, URLs, backslashes, empty components and parent traversal are rejected during resolution. Constructing an AssetPath chooses intent; the dependency request performs validation, so do not treat the enum constructor as a filesystem existence check.

## Use it

Relative paths are convenient for metadata and its sibling spritesheet. Use AssetPath::root when the dependency is anchored to the game's content root.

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

<a id="api-engine-3a-3aAssetPath"></a>

## API: `engine::AssetPath`

```rust
enum AssetPath
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L18)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AssetPath::Relative](#api-engine-3a-3aAssetPath-3a-3aRelative) | <code>Relative(alloc::string::String)</code> | A child path resolved beside the parent asset. Parent traversal, empty components and host-specific separators remain invalid. |
| [engine::AssetPath::Relative::field::0](#api-engine-3a-3aAssetPath-3a-3aRelative-3a-3afield-3a-3a0) | <code>0: alloc::string::String</code> | Owned slash-separated virtual dependency name. Resolve beside the parent metadata file. Resolution rejects traversal and host-absolute names. |
| [engine::AssetPath::Root](#api-engine-3a-3aAssetPath-3a-3aRoot) | <code>Root(alloc::string::String)</code> | A child path resolved from the virtual content root. The host maps this root to storage; game code keeps portable slash-separated names. |
| [engine::AssetPath::Root::field::0](#api-engine-3a-3aAssetPath-3a-3aRoot-3a-3afield-3a-3a0) | <code>0: alloc::string::String</code> | Owned slash-separated virtual dependency name. Resolve inside the mounted asset root. Resolution rejects traversal and host-absolute names. |
| [engine::AssetPath::relative](#api-engine-3a-3aAssetPath-3a-3arelative) | <code>fn relative(path: impl core::convert::Into&lt;alloc::string::String&gt;) -&gt; Self</code> | Marks a dependency name as relative to its parent metadata directory. Resolution validates the virtual path when LoadDeps submits the request. |
| [engine::AssetPath::root](#api-engine-3a-3aAssetPath-3a-3aroot) | <code>fn root(path: impl core::convert::Into&lt;alloc::string::String&gt;) -&gt; Self</code> | Marks a dependency name as relative to the mounted game-content root. This is not a host-absolute filesystem or URL path. |

<a id="api-engine-3a-3aAssetPath-3a-3aRelative"></a>

#### `engine::AssetPath::Relative`

```rust
Relative(alloc::string::String)
```

A child path resolved beside the parent asset. Parent traversal, empty components and host-specific separators remain invalid.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L19)

<a id="api-engine-3a-3aAssetPath-3a-3aRelative-3a-3afield-3a-3a0"></a>

#### `engine::AssetPath::Relative::field::0`

```rust
0: alloc::string::String
```

Owned slash-separated virtual dependency name. Resolve beside the parent metadata file. Resolution rejects traversal and host-absolute names.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L19)

<a id="api-engine-3a-3aAssetPath-3a-3aRoot"></a>

#### `engine::AssetPath::Root`

```rust
Root(alloc::string::String)
```

A child path resolved from the virtual content root. The host maps this root to storage; game code keeps portable slash-separated names.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L20)

<a id="api-engine-3a-3aAssetPath-3a-3aRoot-3a-3afield-3a-3a0"></a>

#### `engine::AssetPath::Root::field::0`

```rust
0: alloc::string::String
```

Owned slash-separated virtual dependency name. Resolve inside the mounted asset root. Resolution rejects traversal and host-absolute names.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L20)

<a id="api-engine-3a-3aAssetPath-3a-3arelative"></a>

#### `engine::AssetPath::relative`

```rust
fn relative(path: impl core::convert::Into<alloc::string::String>) -> Self
```

Implementation bounds:

```rust
impl engine::AssetPath
```

Marks a dependency name as relative to its parent metadata directory. Resolution validates the virtual path when LoadDeps submits the request.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L24)

<a id="api-engine-3a-3aAssetPath-3a-3aroot"></a>

#### `engine::AssetPath::root`

```rust
fn root(path: impl core::convert::Into<alloc::string::String>) -> Self
```

Implementation bounds:

```rust
impl engine::AssetPath
```

Marks a dependency name as relative to the mounted game-content root. This is not a host-absolute filesystem or URL path.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L28)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::AssetPath
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::AssetPath
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::AssetPath
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::AssetPath
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::AssetPath
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::AssetPath
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::AssetPath
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::AssetPath
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::AssetPath
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::AssetPath where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::AssetPath where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::AssetPath where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::AssetPath where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::AssetPath where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::AssetPath where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::AssetPath where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::AssetPath where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::AssetPath
```

</details>



## Continue

Related types: [LoadDeps](/reference/load-deps/), [InvalidAssetPath](/reference/invalid-asset-path/), [Loader](/reference/loader/).

[Assets and loading](/concepts/assets-loading/) connects requests to readiness. [Custom asset pipelines](/advanced/custom-asset-pipelines/) covers application formats and dependencies.
