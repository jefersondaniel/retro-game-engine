+++
title = "FrameContext"
weight = 20
+++

## Mental Model

`FrameContext` is a temporary view of the current frame. It combines immutable
facts sampled by the host with mutable access to game-facing engine services.
Do not store the context itself; store your own state and the handles or IDs you
obtain from it.

| Field | Meaning |
|---|---|
| `frame: u64` | Monotonic frame number supplied by the host |
| `dt: Duration` | Elapsed host time for this delivered frame |
| `input: &SampledInputs` | Immutable keyboard, controller, pointer, system, and action snapshot |
| `render_stats: RenderStats` | Observations from the previous completed host render attempt |
| `assets: &mut Assets` | Submit loads and inspect custom/binary asset state |
| `renderer: &mut Renderer` | Create, mutate, query, and destroy retained graphics resources |
| `audio: &mut Audio` | Create groups and control sound playback directly |
| `storage: &mut Storage` | Read and write saved data that persists between sessions |
| `workers: &mut Workers` | Start background workers and job pools registered in `Game::workers` |
| `host_effects: &mut Vec<HostEffect>` | Request actions from the active host runner |

## A Useful Frame Order

A frame is easier to reason about when information flows in one direction:

```rust
fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    // 1. Read one immutable input snapshot.
    let player = ctx.input.players().p1();

    // 2. Advance game-owned state with bounded elapsed time.
    let dt = ctx.dt.as_secs_f32().min(0.05);
    if player.right().is_down() {
        self.position.x += self.speed * dt;
    }

    // 3. Apply the result to retained engine state.
    ctx.renderer.update_sprite(
        self.sprite,
        SpriteMutation::new().position(self.position),
    )?;

    Ok(())
}
```

Clamping `dt` is a game policy, not an engine rule. It can prevent a long pause
or debugger stop from producing a huge movement step. On wasm, lifecycle events
such as returning from a hidden tab can intentionally deliver a zero `dt`.

## Same-Frame Resource Use

The engine permits creating a resource and using it in the same callback. For
example, `new` can request an image, create a layer, and create a sprite from the
still-loading image handle. The retained sprite draws nothing until installation
finishes; game code does not need a deferred-creation queue.

Loading work never runs inside `Game::frame`. File fetch, parsing, decoding, and
install settling are host/framework work between callbacks. On wasm, decode and
custom-loader work currently runs synchronously on the browser task after an
asynchronous fetch; a large asset can therefore delay browser frame delivery
even though the game callback itself did not block. Custom loaders cannot call
the renderer or audio service from that task.

## Render Diagnostics Are One Frame Behind

`ctx.render_stats` describes the previous render attempt because the current
game callback runs before the host extracts and submits this frame. A skipped or
zero-sized output can report default zero statistics. Use these values for
diagnostics and smoke tests, not gameplay decisions.

## Requesting Host Actions

`HostEffect` is exported as `engine::HostEffect` rather than by the prelude:

```rust
ctx.host_effects.push(engine::HostEffect::SetWindowTitle(
    format!("Score: {}", self.score),
));
```

Available requests are quit, output-size change, window-title change, error
reporting, and graphics reset. They express intent; a host may apply them
differently or be unable to honor them. In particular, an output-size request is
not a replacement for changing the renderer's logical viewport.

Emit host requests from `frame` or `on_graphics_reset`. Requests made during
`new` are not supported. Set initial options through `Game::config()` and return
an error from `new` if startup cannot proceed.

**Next:** [Host Targets](/concepts/host-targets/) explains which runtime owns
these services on each platform. [Input](/concepts/input/) then shows how the
immutable snapshot is declared and read.
