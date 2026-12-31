# Host conformance fixture

This private example supplies deterministic signals for frontend integration
checks. It uses only the shared public `Game` API, generated image/PCM data and
one entry macro. No assets, host imports or wall-clock animation are involved.

At the 320 × 180 logical resolution, top-left coordinates describe:

- Black clear background.
- Red 24 × 40 sprite at (16, 40), sampling a white **3 × 5 NPOT** texture.
- Fixed green 32 × 32 indexed mesh at (100, 40), sampling that texture.
- Blue 12 × 20 reset indicator at (16, 120).
- Yellow 80 × 4 bar at (240, 0) and, over it, cyan 4 × 90 bar at (316, 0): they
  touch the top and right edges, whose pixels a libretro core repeats past the
  frame.
- A continuously looping 480 Hz mono square wave at amplitude ±2000, mixed to
  the configured 48 kHz stereo output. Audio is nonzero independently of input.

With no input, rendered frames must remain identical. Holding player-one Right
moves the red sprite exactly one logical pixel per frame, clamped at x=280.
Each player-one A press toggles its color red/green; holding A does not retrigger.
Native keyboard bindings are Right Arrow and Space. Frontend harnesses should
inject the controller position mapped to engine PlayerButton::A, not assume
that a frontend's printed A label has that position.

Each `Game::on_graphics_reset` invocation moves only the blue indicator 16 pixels
right, cycling after 16 resets. Prior sprite position/color remains intact.
A soft game reset reconstructs all initial state, unlike a graphics reset.
Compare interior pixels to avoid raster-edge conventions. GL framebuffer
readback rows may need flipping to obtain the logical top-left coordinates.

Build the shared core with:

```sh
CARGO_BUILD_JOBS=2 cargo build -p host-conformance --features libretro --lib
```

Run the native game with `cargo run -p host-conformance --features native`.
Generated libraries and capture files belong under ignored build output.

Each player-one Y press toggles `ClearMode` between `Always` and `Never`.
Under `Never`, moving the sprite leaves a trail: the pixels it covered stay
until the next `Always` frame, whichever framebuffer the frontend hands over.
Stopping clearing again after `Always` frames starts from the clear color: the
old trail never comes back.

Each player-one X press toggles the present color between the identity and
half brightness. While it is halved, the picture is shown at half brightness,
also when the frontend's framebuffer changes from frame to frame; back at the
identity it is shown as drawn.

Select changes the logical viewport to 400×200. Soft reset must restore both the game and frontend geometry to 320×180.

Start requests a live graphics reset through the shared `HostEffect` API. The
next frame must retain gameplay and move the reset indicator once; the core
must release its shader before returning from the requesting frame as well.
