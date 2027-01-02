+++
title = "Background work"
description = "Choose a job or a stateful worker, match replies to requests and plan for browser fallback."
weight = 170
+++

## Do you need this?

Imagine a menu that shows the size of the selected level. Reading a
few rows takes little work. Scanning a large map while the player
scrolls might delay the next frame. At 60 frames per second, the
whole frame has about 16.7 milliseconds. [Measure the delay](@/advanced/diagnose-performance.md)
before moving the calculation.

The first question is whether the game can keep going without the
answer. The menu can draw the level name now and fill in the size
later. A collision that decides the player's next position may need
an answer on this very step. Keep that decision in the simulation
unless you have a rule for what happens while it waits.

| What the calculation needs | Where to put it |
| --- | --- |
| A small amount of work with an immediate answer | In the game |
| One file in, one summary out | A [job](@/reference/job-pool.md) |
| A map that many searches reuse | A [worker](@/reference/worker.md) |

## A pathfinding worker

Suppose several enemies need routes across the same map. Register the
worker type once in `Game::workers`. Spawn it with the walls as its
`Start` message when the level opens. Keep the handle on the game.
The worker builds its own map once and handles one request at a time.

Send the starting tile and destination along with an enemy ID and a
request number. Have the worker return both numbers with the route.
An enemy can disappear or change direction during the search. Look
up the enemy again and use the route only if the request number still
matches. If you reuse enemy IDs, give new requests fresh numbers too.

A pool already gives each submission a `JobId`. The
[jobs and workers guide](@/advanced/jobs-and-workers.md) uses that
ID to reject a level summary after the player moves on.

## Messages, not shared state

A worker gets no `FrameContext`. The game loads the data, sends owned
values and decides how to draw the reply. The worker can change its
own map without changing anything the game is reading. To open a door,
send a message that updates the worker's map too. Discard routes
calculated for the old walls.

For custom messages add `serde = { version = "1", features = ["derive"] }`
under `[dependencies]` in `Cargo.toml` and derive `Serialize` and
`Deserialize`. Keep every field needed for the calculation. A field
skipped during encoding can keep its value on a native thread and
lose it in the browser.

## When replies arrive

| When | What the game knows |
| --- | --- |
| During a frame | Sending succeeded. The answer is still unknown. |
| Before a later frame | The host collects available replies and changes in worker status. |
| During that frame | The game reads those replies. More can become visible at the next collection. |

Reading consumes a reply. `next_message()` takes the oldest.
`messages()` removes one per iteration. `latest()` discards older
unread messages and takes the newest. Use it for a complete picture
of moving objects. If each reply adds points, read every reply or
you'll lose points. Save the result on the game if two screens need it.

Even the newest reply can describe an old selection. Check its ID.
The frame in which an answer appears depends on the host and load.
For [rewind](@/advanced/state-snapshots.md), invalidate requests from
the abandoned future when you restore the game.

## Limits and failure

If spawning returns `NotRegistered`, add the missing type in
`Game::workers` with `add` for workers or `add_job` for jobs.
Every host checks registration.

Eight slots are available to the game. Each pool member takes one.
Each worker accepts up to 64 inputs whose completion the host has
yet to collect. A full mailbox rejects the next send. Keep just the
newest unsent destination and try again later. Waiting in a loop
would prevent the next collection.

A handle's `pending()` falls when the host collects completions.
Unread replies can still accumulate. A pool's `pending()` includes
answers until you take them. Drain results regularly and check
`status()` on a handle with no progress. A failed worker can have
zero pending messages and still reject every send.

Drop a failed handle or pool to release its slots. Dropping a handle
doesn't undo work. A native thread may finish queued requests.
Keep calls short enough to finish during shutdown. Desktop and phone
hosts wait up to five seconds, and libretro up to thirty. A thread
still running when the frontend unloads the core can crash it.

## Where workers run

| Host | Execution and message delivery |
| --- | --- |
| Desktop, Android, iOS and libretro | One operating system thread per worker. Values move directly. |
| Web | A module Web Worker has separate memory. Messages cross as encoded bytes. |
| Web fallback and [inline tests](@/reference/workers.md) | The calling thread processes queued messages before the frame or during a test pump. Messages still go through encoding. |

Deploy the [whole web build](@/advanced/web.md#putting-it-online),
including `pkg/snippets/`. If a Web Worker cannot be created or
fails to boot, the host can replay its waiting inputs on the page
thread. Later workers start there too. Already running workers can
continue separately. An error returned by your worker's `start` or
`receive` stops that worker.

Check `ctx.workers.run_in_background()` every frame if the work is
expensive. Once false, it stays false for that run. A slow calculation
can now delay input and drawing. Reduce the work or turn the feature
off.

You can't tell where the work runs just by watching the game.
In a release build of the [bouncing balls example](@/examples/background-worker.md),
the balls settled, jumped on Space and fell again in both runs.
The test used a headless browser on x86-64 Linux with software WebGL.

| At page load | What the browser reported |
| --- | --- |
| Normal startup | One dedicated worker and no fallback warning |
| `Worker` removed before startup | No dedicated worker and a warning beginning with `engine workers run on the main thread` |

Neither run raised an exception. The test didn't measure speed.
[Check the console and worker list](@/advanced/web-checks.md) in
your own build, then measure frame times separately.
