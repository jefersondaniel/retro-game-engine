+++
title = "Assets"
[extra]
generated_by = "docs-generator"
+++

`Assets` reserves and owns typed loading entries so a game can request content without opening platform files. Calls return handles immediately; the host fetches bytes and invokes the selected loader, then the framework settles completed data between callbacks.

Generic `Handle<T>` values expose pure data through `get` or `readiness`. Dedicated image, sound and font handles proceed through their subsystem's installation stage. These routes share decoder selection but have separate stores and identities; loading a PNG generically does not create a drawable Image.

## Use it

Retain the handle returned by `request_pixels` and call `inspect_pixels` on later frames. Do not resubmit or reconstruct a scene on every Ready poll.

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

<a id="api-engine-3a-3aAssets"></a>

## API: `engine::Assets`

```rust
struct Assets
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L29)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Assets::binary_error](#api-engine-3a-3aAssets-3a-3abinary-5ferror) | <code>fn binary_error(&amp;self, binary: engine::BinaryAsset) -&gt; engine::Result&lt;core::option::Option&lt;alloc::sync::Arc&lt;anyhow::Error&gt;&gt;&gt;</code> | Returns a stored binary load failure without taking the bytes: AssetNotFound for a missing file, AssetRangePastEnd for a range starting beyond the file, AssetSourceUnavailable for an unavailable program-file source, or another load error. A second take reports BinaryAssetTaken through take_binary rather than rewriting the load result. |
| [engine::Assets::binary_status](#api-engine-3a-3aAssets-3a-3abinary-5fstatus) | <code>fn binary_status(&amp;self, binary: engine::BinaryAsset) -&gt; engine::Result&lt;engine::ResourceStatus&gt;</code> | Queries the generic entry behind a binary handle. Taking the bytes is a separate one-shot state inside the ready payload, not a second load operation. |
| [engine::Assets::error](#api-engine-3a-3aAssets-3a-3aerror) | <code>fn error&lt;T: engine::Asset&gt;(&amp;self, handle: engine::Handle&lt;T&gt;) -&gt; engine::Result&lt;core::option::Option&lt;alloc::sync::Arc&lt;anyhow::Error&gt;&gt;&gt;</code> | Returns the shared original failure for a generic asset, if any. The error can retain concrete loader/path types for downcasting: a missing file is AssetNotFound. AssetSourceUnavailable can identify an absent program-file source. Other failures can be wrapped in AssetLoadFailed. Stale handles fail the query itself. |
| [engine::Assets::get](#api-engine-3a-3aAssets-3a-3aget) | <code>fn get&lt;T: engine::Asset&gt;(&amp;self, handle: engine::Handle&lt;T&gt;) -&gt; engine::Result&lt;core::option::Option&lt;engine::AssetRead&lt;'_, T&gt;&gt;&gt;</code> | Returns an optional ready read view without holding the store mutex. None means no ready value; use readiness or error when a stored failure must be distinguished. |
| [engine::Assets::list](#api-engine-3a-3aAssets-3a-3alist) | <code>fn list(&amp;mut self, path: &amp;str) -&gt; engine::Handle&lt;engine::AssetListing&gt;</code> | List the entries directly inside directory `path` (`&quot;&quot;` or `&quot;user://&quot;` for a source's root), sorted by name. Each call is a fresh query; a missing directory fails the handle. |
| [engine::Assets::load](#api-engine-3a-3aAssets-3a-3aload) | <code>fn load&lt;T: engine::Asset&gt;(&amp;mut self, path: &amp;str) -&gt; engine::Handle&lt;T&gt;</code> | Reserves a generic pure-data handle using normalized path and output type. Repeated requests share its entry, including cached failures; unload before an intentional retry. |
| [engine::Assets::load_audio](#api-engine-3a-3aAssets-3a-3aload-5faudio) | <code>fn load_audio(&amp;mut self, path: &amp;str) -&gt; engine::Sound</code> | Reserves an audio-owned Sound. It may be passed to play while loading; actual start also depends on the host's start gate and installation result. |
| [engine::Assets::load_binary](#api-engine-3a-3aAssets-3a-3aload-5fbinary) | <code>fn load_binary(&amp;mut self, path: &amp;str) -&gt; engine::BinaryAsset</code> | Reserves a one-shot byte payload. This wrapper shares the generic BinaryAssetData entry, and a matching registered binary loader takes precedence over raw fallback. |
| [engine::Assets::load_binary_mapped](#api-engine-3a-3aAssets-3a-3aload-5fbinary-5fmapped) | <code>fn load_binary_mapped(&amp;mut self, path: &amp;str) -&gt; engine::BinaryAsset</code> | Load the whole file at `path` as raw bytes the system can page out (ADR 0098): a read-only memory mapping where the host can map it, so a large file a game keeps for a whole scene is not held in its heap. Take it with [`take_binary_mapped`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3atake-5fbinary-5fmapped). |
| [engine::Assets::load_binary_range](#api-engine-3a-3aAssets-3a-3aload-5fbinary-5frange) | <code>fn load_binary_range(&amp;mut self, path: &amp;str, range: core::ops::Range&lt;u64&gt;) -&gt; engine::BinaryAsset</code> | Read bytes `range` of the file at `path`, for formats that keep an index of their contents (read the header, then the parts needed). A range past the end of the file is shortened, and one starting exactly at the end is empty; one starting past it fails with `AssetRangePastEnd`. Requests for the same path and range share a handle. |
| [engine::Assets::load_image](#api-engine-3a-3aAssets-3a-3aload-5fimage) | <code>fn load_image(&amp;mut self, path: &amp;str) -&gt; engine::Image</code> | Reserves a renderer Image that can be assigned to a pending sprite immediately. Decoder selection uses ImageData, but storage and readiness are separate from generic ImageData loads. |
| [engine::Assets::load_image_in](#api-engine-3a-3aAssets-3a-3aload-5fimage-5fin) | <code>fn load_image_in(&amp;mut self, atlas: engine::Atlas, path: &amp;str) -&gt; engine::Image</code> | Load an image file into `atlas`. When it finishes loading, the engine packs it into the atlas's shared textures, so its sprites batch with the atlas's other images; it is freed with the atlas (`Renderer::destroy_atlas`) or alone (`Renderer::unload_image`). Loading the same path into the same atlas again returns the same image; loading it with `load_image` gives a separate image. |
| [engine::Assets::load_optional](#api-engine-3a-3aAssets-3a-3aload-5foptional) | <code>fn load_optional&lt;T: engine::Asset&gt;(&amp;mut self, path: &amp;str) -&gt; engine::Handle&lt;T&gt;</code> | Load `path` as one place a search looks in, when the game reports what the search found itself (ADR 0061). It loads and shares its handle like [`load`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload), and a missing file still fails it with `AssetNotFound`, but that miss is logged at debug level instead of as a warning. Any other failure is still a warning, and so is a miss that a later `load` of the same path reuses. |
| [engine::Assets::load_optional_binary](#api-engine-3a-3aAssets-3a-3aload-5foptional-5fbinary) | <code>fn load_optional_binary(&amp;mut self, path: &amp;str) -&gt; engine::BinaryAsset</code> | [`load_binary`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5fbinary) for one place a search looks in: a missing file is not a warning. See [`load_optional`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5foptional). |
| [engine::Assets::load_optional_binary_mapped](#api-engine-3a-3aAssets-3a-3aload-5foptional-5fbinary-5fmapped) | <code>fn load_optional_binary_mapped(&amp;mut self, path: &amp;str) -&gt; engine::BinaryAsset</code> | [`load_binary_mapped`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5fbinary-5fmapped) for one place a search looks in: a missing file is not a warning. See [`load_optional`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5foptional). |
| [engine::Assets::load_optional_binary_range](#api-engine-3a-3aAssets-3a-3aload-5foptional-5fbinary-5frange) | <code>fn load_optional_binary_range(&amp;mut self, path: &amp;str, range: core::ops::Range&lt;u64&gt;) -&gt; engine::BinaryAsset</code> | [`load_binary_range`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5fbinary-5frange) for one place a search looks in: a missing file is not a warning. See [`load_optional`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5foptional). |
| [engine::Assets::load_ttf](#api-engine-3a-3aAssets-3a-3aload-5fttf) | <code>fn load_ttf(&amp;mut self, path: &amp;str) -&gt; engine::Font</code> | Reserves a Font using the selected TtfFontData loader. Retained text can refer to it before the renderer finishes installation. |
| [engine::Assets::mount](#api-engine-3a-3aAssets-3a-3amount) | <code>fn mount(&amp;mut self, name: &amp;str, source: impl engine::AssetSource) -&gt; engine::Result&lt;()&gt;</code> | Serve `name://...` paths from `source`, replacing an earlier mount of the same name. Names are two or more lowercase letters, digits, or `-`. `user`, `app` and URL schemes are reserved. Loads already started keep the source they started with. |
| [engine::Assets::path_case](#api-engine-3a-3aAssets-3a-3apath-5fcase) | <code>fn path_case(&amp;self) -&gt; engine::AssetPathCase</code> | How hosts match path case (`GameConfig::asset_path_case`). |
| [engine::Assets::probe](#api-engine-3a-3aAssets-3a-3aprobe) | <code>fn probe(&amp;mut self, path: &amp;str) -&gt; engine::Handle&lt;engine::AssetProbe&gt;</code> | Ask whether a file or directory exists at `path`, and its size. Each call is a fresh query; `unload` the handle once read. |
| [engine::Assets::readiness](#api-engine-3a-3aAssets-3a-3areadiness) | <code>fn readiness&lt;T: engine::Asset&gt;(&amp;self, handle: engine::Handle&lt;T&gt;) -&gt; engine::Result&lt;engine::AssetReadiness&lt;'_, T&gt;&gt;</code> | Return the current state of a custom asset handle with one store lookup. |
| [engine::Assets::register_boxed](#api-engine-3a-3aAssets-3a-3aregister-5fboxed) | <code>fn register_boxed(&amp;mut self, loader: engine::BoxedLoader) -&gt; engine::Result&lt;()&gt;</code> | Registers a type-erased loader while preserving its output identity. Use when combining different loader implementations in a collection. |
| [engine::Assets::register_loader](#api-engine-3a-3aAssets-3a-3aregister-5floader) | <code>fn register_loader&lt;L: engine::Loader&gt;(&amp;mut self, loader: L) -&gt; engine::Result&lt;()&gt;</code> | Registers a concrete typed loader. Prefer Game::loaders for normal startup ordering; duplicate normalized extension/output keys are rejected atomically. |
| [engine::Assets::status](#api-engine-3a-3aAssets-3a-3astatus) | <code>fn status&lt;T: engine::Asset&gt;(&amp;self, handle: engine::Handle&lt;T&gt;) -&gt; engine::Result&lt;engine::ResourceStatus&gt;</code> | Reports the generic entry's coarse loading/ready/failed state. Foreign or unloaded handles return a query error instead of becoming valid through a repeated poll. |
| [engine::Assets::take_binary](#api-engine-3a-3aAssets-3a-3atake-5fbinary) | <code>fn take_binary(&amp;self, binary: engine::BinaryAsset) -&gt; engine::Result&lt;alloc::vec::Vec&lt;u8&gt;&gt;</code> | The loaded bytes. A whole-file buffer moves out directly. Taking a range can require a copy. A second take fails with `BinaryAssetTaken`, and an asset loaded with `load_binary_mapped` fails with `BinaryAssetMapped`. Wrap them in `std::io::Cursor::new(bytes)` to read them as a stream. |
| [engine::Assets::take_binary_mapped](#api-engine-3a-3aAssets-3a-3atake-5fbinary-5fmapped) | <code>fn take_binary_mapped(&amp;self, binary: engine::BinaryAsset) -&gt; engine::Result&lt;engine::FileBytes&gt;</code> | The bytes of a `load_binary_mapped`, mapped where the host could map the file, moved out like `take_binary`. It takes any binary asset: another load's bytes come on the heap, without a copy beyond what `take_binary` makes. Clones share the bytes; the mapping is released with the last one. |
| [engine::Assets::take_binary_range](#api-engine-3a-3aAssets-3a-3atake-5fbinary-5frange) | <code>fn take_binary_range(&amp;self, binary: engine::BinaryAsset) -&gt; engine::Result&lt;engine::BinaryRange&gt;</code> | The fetched bytes and their position in the file. Like `take_binary`, this consumes the asset's bytes. A range ends at the end of the file if it is shorter than requested. The result can be the whole file when the source could not read just part of it. Keep them to serve later ranges without fetching the file again (ADR 0048). |
| [engine::Assets::unload](#api-engine-3a-3aAssets-3a-3aunload) | <code>fn unload&lt;T: engine::Asset&gt;(&amp;mut self, handle: engine::Handle&lt;T&gt;) -&gt; engine::Result&lt;()&gt;</code> | Releases this owner's generic entry and invalidates its copied handles. Repeated or foreign cleanup is idempotent; a later load of the path reserves a fresh entry. |
| [engine::Assets::unload_binary](#api-engine-3a-3aAssets-3a-3aunload-5fbinary) | <code>fn unload_binary(&amp;mut self, binary: engine::BinaryAsset) -&gt; engine::Result&lt;()&gt;</code> | Release a binary asset, including pending, failed, or already taken data. Copied handles become stale; unloading stale or foreign handles is a no-op. |
| [engine::Assets::unmount](#api-engine-3a-3aAssets-3a-3aunmount) | <code>fn unmount(&amp;mut self, name: &amp;str) -&gt; bool</code> | Stop serving new requests for `name://`. Existing handles stay valid, and another load of a cached path can return the same handle. Unload those entries before loading replacement content under the same name. Returns whether a source was mounted under that name. |
| [engine::Assets::user_content_revision](#api-engine-3a-3aAssets-3a-3auser-5fcontent-5frevision) | <code>fn user_content_revision(&amp;self) -&gt; u64</code> | A counter that goes up each time new player content reaches `user://`: a browser import (`HostEffect::ImportUserContent`) or files dropped on the game. Keep the last value you saw and list `user://` again when it differs. It starts at 0 and never changes on hosts where players copy files into a folder themselves. |

<a id="api-engine-3a-3aAssets-3a-3abinary-5ferror"></a>

#### `engine::Assets::binary_error`

```rust
fn binary_error(&self, binary: engine::BinaryAsset) -> engine::Result<core::option::Option<alloc::sync::Arc<anyhow::Error>>>
```

Implementation bounds:

```rust
impl engine::Assets
```

Returns a stored binary load failure without taking the bytes: AssetNotFound for a missing file, AssetRangePastEnd for a range starting beyond the file, AssetSourceUnavailable for an unavailable program-file source, or another load error. A second take reports BinaryAssetTaken through take_binary rather than rewriting the load result.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L262)

<a id="api-engine-3a-3aAssets-3a-3abinary-5fstatus"></a>

#### `engine::Assets::binary_status`

```rust
fn binary_status(&self, binary: engine::BinaryAsset) -> engine::Result<engine::ResourceStatus>
```

Implementation bounds:

```rust
impl engine::Assets
```

Queries the generic entry behind a binary handle. Taking the bytes is a separate one-shot state inside the ready payload, not a second load operation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L258)

<a id="api-engine-3a-3aAssets-3a-3aerror"></a>

#### `engine::Assets::error`

```rust
fn error<T: engine::Asset>(&self, handle: engine::Handle<T>) -> engine::Result<core::option::Option<alloc::sync::Arc<anyhow::Error>>>
```

Implementation bounds:

```rust
impl engine::Assets
```

Returns the shared original failure for a generic asset, if any. The error can retain concrete loader/path types for downcasting: a missing file is AssetNotFound. AssetSourceUnavailable can identify an absent program-file source. Other failures can be wrapped in AssetLoadFailed. Stale handles fail the query itself.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L241)

<a id="api-engine-3a-3aAssets-3a-3aget"></a>

#### `engine::Assets::get`

```rust
fn get<T: engine::Asset>(&self, handle: engine::Handle<T>) -> engine::Result<core::option::Option<engine::AssetRead<'_, T>>>
```

Implementation bounds:

```rust
impl engine::Assets
```

Returns an optional ready read view without holding the store mutex. None means no ready value; use readiness or error when a stored failure must be distinguished.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L237)

<a id="api-engine-3a-3aAssets-3a-3alist"></a>

#### `engine::Assets::list`

```rust
fn list(&mut self, path: &str) -> engine::Handle<engine::AssetListing>
```

Implementation bounds:

```rust
impl engine::Assets
```

List the entries directly inside directory `path` (`""` or
`"user://"` for a source's root), sorted by name. Each call is a
fresh query; a missing directory fails the handle.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets/sources.rs#L68)

<a id="api-engine-3a-3aAssets-3a-3aload"></a>

#### `engine::Assets::load`

```rust
fn load<T: engine::Asset>(&mut self, path: &str) -> engine::Handle<T>
```

Implementation bounds:

```rust
impl engine::Assets
```

Reserves a generic pure-data handle using normalized path and output type. Repeated requests share its entry, including cached failures; unload before an intentional retry.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L83)

<a id="api-engine-3a-3aAssets-3a-3aload-5faudio"></a>

#### `engine::Assets::load_audio`

```rust
fn load_audio(&mut self, path: &str) -> engine::Sound
```

Implementation bounds:

```rust
impl engine::Assets
```

Reserves an audio-owned Sound. It may be passed to play while loading; actual start also depends on the host's start gate and installation result.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L201)

<a id="api-engine-3a-3aAssets-3a-3aload-5fbinary"></a>

#### `engine::Assets::load_binary`

```rust
fn load_binary(&mut self, path: &str) -> engine::BinaryAsset
```

Implementation bounds:

```rust
impl engine::Assets
```

Reserves a one-shot byte payload. This wrapper shares the generic BinaryAssetData entry, and a matching registered binary loader takes precedence over raw fallback.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L104)

<a id="api-engine-3a-3aAssets-3a-3aload-5fbinary-5fmapped"></a>

#### `engine::Assets::load_binary_mapped`

```rust
fn load_binary_mapped(&mut self, path: &str) -> engine::BinaryAsset
```

Implementation bounds:

```rust
impl engine::Assets
```

Load the whole file at `path` as raw bytes the system can page out
(ADR 0098): a read-only memory mapping where the host can map it, so
a large file a game keeps for a whole scene is not held in its heap.
Take it with [`take_binary_mapped`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3atake-5fbinary-5fmapped).

Desktop, iOS, libretro, Android `user://` and an Android APK asset
stored uncompressed map; a compressed APK asset, a source the game
mounted and the browser read into memory instead, which saves
nothing there: read such files in ranges where
[`FileBytes::is_mapped`](@/reference/file-bytes.md#api-engine-3a-3aFileBytes-3a-3ais-5fmapped) says they are not mapped. Only map files
that stay as they are: a mapped file truncated by another program
crashes the reader on Unix, and Windows can't delete or replace it
while it is mapped. Loads of the same path share a handle, apart
from `load_binary` ones; no loader runs.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L138)

<a id="api-engine-3a-3aAssets-3a-3aload-5fbinary-5frange"></a>

#### `engine::Assets::load_binary_range`

```rust
fn load_binary_range(&mut self, path: &str, range: core::ops::Range<u64>) -> engine::BinaryAsset
```

Implementation bounds:

```rust
impl engine::Assets
```

Read bytes `range` of the file at `path`, for formats that keep an
index of their contents (read the header, then the parts needed). A
range past the end of the file is shortened, and one starting exactly
at the end is empty; one starting past it fails with
`AssetRangePastEnd`. Requests for the same path and range share a
handle.

`take_binary` returns exactly the range. Some sources must fetch the
whole file to answer (a web server that ignores `Range`, a mounted
source with no `read_range` of its own); `take_binary_range` hands
over everything that was fetched, so the next range need not fetch
the file again.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets/sources.rs#L84)

<a id="api-engine-3a-3aAssets-3a-3aload-5fimage"></a>

#### `engine::Assets::load_image`

```rust
fn load_image(&mut self, path: &str) -> engine::Image
```

Implementation bounds:

```rust
impl engine::Assets
```

Reserves a renderer Image that can be assigned to a pending sprite immediately. Decoder selection uses ImageData, but storage and readiness are separate from generic ImageData loads.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L163)

<a id="api-engine-3a-3aAssets-3a-3aload-5fimage-5fin"></a>

#### `engine::Assets::load_image_in`

```rust
fn load_image_in(&mut self, atlas: engine::Atlas, path: &str) -> engine::Image
```

Implementation bounds:

```rust
impl engine::Assets
```

Load an image file into `atlas`. When it finishes loading, the
engine packs it into the atlas's shared textures, so its sprites batch
with the atlas's other images; it is freed with the atlas
(`Renderer::destroy_atlas`) or alone (`Renderer::unload_image`).
Loading the same path into the same atlas again returns the same
image; loading it with `load_image` gives a separate image.

Like load_image, but packs the file into the atlas once it has loaded. Loading the same path into the same atlas again returns the same Image; load_image of that path is a separate picture with its own texture.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L173)

<a id="api-engine-3a-3aAssets-3a-3aload-5foptional"></a>

#### `engine::Assets::load_optional`

```rust
fn load_optional<T: engine::Asset>(&mut self, path: &str) -> engine::Handle<T>
```

Implementation bounds:

```rust
impl engine::Assets
```

Load `path` as one place a search looks in, when the game reports
what the search found itself (ADR 0061). It loads and shares its
handle like [`load`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload), and a missing file still fails it
with `AssetNotFound`, but that miss is logged at debug level instead
of as a warning. Any other failure is still a warning, and so is a
miss that a later `load` of the same path reuses.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L93)

<a id="api-engine-3a-3aAssets-3a-3aload-5foptional-5fbinary"></a>

#### `engine::Assets::load_optional_binary`

```rust
fn load_optional_binary(&mut self, path: &str) -> engine::BinaryAsset
```

Implementation bounds:

```rust
impl engine::Assets
```

[`load_binary`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5fbinary) for one place a search looks in:
a missing file is not a warning. See
[`load_optional`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5foptional).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L111)

<a id="api-engine-3a-3aAssets-3a-3aload-5foptional-5fbinary-5fmapped"></a>

#### `engine::Assets::load_optional_binary_mapped`

```rust
fn load_optional_binary_mapped(&mut self, path: &str) -> engine::BinaryAsset
```

Implementation bounds:

```rust
impl engine::Assets
```

[`load_binary_mapped`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5fbinary-5fmapped) for one place a
search looks in: a missing file is not a warning. See
[`load_optional`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5foptional).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L145)

<a id="api-engine-3a-3aAssets-3a-3aload-5foptional-5fbinary-5frange"></a>

#### `engine::Assets::load_optional_binary_range`

```rust
fn load_optional_binary_range(&mut self, path: &str, range: core::ops::Range<u64>) -> engine::BinaryAsset
```

Implementation bounds:

```rust
impl engine::Assets
```

[`load_binary_range`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5fbinary-5frange) for one place a search
looks in: a missing file is not a warning. See
[`load_optional`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5foptional).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets/sources.rs#L91)

<a id="api-engine-3a-3aAssets-3a-3aload-5fttf"></a>

#### `engine::Assets::load_ttf`

```rust
fn load_ttf(&mut self, path: &str) -> engine::Font
```

Implementation bounds:

```rust
impl engine::Assets
```

Reserves a Font using the selected TtfFontData loader. Retained text can refer to it before the renderer finishes installation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L217)

<a id="api-engine-3a-3aAssets-3a-3amount"></a>

#### `engine::Assets::mount`

```rust
fn mount(&mut self, name: &str, source: impl engine::AssetSource) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Assets
```

Serve `name://...` paths from `source`, replacing an earlier mount of
the same name. Names are two or more lowercase letters, digits, or
`-`. `user`, `app` and URL schemes are reserved. Loads already started keep
the source they started with.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets/sources.rs#L38)

<a id="api-engine-3a-3aAssets-3a-3apath-5fcase"></a>

#### `engine::Assets::path_case`

```rust
fn path_case(&self) -> engine::AssetPathCase
```

Implementation bounds:

```rust
impl engine::Assets
```

How hosts match path case (`GameConfig::asset_path_case`).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets/sources.rs#L115)

<a id="api-engine-3a-3aAssets-3a-3aprobe"></a>

#### `engine::Assets::probe`

```rust
fn probe(&mut self, path: &str) -> engine::Handle<engine::AssetProbe>
```

Implementation bounds:

```rust
impl engine::Assets
```

Ask whether a file or directory exists at `path`, and its size. Each
call is a fresh query; `unload` the handle once read.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets/sources.rs#L61)

<a id="api-engine-3a-3aAssets-3a-3areadiness"></a>

#### `engine::Assets::readiness`

```rust
fn readiness<T: engine::Asset>(&self, handle: engine::Handle<T>) -> engine::Result<engine::AssetReadiness<'_, T>>
```

Implementation bounds:

```rust
impl engine::Assets
```

Return the current state of a custom asset handle with one store lookup.

`AssetReadiness::Ready` carries an [`AssetRead`](@/reference/asset-read.md#api-engine-3a-3aAssetRead) that keeps the ready value
alive without holding the generic asset-store lock. `AssetReadiness::Failed`
returns the original loader error behind an `Arc`, preserving downcasts
and identity across repeated polls.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L254)

<a id="api-engine-3a-3aAssets-3a-3aregister-5fboxed"></a>

#### `engine::Assets::register_boxed`

```rust
fn register_boxed(&mut self, loader: engine::BoxedLoader) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Assets
```

Registers a type-erased loader while preserving its output identity. Use when combining different loader implementations in a collection.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L68)

<a id="api-engine-3a-3aAssets-3a-3aregister-5floader"></a>

#### `engine::Assets::register_loader`

```rust
fn register_loader<L: engine::Loader>(&mut self, loader: L) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Assets
```

Registers a concrete typed loader. Prefer Game::loaders for normal startup ordering; duplicate normalized extension/output keys are rejected atomically.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L64)

<a id="api-engine-3a-3aAssets-3a-3astatus"></a>

#### `engine::Assets::status`

```rust
fn status<T: engine::Asset>(&self, handle: engine::Handle<T>) -> engine::Result<engine::ResourceStatus>
```

Implementation bounds:

```rust
impl engine::Assets
```

Reports the generic entry's coarse loading/ready/failed state. Foreign or unloaded handles return a query error instead of becoming valid through a repeated poll.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L233)

<a id="api-engine-3a-3aAssets-3a-3atake-5fbinary"></a>

#### `engine::Assets::take_binary`

```rust
fn take_binary(&self, binary: engine::BinaryAsset) -> engine::Result<alloc::vec::Vec<u8>>
```

Implementation bounds:

```rust
impl engine::Assets
```

The loaded bytes. A whole-file buffer moves out directly. Taking
a range can require a copy. A second take fails with
`BinaryAssetTaken`, and an asset loaded with
`load_binary_mapped` fails with `BinaryAssetMapped`. Wrap them in
`std::io::Cursor::new(bytes)` to read them as a stream.

Returns the loaded bytes as a Vec<u8>. A whole-file buffer moves directly. Taking a range from a larger response can require a copy. A later take through any alias reports BinaryAssetTaken; the bytes stay yours after the entry is unloaded. Wrap them in std::io::Cursor to read them as a stream.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L274)

<a id="api-engine-3a-3aAssets-3a-3atake-5fbinary-5fmapped"></a>

#### `engine::Assets::take_binary_mapped`

```rust
fn take_binary_mapped(&self, binary: engine::BinaryAsset) -> engine::Result<engine::FileBytes>
```

Implementation bounds:

```rust
impl engine::Assets
```

The bytes of a `load_binary_mapped`, mapped where the host could map
the file, moved out like `take_binary`. It takes any binary asset:
another load's bytes come on the heap, without a copy beyond what
`take_binary` makes. Clones share the bytes; the mapping is released
with the last one.

Moves a load_binary_mapped out as FileBytes: a read-only memory mapping where the host could map the file, else the heap buffer the read produced, moved. It takes any binary asset; another load's bytes come on the heap as take_binary gives them. It counts as the one take.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L293)

<a id="api-engine-3a-3aAssets-3a-3atake-5fbinary-5frange"></a>

#### `engine::Assets::take_binary_range`

```rust
fn take_binary_range(&self, binary: engine::BinaryAsset) -> engine::Result<engine::BinaryRange>
```

Implementation bounds:

```rust
impl engine::Assets
```

The fetched bytes and their position in the file. Like `take_binary`,
this consumes the asset's bytes. A range ends at the end of the file
if it is shorter than requested. The result can be the whole file
when the source could not read just part
of it. Keep them to serve later ranges without fetching the file
again (ADR 0048).

Moves out everything the read fetched as a BinaryRange: the requested bytes up to the end of the file, possibly the whole file when the source could not read just part of it. It counts as the one take, like take_binary. Keep the result to serve later parts of the file without fetching them.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L284)

<a id="api-engine-3a-3aAssets-3a-3aunload"></a>

#### `engine::Assets::unload`

```rust
fn unload<T: engine::Asset>(&mut self, handle: engine::Handle<T>) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Assets
```

Releases this owner's generic entry and invalidates its copied handles. Repeated or foreign cleanup is idempotent; a later load of the path reserves a fresh entry.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L297)

<a id="api-engine-3a-3aAssets-3a-3aunload-5fbinary"></a>

#### `engine::Assets::unload_binary`

```rust
fn unload_binary(&mut self, binary: engine::BinaryAsset) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Assets
```

Release a binary asset, including pending, failed, or already taken data.
Copied handles become stale; unloading stale or foreign handles is a no-op.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L305)

<a id="api-engine-3a-3aAssets-3a-3aunmount"></a>

#### `engine::Assets::unmount`

```rust
fn unmount(&mut self, name: &str) -> bool
```

Implementation bounds:

```rust
impl engine::Assets
```

Stop serving new requests for `name://`. Existing handles stay
valid, and another load of a cached path can return the same handle.
Unload those entries before loading replacement content under the
same name. Returns whether a source was mounted under that name.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets/sources.rs#L55)

<a id="api-engine-3a-3aAssets-3a-3auser-5fcontent-5frevision"></a>

#### `engine::Assets::user_content_revision`

```rust
fn user_content_revision(&self) -> u64
```

Implementation bounds:

```rust
impl engine::Assets
```

A counter that goes up each time new player content reaches
`user://`: a browser import (`HostEffect::ImportUserContent`) or files
dropped on the game. Keep the last value you saw and list `user://`
again when it differs. It starts at 0 and never changes on hosts
where players copy files into a folder themselves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets/sources.rs#L124)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Assets::impl::core::fmt::Debug::fmt](#api-engine-3a-3aAssets-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership. |
| [engine::Assets::impl::core::ops::Drop::drop](#api-engine-3a-3aAssets-3a-3aimpl-3a-3acore-3a-3aops-3a-3aDrop-3a-3adrop) | <code>fn drop(&amp;mut self)</code> | Closes this facade’s dependency reservation coordinator as its owner is released. Do not rely on dropping copied asset handles to perform the same cleanup. |

<a id="api-engine-3a-3aAssets-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::Assets::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::Assets
```

Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership.

[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L42)

<a id="api-engine-3a-3aAssets-3a-3aimpl-3a-3acore-3a-3aops-3a-3aDrop-3a-3adrop"></a>

#### `engine::Assets::impl::core::ops::Drop::drop`

```rust
fn drop(&mut self)
```

Implementation bounds:

```rust
impl core::ops::Drop for engine::Assets
```

Closes this facade’s dependency reservation coordinator as its owner is released. Do not rely on dropping copied asset handles to perform the same cleanup.

[Trait documentation: `core::ops::Drop`](https://doc.rust-lang.org/stable/core/ops/trait.Drop.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/assets.rs#L565)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl !core::marker::Send for engine::Assets
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl !core::marker::Sync for engine::Assets
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl !core::panic::RefUnwindSafe for engine::Assets
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl !core::panic::UnwindSafe for engine::Assets
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::Assets
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::Assets
```

[Trait documentation](https://doc.rust-lang.org/stable/core/ops/trait.Drop.html)

```rust
impl core::ops::Drop for engine::Assets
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

Related types: [Handle](@/reference/handle.md), [AssetReadiness](@/reference/asset-readiness.md), [Loader](@/reference/loader.md), [LoadDeps](@/reference/load-deps.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
