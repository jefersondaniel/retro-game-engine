# Libretro Core Authoring with `libretro-core-rs` — Reference for Future Agents

> Version note: the typed `Gl`/`glsym` examples below describe the pre-1.0
> library and are historical. Engine plan `0036.05` adopts released libretro-core
> 1.0, which removes those APIs and exposes `Runtime::create_glow_context()` only
> during `hw_context_reset`. See the library's 1.0 migration guide and the engine's
> current libretro runtime for executable usage. Frontend ownership and ABI
> contracts below remain relevant.

> **Scope.** This document is a navigable index of everything an agent needs to build a libretro core in Rust using the [`libretro-core-rs`](https://github.com/jefersondaniel/libretro-core-rs) workspace. It is deliberately exhaustive on concepts and cross-links. For any given concept, follow the link to the upstream book chapter or rustdoc for the authoritative wording.
>
> **Primary upstream sources** — always defer to these when this document drifts:
> - Repository — <https://github.com/jefersondaniel/libretro-core-rs>
> - Book (mdBook) home — <https://jefersondaniel.com/libretro-core-rs/>
> - Single-page print view (every chapter on one URL, ideal for grep) — <https://jefersondaniel.com/libretro-core-rs/print.html>
> - Rustdoc map (links to every public type) — <https://jefersondaniel.com/libretro-core-rs/reference/rustdoc-map.html>
> - Local upstream-libretro specs index — <https://jefersondaniel.com/libretro-core-rs/reference/libretro-specs.html>
>
> **How this document is organised.** Sections progress from "what is libretro" down to specific subsystems (input, audio, video, GL, memory, savestates, disks, VFS, frontend services). Each subsystem section ends with a *Reference* block listing the key Rust items and a link back to the upstream chapter anchor on `print.html`.

---

## 1. What `libretro-core-rs` is, and what a libretro core is

**Libretro** is a frontend/core boundary spec. A core is a dynamic library (`.so` / `.dylib` / `.dll`) that exports a fixed set of C ABI symbols (`retro_init`, `retro_run`, `retro_get_system_info`, …). A frontend like **RetroArch** loads the library, drives the lifecycle, owns the window/audio/input devices, and routes callbacks for video, audio, input, and *environment* commands. The core never opens a window or talks to hardware directly.

**`libretro-core-rs`** is a Rust workspace that wraps that C ABI so you implement *one safe Rust trait* (`Core`) and one macro call (`libretro::export_core!`) instead of dozens of `unsafe extern "C"` functions. The wrapper:

- Generates all required ABI symbols.
- Manages the core-instance lifecycle and contains panics before they cross the boundary.
- Converts frontend callbacks into typed Rust handles (`Runtime`, `Environment`, `Gl`, …).
- Replaces magic numbers and `*mut c_void` with enums, newtypes, builders, slices, owned strings, `Option`, and `Result`.

Book chapter — [Libretro In Rust](https://jefersondaniel.com/libretro-core-rs/libretro-in-rust.html) ([print anchor](https://jefersondaniel.com/libretro-core-rs/print.html#libretro-in-rust)).

### 1.1 Two crates in the workspace

| Crate | Imported as | Purpose |
|---|---|---|
| `libretro-core` | `libretro` | The `Core` trait, `export_core!` macro, `Runtime`/`Environment` handles, GL wrapper, content/AV/input/audio helpers. |
| `libretro-diagnostics` | `libretro_diagnostics` | Optional visible failure-diagnostic frames (software + GL text overlay). Use it so a broken core shows a readable diagnostic instead of a black screen. |

### 1.2 Workspace examples (study these before writing your own core)

The repo ships four reference cores under [`examples/`](https://github.com/jefersondaniel/libretro-core-rs/tree/main/examples):

| Example | Purpose |
|---|---|
| [`hello-libretro`](https://github.com/jefersondaniel/libretro-core-rs/tree/main/examples/hello-libretro) | Minimal first buildable core — 320×240 blue framebuffer + silent stereo @ 48 kHz. Pair with the [Hello World Core chapter](https://jefersondaniel.com/libretro-core-rs/hello-world-core.html). |
| [`software-libretro`](https://github.com/jefersondaniel/libretro-core-rs/tree/main/examples/software-libretro) | Smallest reusable software-rendered lifecycle. Reference pattern for the `Software Core` chapter. |
| [`retrocompat-libretro`](https://github.com/jefersondaniel/libretro-core-rs/tree/main/examples/retrocompat-libretro) | OpenGL **compatibility-profile** core (legacy GL features). |
| [`demo-libretro`](https://github.com/jefersondaniel/libretro-core-rs/tree/main/examples/demo-libretro) | Full showcase — modern OpenGL, input, audio, options. |

---

## 2. Project setup

Book chapter — [Quick Start](https://jefersondaniel.com/libretro-core-rs/quick-start.html) ([print anchor](https://jefersondaniel.com/libretro-core-rs/print.html#quick-start)).

A core is a **`cdylib`**, never a binary. Minimum `Cargo.toml`:

```toml
[package]
name = "hello-libretro"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
libretro = { package = "libretro-core", version = "0.1" }
```

Inside the workspace itself, use a path dependency:
`libretro = { package = "libretro-core", path = "../../crates/libretro-core" }`.

Build with `cargo build --release` ([Running a Core](https://jefersondaniel.com/libretro-core-rs/running-a-core.html) — [print anchor](https://jefersondaniel.com/libretro-core-rs/print.html#running-a-core)). Output paths:

| Platform | Output |
|---|---|
| Linux | `target/release/libhello_libretro.so` |
| macOS | `target/release/libhello_libretro.dylib` |
| Windows | `target/release/hello_libretro.dll` |

Validate with `cargo test --workspace` and then load the artefact into a libretro frontend (RetroArch is the canonical one).

---

## 3. The `Core` trait and core lifecycle

Book chapter — [Core Lifecycle](https://jefersondaniel.com/libretro-core-rs/print.html#core-lifecycle).

### 3.1 Minimal `Core` trait surface

```rust
use libretro::{Core, Runtime, Environment, GameInfo, SystemInfo, SystemAvInfo,
               fixed_system_av_info};

pub trait Core {
    fn system_info(&self) -> SystemInfo;
    fn av_info(&self) -> SystemAvInfo;
    fn load_game(&mut self, game: Option<GameInfo<'_>>, runtime: &mut Runtime<'_>) -> bool;
    fn run(&mut self, runtime: &mut Runtime<'_>);
}
```

All other methods are optional. The full optional surface (see [print#core-trait](https://jefersondaniel.com/libretro-core-rs/print.html#core-trait)):

| Method | When the frontend calls it |
|---|---|
| `on_set_environment(&mut self, env: &mut Environment<'_>)` | Once at startup, before `load_game`. Use this for startup registration: content contract, input descriptors, controller info, core options, subsystems, memory maps, disk control interface. Negotiate hardware rendering during `load_game`, not here. |
| `unload_game(&mut self)` | Before loading new content. Release ROM-tied resources. |
| `reset(&mut self)` | Soft-reset request. |
| `deinit(&mut self)` | Tear-down before swapping content (not called on process exit). |
| `hw_context_reset(&mut self, runtime: &mut Runtime<'_>)` | Frontend created or recreated a GL context. Rebuild GL objects and load symbols here. |
| `hw_context_destroy(&mut self, runtime: &mut Runtime<'_>)` | Frontend is about to destroy the GL context. Drop GL handles, no GL calls afterwards. |
| `configure_events(&mut self, events: &mut CoreEventConfig<Self>)` | Register frame-time, keyboard, audio-callback, audio-buffer-status, camera, and location listeners. |
| `memory_region(&mut self, region: MemoryRegion) -> Option<CoreMemory<'_>>` | Expose save RAM / system RAM / video RAM / ROM by region. |
| `serialize_size(&self) -> usize` / `serialize(&self, &mut [u8]) -> bool` / `unserialize(&mut self, &[u8]) -> bool` | Savestates (also used for rewind, runahead, netplay rollback). |
| `cheat_reset(&mut self)` / `cheat_set(&mut self, idx, enabled, code)` | Cheat list maintenance. |
| `disk_image_count`, `disk_image_index`, `disk_set_image_index`, `disk_tray_state`, `disk_set_tray_state`, `disk_replace_image_index`, `disk_add_image_index`, `disk_image_path`, `disk_image_label` | Disk control interface (CD-ROM swap, multi-disc). |
| `set_controller_port_device(&mut self, port: InputPort, device: ControllerDevice)` | React to a frontend changing the device type plugged into a port. |

### 3.2 Lifecycle order

[print#core-lifecycle](https://jefersondaniel.com/libretro-core-rs/print.html#core-lifecycle):

1. Frontend calls `system_info()`.
2. Frontend installs the environment callback → wrapper calls `on_set_environment(env)`.
3. Frontend calls `load_game(Option<GameInfo>, runtime)`. Return `false` to refuse content. Use `runtime.logger()` and `runtime.set_message(...)` so the failure is *visible* in the frontend.
4. Frontend calls `av_info()` to learn geometry, FPS, and sample rate.
5. Frontend repeatedly calls `run(runtime)` — one call per video frame.
6. Frontend eventually calls `unload_game()` and `deinit()`.

Hardware-rendered cores additionally see `hw_context_reset` on context creation (and on every context loss) and `hw_context_destroy` before teardown. GL handles must live only inside that window. See [§7 OpenGL](#7-hardware-rendering--opengl).

### 3.3 Exporting symbols

[print#core-trait](https://jefersondaniel.com/libretro-core-rs/print.html#core-trait):

```rust
libretro::export_core!(MyCore::default());
```

This is the *only* macro call required. It generates every `retro_*` symbol, owns the singleton core instance, marshals callbacks, and contains panics so a panic never crosses the C ABI.

### 3.4 Core state vs. `Runtime` (do not confuse them)

[print#core-state-vs-runtime](https://jefersondaniel.com/libretro-core-rs/print.html#core-state-vs-runtime).

- **Your `Core` struct** owns persistent state: framebuffer, audio buffers, ROM-derived data, emulator/CPU state, GL handles (only while a context is alive), option cache.
- **`Runtime<'_>`** is a borrowed handle valid *only for the current callback*. **Never store it.** It exposes frontend services (input poll, video submit, audio submit, environment access, logger). Treat it like `&mut dyn FrontendServices` with a lifetime.

---

## 4. Minimum viable core (Hello World)

Book chapter — [Hello World Core](https://jefersondaniel.com/libretro-core-rs/hello-world-core.html) ([print anchor](https://jefersondaniel.com/libretro-core-rs/print.html#hello-world-core)).

```rust
use libretro::{
    ContentContract, Core, Environment, GameInfo, Runtime, SystemAvInfo, SystemInfo,
    fixed_system_av_info, silent_stereo_frames_for_video_frame,
};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 240;
const FPS_HZ: u32 = 60;
const SAMPLE_RATE_HZ: u32 = 48_000;
const BLUE_0RGB1555: u16 = 0x001f;

struct HelloCore {
    frame: Vec<u16>,
    silence: Vec<[i16; 2]>,
}

impl Default for HelloCore {
    fn default() -> Self {
        Self {
            frame: vec![BLUE_0RGB1555; (WIDTH * HEIGHT) as usize],
            silence: silent_stereo_frames_for_video_frame(SAMPLE_RATE_HZ, FPS_HZ),
        }
    }
}

impl Core for HelloCore {
    fn system_info(&self) -> SystemInfo {
        let mut info = SystemInfo::new("hello-libretro", env!("CARGO_PKG_VERSION"));
        content_contract().apply_to_system_info(&mut info);
        info
    }

    fn av_info(&self) -> SystemAvInfo {
        fixed_system_av_info(WIDTH, HEIGHT, FPS_HZ as f64, SAMPLE_RATE_HZ as f64)
    }

    fn on_set_environment(&mut self, env: &mut Environment<'_>) {
        let _ = content_contract().register_environment(env);
    }

    fn load_game(&mut self, _game: Option<GameInfo<'_>>, _runtime: &mut Runtime<'_>) -> bool {
        true
    }

    fn run(&mut self, runtime: &mut Runtime<'_>) {
        runtime.poll_input();
        let pitch = WIDTH as usize * core::mem::size_of::<u16>();
        let _ = runtime.video_refresh_frame_with_audio(
            &self.frame, WIDTH, HEIGHT, pitch, &self.silence,
        );
    }
}

fn content_contract() -> ContentContract {
    ContentContract::new("").with_support_no_game(true)
}

libretro::export_core!(HelloCore::default());
```

Things to notice:
- Pitch is **bytes per row**, not pixels. For a `Vec<u16>` framebuffer at `WIDTH` pixels wide, pitch = `WIDTH * 2`.
- Audio frames are `[i16; 2]` (interleaved L/R stereo). `silent_stereo_frames_for_video_frame(48_000, 60)` gives exactly 800 silent frames per video frame.
- The `ContentContract` is declared **once** and reused in both `system_info` and `on_set_environment` to keep metadata and negotiation in sync.
- `apply_to_system_info` writes the `valid_extensions`, `need_fullpath`, `block_extract` fields; `register_environment` calls the matching env commands (`set_support_no_game`, etc.).

---

## 5. Content, AV info, and timing

Book chapter — [Content, AV, and Timing](https://jefersondaniel.com/libretro-core-rs/print.html#content-av-and-timing).

### 5.1 `ContentContract` ([print#content-contract](https://jefersondaniel.com/libretro-core-rs/print.html#content-contract))

The single source of truth for what content the core accepts:

```rust
ContentContract::new("bin|dat")          // pipe-separated valid extensions
    .with_support_no_game(true)          // can start with no ROM
    .with_need_fullpath(false)           // needs filesystem path, not in-memory bytes
    .with_block_extract(false)           // don't auto-extract archives
    .with_persistent_data(false);        // does the borrow survive load_game?
```

Apply it to both surfaces so they never disagree:

```rust
content_contract().apply_to_system_info(&mut info);     // in system_info()
content_contract().register_environment(env);           // in on_set_environment()
```

### 5.2 `GameInfo` ([print#gameinfo](https://jefersondaniel.com/libretro-core-rs/print.html#gameinfo))

What `load_game` receives. Fields are `path: Option<&CStr>`, `data: Option<&[u8]>`, `meta: Option<&CStr>`. Use the lossy helpers:

```rust
fn load_game(&mut self, game: Option<GameInfo<'_>>, _: &mut Runtime<'_>) -> bool {
    let Some(game) = game else { return true; }; // support-no-game path
    if let Some(path) = game.path_lossy() { /* Cow<str> */ }
    if let Some(meta) = game.meta_lossy() { /* Cow<str> */ }
    let bytes = game.data.unwrap_or(&[]);
    /* parse… */ true
}
```

### 5.3 `SystemAvInfo`, `GameGeometry`, `SystemTiming` ([print#systemavinfo](https://jefersondaniel.com/libretro-core-rs/print.html#systemavinfo))

- `fixed_system_av_info(width, height, fps, sample_rate) -> SystemAvInfo` — easiest path.
- `game_geometry(width, height) -> GameGeometry` for fixed geometry.
- `bounded_game_geometry(base_w, base_h, max_w, max_h) -> GameGeometry` when the core may resize up to a max.
- `system_av_info(geometry, fps, sample_rate)` for fully custom builds.

Fields you can set directly on `GameGeometry`: `base_width`, `base_height`, `max_width`, `max_height`, `aspect_ratio: f32` (0.0 means *derive from base dimensions*). Fields on `SystemTiming`: `fps: f64`, `sample_rate: f64`.

### 5.4 Changing geometry / timing after startup ([print#dynamic-geometry-and-timing](https://jefersondaniel.com/libretro-core-rs/print.html#dynamic-geometry-and-timing))

- Geometry change only — `runtime.set_geometry(new_geometry)`.
- Full AV info change (e.g. video standard change) — `runtime.environment().set_system_av_info(new_av_info)`. This will cause the frontend to reset audio and may resize windows.

---

## 6. The `Runtime` handle: per-callback frontend services

Book chapter — [Runtime, Video and Audio](https://jefersondaniel.com/libretro-core-rs/print.html#runtime-video-and-audio).

`Runtime<'_>` is the *only* legitimate channel for frontend services during a callback. **Never store it.** Categories of methods (full list per upstream rustdoc map):

### 6.1 Input methods ([print#input-from-runtime](https://jefersondaniel.com/libretro-core-rs/print.html#input-from-runtime))

```text
poll_input()
joypad_pressed(port, JoypadButton) -> bool
joypad_buttons(port) -> JoypadButtonBitmask
analog_axis(port, AnalogStick, AnalogAxis) -> i16
analog_button(port, AnalogButton) -> u8
mouse_axis(port, MouseAxis) -> i16
pointer_axis(port, PointerAxis) -> i16
pointer_pressed(port, PointerButton) -> bool
pointer_count() -> u32
pointer_is_offscreen(port) -> bool
lightgun_axis(port, LightgunAxis) -> i16
lightgun_pressed(port, LightgunButton) -> bool
lightgun_is_offscreen(port) -> bool
```

### 6.2 Video methods ([print#video-from-runtime](https://jefersondaniel.com/libretro-core-rs/print.html#video-from-runtime))

```text
video_refresh_frame(&pixels, width, height, pitch) -> bool
video_refresh_dupe_frame() -> bool
video_refresh_hw(width, height, rotation) -> bool

// "with_audio" variants are the recommended path — they submit the audio
// batch atomically with the frame, which the frontend uses for syncing.
video_refresh_frame_with_audio(&pixels, width, height, pitch, &audio) -> usize
video_refresh_dupe_with_audio(width, height, &audio) -> usize
video_refresh_hw_with_audio(width, height, rotation, &audio) -> usize

current_framebuffer() -> Option<u32>   // FBO handle for hw rendering
```

### 6.3 Audio methods ([print#audio-from-runtime](https://jefersondaniel.com/libretro-core-rs/print.html#audio-from-runtime))

```text
audio_sample(left: i16, right: i16)
audio_sample_batch(&[[i16; 2]]) -> usize
```

### 6.4 Environment, messages, logging ([print#environment-from-runtime](https://jefersondaniel.com/libretro-core-rs/print.html#environment-from-runtime))

```text
environment() -> Environment<'_>
set_message(text: &str, frames: u32) -> bool
logger() -> Logger
hw_proc_address(name: &str) -> Option<*const ()>
```

---

## 7. Input

Book chapter — [Input and Events](https://jefersondaniel.com/libretro-core-rs/print.html#input-and-events). Local libretro spec — [`spec/input-api.md`](https://github.com/jefersondaniel/libretro-core-rs/blob/main/spec/input-api.md).

### 7.1 Polled gamepads (RetroPad) ([print#gamepad-support](https://jefersondaniel.com/libretro-core-rs/print.html#gamepad-support))

Call `runtime.poll_input()` exactly once per frame before reading state. The **RetroPad** button set (enum `JoypadButton`):

```text
B  Y  Select  Start  Up  Down  Left  Right  A  X  L  R  L2  R2  L3  R3
```

Read one button:

```rust
if runtime.joypad_pressed(0, JoypadButton::A) { /* … */ }
```

Read many at once via the bitmask path (faster — uses the modern bitmask env command under the hood):

```rust
let mask = runtime.joypad_buttons(0); // JoypadButtonBitmask
```

### 7.2 Polled non-pad devices

- **Analog sticks/triggers**: `analog_axis(port, AnalogStick::{Left, Right}, AnalogAxis::{X, Y}) -> i16` (libretro range), `analog_button(port, AnalogButton::{L, R}) -> u8`.
- **Mouse**: `mouse_axis(port, MouseAxis::{X, Y}) -> i16` returning *relative* deltas.
- **Pointer (touch / abs)**: `pointer_axis`, `pointer_pressed`, `pointer_count`, `pointer_is_offscreen`. Pointer is screen-space absolute.
- **Lightgun**: `lightgun_axis` (`ScreenX`, `ScreenY`), `lightgun_pressed` (`Trigger`, `Reload`, `AuxA`, `AuxB`, `Start`, `Select`, `AuxC`), `lightgun_is_offscreen`.

### 7.3 Input descriptors and controller info ([print#descriptors-and-controller-info](https://jefersondaniel.com/libretro-core-rs/print.html#descriptors-and-controller-info))

Declared in `on_set_environment` so the frontend can label inputs in its UI:

```rust
env.set_input_descriptors(&[
    InputDescriptor::joypad(0, JoypadButton::A, "Jump"),
    InputDescriptor::joypad(0, JoypadButton::B, "Shoot"),
    InputDescriptor::analog(0, AnalogStick::Left, AnalogAxis::X, "Move X"),
]);

env.set_controller_info(&[
    ControllerInfo::new(vec![
        ControllerDescription::new("RetroPad", ControllerDevice::Joypad),
        ControllerDescription::new("Multitap", ControllerDevice::Multitap),
    ]),
]);
```

Devices: `ControllerDevice::{Joypad, Multitap, Lightgun, Joypad1394, Pokken}`. If your core needs to react when the frontend changes the device, implement `Core::set_controller_port_device(port, device) -> bool`.

### 7.4 Keyboard, mouse, pointer events (callback path) ([print#keyboard-events](https://jefersondaniel.com/libretro-core-rs/print.html#keyboard-events))

Keyboard isn't polled — it's delivered via callbacks. Register listeners inside `configure_events`:

```rust
fn configure_events(&mut self, events: &mut CoreEventConfig<Self>) {
    events.add_keyboard_event_listener(Self::on_key);
}

fn on_key(&mut self, ev: KeyboardEvent) {
    if ev.down {
        let _key: KeyboardKey = ev.key;
        let _ch:  KeyboardCharacter = ev.character; // .as_char() -> Option<char>
        let _mod: KeyboardModifier = ev.modifiers;  // Shift | Ctrl | Alt | Meta
    }
}
```

`KeyboardKey` covers ~320 semantic key constants (`A`, `Return`, `Escape`, `Backspace`, `Tab`, `KP0`, …).

### 7.5 Input device capabilities (query)

`runtime.environment().input_device_capabilities()` returns an `Option<InputDeviceCapabilities>` bitmask of `Keyboard | Lightgun | Mouse | Pointer | Joypad | Analog` — use it to gracefully degrade UI for devices the frontend can't deliver.

**Reference block** — [print#reference-1](https://jefersondaniel.com/libretro-core-rs/print.html#reference-1).

---

## 8. Audio

Book chapter — [Audio](https://jefersondaniel.com/libretro-core-rs/print.html#audio).

### 8.1 Sample format

Stereo, interleaved, signed 16-bit PCM, native endianness. The Rust type is `&[[i16; 2]]` — each frame is `[left, right]`. Silence is `[0, 0]`.

### 8.2 Submission paths

Prefer the "with audio" variants so the audio batch travels alongside the video frame:

```rust
runtime.video_refresh_frame_with_audio(&pixels, w, h, pitch, &audio_batch);
runtime.video_refresh_dupe_with_audio(w, h, &audio_batch);
runtime.video_refresh_hw_with_audio(w, h, rotation, &audio_batch);
```

Or pure-audio submission outside the video helpers:

```rust
runtime.audio_sample_batch(&audio_batch);   // batch path
runtime.audio_sample(left, right);          // single-frame path
```

### 8.3 Pacing without drift ([print#pacing](https://jefersondaniel.com/libretro-core-rs/print.html#pacing))

For integer-ratio cases (`sample_rate % fps == 0`) use the helper:

```rust
let silence = silent_stereo_frames_for_video_frame(48_000, 60); // 800 frames
```

Helper panics on non-integer division. For fractional FPS (NTSC 59.94, etc.) use an accumulator:

```rust
audio_remainder += sample_rate_hz as f64;
let frames = (audio_remainder / fps_hz).floor() as usize;
audio_remainder -= frames as f64 * fps_hz;
```

Or call `exact_audio_frames_per_video_frame(sample_rate_hz, fps_hz) -> f64` and round yourself.

See also the upstream [dynamic rate control spec](https://github.com/jefersondaniel/libretro-core-rs/blob/main/spec/dynamic-rate-control.md) when the frontend nudges the audio sample rate to absorb drift.

### 8.4 Frame-time and audio-status callbacks ([print#frame-time-callback](https://jefersondaniel.com/libretro-core-rs/print.html#frame-time-callback), [print#audio-callbacks](https://jefersondaniel.com/libretro-core-rs/print.html#audio-callbacks))

Inside `configure_events`:

```rust
events.set_frame_time_callback(FrameTime::from_micros(16_667), Self::frame_time);
events.add_audio_buffer_status_listener(Self::audio_status);
events.add_audio_callback_listener(Self::on_audio_request);
events.add_audio_callback_state_changed_listener(Self::on_audio_state_change);
```

- `FrameTime` stores microseconds; methods `from_micros(i64)`, `as_micros() -> i64`.
- `AudioBufferStatus` carries `active: bool`, `occupancy.percent()` (`Option<0..=100>`), `occupancy.raw_percent()`, `underrun_likely: bool`.
- `AudioCallbackState::is_active()` indicates whether the frontend is requesting samples.

**Reference block** — [print#reference-1](https://jefersondaniel.com/libretro-core-rs/print.html#reference-1).

---

## 9. Video and pixel formats

Book chapter — [Hello World → Frame Loop Basics](https://jefersondaniel.com/libretro-core-rs/print.html#frame-loop-basics).

### 9.1 Supported software pixel formats

Negotiated once in `on_set_environment` via `env.set_pixel_format(PixelFormat)`:

| Variant | Bits | Layout | Notes |
|---|---|---|---|
| `PixelFormat::Xrgb8888` | 32 | `XRGB` (X is unused) | Best quality; default for most modern cores. |
| `PixelFormat::Rgb565` | 16 | `RRRRR GGGGGG BBBBB` | Cheap memory; common for GBA-class cores. |
| `PixelFormat::Xrgb1555` | 16 | `0RRR RRGG GGGB BBBB` | Libretro's historical default; used by the Hello World example. |

If you never call `set_pixel_format`, the frontend assumes `Xrgb1555`.

### 9.2 Pitch

`pitch` in every `video_refresh_*` is **bytes between successive row starts**, not pixels. Always compute as `row_width_in_pixels * size_of::<PixelType>()`, padded if the buffer has stride.

### 9.3 Duplicate frames

If the core didn't produce a new image this tick, send a dupe instead of re-uploading — the frontend will reuse the previous frame:

```rust
runtime.video_refresh_dupe_with_audio(w, h, &audio_batch);
```

Cores must register support first via `runtime.environment().can_dupe_frames()` returning `Some(true)`.

### 9.4 Software framebuffer fast path ([print#software-framebuffer](https://jefersondaniel.com/libretro-core-rs/print.html#software-framebuffer))

When the frontend owns the buffer, request a writable view to avoid an extra copy:

```rust
let request = SoftwareFramebufferRequest::new(w, h)
    .with_access(FramebufferMemoryAccess::Write.into());
if let Some(mut fb) = runtime.environment().current_software_framebuffer(request) {
    let pitch = fb.pitch();
    if let Some(bytes) = fb.bytes_mut() {
        /* write rows */
    }
}
```

`SoftwareFramebuffer` methods: `width()`, `height()`, `pitch()`, `format() -> PixelFormat`, `access() -> FramebufferMemoryAccess`, `memory() -> FramebufferMemoryFlags`, `bytes()`, `bytes_mut()`.

---

## 10. Hardware rendering & OpenGL

Book chapter — [OpenGL](https://jefersondaniel.com/libretro-core-rs/print.html#opengl). Local upstream spec — [`spec/opengl-cores.md`](https://github.com/jefersondaniel/libretro-core-rs/blob/main/spec/opengl-cores.md). Reference example — [`examples/demo-libretro`](https://github.com/jefersondaniel/libretro-core-rs/tree/main/examples/demo-libretro) (modern), [`examples/retrocompat-libretro`](https://github.com/jefersondaniel/libretro-core-rs/tree/main/examples/retrocompat-libretro) (compatibility).

### 10.1 The contract

The **frontend** owns the GL context. The core does not create the window or the context. The frontend chooses the GL profile from the candidates you offer and may *destroy and recreate* the context at any time (resizes, video driver swaps, fullscreen toggles). GL objects therefore have **context lifetime**, not program lifetime — keep them inside `Option<…>` fields zeroed in `hw_context_destroy`.

### 10.2 Negotiation (in `load_game`)

```rust
let candidates = opengl_modern_preferred_hw_render_candidates();
// or: opengl_compatibility_hw_render_candidates()
let mut env = runtime.environment();
env.set_pixel_format(PixelFormat::Xrgb8888);
let accepted = env.set_hw_render_from_candidates(&candidates); // Option<HwRenderConfig>
```

`HwContextType` variants include `OpenGl`, `OpenGlCore`, `OpenGlEs2`, `OpenGlEs3` and `OpenGlEsVersion`. Offer only contexts the renderer implements; the engine baseline excludes desktop core profile.

### 10.3 Loading GL symbols on `hw_context_reset`

```rust
fn hw_context_reset(&mut self, runtime: &mut Runtime<'_>) {
    let gl = Gl::init(runtime).expect("failed to load GL symbols");
    self.gl = Some(gl);
}
```

`Gl::init` loads the **mandatory clear/framebuffer/viewport path** synchronously. Richer features (shaders, buffers, textures, VAOs) are loaded *lazily and optionally*; their methods return `Err(GlError::Unavailable)` on contexts that don't expose them. Capability checks:

```rust
gl.supports_shader_pipeline() -> bool
gl.supports_textures() -> bool
gl.supports_vertex_arrays() -> bool
gl.context_type() -> GlContextType
```

### 10.4 Per-frame render path

Every frame, in `run`:

1. Query the **current** framebuffer (the FBO handle can change between frames):
   ```rust
   let fbo = runtime.current_framebuffer().expect("no FBO");
   gl.bind_framebuffer(GlFramebufferTarget::Framebuffer, GlFramebuffer::from_raw(fbo))?;
   ```
2. Set viewport: `gl.viewport(GlRect::new(0, 0, w, h))?;`
3. Clear: `gl.clear_color(r, g, b, a); gl.clear_color_buffer();`
4. Draw your content (programs, buffers, textures — see below).
5. Restore any shared GL state you touched (the frontend may rely on defaults afterwards).
6. Unbind FBO: `gl.unbind_framebuffer(GlFramebufferTarget::Framebuffer);`
7. Submit:
   ```rust
   runtime.video_refresh_hw_with_audio(w, h, rotation, &audio);
   ```

`rotation` is one of `0`, `90`, `180`, `270` degrees.

### 10.5 Cleanup on `hw_context_destroy`

```rust
fn hw_context_destroy(&mut self) {
    if let Some(gl) = self.gl.as_ref() {
        if let Some(program) = self.program.take() { gl.delete_program(program); }
        if let Some(buf)     = self.vbo.take()     { gl.delete_buffer(buf); }
        if let Some(tex)     = self.texture.take() { gl.delete_texture(tex); }
    }
    self.gl = None;
}
```

After this call, **do not** issue any GL call until the next `hw_context_reset`.

### 10.6 Full `Gl` surface — quick index

| Area | Methods |
|---|---|
| Framebuffer/viewport/clear | `bind_framebuffer`, `unbind_framebuffer`, `viewport`, `clear_color`, `clear_color_buffer` |
| Programs | `build_program(vs, fs)`, `use_program`, `use_no_program`, `delete_program`, `required_attrib_location`, `required_uniform_location` |
| Buffers | `gen_buffer`, `bind_buffer`, `unbind_buffer`, `buffer_data`, `delete_buffer` |
| Textures | `gen_texture`, `active_texture`, `bind_texture`, `unbind_texture`, `tex_image_2d`, `tex_sub_image_2d`, `tex_min_filter`, `tex_mag_filter`, `tex_wrap_s`, `tex_wrap_t`, `delete_texture`, `pixel_store_unpack_alignment` |
| Vertex attribs | `enable_vertex_attrib`, `disable_vertex_attrib`, `vertex_attrib_pointer_f32`, `vertex_attrib_pointer_i32` |
| Drawing | `draw_arrays(mode, range)`, `draw_elements(mode, count, index_type, offset)` |
| Uniforms | `uniform_1i`, `uniform_1f`, `uniform_2f`, `uniform_3f`, `uniform_4f`, `uniform_matrix_4fv` |

Enum cheat-sheet:

```text
GlBufferTarget        ArrayBuffer | ElementArrayBuffer
GlBufferUsage         StaticDraw | DynamicDraw | StreamDraw
GlFramebufferTarget   Framebuffer | ReadFramebuffer | DrawFramebuffer
GlTextureTarget       Texture2D | TextureCubeMap | Texture1D | Texture3D
GlTextureInternalFmt  Rgba | Rgb | Luminance | Srgb | …
GlTextureFormat       Rgba | Rgb | Bgra | Luminance
GlTextureDataType     UnsignedByte | UnsignedShort565 | UnsignedShort4444 |
                      UnsignedShort5551 | UnsignedInt8888 | Float
GlTextureMinFilter    Nearest | Linear | NearestMipmapNearest |
                      LinearMipmapNearest | NearestMipmapLinear |
                      LinearMipmapLinear
GlTextureMagFilter    Nearest | Linear
GlTextureWrap         ClampToEdge | Repeat | MirroredRepeat
GlDrawMode            Triangles | TriangleStrip | TriangleFan | Quads |
                      Lines | LineStrip | LineLoop | Points
GlIndexDataType       UnsignedByte | UnsignedShort | UnsignedInt
GlPixelStoreAlignment One | Two | Four | Eight
GlVertexAttribF32Components  One | Two | Three | Four
```

### 10.7 Troubleshooting ([print#troubleshooting](https://jefersondaniel.com/libretro-core-rs/print.html#troubleshooting))

- Black screen → most often a stale FBO or missing `viewport`/`clear`. Use `libretro-diagnostics` to render a visible error message instead of silence. See [§14 Diagnostics](#14-diagnostics--performance).
- Symbol missing → check `Gl::init` returned `Err`; degrade gracefully or report via `runtime.set_message`.
- Crash on resize → you stored a GL handle past `hw_context_destroy`. Move it into `Option<…>` and clear on destroy.

---

## 11. Environment commands & core options

Book chapter — [Environment and Core Options](https://jefersondaniel.com/libretro-core-rs/print.html#environment-and-core-options).

### 11.1 `Environment` access modes

- Inside `on_set_environment(&mut self, env: &mut Environment<'_>)` — declarative setup negotiation, called once.
- Anywhere else — `runtime.environment()` for runtime queries (variable updates, paths, language, throttle, etc.).

### 11.2 Setup-phase commands ([print#setup-negotiation](https://jefersondaniel.com/libretro-core-rs/print.html#setup-negotiation))

```text
set_support_no_game(bool)
set_pixel_format(PixelFormat)
set_hw_render_from_candidates(&[HwRenderConfig]) -> Option<HwRenderConfig> // load_game only
set_input_descriptors(&[InputDescriptor])
set_controller_info(&[ControllerInfo])
set_variables(&[VariableDefinition])              // legacy v1 options
set_core_options_v2(CoreOptions)                  // modern, preferred
set_core_option_display(CoreOptionDisplay)        // show/hide options at runtime
set_message(text, frames)
set_message_ext(ExtendedMessage)
set_performance_level(PerformanceLevel)
set_memory_maps(&[MemoryMapDescriptor])
set_disk_control_interface()
set_disk_control_ext_interface()
set_subsystem_info(&[SubsystemInfo])
set_serialization_quirks(SerializationQuirk) -> SerializationQuirk
```

### 11.3 Runtime queries

```text
variables_updated() -> bool         // true once after frontend changes any option
get_variable(key) -> Option<String>
set_variable(key, value) -> bool

language() -> Option<Language>
username() -> Option<String>
fastforwarding() -> Option<bool>
throttle_state() -> Option<ThrottleState>
audio_video_enable() -> Option<AvEnableFlags>          // Video | Audio bits

save_directory() -> Option<String>
system_directory() -> Option<String>
core_assets_directory() -> Option<String>
savestate_directory() -> Option<String>
screenshot_directory() -> Option<String>

jit_capable() -> Option<bool>
can_dupe_frames() -> Option<bool>
input_device_capabilities() -> Option<InputDeviceCapabilities>
savestate_context() -> Option<SavestateContext>
core_options_version() -> CoreOptionsVersion
disk_control_interface_version() -> Option<DiskControlInterfaceVersion>
message_interface_version() -> Option<MessageInterfaceVersion>
```

Setup-vs-runtime decision table — [print#setup-vs-runtime](https://jefersondaniel.com/libretro-core-rs/print.html#setup-vs-runtime).

### 11.4 Core options — modern (`v2`) ([print#core-options](https://jefersondaniel.com/libretro-core-rs/print.html#core-options))

```rust
let options = CoreOptions::new([
    CoreOptionDefinition::new("hello_color", "Color", "blue")
        .with_values([
            CoreOptionValue::new("blue").with_label("Blue"),
            CoreOptionValue::new("red").with_label("Red"),
        ])
        .with_info("Background color of the demo frame")
        .with_category("display"),
])
.with_categories([
    CoreOptionCategory::new("display", "Display"),
]);

env.set_core_options_v2(options);
```

Strings are retained internally; temporaries are safe.

Translation reference — [`spec/core-options-translation.md`](https://github.com/jefersondaniel/libretro-core-rs/blob/main/spec/core-options-translation.md).

### 11.5 Core options — legacy (`v1`)

`env.set_variables(&[VariableDefinition::new("key", "Label; val1|val2|val3")])`. Use only as a fallback path when `env.core_options_version().supports_v2()` returns `false`.

### 11.6 Reading option values per frame ([print#reading-option-values](https://jefersondaniel.com/libretro-core-rs/print.html#reading-option-values))

```rust
fn run(&mut self, runtime: &mut Runtime<'_>) {
    let mut env = runtime.environment();
    if env.variables_updated() {
        if let Some(v) = env.get_variable("hello_color") {
            self.color = parse_color(&v);
        }
    }
    /* …frame work… */
}
```

`variables_updated()` is **edge-triggered** — it returns `true` exactly once after the frontend changes anything.

### 11.7 Messages & logging ([print#messages-and-logging](https://jefersondaniel.com/libretro-core-rs/print.html#messages-and-logging))

- `runtime.set_message("loading…", 120)` — simple OSD toast for N frames.
- `env.set_message_ext(ExtendedMessage::new(...))` — richer message with target (`All`, `Osd`, `Log`), kind (`Notification`, `NotificationAlt`, `Status`, `Progress`), and progress (`Indeterminate`, `Percent(0..=100)`).
- `runtime.logger()` — typed `Logger` with `.info`, `.warn`, `.error`, `.debug`. Goes to the frontend's log pipeline.

---

## 12. Memory, savestates, cheats

Book chapter — [Memory, Savestates, and Serialization](https://jefersondaniel.com/libretro-core-rs/print.html#memory-savestates-and-serialization).

### 12.1 Exposing memory regions ([print#exposing-memory-regions](https://jefersondaniel.com/libretro-core-rs/print.html#exposing-memory-regions))

```rust
fn memory_region(&mut self, region: MemoryRegion) -> Option<CoreMemory<'_>> {
    match region {
        MemoryRegion::SaveRam   => Some(CoreMemory::read_write(&mut self.save_ram)),
        MemoryRegion::SystemRam => Some(CoreMemory::read_only(&self.work_ram)),
        MemoryRegion::VideoRam  => Some(CoreMemory::read_only(&self.vram)),
        _ => None,
    }
}
```

`MemoryRegion` — `SaveRam`, `Rtc`, `SystemRam`, `VideoRam`, `Rom`, `Unknown(u32)`. `CoreMemory::read_only(&[u8])` / `read_write(&mut [u8])` wrap a borrow with the right access flag.

### 12.2 Memory map descriptors (debuggers / cheats) ([print#memory-map-descriptors](https://jefersondaniel.com/libretro-core-rs/print.html#memory-map-descriptors))

Tells debuggers and cheat engines how host buffers map onto the emulated address space.

```rust
let desc = MemoryMapDescriptor::from_slice(
    Some("WRAM".to_string()),
    EmulatedAddress::from(0xC000),
    &mut self.work_ram,
)
.with_flags(MemoryDescriptorFlag::SystemRam.into())
.with_select(MemoryMapMask::from(0xE000))
.with_len(MemoryMapLen::from(0x2000));

env.set_memory_maps(&[desc]);
```

Builder methods:

| Builder | Notes |
|---|---|
| `with_flags(MemoryDescriptorFlags)` | Bitwise `Constant`, `BigEndian`, `SystemRam`, `SaveRam`, `VideoRam`. |
| `with_alignment(MemoryDescriptorAlignment)` | `TwoBytes`, `FourBytes`, `EightBytes`. |
| `with_min_access_size(MemoryDescriptorMinAccessSize)` | `EightBits`, `SixteenBits`, `ThirtyTwoBits`, `SixtyFourBits`. |
| `with_offset(MemoryMapOffset)` | Host buffer offset. |
| `with_select(MemoryMapMask)` | Address space select mask. |
| `with_disconnect(MemoryMapMask)` | Disconnected address lines. |
| `with_len(MemoryMapLen)` | Region length. |

Use `MemoryMapDescriptor::new_inaccessible(label, EmulatedAddress, MemoryMapMask)` for ROM/IO areas that the frontend should not poke.

### 12.3 Savestates ([print#savestates](https://jefersondaniel.com/libretro-core-rs/print.html#savestates))

```rust
fn serialize_size(&self) -> usize { /* upper bound */ }
fn serialize(&self, buf: &mut [u8]) -> bool { /* return true on success */ }
fn unserialize(&mut self, data: &[u8]) -> bool { /* … */ }
```

Used by **savestates, rewind, runahead, and netplay rollback**. Be deterministic — runahead and rollback re-run frames after restoring state.

Use `savestate_context()` to distinguish the call site:

```text
SavestateContext::Normal
SavestateContext::RunaheadSameInstance
SavestateContext::RunaheadSameBinary
SavestateContext::RollbackNetplay
SavestateContext::Unknown(i32)
```

### 12.4 Serialization quirks ([print#savestate-context-and-quirks](https://jefersondaniel.com/libretro-core-rs/print.html#savestate-context-and-quirks))

Declare limitations once in `on_set_environment`:

```rust
let quirks = SerializationQuirk::SingleSession | SerializationQuirk::EndianDependent;
env.set_serialization_quirks(quirks);
```

Bitflag variants: `Incomplete`, `MustInitialize`, `CoreVariableSize`, `FrontendVariableSize`, `SingleSession`, `EndianDependent`, `PlatformDependent`.

### 12.5 Cheats ([print#cheats](https://jefersondaniel.com/libretro-core-rs/print.html#cheats))

```rust
fn cheat_reset(&mut self) { self.cheats.clear(); }
fn cheat_set(&mut self, idx: CheatIndex, enabled: bool, code: Option<CheatCode<'_>>) {
    let Some(code) = code else { return; };
    let text = code.to_string_lossy();
    /* parse text, install at idx if enabled */
}
```

---

## 13. Storage — disks, subsystems, VFS

Book chapter — [Storage: Disks and VFS](https://jefersondaniel.com/libretro-core-rs/print.html#storage-disks-and-vfs).

### 13.1 Disk control ([print#disk-control](https://jefersondaniel.com/libretro-core-rs/print.html#disk-control))

For multi-disc / CD-swap systems. Implement on `Core`:

```text
disk_image_count() -> u32
disk_image_index() -> DiskIndex
disk_set_image_index(DiskIndex) -> bool
disk_tray_state() -> DiskTrayState           // Closed | Ejected
disk_set_tray_state(DiskTrayState) -> bool
disk_replace_image_index(DiskIndex, Option<GameInfo<'_>>) -> bool
disk_add_image_index() -> bool
disk_image_path(DiskIndex) -> Option<String>
disk_image_label(DiskIndex) -> Option<String>
```

Register during `on_set_environment` — prefer the *ext* version when the frontend supports it:

```rust
if let Some(v) = env.disk_control_interface_version() {
    if v.supports_extended() { env.set_disk_control_ext_interface(); }
    else                     { env.set_disk_control_interface();     }
}
```

### 13.2 Subsystems ([print#subsystems](https://jefersondaniel.com/libretro-core-rs/print.html#subsystems))

For multi-ROM content (e.g. Super Game Boy = SNES + GB ROM):

```rust
let sgb = SubsystemInfo::new("Super Game Boy", "sgb", SubsystemId::from(0))
    .with_roms([
        SubsystemRomInfo::new("Game Boy", "gb")
            .with_required(true)
            .with_need_fullpath(true)
            .with_memory([
                SubsystemMemoryInfo::new("srm", SubsystemMemoryType::from(0)),
            ]),
    ]);
env.set_subsystem_info(&[sgb]);
```

### 13.3 VFS ([print#vfs](https://jefersondaniel.com/libretro-core-rs/print.html#vfs))

Frontend-mediated file IO. Useful when you need files but `need_fullpath` is unavailable (mobile / web / archive-mounted content).

```rust
self.vfs = env.vfs_interface(VfsInterfaceVersion::new(3));

let access = VfsFileAccessFlags::from(VfsFileAccess::Read);
let hints  = VfsFileAccessHints::empty();
if let Some(mut file) = self.vfs.open_file(path, access, hints) {
    let mut buf = vec![0u8; 4096];
    while let Some(n) = file.read(&mut buf) { if n == 0 { break; } }
    file.seek(0, VfsSeekPosition::Start);
    let pos = file.tell();
    file.flush();
    // dropped or close()
}
```

Directories — `vfs.open_dir(path, include_hidden)`, then `read_next()`, `entry_name()`, `entry_is_dir()`. Other ops: `stat`, `create_dir`, `rename`, `remove_file`. `VfsStatFlags`: `Valid | Directory | CharacterSpecial`.

---

## 14. Diagnostics & performance

Book chapter — [Diagnostics and Performance](https://jefersondaniel.com/libretro-core-rs/print.html#diagnostics-and-performance).

### 14.1 `libretro-diagnostics` crate

When something fails (GL init, content load), don't return silently to a black screen — render a *visible* diagnostic so users and reviewers can see what's wrong.

- **Software diagnostic frame** — [print#software-diagnostic-frame](https://jefersondaniel.com/libretro-core-rs/print.html#software-diagnostic-frame). Generates an error frame in `Rgb565`/`Xrgb1555`/`Xrgb8888` with text.
- **Staged GL initialization** — [print#staged-gl-initialization](https://jefersondaniel.com/libretro-core-rs/print.html#staged-gl-initialization). Use `StagedDiagnosticGl` to stage GL symbol loading so partial failures still produce a readable overlay.
- **Text overlay** — [print#text-overlay](https://jefersondaniel.com/libretro-core-rs/print.html#text-overlay). `DiagnosticTextOverlay` draws ASCII text over a hardware frame.

### 14.2 Performance counters ([print#performance-counters](https://jefersondaniel.com/libretro-core-rs/print.html#performance-counters))

`env.perf_interface()` returns an optional handle for the libretro performance counter API (per-section timers visible to the frontend).

### 14.3 CPU features ([print#cpu-features](https://jefersondaniel.com/libretro-core-rs/print.html#cpu-features))

Query SIMD support via the perf interface and gate fast paths accordingly.

### 14.4 When to use each diagnostic tool

See [print#when-to-use-each-tool](https://jefersondaniel.com/libretro-core-rs/print.html#when-to-use-each-tool).

---

## 15. Frontend services (optional but useful)

Book chapter — [Frontend Services](https://jefersondaniel.com/libretro-core-rs/print.html#frontend-services).

All of these are *optional* — query, and gracefully degrade when the frontend doesn't expose them.

| Service | Acquire | Use for |
|---|---|---|
| Rumble | `env.rumble_interface()` | Vibration on controllers that support it. |
| LED | `env.led_interface()` | Player LEDs, keyboard caps lock indicators, etc. |
| Sensors | `env.sensor_interface()` | Accelerometer/gyro on mobile-style frontends. |
| Microphone | `env.microphone_interface()` | DS-style mic input. |
| MIDI | `env.midi_interface()` | MIDI in/out routing. |
| Location | `env.location_interface()` | GPS coordinates (mobile). |
| Camera | `env.camera_interface(request)` | Webcam-like input. Callback variants for raw vs. texture frames. |
| Performance | `env.perf_interface()` | Counters + CPU feature bits. |
| Netplay packets | (see [print#netplay-packets](https://jefersondaniel.com/libretro-core-rs/print.html#netplay-packets)) | Lockstep packet exchange. |
| VFS | `env.vfs_interface(version)` | Sandboxed file IO. |
| Logger | `runtime.logger()` | Structured logging to the frontend. |

---

## 16. Validation, publishing, and the "is it correct" checklist

Book chapters — [Running a Core](https://jefersondaniel.com/libretro-core-rs/running-a-core.html), [Publishing and Validation](https://jefersondaniel.com/libretro-core-rs/print.html#publishing-and-validation).

Recommended validation flow:

1. `cargo test --workspace` — unit tests pass.
2. `cargo build --release -p <your-core>` — builds cleanly as `cdylib`.
3. Load `target/release/lib<your_core>.so` (or `.dylib`/`.dll`) into RetroArch.
4. Confirm the core appears in the load-core menu with the right name/version.
5. With `support_no_game = true`, "Start Core" without content; expect your idle frame.
6. With content, point RetroArch at a sample file; expect successful `load_game`.
7. Test option toggles via `Quick Menu → Options`; confirm `variables_updated()` fires and your `run` reacts.
8. Test savestate / rewind / runahead / netplay rollback if your core implements `serialize`.
9. Test resize, fullscreen toggle, and "Restart" — your GL context must survive `hw_context_destroy → hw_context_reset`.
10. When anything fails, render a [diagnostic frame](#14-diagnostics--performance) instead of a black screen.

---

## 17. Raw ABI escape hatch

Book chapter — [Raw ABI Boundaries](https://jefersondaniel.com/libretro-core-rs/print.html#raw-abi-boundaries).

The wrapper is intentionally non-exhaustive — when an upstream libretro extension isn't yet modelled in Rust, you can drop down to raw `sys::*` types. The chapter explains:

- [When to reach for raw types](https://jefersondaniel.com/libretro-core-rs/print.html#when-to-reach-for-raw-types).
- [Rules when adding a new mapping](https://jefersondaniel.com/libretro-core-rs/print.html#rules-when-adding-a-new-mapping) (use newtypes, keep the Rust side `unsafe`-free at the call site, contribute the mapping back).
- [What lives where](https://jefersondaniel.com/libretro-core-rs/print.html#what-lives-where) — a map from Rust modules to upstream libretro headers.

---

## 18. Cross-reference index

### 18.1 Book chapter map

- [Introduction](https://jefersondaniel.com/libretro-core-rs/print.html#introduction)
- [Quick Start](https://jefersondaniel.com/libretro-core-rs/print.html#quick-start)
  - [Concept overview](https://jefersondaniel.com/libretro-core-rs/print.html#concept-overview)
  - [Step by step](https://jefersondaniel.com/libretro-core-rs/print.html#step-by-step)
- [Libretro In Rust](https://jefersondaniel.com/libretro-core-rs/print.html#libretro-in-rust)
  - [What you implement](https://jefersondaniel.com/libretro-core-rs/print.html#what-you-implement)
  - [What the library owns](https://jefersondaniel.com/libretro-core-rs/print.html#what-the-library-owns)
  - [Runtime](https://jefersondaniel.com/libretro-core-rs/print.html#runtime)
- [Hello World Core](https://jefersondaniel.com/libretro-core-rs/print.html#hello-world-core)
  - [Cargo setup](https://jefersondaniel.com/libretro-core-rs/print.html#cargo-setup)
  - [Core code](https://jefersondaniel.com/libretro-core-rs/print.html#core-code)
  - [Build and load](https://jefersondaniel.com/libretro-core-rs/print.html#build-and-load)
- [Running a Core](https://jefersondaniel.com/libretro-core-rs/print.html#running-a-core)
- [Frame Loop Basics](https://jefersondaniel.com/libretro-core-rs/print.html#frame-loop-basics)
- [Input](https://jefersondaniel.com/libretro-core-rs/print.html#input)
- [Audio](https://jefersondaniel.com/libretro-core-rs/print.html#audio)
- [OpenGL](https://jefersondaniel.com/libretro-core-rs/print.html#opengl)
- [Core Lifecycle](https://jefersondaniel.com/libretro-core-rs/print.html#core-lifecycle)
- [Content, AV, and Timing](https://jefersondaniel.com/libretro-core-rs/print.html#content-av-and-timing)
- [Runtime, Video and Audio](https://jefersondaniel.com/libretro-core-rs/print.html#runtime-video-and-audio)
- [Input and Events](https://jefersondaniel.com/libretro-core-rs/print.html#input-and-events)
- [Environment and Core Options](https://jefersondaniel.com/libretro-core-rs/print.html#environment-and-core-options)
- [Memory, Savestates, and Serialization](https://jefersondaniel.com/libretro-core-rs/print.html#memory-savestates-and-serialization)
- [Storage: Disks and VFS](https://jefersondaniel.com/libretro-core-rs/print.html#storage-disks-and-vfs)
- [Hardware Rendering and OpenGL](https://jefersondaniel.com/libretro-core-rs/print.html#hardware-rendering-and-opengl)
- [Frontend Services](https://jefersondaniel.com/libretro-core-rs/print.html#frontend-services-1)
- [Diagnostics and Performance](https://jefersondaniel.com/libretro-core-rs/print.html#diagnostics-and-performance)
- [Raw ABI Boundaries](https://jefersondaniel.com/libretro-core-rs/print.html#raw-abi-boundaries)
- [Tutorial Cross-links](https://jefersondaniel.com/libretro-core-rs/print.html#tutorial-cross-links)
  - Hello World, Software, Modern OpenGL, Compatibility OpenGL cores.
- [Local Libretro Specs](https://jefersondaniel.com/libretro-core-rs/print.html#local-libretro-specs)
- [Rustdoc Map](https://jefersondaniel.com/libretro-core-rs/print.html#rustdoc-map)
- [Publishing and Validation](https://jefersondaniel.com/libretro-core-rs/print.html#publishing-and-validation)

### 18.2 Rustdoc — primary symbols

Per the upstream [Rustdoc Map](https://jefersondaniel.com/libretro-core-rs/reference/rustdoc-map.html):

| Item | Path | Purpose |
|---|---|---|
| `Core` | `libretro::Core` | Trait every core implements. |
| `Runtime` | `libretro::Runtime` | Per-callback frontend handle. |
| `Environment` | `libretro::Environment` | Setup negotiation + runtime queries. |
| `CoreEventConfig` | `libretro::CoreEventConfig` | Event listener registration in `configure_events`. |
| `ContentContract` | `libretro::ContentContract` | Reusable content extension / no-game declaration. |
| `SystemInfo` | `libretro::SystemInfo` | Core name / version / valid extensions. |
| `SystemAvInfo` | `libretro::SystemAvInfo` | Geometry + timing. |
| `CoreOptions` | `libretro::CoreOptions` | V2 options builder. |
| `MemoryRegion` | `libretro::MemoryRegion` | Variant for `memory_region`. |
| `VfsInterface` | `libretro::VfsInterface` | Frontend-mediated IO. |
| `HwRenderConfig` | `libretro::HwRenderConfig` | GL/GLES context negotiation request. |
| `Gl` | `libretro::Gl` | Typed GL wrapper loaded on `hw_context_reset`. |
| `StagedDiagnosticGl` | `libretro_diagnostics::StagedDiagnosticGl` | Staged GL init with visible failure overlay. |
| `DiagnosticTextOverlay` | `libretro_diagnostics::DiagnosticTextOverlay` | Hardware text overlay for error reporting. |

To browse the full rustdoc locally:

```bash
git clone https://github.com/jefersondaniel/libretro-core-rs
cd libretro-core-rs
cargo doc --workspace --no-deps --open
```

### 18.3 Upstream libretro specs (bundled in `spec/`)

Local mirrors of upstream libretro documents — read these whenever the wrapper is silent on a question because the upstream contract is authoritative.

| File | Topic |
|---|---|
| [`spec/README.md`](https://github.com/jefersondaniel/libretro-core-rs/blob/main/spec/README.md) | Index. |
| [`spec/developing-cores.md`](https://github.com/jefersondaniel/libretro-core-rs/blob/main/spec/developing-cores.md) | General core-author guide from the libretro project. |
| [`spec/input-api.md`](https://github.com/jefersondaniel/libretro-core-rs/blob/main/spec/input-api.md) | Input device IDs, port semantics, bitmask layout. |
| [`spec/dynamic-rate-control.md`](https://github.com/jefersondaniel/libretro-core-rs/blob/main/spec/dynamic-rate-control.md) | Audio drift compensation between core and frontend. |
| [`spec/opengl-cores.md`](https://github.com/jefersondaniel/libretro-core-rs/blob/main/spec/opengl-cores.md) | GL/GLES core requirements and context lifetime. |
| [`spec/core-options-translation.md`](https://github.com/jefersondaniel/libretro-core-rs/blob/main/spec/core-options-translation.md) | Localising core option labels. |

---

## 19. Quick checklist for an agent building a libretro core from scratch

1. **Create a `cdylib` crate** with `libretro = { package = "libretro-core", version = "0.1" }`.
2. **Decide content shape** — extensions, `support_no_game`, `need_fullpath`. Bake into one `ContentContract` reused in both `system_info` and `on_set_environment`.
3. **Define your `Core` state struct** — framebuffer, audio buffer, emulator state, *optional* GL handles.
4. **Implement the four required methods** — `system_info`, `av_info`, `load_game`, `run`. Stub `on_set_environment` for negotiation.
5. **Negotiate pixel format** in `on_set_environment` if you don't want the default `Xrgb1555`.
6. **Decide software vs. hardware rendering.** If GL: implement `hw_context_reset` (load `Gl`), `hw_context_destroy` (free), query `current_framebuffer()` every frame.
7. **Compute audio per frame** — `silent_stereo_frames_for_video_frame` for integer ratios, accumulator for fractional FPS.
8. **Hook input** — `poll_input()` once per frame; for keyboard use `configure_events` + listener.
9. **Register options** via `set_core_options_v2`; read with `variables_updated()` + `get_variable()`.
10. **Add memory + savestate** if needed (`memory_region`, `serialize_size`/`serialize`/`unserialize`, optional `set_serialization_quirks`).
11. **Add disk/subsystem/VFS** only if your content model demands them.
12. **Add visible diagnostics** for every failure path with `libretro-diagnostics`.
13. **Export** with `libretro::export_core!(MyCore::default());`.
14. **Validate** — `cargo test --workspace`, `cargo build --release`, then load in RetroArch and run through the [§16 checklist](#16-validation-publishing-and-the-is-it-correct-checklist).


## Engine integration notes (plan 0036)

The engine pins wrapper revision `edf0d6a099b18c317a18c4bb094ea1e0ab2b83b7`,
which preserves default framebuffer zero as `Some(0)` instead of conflating it
with an unavailable callback. Query the framebuffer every frame.

Hardware negotiation belongs in `load_game` (vendored `libretro.h`'s
`RETRO_ENVIRONMENT_SET_HW_RENDER` contract). Initialize GPU objects in
`hw_context_reset`, delete only during valid-context cleanup, and abandon old
names when reset occurs without destroy. The engine delegates execution to
`engine-glow`, supporting GL 2.1 compatibility and GLES2/GLES3; core-profile GL
is outside this baseline.

The wrapper's `Core: Send` bound is retained. Engine game/render/audio state is
owner-thread TLS behind a Send proxy; wrong-thread stateful callbacks are
rejected. This runtime uses std filesystem streams and OS decoding threads,
not frontend VFS. `.rge` marker parent or `system_directory/retro-game-engine`
defines its asset root. `engine-audio` supplies resident/streamed audio
and the host submits stereo PCM at 60 Hz with fractional sample accounting.
These are implementation contracts under review, not claims of universal
frontend or architecture runtime validation.
