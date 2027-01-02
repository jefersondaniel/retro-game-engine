+++
title = "Drive a game from a host"
description = "Build a host loop in a Rust test and drive startup, two frames, a simulated graphics reset and quit."
weight = 133
+++

A game implements [callbacks](@/concepts/game-lifecycle.md). A **host**
decides when to call them and supplies the objects the game uses.
Build a small host that runs entirely inside a test. You'll be able to
check the order of calls before you have a window, a graphics driver
or even a clock on your target.

This is for people porting the engine. If you just need to launch
a game, use [the standard wrappers](@/advanced/host-integration.md).
The types in `engine::host` are internal interfaces exposed for
host authors. Keep the host and engine on matching releases and
recheck these calls when you upgrade.

## Make a game that asks for two things

Start with the [Quick Start package](@/quick-start/_index.md#1-create-your-game).
Keep the dependency named `engine`. Create `tests/host.rs` beside
the `src` folder and put both listings in it, in order. Leave your
game and launcher alone. The test contains its own game, `Probe`,
which needs no files or host features.

Each callback leaves a word in the game. The first frame asks the
host to reset the graphics. The second asks it to quit. If the host
ever calls a third frame, the game fails the test.

<!-- BEGIN COMPILED: host-probe -->

```rust
use engine::host::{GameAdapter, HostAdapter, RuntimeBuilder};
use engine::{
    FrameContext, FramePacing, FrameTime, Game, HostEffect, InputBindings, RendererConfig, Result,
    SampledInputs, ViewportConfig,
};
use std::time::Duration;

struct Probe {
    steps: Vec<&'static str>,
}

impl Game for Probe {
    fn new(ctx: &mut FrameContext<'_>) -> Result<Self> {
        assert_eq!(ctx.dt, Duration::ZERO);
        Ok(Self { steps: vec!["new"] })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> Result<()> {
        assert_eq!(ctx.dt, Duration::from_millis(20));
        self.steps.push("frame");
        ctx.host_effects.push(match ctx.frame {
            0 => HostEffect::RequestGraphicsReset,
            1 => HostEffect::RequestQuit,
            _ => panic!("frame after quit"),
        });
        Ok(())
    }

    fn on_graphics_reset(&mut self, ctx: &mut FrameContext<'_>) -> Result<()> {
        assert_eq!(ctx.dt, Duration::ZERO);
        self.steps.push("reset");
        Ok(())
    }
}
```
<!-- END COMPILED: host-probe -->

A [host effect](@/reference/host-effect.md) is a request in a list.
Pushing one doesn't interrupt the callback. The host gets control
back when the callback returns. This is why the test can catch a
host that ignores quit.

## Give the game a runtime

A runtime is the set of objects that live for one run of the game.
Use one `RuntimeBuilder` for assets, rendering and audio. They need
a common owner so a handle obtained through one can be used by the
others. Each successful `take_*` consumes one slot. For example,
taking silent audio now rules out installing a device backend through
the same builder later. Choose before taking that slot.

The [frame context](@/concepts/frame-context.md) borrows these
objects. Here the same test function owns everything, so we can
keep the borrows and update the clock fields in place. A windowed
host usually owns the objects between events and builds a fresh
context for each callback. That frees it to borrow the renderer
again when it's time to present the frame.

Append this test below the game.

<!-- BEGIN COMPILED: host-loop -->

```rust
#[test]
fn drive_probe() -> Result<()> {
    let config = Probe::config();
    let input = config.input.validate()?;
    let mut runtime = RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let mut renderer = runtime.take_renderer(RendererConfig {
        viewport: ViewportConfig {
            size: config.internal_resolution,
            projection: config.projection,
        },
        ..RendererConfig::default()
    })?;
    let mut audio = runtime.take_audio(config.audio)?;
    let pacing = FramePacing::Fixed { hz: 50 };
    let mut ctx = FrameContext {
        frame: 0,
        dt: Duration::ZERO,
        time: FrameTime::new_for_host(Duration::ZERO, Duration::ZERO, pacing),
        focused: true,
        available_heap_bytes: None,
        input: &SampledInputs::empty_for_host_config(&input),
        input_bindings: &mut InputBindings::for_host_config(&input),
        rumble: &mut engine::Rumble::default(),
        render_stats: engine::RenderStats::default(),
        assets: &mut assets,
        renderer: &mut renderer,
        audio: &mut audio,
        storage: &mut engine::Storage::default(),
        workers: &mut engine::Workers::default(),
        host_effects: &mut Vec::new(),
    };
    let mut game = GameAdapter::<Probe>::new(&mut ctx)?;
    assert!(ctx.host_effects.is_empty());

    for frame in 0..3 {
        ctx.frame = frame;
        ctx.dt = Duration::from_millis(20);
        let elapsed = ctx.dt * (frame as u32 + 1);
        ctx.time = FrameTime::new_for_host(elapsed, elapsed, pacing);

        ctx.assets.prepare()?;
        ctx.assets.prepare_renderer(ctx.renderer)?;
        ctx.assets.prepare_audio(ctx.audio)?;
        ctx.renderer.prepare()?;
        ctx.audio.prepare()?;
        ctx.workers.pump();
        game.frame(&mut ctx)?;

        assert_eq!(ctx.host_effects.len(), 1);
        match ctx.host_effects.pop().unwrap() {
            HostEffect::RequestGraphicsReset => {
                ctx.dt = Duration::ZERO;
                game.on_graphics_reset(&mut ctx)?;
                assert!(ctx.host_effects.is_empty());
            }
            HostEffect::RequestQuit => break,
            other => panic!("unexpected request: {other:?}"),
        }
    }
    assert_eq!(game.game().steps, ["new", "frame", "reset", "frame"]);
    assert!(ctx.workers.shutdown(Duration::from_secs(1)));
    Ok(())
}
```
<!-- END COMPILED: host-loop -->

From the package folder run

```sh
cargo test --test host
```

Look for `drive_probe ... ok` and one passing test. No window opens.
If Cargo can't find the test target, check that `tests` and
`Cargo.toml` are in the same folder. If Rust can't find the
`frame` method on the adapter, check the import of the
`HostAdapter` trait in the first listing.

## Follow the two frames

```text
Host                                      Probe
build runtime and context
GameAdapter::new  ----------------------> new
prepare services, frame 0  -------------> frame
                         <--------------- RequestGraphicsReset
set dt to zero  ------------------------> on_graphics_reset
prepare services, frame 1  -------------> frame
                         <--------------- RequestQuit
check the record, shut down workers
```

The adapter keeps the same game alive across the reset. Calling
`new` again would throw away its record. The reset here only tests
the callback. There is no graphics device to rebuild.

The test advances a pretend clock by 20 milliseconds per frame,
giving 50 steps per simulated second. It never sleeps. Both clocks
start at zero so the result is repeatable. On a device, supply
monotonic elapsed time and wall time separately. The player can change
the wall clock. Using it to move a character could send the character
backwards.

The preparation calls matter as soon as the game loads something.
First collect completed loads, then install the results for rendering
and audio. Prepare those services and pump worker replies before the
game checks them. This probe has empty queues. Calling `prepare`
alone won't open files or start a loading service.

## Prove the test can fail

In the quit arm change `break` to `continue` and run the same command.
The third iteration should fail with `frame after quit`. Restore
`break` and run again. A loop limited to two iterations would have
hidden this mistake.

The single request per frame is also a rule of this probe. A real
game may send several requests or none. Give each callback a clean
list and process its requests in order when it succeeds. Check the
requests from a reset too. During construction use `GameConfig`
for initial settings and return an error from `new` to reject
startup. Requests from `new` aren't supported.

## Before you substitute a real game

This loop deliberately knows the game it runs. It supplies empty
input, silent audio, default storage and no registered work. It
doesn't draw the retained scene. A different game might spend every
frame waiting for a load that nobody serves.

Start by [presenting a frame](@/advanced/host-rendering.md).
Then [connect the host services](@/advanced/host-services.md) one
at a time. Feed a known input change and record which frame sees it
before you connect a physical button. Use [the host verification checklist](@/advanced/host-verification.md)
to decide what to measure and what you can claim after each test.
