# 0108. Sound is mixed on a thread of its own

- Status: Accepted
- Date: 2026-12-30
- Amends: [0022](0022-threading-and-workers.md), [0034](0034-loop-regions-in-frames-on-every-sound.md)

## Context

Hosts with their own mixer ran it on the game thread, once a frame, and kept
about 50 ms queued for the device. A frame longer than the queue, such as one
that loads a level, left the device with nothing to play. Mixing also took its
time from the game's frame, on machines that often have another core idle.

Sound does not depend on the picture, so it should not wait for it.

## Decision

- Where the platform has threads and the host owns the output, the engine
  mixes on a sound thread. Games see no difference: `Audio` stays on the game
  thread with the same methods.
- `SoftwareAudioBackend` has two halves. The **control half** stays on the game
  thread: it installs sounds, starts and retires decoders, gives out playback
  ids and reports errors at once. The **mixer** owns only the voices that sound.
- The halves talk through bounded queues without locks. The control half sends
  finished voices to add, and stop, pause, resume and parameter changes. The
  mixer sends back the voices that ended.
- The mixer never allocates, frees, decodes, starts a thread or waits for the
  game. A voice carries what it plays (`Arc` of the samples, or the reading end
  of its stream), and goes back to the control half to be freed.
- A game-fed PCM stream is a queue of its own, which the game fills and the
  voice empties, so `push_pcm` still says at once how much was taken.
- libretro keeps both halves on one thread, because the frontend asks for the
  sound of each frame. Browsers mix by themselves. Without an output device the
  game thread runs the mixer at the pace of its frames, so sounds still end.

## Consequences

- Desktop, iOS, Android and ARM Linux look at the queue every 5 ms. A new sound is heard
  after what is queued already, so the queue is as short as the device allows
  (`Cushion`): 50 ms at first, then what the device takes at once and 11 ms more, and at
  least 30 ms. When it nearly runs out later it gets longer again, up to 50 ms, for as
  long as the game runs.
- The Vita's thread mixes one block of 12 ms ahead and waits for the device.
- A device that fails on the Vita is opened again while the thread keeps the pace.
- When a desktop or phone output takes nothing for a second, such as an unplugged
  headset, the thread mixes on unheard at the same pace. Sounds still end, and an
  output that comes back is heard again.
- An Android game that stands still under another window, such as a screensaver,
  pauses its sound thread, as one in the background does.
- Two sounds started in the same frame are now and then one mix apart, about 10 ms,
  because the thread can mix between the two calls.
- A long frame no longer silences music and effects that are already playing.
  New sounds still wait for the game to ask for them.
- `playback_status` reports an ended voice at the next `prepare`, as before.
- A stopped sound is heard until what is already queued has played.
- A PCM stream still runs dry if the game stops feeding it.
