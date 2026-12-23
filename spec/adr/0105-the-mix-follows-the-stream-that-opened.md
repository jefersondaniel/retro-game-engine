# 0105. The mix follows the stream that opened

- Status: Accepted
- Date: 2026-12-23

## Context

[ADR 0067](0067-the-mix-rate-is-a-request-on-cpal-hosts.md) made the mix rate a request on the cpal hosts, but it chose the format from the device's list of supported configs and built the mixer before the stream was opened. The list can't be trusted. For any Windows output device, cpal 0.18 lists every common rate, because it asks Windows to convert, yet cpal 0.18.1 then refuses each format the shared mode doesn't take as it is. A game asking for 44.1 kHz didn't start on a Windows output device whose shared mode runs at another rate. The list also has only the device's own channel count there, so a stereo game failed on a mono or surround output.

Other engines let the device decide. Godot's WASAPI driver starts from the device's mix format (`GetMixFormat` in `audio_driver_wasapi.cpp`, read at 1d0a6fe), and LÖVE leaves the device's format to OpenAL (ffdd3f4). rodio, which Bevy plays through, goes on to the device's other configs when the first doesn't open (`open_sink_or_fallback`, 685e057).

## Decision

On desktop and iOS, both fields of `AudioConfig` are a request, and the opened stream settles the mix format. `NativeAudioOutput::open` tries, in order: the requested format, when the device lists it; the requested channels at the device's default rate, or the nearest listed one; the device's default config as it is, whatever its rate, channels and sample type. The first that opens and starts wins, and only then is `SoftwareAudioBackend` built, in `NativeAudioOutput::mix_format`. When all fail, the error names each attempt.

The mix has the requested channels as far as the device has them, and at least stereo when the device does. On a wider device it plays on the first channels and the others are silent.

A format the device doesn't list is never tried. ALSA through cpal opens the nearest rate without an error, and the game would play at the wrong pitch.

cpal 0.18.2 is the minimum. It lets Windows convert the formats it lists, so there the request is normally kept.

This amends ADR 0067. Its reasons for mixing at the content's rate stand, and Android, libretro and the browser are unchanged.

## Consequences

Audio starts on any device that opens in its own default config, and pitch and speed follow the opened rate. A new host or a cpal bug that misreports formats costs a fallback and a warning, not the game.

A game can't assume the channel count it asked for, as it already couldn't the rate. A surround mix isn't made from stereo sounds: the centre and surround speakers stay silent.

A machine with no output device, or one that refuses every attempt, still fails at startup with an actionable error rather than running silently.
