+++
title = "Connect input, loading, audio and workers"
description = "Replace the empty services in the host test and trace a button press through to a sound."
weight = 136
+++

Start with the [two-frame host](@/advanced/writing-a-host.md) and a
[working display](@/advanced/host-rendering.md). For this check, let
the game keep running. Use a game with one button that plays a short
sound and changes a shape. Have it show when the sound is ready.
That gives you three separate things to check before you blame the
speakers. Did the game see the press? Did the file load? Did the game
ask for playback?

Keep the objects below in the host that owns the adapter. Lend them
to each `FrameContext`. Recreating them every frame loses information
such as which buttons were down or which loads are still waiting.

## Collect changes between frames

Validate `GameConfig::input` once. Use that configuration for
`engine::host::input::HostInput`, `InputBindings`, `SampledInputs`
and `InputResolver`. The first collects changes. The bindings tell
you which controls they mean. The sample is what the game reads.
The resolver applies the game's action mappings.

Feed key presses and releases to `HostInput::key` with timestamps
from one clock that never runs backwards. For a controller, report
connection, then controller frames for its slot, then disconnection.
If the platform only gives you the current state, timestamp it when
you poll. A tap entirely between two polls is invisible to that host.
An event source that reports both changes can preserve the tap.

Immediately before the game frame, collect the pointer snapshot using
the current viewport and physical output size. Call `sample_into`
with the time, pointer snapshot, current bindings and reusable sample.
Then call `InputResolver::resolve` on that sample. Pass the same
bindings to the game so a change it makes reaches the next sample.

Try a press and release before a single sample. Look for both changes
in order even though the key is no longer held. If only the release arrives,
check whether your event handler kept just the last state. Then hold
a key, move focus away and release it elsewhere. On focus loss call
`release_all`, cancel active pointer contacts and update `focused`.
Check that returning to the game doesn't leave the action held.
After each callback, deliver rumble requests to supported controllers
and discard requests you can't play.

## Give requests somewhere to go

Taking `Assets` from the runtime gives the game a way to request a
file. Your host still needs to answer. Register the game's loaders
before constructing it. Open sources with the game's path case policy.
A `DirectorySource` serves a folder on a blocking thread. For a package
that can't list its contents, `AssetIndex` answers queries from
`asset-index.txt`. You still need a way to read the actual bytes.

On a host with threads, use `engine::host::load_workers` and follow
the native startup order.

1. Get the dependency requester from `Assets`. Take `load_channels`
   once. Keep the request receiver and completion sender together.
2. Pass the game construction closure, thread name, both channel ends,
   dependency requester and sources to `LoadWorkerPool::start_after`.
   Requests made in `Game::new` wait in the queue until construction
   succeeds. Don't wait inside the constructor for the sound to load.
3. Keep the returned adapter and pool alive. On shutdown drop `Assets`
   before joining the pool. A loader may be waiting for the game
   thread to reserve a dependency. Closing `Assets` releases that wait.

On a browser event loop, start asynchronous reads and return control
so completions can arrive. In either design, trace one request from
its [content root](@/concepts/asset-paths.md) to a completion. Also
request a missing file. An error should reach the game instead of
leaving it waiting indefinitely.

## Make results available before the game runs

Keep the preparation calls from the [host test](@/advanced/writing-a-host.md)
in order. They answer different questions.

| Call | What to check |
| --- | --- |
| `assets.prepare` | Did completed work reach the game thread? |
| `assets.prepare_renderer` and `assets.prepare_audio` | Did images and sounds reach the matching runtime objects? |
| `renderer.prepare` and `audio.prepare` | Did either service report an error before the game ran? |
| `workers.pump` | Can the game collect results from its own workers? |

The asset pool doesn't run [game workers](@/advanced/jobs-and-workers.md).
Replace the test's empty worker set with `engine::host::thread_workers`
for your game type on a threaded native host. This validates the
registry and uses a thread per worker. For a custom executor, build
`Workers` with the game's registry and your executor. An
`InlineExecutor` shares the game thread. Keep each piece of work
short enough to leave time for drawing.

Send one numbered job and record the frame that collects its reply.
If files arrive but the reply never does, check the worker registration
and pump separately from the load channels.

## Connect playback to the output

Choose the mix format before taking audio from the same
`RuntimeBuilder` as the assets. The native host uses `rge-audio`
(imported as `engine_audio`). It splits a
`SoftwareAudioBackend` into a game side and a mixer. Give the game
side to `take_audio_with_backend` with that format. Give the mixer
to the output path. Keep file reads, decoding and game callbacks
away from the device callback. The output needs samples even when
a game frame takes longer than usual.

When native output isn't playing, the native loop advances an
unheard mix using the frame duration. This lets a short sound finish
even in silence. Avoid advancing the same sound from both paths.
A finished voice alone can't prove anyone heard it.

After the game returns, apply rumble, [pump saved changes](@/advanced/storage-backend.md)
and service audio before presenting. For the button test, record the
ready state, the press, the playback result and whether the output
consumed samples. Check audible output separately. If the shape reacts
but the sound cuts out under load, inspect output refill timing and
[stream buffering](@/advanced/pcm-streams.md). Finish with the
[shutdown checks](@/advanced/host-verification.md).
