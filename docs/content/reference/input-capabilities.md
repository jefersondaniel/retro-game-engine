+++
title = "InputCapabilities"
[extra]
generated_by = "docs-generator"
+++

`ctx.input.capabilities()` says what the host's input offers, so a game can adapt its screens instead of checking which platform it runs on.

- `has_keyboard` is false on libretro, where the core receives no keyboard. Desktop, browsers, Android, and iOS report true; on mobile that means a hardware keyboard can work, not that one is attached.
- `host_remaps_controls` is true on libretro, where the frontend lets the player remap the RetroPad. A game there usually hides its own controls screen.

The value is fixed for the whole run. Hosts set it at startup; games only read it.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: input_capabilities -->

```rust
/// Show the controls screen only where the game, not the host, owns remapping.
pub fn offers_controls_screen(ctx: &FrameContext<'_>) -> bool {
    !ctx.input.capabilities().host_remaps_controls()
}

/// Prompt for keys only where a keyboard can exist.
pub fn controls_prompt(ctx: &FrameContext<'_>) -> &'static str {
    if ctx.input.capabilities().has_keyboard() {
        "Press a key or button"
    } else {
        "Press a button"
    }
}
```
<!-- END COMPILED: input_capabilities -->

<a id="api-engine-3a-3aInputCapabilities"></a>

## API: `engine::InputCapabilities`

```rust
struct InputCapabilities
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/capabilities.rs#L9)

Available in the checked configurations: libretro, native, wasm.

What the host's input offers. Read it with `ctx.input.capabilities()`.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::InputCapabilities::has_keyboard](#api-engine-3a-3aInputCapabilities-3a-3ahas-5fkeyboard) | <code>const fn has_keyboard(self) -&gt; bool</code> | True when the host can deliver keyboard keys. Mobile hosts report true because hardware keyboards work there, even if none is attached. |
| [engine::InputCapabilities::host_remaps_controls](#api-engine-3a-3aInputCapabilities-3a-3ahost-5fremaps-5fcontrols) | <code>const fn host_remaps_controls(self) -&gt; bool</code> | True when the host lets the player remap controls (a libretro frontend), so the game's own controls screen is optional. |

<a id="api-engine-3a-3aInputCapabilities-3a-3ahas-5fkeyboard"></a>

#### `engine::InputCapabilities::has_keyboard`

```rust
const fn has_keyboard(self) -> bool
```

Implementation bounds:

```rust
impl engine::InputCapabilities
```

True when the host can deliver keyboard keys. Mobile hosts report
true because hardware keyboards work there, even if none is attached.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/capabilities.rs#L38)

<a id="api-engine-3a-3aInputCapabilities-3a-3ahost-5fremaps-5fcontrols"></a>

#### `engine::InputCapabilities::host_remaps_controls`

```rust
const fn host_remaps_controls(self) -> bool
```

Implementation bounds:

```rust
impl engine::InputCapabilities
```

True when the host lets the player remap controls (a libretro
frontend), so the game's own controls screen is optional.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/capabilities.rs#L44)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::InputCapabilities
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::InputCapabilities
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::InputCapabilities
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::InputCapabilities
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::InputCapabilities
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::InputCapabilities
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::InputCapabilities
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::InputCapabilities
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::InputCapabilities
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::InputCapabilities
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::InputCapabilities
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



## Learn More

Change bindings from a controls screen with [InputBindings](/reference/input-bindings/). Read the [input guide](/concepts/input/) for the complete workflow.
