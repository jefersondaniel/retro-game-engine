# rge-audio

`rge-audio` decodes compressed sounds and mixes playing sounds into
one stream of samples. The host opens the audio device and delivers
those samples to it.

**Writing a game?** Depend on `rge-engine`. Use the audio service in
your frame context to [play a sound](https://jefersondaniel.com/retro-game-engine/concepts/audio/).

## Writing a host

Import this crate as `engine_audio`. Its host interfaces can change,
so keep it on the same release as the core.

Choose the sample rate and channel count for your output. Pass that
configuration to `SoftwareAudioBackend::split`. It gives you two parts.

- On the game thread, call `RuntimeBuilder::take_audio_with_backend`
  with the same configuration and the backend wrapped in a `Box`.
- Use `SoftwareMixer::fill` to fill the output buffer with signed
  16-bit samples. For stereo, the buffer holds alternating left and
  right samples. The mixer writes silence when nothing is playing.

If a sound finishes but you hear nothing, check whether the host is
sending the mixed samples to the device. A host can also advance
playback silently with `UnheardMix`. If you switch to silent playback,
drop the separate `SoftwareMixer` first so the backend can take it back.

See [Connect playback to the output](https://jefersondaniel.com/retro-game-engine/advanced/host-services/#connect-playback-to-the-output)
for the steps that take a sound from loading to playback.
