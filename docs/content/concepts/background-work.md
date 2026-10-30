+++
title = "Background Work"
weight = 170
+++

## Keep Heavy Work Off The Frame

`Game::frame` runs on one thread and must never wait. Work that takes longer
than a frame, such as a physics simulation, pathfinding over a large map, or
parsing a big binary file, goes to a **worker**: a piece of background logic
with its own state that talks to the game only through messages.

```rust
impl Game for PhysicsGame {
    fn workers(registry: &mut WorkerRegistry) {
        registry.add::<PhysicsServer>();
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let physics = ctx.workers.spawn::<PhysicsServer>(starting_bodies())?;
        Ok(Self { physics, bodies: Vec::new() })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if let Some(snapshot) = self.physics.latest() {
            self.bodies = snapshot.bodies;
        }
        if self.physics.pending() == 0 {
            self.physics.send(Step { dt: ctx.dt.as_secs_f32() })?;
        }
        Ok(())
    }
}
```

A worker implements [`Worker`](/reference/worker/): a `NAME`, the message
types it starts from, receives, and sends, and the `start` and `receive`
functions that run in the background. One-shot work with one input and one
output is simpler as a [`Job`](/reference/job-pool/) run by a `JobPool`.

## Messages, Not Shared State

A worker shares nothing with the game. It cannot reach `Renderer`, `Audio`,
`Assets`, `Storage`, or the filesystem; it works on what its messages carry
and sends results back. Messages are plain `serde` types: derive
`Serialize` and `Deserialize` (glam vectors such as `Vec2` work).

This is what lets one worker run on every host. In the browser, each worker is
a Web Worker with its own copy of the game and its own memory, so messages are
encoded to bytes and copied across. On desktop, Android, iOS, and libretro, workers
are OS threads and messages move without encoding.

## When Replies Arrive

The host collects replies once before each frame, so `messages()` and
`latest()` return the same set for the whole frame, and a reply arrives in a
later frame than its message. Two patterns cover most games:

- **Pipeline:** keep one message in flight. The worker computes step N+1 while
  the game draws step N; `latest()` skips results the game no longer needs.
- **Jobs:** submit work when it appears and collect `finished()` results as
  they come, in any order, matched by `JobId`.

Which frame a reply arrives in depends on the machine, so do not build
gameplay that needs a reply in an exact frame. Deterministic simulation, if a
game needs it, is the game's job.

## Limits And Failure

A game can run at most 8 workers at once, counting every job pool member, and
each worker accepts at most 64 waiting messages; `send` fails instead of
queueing forever. Every worker must be added in `Game::workers` first. The
browser starts workers from that list by name, and the same check runs on
every host, so a missing registration fails on desktop too.

A worker that returns an error or panics stops with `WorkerStatus::Failed` and
a reason; the game keeps running and can spawn it again. `receive` should
return in bounded time: desktop, Android, iOS, and libretro wait for the current message
when the game exits, and libretro must, because the frontend may unload the
core's code next.

## Where Workers Run

| Host | Each worker is | Messages |
|---|---|---|
| Desktop | An OS thread | Moved as values |
| libretro | An OS thread, joined on unload and soft reset | Moved as values |
| Web | A module Web Worker running its own copy of the game | Encoded with `postcard` and transferred |
| Web, workers unavailable | Run on the main thread before each frame, with a console warning | Encoded |

Web Workers load the same `wasm-bindgen --target web` output as the page,
including its `snippets/` folder, so deploy the whole output directory. The
browser falls back to the main thread when it cannot create Web Workers,
for example under a content security policy that blocks them. The game
behaves the same, only slower. The web host
also uses its own workers, outside the game's limit, to decode PNG and JPEG
images.

`Workers::inline` runs workers on the calling thread with the same encoding as
the browser, so ordinary tests can check a worker; see
[Workers](/reference/workers/).

**Next:** study [Background Worker](/examples/background-worker/), a physics
server that simulates bouncing balls while the game only draws them.
