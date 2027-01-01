+++
title = "Result"
[extra]
generated_by = "docs-generator"
+++

`engine::Result<T>` is the engine's name for `anyhow::Result<T>`.
`Ok(value)` carries a value of type `T`. When there is no value to
return, use `Ok(())`. An `Err` carries the failure. A `?` unwraps a
success or returns a failure from the current function.

## Use it

This helper from the [play clock](@/concepts/game-lifecycle.md#a-complete-small-game)
uses `FONT`, the path passed to `load_ttf`. It needs the course's
`anyhow` dependency for `bail!`.

<!-- BEGIN COMPILED: clock-ready -->

```rust
fn font_ready(ctx: &FrameContext<'_>, font: Font) -> engine::Result<bool> {
    if let Some(error) = ctx.renderer.font_error(font)? {
        anyhow::bail!("Could not load {FONT}: {error}");
    }
    Ok(ctx.renderer.font_status(font)? == ResourceStatus::Ready)
}
```
<!-- END COMPILED: clock-ready -->

`Ok(false)` means try again on a later frame. `Ok(true)` means the
font is ready. An error means the handle is invalid or the load
failed. The caller decides whether to recover or pass that error on
to the host. To recognize a specific error such as a
[stale handle](@/reference/stale-handle.md), use `downcast_ref` on
the error. The text inside `Some(error)` here is already a string.

<a id="api-engine-3a-3aResult"></a>

## API: `engine::Result`

```rust
type Result<T> = anyhow::Result<T>
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L19)

Available in the checked configurations: libretro, native, wasm.



## Continue

[Find errors and read logs](@/concepts/errors-logging.md) compares this
required font with an optional sound and shows how to test both
startup and frame failures.
