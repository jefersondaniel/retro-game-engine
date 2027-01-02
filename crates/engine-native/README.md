# rge-native

`rge-native` runs a game on desktop, Android and iOS. It opens the
window or drawing surface, delivers input to the game and sends sound
to the audio device.

Depend on `rge-engine` as `engine`. In your game's `Cargo.toml`, add
`native = ["engine/native"]` under `[features]` and enable the game's
`native` feature when building. Without it, `engine::run!` reports an
error at desktop startup and omits the Android entry point.
You don't need to depend on this crate directly.

Start with the [desktop launcher](https://jefersondaniel.com/retro-game-engine/quick-start/).
If it runs only from your project folder, check that the
[desktop package](https://jefersondaniel.com/retro-game-engine/advanced/desktop/)
includes the assets and that the launcher can find them.

A packaged game ran on a virtual Linux display with CPU drawing.
[Android tests](https://jefersondaniel.com/retro-game-engine/advanced/android/)
on hardware covered drawing, touch and saving. An iOS app launched
in the Simulator. Signing and installing with the current
[iOS device workflow](https://jefersondaniel.com/retro-game-engine/advanced/ios-device/)
remain unverified on hardware.
