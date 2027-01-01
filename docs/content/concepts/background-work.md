+++
title = "Background Work"
weight = 170
+++

## Do You Need This?

`frame` runs about 60 times per second, so it has about 16 milliseconds to
do everything. Most games never come close: moving sprites, checking
collisions, and updating a score take a tiny fraction of that.

Some work takes longer: finding paths for 50 enemies across a big map,
simulating many physics bodies, generating a world, or parsing a large file.
Done inside `frame`, it makes the game stutter. A **worker** runs it in the
background instead: a piece of your code with its own state, running beside
the game, that talks to it only through messages.

## A Pathfinding Worker

Enemies ask for a path; the worker searches the map and sends the path back.
Three message types describe the conversation:

```rust
use serde::{Deserialize, Serialize};

/// Sent once, to start the worker: the level's walls.
#[derive(Serialize, Deserialize)]
struct LevelMap {
    width: u16,
    walls: Vec<bool>, // one per tile, row by row
}

/// Sent by the game: "find a path for this enemy".
#[derive(Serialize, Deserialize)]
struct FindPath {
    enemy: u32,
    from: (u16, u16),
    to: (u16, u16),
}

/// Sent back by the worker: the tiles to walk through.
#[derive(Serialize, Deserialize)]
struct PathFound {
    enemy: u32,
    tiles: Vec<(u16, u16)>,
}
```

Messages derive serde's `Serialize` and `Deserialize`, so add
`serde = { version = "1", features = ["derive"] }` to your game's
dependencies. The worker keeps the map and answers each request:

```rust
struct Pathfinder {
    map: LevelMap,
}

impl Worker for Pathfinder {
    const NAME: &'static str = "pathfinder"; // a stable name for this worker
    type Start = LevelMap;
    type In = FindPath;
    type Out = PathFound;

    fn start(map: LevelMap, _out: &mut Outbox<PathFound>) -> anyhow::Result<Self> {
        Ok(Self { map })
    }

    fn receive(&mut self, request: FindPath, out: &mut Outbox<PathFound>) -> anyhow::Result<()> {
        let tiles = self.search(request.from, request.to); // your A* search over self.map
        out.send(PathFound { enemy: request.enemy, tiles });
        Ok(())
    }
}
```

The game registers the worker, starts it with the map, sends requests, and
reads the answers on later frames:

```rust
impl Game for DungeonGame {
    fn workers(registry: &mut WorkerRegistry) {
        registry.add::<Pathfinder>(); // every worker the game may start
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let map = load_level_map(); // your level data
        let pathfinder = ctx.workers.spawn::<Pathfinder>(map)?;
        Ok(Self { pathfinder, enemies: Vec::new() })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        // Answers to earlier requests.
        for found in self.pathfinder.messages() {
            self.enemies[found.enemy as usize].path = found.tiles;
        }
        // New requests, for enemies that need a path.
        for (index, enemy) in self.enemies.iter_mut().enumerate() {
            if enemy.needs_path && self.pathfinder.can_send() {
                self.pathfinder.send(FindPath { enemy: index as u32, from: enemy.tile, to: self.player_tile })?;
                enemy.needs_path = false;
            }
        }
        Ok(())
    }
}
```

For one-off work with one input and one result, such as decoding a level
file, a [`Job`](@/reference/job-pool.md) run by a `JobPool` is simpler: you
submit inputs and collect results. The pool keeps its workers between jobs.

## Messages, Not Shared State

The engine gives a worker its own state and messages, without a
`FrameContext`. For portable code, load files through the game and send
the data to the worker. Native filesystem calls do not give you the
same access in a browser. Messages are plain `serde` types: derive
`Serialize` and `Deserialize` (glam vectors such as `Vec2` work).

This is what lets one worker run on every host. In the browser, a Web
Worker has its own memory, so messages are encoded to bytes. The
main-thread fallback uses the same encoding. On desktop, Android, iOS,
and libretro, workers
are OS threads and messages move without encoding.

## When Replies Arrive

The host collects replies once before each frame. No new replies arrive
during `Game::frame`, but reading removes them. `next_message()` takes
the oldest. `messages()` takes them in order as you iterate. `latest()`
takes the newest and discards the older unread replies. Save a reply
yourself if two parts of the game need it. A request sent this frame
can first be answered on a later frame.

Two patterns cover most games:

- **Pipeline:** keep one message in flight, for example a physics step.
  The worker computes step N+1 while the game draws step N; `latest()` skips
  results the game no longer needs.
- **Requests:** send work when it appears, as the pathfinder above does,
  and handle answers as they come, in any order, matched by an ID you put in
  the message (`enemy` above). Job pools work the same way with `finished()`
  results matched by `JobId`.

Which frame a reply arrives in depends on the machine, so do not build
gameplay that needs a reply in an exact frame. Deterministic simulation, if a
game needs it, is the game's job.

## Limits And Failure

A game has 8 worker slots, counting each job pool member. A failed worker
still occupies a slot until its handle or pool is dropped. Each worker
accepts at most 64 messages whose completion the game has not yet
collected. `send` fails when the mailbox is full. Every worker must be
added in `Game::workers` first. The
browser starts workers from that list by name, and the same check runs on
every host, so a missing registration fails on desktop too.

A worker error or caught panic stops that worker with
`WorkerStatus::Failed`. Drop its handle before spawning a replacement.
Keep `receive` short. A thread can finish queued work after its handle
is dropped. At shutdown desktop and phone hosts wait up to five seconds
for workers, and libretro up to thirty. A worker still running when a
frontend unloads the core can crash the frontend.

## Where Workers Run

| Host | Each worker is | Messages |
|---|---|---|
| Desktop | An OS thread | Moved as values |
| Android, iOS | An OS thread | Moved as values |
| libretro | An OS thread. Unload and soft reset wait up to 30 seconds for workers. | Moved as values |
| Web | A module Web Worker running its own copy of the game | Encoded with `postcard` and transferred |
| Web, workers unavailable | Run on the main thread before each frame, with a console warning | Encoded |

Web Workers load the same `pkg/` files as the page, including its
`snippets/` folder, so deploy the whole folder `cargo rge web` writes
([Browser games](@/advanced/web.md#putting-it-online)). The
browser falls back to the main thread when it cannot create Web Workers,
for example under a content security policy that blocks them. The game
behaves the same, only slower. A game whose workers are too slow to run inside
its frames can ask `ctx.workers.run_in_background()` each frame, and drop its
workers and tell the player when the answer is `false`. The web host
also uses its own workers, outside the game's limit, to decode PNG and JPEG
images.

`Workers::inline` runs workers on the calling thread with the same encoding as
the browser, so ordinary tests can check a worker; see
[Workers](@/reference/workers.md).

**Next:** study [Background Worker](@/examples/background-worker.md), a physics
server that simulates bouncing balls while the game only draws them.
