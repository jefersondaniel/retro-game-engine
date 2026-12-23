# 0067. The mix rate is a request on cpal hosts

- Status: Accepted; amended by [0105](0105-the-mix-follows-the-stream-that-opened.md) (the opened stream settles the format, channels included)
- Date: 2026-11-10

## Context

The software mixer converts every voice whose rate differs from the mix rate by linear interpolation (`engine-audio`). That conversion dulls the treble and folds images into the top octave. A 44.1 kHz song mixed at the default 48 kHz measured 35 dB from a band-limited reference, against 81 dB when mixed at its own rate. A game whose content is mostly at one rate can avoid the conversion by asking for that rate in `GameConfig::audio`. But the cpal hosts (`device_cpal.rs`) failed to start audio at all when the default output device didn't play the requested rate. Shared-mode devices on some platforms play only their own mix rate, so a game couldn't safely ask for anything but the most common rate.

## Decision

On desktop and iOS, `AudioConfig::sample_rate` is a request. Before the mixer is built, the native runtime chooses the format (`NativeAudioOutput::choose_format`). It keeps the requested format when the default output device plays it. Otherwise it keeps the requested channels at the device's default config rate, or failing that, at the supported rate nearest the request. `SoftwareAudioBackend`, the output ring, the audio pump and the frame-stage recorder all use the chosen format, and one warning says which rate the device took. Startup still fails when no config has the requested channels.

OpenSL ES on Android takes PCM at any rate and the system converts it, so Android keeps the request. Libretro advertises the requested rate to its frontend. The browser chooses its own context rate and isn't affected.

## Consequences

A game can ask for its content's rate and get it wherever the device allows, with no conversion in the mix, and still plays on a device that doesn't allow it. The rate the mix runs at is no longer guaranteed to be the one asked for, and nothing tells the game which was chosen. Nothing here reads it today: the mixer converts each voice to whatever rate it runs at.

Voices at other rates still go through linear interpolation. A band-limited converter was considered and left out: a 32-tap polyphase filter is estimated at about 1 ms of CPU per 60 Hz frame on a 1 GHz Cortex-A7 for stereo at 48 kHz, half the spare time of the slowest target. That estimate is inferred, not measured. Converting resident sounds once at load would avoid that per-frame cost and stays a possible follow-up.
