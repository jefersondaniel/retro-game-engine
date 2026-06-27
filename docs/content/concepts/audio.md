+++
title = "Audio"
+++

Game code uses direct calls on `Audio`: create groups, play sounds, pause,
resume, stop, stop groups, and update playback parameters. There is no
game-facing audio event queue.

Sounds are store-backed handles. `ctx.assets.load_audio(path)` returns a handle
immediately. `audio.play(sound, params)` can be called while the sound is still
loading; if the backend start gate is open, the voice queues until install is
ready. On wasm before WebAudio unlock, pre-unlock plays are suppressed and must
be triggered again after a user gesture.

Audio groups are ID-based runtime buckets for batch stop and destruction.
Destroying a group stops members and invalidates the group.

Native desktop and wasm are audible reference runtimes today. Mobile and
libretro audio remain compile seams until their host runners implement visible
or audible output.
