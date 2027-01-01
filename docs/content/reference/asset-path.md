+++
title = "AssetPath"
[extra]
generated_by = "docs-generator"
+++

`AssetPath` makes the base of a loader dependency explicit: Relative means beside the parent asset; Root means inside the mounted game-content root. It separates portable naming from whichever storage mechanism the host uses.

Use forward slashes. A path may start with a source: no prefix is the game's content, `user://` is content the player supplied, `app://` is the program's own files where available, and other prefixes name sources mounted with `Assets::mount`. Relative dependencies without a prefix stay in their parent's source. `..` may move up while it stays inside the source. Absolute paths, URLs, backslashes, and empty components are rejected during resolution. Constructing an AssetPath chooses intent; the dependency request performs validation, so do not treat the enum constructor as a filesystem existence check.

## Use it

Relative paths are convenient for metadata and its sibling sprite sheet. Use AssetPath::root when the dependency is anchored to the game's content root.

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L22)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AssetPath::Relative](#api-engine-3a-3aAssetPath-3a-3aRelative) | <code>Relative(alloc::string::String)</code> | A child path resolved beside the parent asset. A parent component is allowed within the source root. Leaving that root, empty components and host-specific separators are invalid. |
| [engine::AssetPath::Relative::field::0](#api-engine-3a-3aAssetPath-3a-3aRelative-3a-3afield-3a-3a0) | <code>0: alloc::string::String</code> | Owned slash-separated virtual dependency name. Resolve an unprefixed name beside the parent metadata file. A source prefix selects its own root. Resolution rejects paths that leave the root and host-absolute names. |
| [engine::AssetPath::Root](#api-engine-3a-3aAssetPath-3a-3aRoot) | <code>Root(alloc::string::String)</code> | A child path resolved from the virtual content root. The host maps this root to storage; game code keeps portable slash-separated names. |
| [engine::AssetPath::Root::field::0](#api-engine-3a-3aAssetPath-3a-3aRoot-3a-3afield-3a-3a0) | <code>0: alloc::string::String</code> | Owned slash-separated virtual dependency name. Resolve from the selected source root. Parent components may stay inside that root. Leaving it or using a host-absolute name fails. |
| [engine::AssetPath::relative](#api-engine-3a-3aAssetPath-3a-3arelative) | <code>fn relative(path: impl core::convert::Into&lt;alloc::string::String&gt;) -&gt; Self</code> | Marks a dependency name as relative to its parent metadata directory. Resolution validates the virtual path when LoadDeps submits the request. |
| [engine::AssetPath::root](#api-engine-3a-3aAssetPath-3a-3aroot) | <code>fn root(path: impl core::convert::Into&lt;alloc::string::String&gt;) -&gt; Self</code> | Marks a dependency name as relative to the mounted game-content root. This is not a host-absolute filesystem or URL path. |

<a id="api-engine-3a-3aAssetPath-3a-3aRelative"></a>

#### `engine::AssetPath::Relative`

```rust
Relative(alloc::string::String)
```

A child path resolved beside the parent asset. A parent component is allowed within the source root. Leaving that root, empty components and host-specific separators are invalid.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L23)

<a id="api-engine-3a-3aAssetPath-3a-3aRelative-3a-3afield-3a-3a0"></a>

#### `engine::AssetPath::Relative::field::0`

```rust
0: alloc::string::String
```

Owned slash-separated virtual dependency name. Resolve an unprefixed name beside the parent metadata file. A source prefix selects its own root. Resolution rejects paths that leave the root and host-absolute names.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L23)

<a id="api-engine-3a-3aAssetPath-3a-3aRoot"></a>

#### `engine::AssetPath::Root`

```rust
Root(alloc::string::String)
```

A child path resolved from the virtual content root. The host maps this root to storage; game code keeps portable slash-separated names.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L24)

<a id="api-engine-3a-3aAssetPath-3a-3aRoot-3a-3afield-3a-3a0"></a>

#### `engine::AssetPath::Root::field::0`

```rust
0: alloc::string::String
```

Owned slash-separated virtual dependency name. Resolve from the selected source root. Parent components may stay inside that root. Leaving it or using a host-absolute name fails.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L24)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L28)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L32)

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



`GameConfig::asset_path_case` chooses how hosts match names. `AssetPathCase::Insensitive` suits content authored on Windows: each path component matches regardless of case, an exact match wins, and several matches without an exact one are ambiguous. The cache shares a key across case variants, so avoid shipping names that differ only in case.

<a id="api-engine-3a-3aAssetPathCase"></a>

## API: `engine::AssetPathCase`

```rust
enum AssetPathCase
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L39)

Available in the checked configurations: libretro, native, wasm.

How hosts match path components against stored names.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AssetPathCase::Exact](#api-engine-3a-3aAssetPathCase-3a-3aExact) | <code>Exact</code> | `Hero.png` and `hero.png` are different files. |
| [engine::AssetPathCase::Insensitive](#api-engine-3a-3aAssetPathCase-3a-3aInsensitive) | <code>Insensitive</code> | Each component matches regardless of case, as on Windows. An exact match wins; several names that differ only in case are an error. Requests for the same file in different cases share one handle. |

<a id="api-engine-3a-3aAssetPathCase-3a-3aExact"></a>

#### `engine::AssetPathCase::Exact`

```rust
Exact
```

`Hero.png` and `hero.png` are different files.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L42)

<a id="api-engine-3a-3aAssetPathCase-3a-3aInsensitive"></a>

#### `engine::AssetPathCase::Insensitive`

```rust
Insensitive
```

Each component matches regardless of case, as on Windows. An exact
match wins; several names that differ only in case are an error.
Requests for the same file in different cases share one handle.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/path.rs#L46)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::AssetPathCase
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::AssetPathCase
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::AssetPathCase
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::AssetPathCase
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::AssetPathCase
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::AssetPathCase
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::AssetPathCase
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::AssetPathCase
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::AssetPathCase
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::AssetPathCase
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::AssetPathCase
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

Related types: [LoadDeps](@/reference/load-deps.md), [InvalidAssetPath](@/reference/invalid-asset-path.md), [Loader](@/reference/loader.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
