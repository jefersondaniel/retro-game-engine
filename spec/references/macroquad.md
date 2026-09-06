# macroquad / miniquad / quad-snd — Internals Reference

> A deep technical reference distilled from reading the upstream sources of
> [`macroquad`](https://github.com/not-fl3/macroquad),
> [`miniquad`](https://github.com/not-fl3/miniquad), and
> [`quad-snd`](https://github.com/not-fl3/quad-snd).
> Intended as a navigable map for engineers building a similar
> portable engine targeting desktop (Linux/Windows/macOS), mobile (Android/iOS),
> and WebAssembly. Every concrete claim is anchored to an upstream `file:line`
> citation so a future reader can jump straight to the source.

---

## Table of Contents

1. [Stack overview](#1-stack-overview)
2. [Repo maps](#2-repo-maps)
3. [Miniquad: platform / windowing layer](#3-miniquad-platform--windowing-layer)
    - [3.1 Desktop backends](#31-desktop-backends-x11-wayland-windows-macos)
    - [3.2 Mobile backends (Android / iOS)](#32-mobile-backends-android--ios)
    - [3.3 WebAssembly backend](#33-webassembly-backend)
    - [3.4 EventHandler trait + Request channel](#34-eventhandler-trait--request-channel)
4. [Miniquad: graphics abstraction](#4-miniquad-graphics-abstraction)
5. [Macroquad: core engine](#5-macroquad-core-engine)
    - [5.1 Global Context + single-thread invariant](#51-global-context--single-thread-invariant)
    - [5.2 Stage adapter & frame loop](#52-stage-adapter--frame-loop)
    - [5.3 `#[macroquad::main]` proc macro](#53-macroquadmain-proc-macro)
    - [5.4 `next_frame().await` and the manual executor](#54-next_frameawait-and-the-manual-executor)
    - [5.5 Coroutines](#55-coroutines)
6. [Macroquad: 2D rendering layer](#6-macroquad-2d-rendering-layer)
7. [**Audio (in depth)**](#7-audio-in-depth)
8. [**Input (in depth)**](#8-input-in-depth)
9. [**Assets / file loading (in depth)**](#9-assets--file-loading-in-depth)
10. [UI, scene system, math, telemetry](#10-ui-scene-system-math-telemetry)
11. [Cross-cutting portability lessons](#11-cross-cutting-portability-lessons)
12. [Building a similar engine — recipe](#12-building-a-similar-engine--recipe)
13. [Known gaps & pitfalls in the upstream stack](#13-known-gaps--pitfalls-in-the-upstream-stack)
14. [Reference index](#14-reference-index)

---

## 1. Stack overview

```
┌─────────────────────────────────────────────────────────────────┐
│  user game code (async fn main)                                 │
├─────────────────────────────────────────────────────────────────┤
│  macroquad         — Context (singleton), 2D batching,          │
│                       texture/material/camera/text/UI/coroutines │
│   ├─ quad-snd      — audio (feature-gated, optional)            │
│   ├─ quad-rand     — RNG                                         │
│   ├─ fontdue       — TTF glyph rasterization                     │
│   ├─ image         — PNG/TGA/JPG decode                          │
│   └─ glam          — math (Vec2/Vec3/Mat4 …)                     │
├─────────────────────────────────────────────────────────────────┤
│  miniquad          — single trait `EventHandler`,                │
│                       window/input/GL-context per platform,      │
│                       `RenderingBackend` trait over GL/GLES/     │
│                       WebGL/Metal                                │
├─────────────────────────────────────────────────────────────────┤
│ Platform: X11 / Wayland / Win32 / Cocoa / NativeActivity+JNI /   │
│           UIKit+EAGL/MTKView / wasm32 + JS glue                  │
└─────────────────────────────────────────────────────────────────┘
```

Two key invariants permeate the entire stack:

- **Single-threaded by construction.** Macroquad's `Context` is a thread-local
  mutable static; `thread_assert::same_thread()` panics on any cross-thread
  access ([`macroquad/src/lib.rs`](https://github.com/not-fl3/macroquad/blob/master/src/lib.rs)
  L167–175, L485, L497–501).
- **No standard async runtime.** `next_frame().await` is a hand-rolled
  two-poll future driven by miniquad's per-frame `draw` callback; the waker
  *panics* if anyone tries to wake from outside the frame loop
  ([`macroquad/src/exec.rs`](https://github.com/not-fl3/macroquad/blob/master/src/exec.rs) L10–28, L47–66).

These two choices ripple through every subsystem and are the foundation of
the API ergonomics (no `Send`/`Sync` bounds, no `Mutex`, no `tokio`).

---

## 2. Repo maps

### 2.1 `miniquad/` (≈ 26 KLoC)

```
src/
├── lib.rs               public re-exports, native_display global
├── conf.rs              Conf{window, platform, sample_count …}
├── event.rs             EventHandler trait, KeyCode/MouseButton/TouchPhase/KeyMods
├── fs.rs                load_file with per-target dispatch
├── log.rs, default_icon.rs
├── graphics.rs          RenderingBackend trait, all resource handles
├── graphics/
│   ├── gl.rs            ≈1.8 KLoC — OpenGL/GLES/WebGL backend
│   └── metal.rs         ≈1.3 KLoC — Metal backend (Apple)
└── native/
    ├── module.rs        dlopen/LoadLibrary symbol loader
    ├── gl.rs            raw GL bindings (≈665 lines)
    ├── egl.rs           EGL context loader (Android + Linux/EGL)
    ├── linux_x11.rs     X11 backend
    ├── linux_x11/       glx.rs, keycodes.rs, libx11.rs, xi_input.rs …
    ├── linux_wayland.rs Wayland backend
    ├── linux_wayland/   xkb, viewporter, decoration, key_repeat
    ├── windows.rs       Win32 backend
    ├── windows/         wgl.rs, keycodes.rs
    ├── macos.rs         Cocoa backend (NSWindow/NSOpenGLContext/CAMetalLayer)
    ├── apple/           shared Cocoa helpers, msg_send! macros
    ├── ios.rs           UIApplicationMain / GLKView / MTKView
    ├── android.rs       NativeActivity-style + render thread (≈730 lines)
    └── wasm.rs          WASM entry + frame()
        wasm/webgl.rs    WebGL bindings (≈993 lines)
        wasm/keycodes.rs
java/                    MainActivity.java, QuadSurface.java, QuadNative.java
js/                      gl.js — WebGL bindings, fetch glue, UTF-8 helpers
```

### 2.2 `macroquad/` (≈ 22 KLoC)

```
src/
├── lib.rs               Stage, Context, Window::new, EventHandler impl     (≈980)
├── exec.rs              FrameFuture, FileLoadingFuture, resume()           (≈76)
├── window.rs            next_frame(), screen_width, request_new_screen…    (≈140)
├── quad_gl.rs           QuadGl batcher, PipelinesStorage, GlPipeline       (≈1130)
├── texture.rs           Texture2D, Image, batcher / atlas                  (≈970)
├── material.rs          Material/GlPipeline wrapper                        (≈265)
├── camera.rs            Camera2D/3D, set_camera, push_camera_state         (≈335)
├── shapes.rs            draw_line/circle/rectangle/poly/triangle            (≈420)
├── color.rs             Color, hsl<->rgb, named colors                     (≈270)
├── text.rs              Font, fontdue rasterization, draw_text             (≈652)
├── text/atlas.rs        dynamic glyph atlas with row-pack and grow         (≈190)
├── models.rs            Mesh, draw_mesh, draw_cube/sphere…                 (≈730)
├── input.rs             public input query API                             (≈252)
├── audio.rs             Sound, PlaySoundParams, load_sound, play_sound     (≈158)
├── file.rs              load_file/load_string, set_pc_assets_folder        (≈76)
├── math/                rect.rs, circle.rs
├── ui.rs + ui/          immediate-mode UI, widgets/, style                 (≈3.9 KLoC)
├── telemetry.rs         ZoneGuard, GPU queries                             (≈377)
├── time.rs              get_time/frame_time/fps                             (≈39)
└── experimental/
    ├── coroutines.rs    start_coroutine, wait_seconds, GenerationalStorage (≈10.6 KLoC incl. tests)
    ├── scene.rs         type-erased ECS-lite with generational nodes
    ├── animation.rs, state_machine.rs
macroquad_macro/         #[macroquad::main] proc macro                     (≈340)
particles/, profiler/, tiled/, physics-platformer/ — companion crates
```

### 2.3 `quad-snd/` (audio, optional)

```
src/
├── lib.rs                AudioContext, Sound, PlaySoundParams trait surface
├── mixer.rs              Mixer, SoundState, MixerControl (lock-free MPSC)
├── alsa_snd.rs           Linux: ALSA → "default" / "pipewire"
├── coreaudio_snd.rs      macOS/iOS: AudioQueue callback
├── wasapi_snd.rs         Windows: WASAPI event-driven
├── opensles_snd.rs       Android: OpenSL ES via `audir-sles`
└── web_snd.rs            WASM: extern "C" calls into JS Web Audio glue
```

---

## 3. Miniquad: platform / windowing layer

Miniquad provides exactly one trait users implement —
[`EventHandler`](https://github.com/not-fl3/miniquad/blob/master/src/event.rs#L164)
— and one entry point per platform that instantiates a window + GL context,
runs an event loop, and dispatches callbacks. Despite radically different host
APIs (X11/XEvent, Wayland/wl_display, Win32/HWND, Cocoa/NSRunLoop,
NativeActivity+JNI, UIKit, requestAnimationFrame) the user sees a single
uniform interface.

### 3.1 Desktop backends (X11, Wayland, Windows, macOS)

#### Dynamic loading of system libraries (`module.rs`)

Miniquad *does not* link against X11, Wayland, GL, or OpenGL ES at build
time. Instead, `src/native/module.rs` (L16–52, L66–72) wraps `dlopen`/
`dlsym` on POSIX and `LoadLibraryA`/`GetProcAddress` on Windows, with the
typical chain `libGL.so` → `libGL.so.1` → EGL fallback
(see `src/native/linux_x11/glx.rs:131–152`). The user binary therefore
ships without hard dependencies, can run on minimal Linux containers, and
can fall back gracefully between GLX and EGL.

#### X11 (`src/native/linux_x11.rs`)

- Window: `XCreateWindow` (via `libx11.rs`) with `ExposureMask |
  StructureNotifyMask | InputMask`, deferred show until after GL context creation (L443–473).
- GL context: prefers `GLX_ARB_create_context` (`glx.rs:299–322`); requests
  OpenGL 2.1 compatibility profile. Vsync via `GLX_SWAP_INTERVAL_EXT/MESA`
  (L464–469). If GLX unusable, EGL fallback at L539–643 (`eglCreateContext`
  with `EGL_CONTEXT_CLIENT_VERSION=2`).
- Event loop: `XNextEvent` for blocking, `XPending` for polling
  (L499–528). The `+1`-pending trick forces a block on empty queue when
  `Conf.platform.blocking_event_loop` is true. Detectable auto-repeat
  enabled with `XkbSetDetectableAutoRepeat(true)` (L677), and repeated key
  events are tracked in `repeated_keycodes[256]` (L49) so `is_key_pressed`
  fires only on first transition.
- Input: keycodes via `XGetKeyboardMapping` → keysym lookup table
  (`linux_x11/keycodes.rs` L10–145); modifiers from `XKeyEvent.state`
  (`translate_mod`). Wheel synthesized from buttons 4–7. Raw mouse motion via
  XInput2 (`xi_input.rs`, L242–246). DnD via XDND protocol (L169–226).
- Quit: WM_PROTOCOLS/WM_DELETE_WINDOW (L169–175).

#### Wayland (`src/native/linux_wayland.rs`)

- Uses EGL exclusively (no GLX); `wl_egl_window` native handle.
- Event loop is fundamentally different: `poll()` on
  `[wl_display_fd, timerfd_for_key_repeat]` (L74–122). Compositor does **not**
  deliver key-repeat events, so miniquad synthesizes them off a timerfd.
- Keymap via libxkbcommon: `xkb_state_key_get_one_sym` for the keysym,
  `xkb_state_key_get_utf32` for text. Modifiers come from xkb state, not
  bitfields.
- Pointer coords are wl_fixed_t (24.8 fixed point); converted with
  `wl_fixed_to_double()` (L27–29). Touch via `wl_touch` (multi-touch
  built in, ID = touch slot).

#### Windows (`src/native/windows.rs`)

- `CreateWindowExW` with `CS_OWNDC` for stable DC for OpenGL (L900–976).
  Hidden helper window for IME isolation (L978–1027).
- WGL with `wglCreateContextAttribsARB`, pixel-format scoring (`wgl.rs:97–188`),
  `wglSwapIntervalEXT` for vsync.
- Event loop: `GetMessageW` (blocking) vs `PeekMessageW` (polling), at
  L1247–1269.
- Input: WM_KEYDOWN extracts keycode from `HIWORD(lparam) & 0x1FF`
  (L694–700), char from WM_CHAR (L573–583). Modifiers via `GetKeyState`
  (L355–372). Raw input via WM_INPUT for cursor-grabbed mode (L526–556).
- IME (most sophisticated of any backend): WM_IME_COMPOSITION pulls
  `GCS_RESULTSTR` via `ImmGetCompositionStringW` and dispatches each
  composed char (L591–626); `set_ime_position(x,y)` (Request) repositions
  composition+candidate windows via `ImmSetCompositionWindow` /
  `ImmSetCandidateWindow` (L141–167).
- DPI: `GetDpiForMonitor` (L1091–1118) — content scale and window scale
  tracked separately.

#### macOS (`src/native/macos.rs`)

- `NSWindow` via `msg_send!` macros; styled by mask flags; window delegate
  intercepts resize/close/occlusion (L1350–1380).
- `NSOpenGLContext` (or `MTKView` + `MTLDevice` + `MTLCommandQueue` if
  `Conf.platform.apple_gfx_api == Metal`). Context made current after view
  attachment (L1405–1407).
- Custom run loop reimplementation (L1436–1489) of
  `[NSApplication run]` to keep frame pacing under miniquad's control,
  combining `nextEventMatchingMask` with an `NSTimer` in
  `NSEventTrackingRunLoopMode` for repaints during menu/resize tracking. A
  `FramePacer` prevents CPU spinning.
- Input: `keyCode` translation table, modifier-flag bit masks, `flagsChanged:`
  synthesizes per-modifier key_down/key_up (L725–809). Workaround at
  L139–151 to synthesize swallowed key-up events while Cmd is held.
- Mouse: y-coordinate flipped from AppKit's bottom-left convention with
  `transform_mouse_point` (L155–161). Cursor grab via
  `CGAssociateMouseAndMouseCursorPosition(false)` (L51–68).
- DnD: `NSDraggingDestination` protocol (L656–723).

### 3.2 Mobile backends (Android / iOS)

#### Android (`src/native/android.rs`, `java/`)

Android is the most complex backend because it involves a Java/Kotlin
process, JNI, a separate render thread, and a surface lifecycle that can
recreate the EGL surface at any time.

- **Java side** (`java/MainActivity.java`, `QuadSurface.java`, `QuadNative.java`):
  `MainActivity` extends `Activity`, creates a `QuadSurface` (custom
  `SurfaceView`), and `System.loadLibrary(...)`. Static native methods live
  in `quad_native.QuadNative` so the JNI symbol prefix is fixed regardless
  of the app's Java package
  (`Java_quad_1native_QuadNative_methodName`).
- **JNI bootstrap**: `JNI_OnLoad` (L20–27) caches the `JavaVM` globally;
  `Java_quad_1native_QuadNative_activityOnCreate` (L554) calls
  `quad_main()`.
- **Threading**: a dedicated **render thread** is spawned by `run()`
  (L371–525); the main (UI) thread routes input + lifecycle events to it
  via an `mpsc::channel<Message>` (`Message` enum L44–72). The render thread
  never blocks on the UI thread.
- **EGL context** (`src/native/egl.rs`): dynamic load of `libEGL.so`,
  `eglGetDisplay → eglInitialize → eglChooseConfig → eglCreateContext`
  (`EGL_CONTEXT_CLIENT_VERSION=2`) → `eglCreateWindowSurface(ANativeWindow)`.
  ANativeWindow obtained from a Java `Surface` via
  `ANativeWindow_fromSurface` (L547–551).
- **Surface lifecycle**: on `SurfaceDestroyed` the EGL **surface** is released
  but the context is retained; on `SurfaceCreated` a new surface is bound
  to the cached context. The user's `EventHandler::draw()` must handle
  intervening size changes (L185–198, L164).
- **Lifecycle events**: `Resume` / `Pause` / `Destroy` (L565–586) route to
  `window_restored_event`, `window_minimized_event`, `quit_requested_event`
  on the EventHandler (L232–247).
- **Input**: `surfaceOnTouch` (L621–643), `surfaceOnKeyDown`/`Up`
  (L646–665), `surfaceOnCharacter` (L668–676). Touch phase mapping in L626–631.
- **IME**: `show_keyboard(bool)` calls Java's `InputMethodManager.showSoftInput`
  via a JNI macro (L280–286). IME position is documented as “not applicable.”
- **Asset loading** (L699–727): JNI to `Activity.getAssets()`,
  `AAssetManager_open(AASSET_MODE_BUFFER)`, `AAsset_read` into a
  **`libc::malloc`-allocated buffer**. The TODO at L719 acknowledges a
  **memory leak**: the buffer is never freed.
- **JNI environment**: `attach_jni_env` (L316–324) calls
  `AttachCurrentThread` but never `DetachCurrentThread` (L295–315 — known
  bug).

#### iOS (`src/native/ios.rs`)

- App entry: store `(handler_factory, conf)` in a static then call
  `UIApplicationMain` with a custom app delegate class assembled at runtime
  (L848–866).
- App delegate (L491–713): `application:didFinishLaunchingWithOptions:`
  creates the view (GLKView for GLES, MTKView for Metal), initializes
  display, spawns a render thread; `applicationDidBecomeActive:` /
  `applicationWillResignActive:` send `Resume`/`Pause` messages.
- Render thread (L616–684): consumes messages, marshals drawing back to the
  UI thread via `performSelectorOnMainThread:`.
- GLES context: `EAGLContext initWithAPI:3` (GLES3) with GLES2 fallback
  (L399–452). Metal: `MTKView setDevice: MTLCreateSystemDefaultDevice()` (L454–481).
- Drawing delegate is unified for both APIs (L320–388): implements
  `glkView:drawInRect:` and `drawInMTKView:` and forwards to
  `event_handler.update()` + `.draw()`.
- Touch: enumerate `[event allTouches]`, use `UITouch *` pointer as stable
  touch ID, multiply by `UIScreen.scale` if `high_dpi` (L139–174).
- Keyboard: **hidden `UITextField`** trick (L535–558, L725–776). Its
  `shouldChangeCharactersInRange:replacementString:` delegate intercepts
  text changes; empty replacement → synthesize Backspace key events; Enter
  → KeyCode::Enter; otherwise dispatch each character via `char_event`.
- Asset loading (L806–841): split path into resource+extension, call
  `NSBundle.mainBundle.pathForResource:ofType:`, then
  `NSData.dataWithContentsOfFile:`.

### 3.3 WebAssembly backend

#### Rust side (`src/native/wasm.rs`, `src/native/wasm/webgl.rs`)

- `run()` (L52–100): calls `init_webgl(version)`, `setup_canvas_size`,
  stores the boxed event handler in a thread-local `EVENT_HANDLER` RefCell
  (L28–38), then calls `run_animation_loop` — an `extern "C"` function
  implemented in JS that drives `requestAnimationFrame`.
- The Rust `frame()` (L222–242) is called per frame from JS; it invokes
  `update()` + `draw()`.
- Every input event is a `#[no_mangle]` extern called from JS:
  `mouse_down/up`, `mouse_move`, `mouse_wheel`, `key_down/up`, `key_press`
  (for char), `touch`, `resize`, `focus`, `on_file_dropped_*`
  (L244–352).
- `webgl.rs` declares **types and constants only**; the actual GL
  functions are *resolved at link time* against `js/gl.js`.

#### JS glue (`js/gl.js`)

- `init_webgl(version)`: requests `"webgl"` (with extension polyfills for
  VAO / instancing / timer queries) or `"webgl2"` directly.
- UTF-8 helpers (`UTF8ToString`, `stringToUTF8`) and pointer-to-typed-array
  views (`getArray`) implement the WASM-↔-JS boundary manually (no
  `wasm-bindgen`).
- File I/O glue (`fs_load_file`, `fs_get_buffer_size`, `fs_take_buffer`):
  JS does `fetch(url)`, stores the resulting `ArrayBuffer` in a
  JS-side `Map<file_id, ArrayBuffer>`, and calls back into WASM
  `file_loaded(file_id)`.
- Clipboard: JS writes the paste contents into WASM linear memory and
  invokes `on_clipboard_paste(ptr, len)` (Rust side at L196–219).

### 3.4 EventHandler trait + Request channel

The user-facing entry point is the
[`EventHandler` trait](https://github.com/not-fl3/miniquad/blob/master/src/event.rs#L164):

```rust
pub trait EventHandler {
    fn update(&mut self);
    fn draw(&mut self);
    fn resize_event(&mut self, _w: f32, _h: f32) {}
    fn mouse_motion_event(&mut self, _x: f32, _y: f32) {}
    fn mouse_wheel_event(&mut self, _x: f32, _y: f32) {}
    fn mouse_button_down_event(&mut self, _b: MouseButton, _x: f32, _y: f32) {}
    fn mouse_button_up_event(&mut self,   _b: MouseButton, _x: f32, _y: f32) {}
    fn raw_mouse_motion(&mut self, _dx: f32, _dy: f32) {}
    fn key_down_event(&mut self, _k: KeyCode, _m: KeyMods, _repeat: bool) {}
    fn key_up_event(&mut self,   _k: KeyCode, _m: KeyMods) {}
    fn char_event(&mut self, _ch: char, _m: KeyMods, _repeat: bool) {}
    fn touch_event(&mut self, _phase: TouchPhase, _id: u64, _x: f32, _y: f32) {}
    fn files_dropped_event(&mut self) {}
    fn window_restored_event(&mut self) {}
    fn window_minimized_event(&mut self) {}
    fn quit_requested_event(&mut self) {}
}
```

User code only goes *one way* through this trait. Going the *other way*
(turn fullscreen on, show the soft keyboard, set IME position, schedule a
repaint) uses the `Request` enum and a per-thread channel:

```rust
// src/native.rs:69–81
pub enum Request {
    ScheduleUpdate,
    SetCursorGrab(bool),
    ShowMouse(bool),
    SetMouseCursor(CursorIcon),
    SetWindowSize { new_width: u32, new_height: u32 },
    SetWindowPosition { new_x: u32, new_y: u32 },
    SetFullscreen(bool),
    ShowKeyboard(bool),
    SetImePosition { x: i32, y: i32 },
    SetImeEnabled(bool),
}
```

On desktop a global `mpsc::Sender<Request>` (`src/native.rs:22`) lets user
code post a request from anywhere; the platform thread drains the channel
once per frame (X11 L500–502, Windows L1248–1250, macOS L1467–1469). On
Android the sender is a `Box<dyn Fn(Request) + Send>` because of JNI
threading constraints.

This “events down, requests up” design keeps all mutable window state on
the platform thread without any locks.

---

## 4. Miniquad: graphics abstraction

The graphics layer is the single trait
[`RenderingBackend`](https://github.com/not-fl3/miniquad/blob/master/src/graphics.rs#L1100)
implemented by `GlContext` (graphics/gl.rs ≈1.8 KLoC) and `MetalContext`
(graphics/metal.rs ≈1.3 KLoC). Resources are opaque newtype handles:

```rust
pub struct ShaderId(usize);
pub struct BufferId(usize);
pub struct Pipeline(usize);
pub struct RenderPass(usize);
pub struct TextureId(TextureIdInner);

pub enum RawId {
    OpenGl(GLuint),
    #[cfg(target_vendor = "apple")] Metal(*mut objc::runtime::Object),
}
```

Internally each backend stores resources in a `ResourceManager<T>`
(graphics/gl.rs `GlContext`). The IDs are *not* generational — deletion
just removes the entry; use-after-free is a programmer error. This is a
deliberate ergonomic trade.

### 4.1 Shaders

`ShaderSource` is **not** cross-compiled — the user passes per-backend
sources and switches on `ctx.info().backend`:

```rust
pub enum ShaderSource<'a> {
    Glsl { vertex: &'a str, fragment: &'a str },
    Msl  { program: &'a str },
}
```

Sample usage:
```rust
let shader = ctx.new_shader(
    match ctx.info().backend {
        Backend::OpenGl => ShaderSource::Glsl { vertex: VS, fragment: FS },
        Backend::Metal  => ShaderSource::Msl  { program: METAL_SRC },
    },
    shader_meta(),
)?;
```

Uniforms are declared up front via `ShaderMeta { uniforms: UniformBlockLayout, images: Vec<String> }`
(graphics.rs:89–93). On shader creation, GL uniform locations are queried
once and cached
([`graphics/gl.rs` L628–636](https://github.com/not-fl3/miniquad/blob/master/src/graphics/gl.rs#L628)),
and `apply_uniforms` interprets a flat byte buffer per declared type
(L1543–1595).

GL version negotiation lives in `gl_info()`
([gl.rs L820–882](https://github.com/not-fl3/miniquad/blob/master/src/graphics/gl.rs#L820))
which parses `glGetString(GL_VERSION)` to classify GL2 / GL3.x / GLES2 /
GLES3 / WebGL1 / WebGL2 and reports `GlslSupport { v100, v100_ext, v300es,
v130, v150, v330 }`. `Features { instancing, resolve_attachments }` is
auto-disabled on GL2 and WebGL1 (L833–836). The user reads
`ctx.info()` to gate feature use.

### 4.2 Pipelines and state

`PipelineParams` bundles every piece of rasterization state — cull,
front-face order, depth test/write, depth bias, color/alpha blend, stencil
state (front+back separately), color mask, primitive type. `apply_pipeline`
(gl.rs L1295–1338) calls only the GL state functions that differ from
the cached state.

### 4.3 Buffers, vertex layout, instancing

```rust
pub struct BufferLayout {
    pub stride: i32,
    pub step_func: VertexStep,   // PerVertex | PerInstance
    pub step_rate: i32,
}
pub struct VertexAttribute {
    pub name: &'static str,
    pub format: VertexFormat,    // Float1..Float4, Int1..Int4, Byte4, Mat4, …
    pub buffer_index: usize,
    pub gl_pass_as_float: bool,
}
```

`apply_bindings` (gl.rs L1446–1541) sets up `glVertexAttribPointer` /
`glVertexAttribIPointer` per attribute, plus `glVertexAttribDivisor` for
instancing (feature-gated).

### 4.4 Textures and render targets

Supported `TextureFormat`: `RGB8`, `RGBA8`, `RGBA16F`, `Depth`, `Depth32`,
`Alpha`. The mapping to `(internal, format, type)` differs on web vs
desktop for `Alpha` (gl.rs L91–105). Render targets can be backed by a
`Texture` or a multi-sample `Renderbuffer`; MSAA resolve is implemented as
a separate FBO blitted at `end_render_pass` (gl.rs L1682–1718).

### 4.5 Draw-call path

```
begin_default_pass(action)     // or begin_pass(Some(rp), action)
apply_pipeline(&pipeline)
apply_bindings(&bindings)      // textures + vbuf + ibuf
apply_uniforms(uniforms)
draw(base, num_elements, num_instances)
…
end_render_pass()
commit_frame()
```

A `GlCache` (in `GlContext`) tracks the currently bound buffer/texture/state
and elides redundant calls.

---

## 5. Macroquad: core engine

### 5.1 Global `Context` + single-thread invariant

The struct lives at
[`macroquad/src/lib.rs` L177–234](https://github.com/not-fl3/macroquad/blob/master/src/lib.rs#L177)
and holds every piece of mutable engine state: window size, key/mouse/touch
sets, mouse position, the `QuadGl` batcher, the `UiContext`, the
`CoroutinesContext`, the boxed `RenderingBackend` (`quad_context`), the
`FontsStorage`, dropped files, frame timing, and the `AudioContext`. The
singleton is just:

```rust
#[no_mangle] static mut CONTEXT: Option<Context> = None;   // L485
fn get_context() -> &'static mut Context {                  // L497
    thread_assert::same_thread();
    unsafe { CONTEXT.as_mut().unwrap() }
}
```

`thread_assert::same_thread()` records the thread ID at engine init
(L167–175) and panics on any cross-thread call. There is **no `Mutex`,
no `RwLock`, no atomics** for engine state. The cost is hard
single-threading; the benefit is no `Send`/`Sync` bounds on user code,
which makes the API enormously friendlier than e.g. bevy or wgpu.

### 5.2 Stage adapter & frame loop

Macroquad implements miniquad's `EventHandler` exactly once, via
[`Stage`](https://github.com/not-fl3/macroquad/blob/master/src/lib.rs#L513):

```rust
struct Stage { main_future: Pin<Box<dyn Future<Output = ()>>> }
```

Per frame, `EventHandler::draw` (L758–817):

1. `get_context().begin_frame()` — clear screen, reset per-frame state.
2. `exec::resume(&mut self.main_future)` — poll the user's async main
   once.
3. `get_context().coroutines_context.update()` — poll all spawned coroutines once.
4. `get_context().end_frame()` — flush batched draw calls; clear
   edge-triggered input sets (`keys_pressed`, `keys_released`,
   `mouse_pressed`, `mouse_released`, `mouse_wheel`); transition touches
   `Started/Moved → Stationary`; remove `Ended/Cancelled` touches; update
   `last_mouse_position`.
5. `frame_time = date::now() - last_frame_time; last_frame_time = now()`.

Input event methods (mouse_button_down_event, key_down_event, …) just
mutate the `Context` sets and also push the raw event into
`Context.input_events: Vec<Vec<MiniquadInputEvent>>` so external UI
subscribers can replay them (see §8.10).

### 5.3 `#[macroquad::main]` proc macro

[`macroquad_macro/src/lib.rs` L34–162](https://github.com/not-fl3/macroquad/blob/master/macroquad_macro/src/lib.rs#L34)
rewrites:

```rust
#[macroquad::main("Hello")]
async fn main() { … }
```

into roughly:

```rust
async fn amain() { … }
fn main() { macroquad::Window::new("Hello", amain()); }
```

If the original returns `Result<(), E>`, it wraps the call to log the error.
A `#[macroquad(crate_rename = "mq")]` attribute is supported for re-exports.

### 5.4 `next_frame().await` and the manual executor

[`exec.rs` L10–28](https://github.com/not-fl3/macroquad/blob/master/src/exec.rs#L10):

```rust
#[derive(Default)] pub struct FrameFuture { done: bool }
impl Future for FrameFuture {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _: &mut Context) -> Poll<()> {
        if self.done { Poll::Ready(()) }
        else { self.done = true; Poll::Pending }
    }
}
```

`exec::resume` (L69–76) drives polling with a hand-built waker (L47–66)
whose `wake` function **panics** if called. Therefore the only legal way
to wait for something across a frame is `next_frame().await` (or
`wait_seconds` inside a coroutine). No tokio, no async-std, no thread-pool
executors — and no compatibility with futures that wake from a
background thread.

### 5.5 Coroutines

(`src/experimental/coroutines.rs`) Coroutines exist because the *single*
user main-future is polled exactly once per frame; if you need fire-and-
forget tasks (animations, AI ticks, “wait 2 seconds then”), you spawn them
into the `CoroutinesContext`:

```rust
let h = start_coroutine(async move {
    wait_seconds(0.5).await;
    play_sound_once(&boom);
});
```

Each coroutine future is boxed (`Pin<Box<dyn Future<Output = Box<dyn Any>>>>`),
stored in a `GenerationalStorage<CoroutineState>` (coroutines.rs:56–80), and
polled in the `coroutines_context.update()` step every frame. `wait_seconds`
is a custom `TimerDelayFuture` that decrements `active_coroutine_delta`
on each poll (coroutines.rs:236–263).

Pitfalls:
- `GenerationalStorage` *recycles* IDs — a stale `Coroutine<T>` handle may
  resolve to a different coroutine.
- Coroutines are not polled the frame they are created; they start on the
  next `draw`.

---

## 6. Macroquad: 2D rendering layer

### 6.1 `QuadGl` batcher (`src/quad_gl.rs`)

Central object. Owns:

- `draw_calls: Vec<DrawCall>` (L558) — one per batch.
- `batch_vertex_buffer: Vec<Vertex>`, `batch_index_buffer: Vec<u16>`
  (L568–569) — growable buffers spanning all batches.
- `PipelinesStorage` (L556) — up to 32 pipelines.
- State: current texture, clip rect, viewport, depth-test flag,
  `model_stack: Vec<Mat4>`, current pipeline, current render pass.

**Batch breaks** (L898–909) on any of: texture change, pipeline change,
draw-mode change, clip/viewport change, model-matrix change, render-pass
change, batch capacity exhausted, manual `set_uniform`, or telemetry
capture flag change.

The vertex format (L486–489) is `Float3 position + Float2 texcoord +
Byte4 color0 + Float4 normal` (the normal slot is free for user data; the
default shader ignores it and normalizes `color0 / 255.0`).

Default pipelines (L375–443): triangles / lines × depth-test on/off, all
using standard alpha blending `Add(SrcAlpha, 1-SrcAlpha)`.

`draw()` (L679–803) iterates `draw_calls`, uploads slices of
`batch_vertex_buffer`/`batch_index_buffer` into per-call miniquad
buffers, sets viewport+scissor+uniforms (`Projection`, `Model`, `_Time`)
and emits `ctx.draw(0, dc.indices_count, 1)`.

### 6.2 Texture & atlas (`src/texture.rs`, `src/text/atlas.rs`)

`Texture2D` (L640–660) wraps a `TextureHandle` which is one of
`Managed(Arc<TextureSlotGuarded>)`, `ManagedWeak(TextureSlotId)`, or
`Unmanaged(miniquad::TextureId)`. The `Drop` impl of `TextureSlotGuarded`
schedules removal via `ctx.textures.schedule_removed()`, processed by
`garbage_collect()`.

`build_textures_atlas()` (texture.rs:936–949) drains the `unbatched`
queue, rasterizes each into the **shared atlas** (`text/atlas.rs`) used
by glyphs too. The atlas (atlas.rs:15–28) is a 512×512 grow-by-doubling
row-pack with a 2-pixel gap; when a sprite no longer fits it doubles
dimensions and re-caches everything (atlas.rs:144–167).

### 6.3 Materials (`src/material.rs`, `src/quad_gl.rs:287–371`)

`Material(Arc<GlPipelineGuarded>)` wraps a compiled miniquad pipeline +
declared uniform layout + named texture slots. `set_uniform<T>` packs by
type size (16-byte or 64-byte chunk) into a `Vec<u8>`; `set_texture`
swaps a `BTreeMap<String, TextureId>` entry. Reserved names: `Texture`,
`_ScreenTexture`, and the engine uniforms `Projection`, `Model`, `_Time`
(L1110–1116).

### 6.4 Camera (`src/camera.rs`)

`Camera2D { rotation, zoom, target, offset, render_target }` composes
`projection = T(offset) · (S(zoom.x, ±zoom.y) · R(rotation)) · T(-target)`
(L77–105). Y is flipped when rendering to screen, preserved when
rendering to an off-screen render target. `Camera3D` uses
`Mat4::perspective_rh_gl` / `orthographic_rh_gl`. `set_camera` flushes
pending draws before switching (L279–292). World↔screen helpers at
L125, L153.

### 6.5 Shapes / text / models

- Shapes (`src/shapes.rs`) tessellate on the fly: rectangles 4 verts/6
  idx, lines extrude perpendicular into a 4-vert quad, polygons use a
  centre-fan tessellation, circles `draw_poly(…, 20, r, …)`.
- Text (`src/text.rs`) uses
  [`fontdue`](https://crates.io/crates/fontdue) for glyph rasterization;
  glyphs lazily cached in the atlas keyed by `(char, u16 size)`
  (text.rs:98–134). `load_ttf_font_from_bytes` pre-caches ASCII at size 15
  (text.rs:287–300).
- Models (`src/models.rs`) include a `Mesh` struct and `draw_mesh`, plus
  parametric 3D primitives (cube, sphere, cylinder). **There is no
  built-in OBJ/glTF loader** in the macroquad crate itself.

### 6.6 Math (`src/math/`)

Macroquad re-exports
[`glam`](https://crates.io/crates/glam) (`Vec2`, `Vec3`, `Mat4`, `Quat`, …)
and adds tiny domain types: `Rect { x, y, w, h }` and `Circle { x, y, r }`
with `contains`, `overlaps`, `intersect`, `combine_with`, etc.

---

## 7. Audio (in depth)

Audio is feature-gated behind macroquad's `audio` Cargo feature
([`Cargo.toml` L15](https://github.com/not-fl3/macroquad/blob/master/Cargo.toml#L15));
with the feature off, `audio.rs` provides a dummy implementation that
warns and no-ops. The real backend is
[`quad-snd`](https://github.com/not-fl3/quad-snd), structurally chosen per
platform via `#[path = …]` in `quad-snd/src/lib.rs`:

| Target | File | OS API |
|--------|------|--------|
| Linux/*BSD | `alsa_snd.rs` | ALSA (`default` then `pipewire`) |
| macOS / iOS | `coreaudio_snd.rs` | AudioToolbox `AudioQueue` |
| Windows | `wasapi_snd.rs` | WASAPI (event-driven) |
| Android | `opensles_snd.rs` | OpenSL ES (via [`audir-sles`](https://crates.io/crates/audir-sles)) |
| WebAssembly | `web_snd.rs` | Web Audio API via `extern "C"` to JS |

### 7.1 Public macroquad API surface (`src/audio.rs`)

```rust
pub struct AudioContext { native_ctx: QuadSndContext }   // L65–85
impl AudioContext {
    pub fn new() -> Self;                                 // L67–71
    #[cfg(target_os = "android")] pub fn pause(&mut self);  // L76–79
    #[cfg(target_os = "android")] pub fn resume(&mut self); // L81–84
}

#[derive(Clone)] pub struct Sound(Arc<QuadSndSoundGuarded>);
struct QuadSndSoundGuarded(QuadSndSound);                 // L87–95
impl Drop for QuadSndSoundGuarded {                       // L89–94
    fn drop(&mut self) {
        let ctx = &get_context().audio_context;
        self.0.delete(&ctx.native_ctx);                   // pushes Delete to mixer
    }
}

pub async fn load_sound(path: &str) -> Result<Sound, Error>;  // L109–113
pub async fn load_sound_from_bytes(data: &[u8]) -> Result<Sound, Error>;  // L118–131
pub fn play_sound_once(sound: &Sound);                    // L133–143
pub fn play_sound(sound: &Sound, params: PlaySoundParams); // L145–148
pub fn stop_sound(sound: &Sound);                         // L150–153
pub fn set_sound_volume(sound: &Sound, volume: f32);      // L155–158
```

`PlaySoundParams { looped: bool, volume: f32 }` is re-exported from
quad-snd. The `Sound` clones cheaply (`Arc`); when the last clone drops,
the mixer entry is freed automatically.

### 7.2 Lifecycle wiring

`AudioContext` is created when the macroquad `Context` is constructed
(`lib.rs` L355–358). On Android, macroquad's `Stage` implementation
forwards miniquad's lifecycle callbacks:

- `window_minimized_event` → `audio_context.pause()`  (lib.rs L842 / 849)
- `window_restored_event` → `audio_context.resume()`  (lib.rs L825)

These map to OpenSL ES `device.pause()` / `device.start()` on Android via
`opensles_snd.rs` (L388–393).

### 7.3 quad-snd mixer architecture

All non-web backends share a single `Mixer` (`quad-snd/src/mixer.rs`)
with **pull-based** callback semantics:

```rust
pub struct Mixer {                                  // L45–49
    rx: mpsc::Receiver<AudioMessage>,
    sounds: HashMap<u32, Arc<[f32]>>,               // decoded PCM, normalized to 44.1kHz stereo f32
    mixer_state: Vec<SoundState>,                   // active playback instances
}
pub struct SoundState {                             // L18–43
    sound_id: u32, play_id: u32,
    sample: usize, data: Arc<[f32]>,
    looped: bool, volume: f32,
}
```

`fill_audio_buffer(buffer, frames)` (L152–241) is called by every backend
when more samples are needed:

```rust
// 1) drain control messages
while let Ok(msg) = self.rx.try_recv() {
    match msg {
        AudioMessage::AddSound(id, data) => { self.sounds.insert(id, data); }
        AudioMessage::Play(sid, pid, looped, vol) => { /* push SoundState */ }
        AudioMessage::Stop(pid)      => { /* remove by play_id */ }
        AudioMessage::SetVolume(pid, v) => { /* update */ }
        AudioMessage::Delete(sid)    => { /* drop sound + all playbacks */ }
    }
}
// 2) zero buffer
buffer.fill(0.0);
// 3) additive mix all active playbacks with per-instance volume
//    + automatic rewind for looped sounds
```

Communication between the main thread and the audio thread is a
**lock-free `std::sync::mpsc`** plus a sound-id counter. No `Mutex` is
ever held while audio mixes, so there are no audio-thread priority
inversions.

### 7.4 Per-platform backends

| Backend | Sample rate | Channels | Buffer | Threading | Approx latency |
|---------|------------|----------|--------|-----------|----------------|
| ALSA (Linux) | 44.1 kHz | 2 | 4096 frames | dedicated thread, `snd_pcm_wait` | ~93 ms |
| CoreAudio (mac/iOS) | 44.1 kHz | 2 | 2 × 4096 | OS callback thread | ~186 ms |
| WASAPI (Win) | 44.1 kHz | 2 | 4096 | dedicated thread, event-driven | ~93 ms |
| OpenSL ES (Android) | 44.1 kHz | 2 | 3 × 1024 | callback + control thread | ~69 ms |
| Web Audio (WASM) | browser-native | 2 | variable | browser thread (no Rust mixer) | 50–200 ms |

Notable per-backend details:

- **ALSA** (`alsa_snd.rs`): tries device names `"default"` then `"pipewire"`
  (L11–12). Uses `snd_pcm_wait(handle, -1)` (L134) to block until the
  driver has space; the entire mixer runs on a Rust thread.
- **CoreAudio** (`coreaudio_snd.rs`): `AudioQueueNewOutput` (L65–73) with
  2 buffers (L78); the C callback `saudio_coreaudio_callback` (L28–42)
  calls `Mixer::fill_audio_buffer` and re-enqueues.
- **WASAPI** (`wasapi_snd.rs`): `AudioClient::Initialize(...,
  AUDCLNT_STREAMFLAGS_EVENTCALLBACK)` (L131–138) + `WaitForSingleObject`
  on a buffer-end event (L160). 32-bit IEEE float format
  (`KSDATAFORMAT_SUBTYPE_IEEE_FLOAT`).
- **OpenSL ES** (`opensles_snd.rs`): 3-buffer queue of 1024 frames
  (L107–109). A separate control thread handles `Pause`/`Resume`
  `ControlMessage`s (L348–394) — the API macroquad calls from Android.
- **Web** (`web_snd.rs`): the Rust side is just `extern "C"` shims to JS
  (`audio_init`, `audio_add_buffer`, `audio_play_buffer`,
  `audio_source_is_loaded`, `audio_source_set_volume`,
  `audio_source_stop`, `audio_source_delete`,
  `audio_playback_*`); the browser owns decoding (`AudioContext`,
  `decodeAudioData`) and playback (`AudioBufferSourceNode`).

### 7.5 Decoding

`Mixer::load_samples_from_file` (mixer.rs:244–277) detects MP3 headers
(`looks_like_mp3`) if the optional `mp3` feature is on (uses
[`puremp3`](https://crates.io/crates/puremp3)); otherwise it delegates to
[`audrey`](https://crates.io/crates/audrey) which decodes WAV and Ogg
Vorbis. The pipeline:

1. Decode to interleaved `f32` at native sample rate.
2. If mono, duplicate samples to stereo (L270).
3. Nearest-neighbour resample to 44 100 Hz (L279–298).

Nearest-neighbour is fast but introduces aliasing for sources sampled
above 44.1 kHz — fine for SFX, audible on music. Decoding happens at
*load* time on native targets; the browser decodes asynchronously on web.

### 7.6 WebAssembly specifics

On WASM `load_sound_from_bytes` returns before the sound is decoded; the
macroquad wrapper polls `is_loaded()` and yields:

```rust
// audio.rs L118–131
let sound = QuadSndSound::load(&mut ctx.native_ctx, data);
#[cfg(target_arch = "wasm32")]
while sound.is_loaded() == false { next_frame().await; }
Ok(Sound(Arc::new(QuadSndSoundGuarded(sound))))
```

Two browser realities the user must handle:

- **User-gesture requirement**: the browser will refuse to start audio
  until a user gesture; the JS glue is responsible for resuming the
  `AudioContext` on the first click/tap. Macroquad does not do this for
  you on bespoke pages.
- **Decoding is async**: `decodeAudioData` runs off-main-thread; the
  polling loop above is the workaround for not having a real waker.

### 7.7 Limitations

Documented gaps in quad-snd:

- No spatialization (no pan, no 3D listener, no HRTF).
- No pitch / playback-rate control. All sounds play at the fixed 44.1 kHz mix rate.
- No streaming decode — entire file held in memory (`Arc<[f32]>`).
- Resample is nearest-neighbour only.
- No effects (EQ, reverb, filters), no master bus / sends.
- No explicit voice cap; very large `mixer_state` will burn CPU linearly.

### 7.8 Building a similar audio subsystem

Lessons that translate well to a new engine:

1. **One thin trait per OS** (open-stream → callback) wraps the platform
   API; the rest of the engine talks to one shared `Mixer`.
2. **Pull model + MPSC commands**: an OS callback (or one dedicated thread
   per platform) pulls samples; the game pushes commands without taking
   locks. This is exactly what professional audio engines do
   (rodio, kira, miniaudio).
3. **Decode at load time to a canonical f32 stereo format**; trade a bit
   of RAM for predictable, branch-free mixing.
4. **Use a reference-counted `Sound` handle** with a `Drop` that pushes a
   `Delete` message — frees the user from manual lifetime tracking.
5. **Add what quad-snd misses if you need it**: a higher-quality resampler
   (sinc / Lanczos), pitch control (just step the read cursor by a
   non-integer amount), pan/3D (per-channel gains), a streaming decode
   path for music (callback fills small batches as needed), per-bus
   master volume, and a hard voice cap.

---

## 8. Input (in depth)

### 8.1 Public macroquad API (`src/input.rs`)

Keyboard
- `is_key_down(KeyCode) -> bool`  (L122)
- `is_key_pressed(KeyCode) -> bool`  (L115) — *edge*, true only on the
  frame the key transitions down
- `is_key_released(KeyCode) -> bool`  (L129)
- `get_keys_down/pressed/released() -> HashSet<KeyCode>`
- `get_char_pressed() -> Option<char>`  (L143) — pops from a FIFO
- `get_last_key_pressed() -> Option<KeyCode>`

Mouse
- `mouse_position() -> (f32, f32)`  (L51) — DPI-scaled logical pixels
- `mouse_position_local() -> Vec2`  (L61) — normalized to [-1, 1]
- `mouse_delta_position() -> Vec2`  (L68)
- `mouse_wheel() -> (f32, f32)`  (L108) — accumulated this frame
- `is_mouse_button_down/pressed/released(MouseButton)`  (L187–205)
- `set_cursor_grab(bool)`, `show_mouse(bool)`

Touch
- `touches() / touches_local() -> Vec<Touch>`  (L91–106)
- `simulate_mouse_with_touch(bool)`  (L78)

Subscriber / files / quit
- `register_input_subscriber() -> usize`  (L235)
- `repeat_all_miniquad_input<T: EventHandler>(&mut T, usize)`  (L244)
- `get_dropped_files()`, `prevent_quit()`, `is_quit_requested()`

### 8.2 Frame-edge vs. continuous state

The pivotal logic is in `end_frame` (lib.rs L434–456):

```rust
self.mouse_wheel = Vec2::new(0., 0.);   // wheel only counts this frame
self.keys_pressed.clear();              // edge sets cleared
self.keys_released.clear();
self.mouse_pressed.clear();
self.mouse_released.clear();
self.last_mouse_position = Some(mouse_position_local());
for touch in self.touches.values_mut() {
    if matches!(touch.phase, Started | Moved) { touch.phase = Stationary; }
}
self.touches.retain(|_, t| !matches!(t.phase, Ended | Cancelled));
```

`key_down_event` (lib.rs L696–701) adds to *both* `keys_down` and
`keys_pressed` only when `repeat == false`; on repeat events only
`keys_down` is touched. `key_up_event` removes from `keys_down` and adds
to `keys_released` (L722).

`Char` events go to `chars_pressed_queue`, consumed FIFO by
`get_char_pressed()`. There is also a parallel `chars_pressed_ui_queue`
the UI subsystem can drain independently.

### 8.3 `KeyCode` (event.rs L21–145)

Single flat enum with **145 variants** using X11-style codepoints
(0xff09 = Tab, 0xff1b = Escape, 0xffbe..0xffd6 = F1..F25, 0xffb0..0xffbd =
Numpad, 0x0041..0x005a = A..Z, 0x0030..0x0039 = 0..9, 0x0020 = Space, etc.),
plus modifiers (`LeftShift` 0xffe1 / `RightShift` 0xffe2 / `LeftControl` /
…), navigation (`Home`/`End`/`PageUp`/`PageDown`/`Left`/`Right`/`Up`/`Down`),
lock keys (`CapsLock`/`NumLock`/`ScrollLock`), `Menu`, `Pause`,
`PrintScreen`, `Back` (Android), `World1`/`World2` (non-ANSI), `Unknown`.

### 8.4 Per-platform keyboard translation

| Backend | Code path |
|---------|-----------|
| **X11** | scancode → `XGetKeyboardMapping` → keysym → table (`linux_x11/keycodes.rs` L10–145); char via `XLookupString` + `xkb_keysym_to_utf32` (L172). `XkbSetDetectableAutoRepeat(true)` (linux_x11.rs L677) + `repeated_keycodes[256]` to dedupe. |
| **Wayland** | xkbcommon: `xkb_state_key_get_one_sym` + `xkb_state_key_get_utf32`; modifiers from xkb state (not bitfield). Key-repeat synthesized off a `timerfd`. |
| **Windows** | `WM_KEYDOWN` → `HIWORD(lparam) & 0x1FF` → `windows/keycodes.rs::translate_keycode` (L694–700); separate `WM_CHAR` → `char_event`. Modifiers via `GetKeyState`. |
| **macOS** | `NSEvent.keyCode` → table + `NSEvent.characters` first char; modifier bits from `modifierFlags`, `flagsChanged:` synthesizes per-modifier key_down/up (L725–809); workaround for Cmd-swallowed key-up events (L139–151). |
| **Android** | `surfaceOnKeyDown(keycode)` via JNI → `android::keycodes::translate_keycode`; text via `surfaceOnCharacter(unicode)` (android.rs L668–676). Modifier state tracked manually (L213–232). |
| **iOS** | Hidden `UITextField` — its `shouldChangeCharactersInRange:` delegate (L725–776) dispatches char_event, synthesizes Backspace on empty replacement, Enter, Space. Real key codes are not available. |
| **WASM** | JS `KeyboardEvent.code` translated to numeric `KeyCode` (`wasm/keycodes.rs`); separate `key_press(unicode_u32)` → `char_event` (wasm.rs L297–310). |

### 8.5 Modifiers (`KeyMods`)

```rust
pub struct KeyMods { shift: bool, ctrl: bool, alt: bool, logo: bool }
```

`logo` is the Windows/Super key on PC and Cmd on macOS. Each backend
extracts these from its native modifier representation
(bitfield/state/manual tracking — see table above).

### 8.6 IME / text input

| Platform | Mechanism | Position control |
|----------|-----------|------------------|
| Windows | Full IMM API. WM_IME_COMPOSITION extracts GCS_RESULTSTR (L591–626). `set_ime_position(x, y)` updates composition+candidate windows (L141–167). `show_keyboard(false)` calls `ImmAssociateContextEx` to disassociate the IME context. |
| macOS | None — system text fields handle composition; in-game text uses raw NSEvent characters. |
| Android | Java `InputMethodManager.showSoftInput` via JNI; ime position is a no-op. |
| iOS | Hidden UITextField hack (no real composition UI). |
| Wayland | `zwp_text_input` protocol (in `linux_wayland/`). |
| Web | None — browser handles composition; final chars arrive via `key_press`. |

### 8.7 Mouse details

- **Position normalization**: stored in physical pixels in `Context.mouse_position` (lib.rs L194), divided by `window::dpi_scale()` on read (input.rs L55–56). `mouse_position_local` maps to NDC `[-1,1]` (input.rs L209).
- **Wheel deltas** are platform-dependent units; macroquad sums per frame and clears at end_frame.
- **Raw mouse motion** (event.rs L208) goes to `raw_mouse_motion(dx, dy)`. X11 reads XInput2 raw events, Windows uses WM_INPUT, macOS uses `event.deltaX/Y` when cursor is grabbed. Use this for FPS-style mouselook only — *do not* use it as a substitute for normal cursor position.
- **Cursor grab**: X11 `XGrabPointer`, Windows `ClipCursor`, macOS `CGAssociateMouseAndMouseCursorPosition(false)`, Web Pointer Lock API.

### 8.8 Touch

- `TouchPhase` (event.rs L156–161): `Started | Moved | Stationary | Ended | Cancelled`.
- Macroquad maintains `touches: HashMap<u64, Touch>` (lib.rs L196) keyed by platform touch id. End/cancel events evict; started/moved transition to stationary at end_frame.
- Touch ID stability: Android uses `MotionEvent.getPointerId()`, iOS uses the `UITouch *` pointer cast to u64 (ios.rs L150–152), Wayland uses the wl_touch slot, Web uses `Touch.identifier`.
- `simulate_mouse_with_touch(true)` (default) routes Started/Moved/Ended to mouse_button_down/motion/up so existing mouse code works on touch screens (lib.rs L655–666).

### 8.9 Gamepad

**Not supported** anywhere in the stack. To add gamepads you would need
either a per-platform layer (XInput on Windows, evdev on Linux, Game
Controller framework on Apple, Android Input on Android, Gamepad API on
Web) or a wrapper like [`gilrs`](https://crates.io/crates/gilrs).

### 8.10 Input subscriber pattern (UI integration)

```rust
let sub = register_input_subscriber();        // input.rs L235
…
repeat_all_miniquad_input(&mut ui_handler, sub);   // input.rs L244
```

Internally, every input EventHandler method pushes a `MiniquadInputEvent`
onto every subscriber's queue (`Context.input_events`, lib.rs L203,
L538–540, …). The macroquad UI uses this; external UIs (egui-macroquad,
…) use the same hook.

### 8.11 File-drop / quit

- File drops: X11 uses XDND (L169–226), Windows WM_DROPFILES with
  `DragQueryFileW` (L741–761), macOS `NSDraggingDestination` (L656–723).
  Files surface to user via `get_dropped_files()` and are cleared at
  end_frame.
- Quit: backend-specific (`WM_CLOSE`, `WM_DELETE_WINDOW`, `windowShouldClose:`,
  Android `onDestroy`, etc.) → `quit_requested_event`. `prevent_quit()`
  sets `Context.prevent_quit_event` so the platform cancels and the game
  can poll `is_quit_requested()`.

### 8.12 Pitfalls & lessons

- **Coordinate systems**: AppKit is y-up from bottom-left; everywhere else
  is y-down from top-left. Macroquad standardizes on y-down logical
  pixels by flipping on macOS.
- **DPI**: always divide raw pixel coords by `dpi_scale` before comparing
  with game-space coordinates.
- **Stuck keys on focus loss**: Windows in particular will not send key-up
  events when the window loses focus. Macroquad's
  `window_minimized_event` clears `keys_down` and `mouse_down` (lib.rs
  L842–843); macOS still requires you to handle `windowDidResignKey`
  yourself.
- **Key repeat**: `is_key_pressed` only fires for the *first* down (repeat
  bit cleared); `is_key_down` is true every repeat. Wayland synthesizes
  repeats off a timerfd; X11 uses detectable auto-repeat + a
  dedupe table.
- **`raw_mouse_motion` is hardware-units, not pixels** — only useful with
  cursor grab.

---

## 9. Assets / file loading (in depth)

### 9.1 The macroquad API

```rust
// src/file.rs
pub async fn load_file(path: &str) -> Result<Vec<u8>, Error>;   // L7
pub async fn load_string(path: &str) -> Result<String, Error>;  // L45
pub fn set_pc_assets_folder(path: &str);                        // L74
```

These wrap miniquad's callback-based `fs::load_file` into a Future via
`exec::FileLoadingFuture`.

### 9.2 `FileLoadingFuture` — callback → poll bridge

```rust
// src/exec.rs L30–45
pub struct FileLoadingFuture {
    pub contents: Arc<Mutex<Option<Result<Vec<u8>, Error>>>>,
}
impl Future for FileLoadingFuture {
    type Output = Result<Vec<u8>, Error>;
    fn poll(self: Pin<&mut Self>, _: &mut Context) -> Poll<Self::Output> {
        let mut c = self.contents.lock().unwrap();
        if let Some(v) = c.take() { Poll::Ready(v) } else { Poll::Pending }
    }
}
```

The waker is the macroquad no-op waker (`exec.rs` L47–66) that panics if
woken, so this future is *only* progressed by macroquad's per-frame
re-poll. On desktop the callback fires synchronously inside
`load_file_inner`, so the very next poll returns `Ready`.

### 9.3 `set_pc_assets_folder`

```rust
// file.rs L29–37
#[cfg(not(target_os = "android"))]
let path = if let Some(ref pc) = get_context().pc_assets_folder {
    format!("{pc}/{path}")
} else { path.to_string() };
```

This solves the “relative paths differ between IDE and packaged binary”
problem on desktop. Mobile and web have their own root conventions
(APK assets/, .app bundle, web server root), so the prefix is skipped
there. iOS additionally `chdir`s to the bundle directory inside
`load_file` (L29–30) to normalize relative paths.

### 9.4 Per-platform implementation (`miniquad/src/fs.rs`)

```rust
// fs.rs L38–50
pub fn load_file<F: Fn(Response) + 'static>(path: &str, on_loaded: F) {
    #[cfg(target_arch = "wasm32")]    wasm::load_file(path, on_loaded);
    #[cfg(target_os = "android")]     load_file_android(path, on_loaded);
    #[cfg(target_os = "ios")]         ios::load_file(path, on_loaded);
    #[cfg(not(any(wasm32, android, ios)))] load_file_desktop(path, on_loaded);
}
pub type Response = Result<Vec<u8>, Error>;
pub enum Error {
    IOError(std::io::Error), DownloadFailed,
    AndroidAssetLoadingError, IOSAssetNoSuchFile, IOSAssetNoData,
}
```

#### Desktop (Linux / macOS / Windows)

```rust
// fs.rs L125–140
fn load_file_desktop<F: Fn(Response)>(path: &str, on_loaded: F) {
    let mut buf = Vec::new();
    let r = std::fs::File::open(path).and_then(|mut f| {
        std::io::Read::read_to_end(&mut f, &mut buf).map(|_| buf)
    });
    on_loaded(r.map_err(Error::IOError));   // synchronous
}
```

#### Android

```rust
// fs.rs L52–76 + native/android.rs L699–727
let asset = AAssetManager_open(mgr, filepath, AASSET_MODE_BUFFER);
let length = AAsset_getLength64(asset);
// TODO: memory leak right here — buffer never freed
let buffer = libc::malloc(length as _);
AAsset_read(asset, buffer, length as _);
AAsset_close(asset);
```

Assets are accessed via the **NDK AssetManager**, not the filesystem:
they live inside the APK's `assets/` directory and have no on-disk path.
Paths passed to `load_file` are *relative to* `assets/` (no prefix). The
`libc::malloc`’d buffer is copied into a Rust `Vec<u8>` in `fs.rs`
(L60–69), but the malloc is never freed — known leak per the code comment.

#### iOS

```rust
// native/ios.rs L806–841
let main = msg_send![class!(NSBundle), mainBundle];
let path_obj = msg_send![main, pathForResource: name ofType: ext];   // splits at last "."
let data = msg_send![class!(NSData), dataWithContentsOfFile: path_obj];
let bytes: *mut u8 = msg_send![data, bytes];
let length: usize = msg_send![data, length];
on_loaded(Ok(std::slice::from_raw_parts(bytes, length).to_vec()));
```

iOS bundling routes through `NSBundle.pathForResource:ofType:`, which
splits your `"path.png"` into `name="path"` and `ofType="png"`. Files must
be added via Xcode's “Copy Bundle Resources” build phase.

#### WebAssembly

```rust
// fs.rs L78–123
thread_local! {
    static FILES: RefCell<HashMap<u32, Box<dyn Fn(Response)>>> = RefCell::new(HashMap::new());
}
pub fn load_file<F: Fn(Response) + 'static>(path: &str, on_loaded: F) {
    let file_id = unsafe { fs::fs_load_file(url.as_ptr(), url.len() as u32) };
    FILES.with(|m| m.borrow_mut().insert(file_id, Box::new(on_loaded)));
}
#[no_mangle] pub extern "C" fn file_loaded(file_id: u32) {
    let cb = FILES.with(|m| m.borrow_mut().remove(&file_id)).unwrap();
    let len = unsafe { fs::fs_get_buffer_size(file_id) };
    if len < 0 { cb(Err(Error::DownloadFailed)); return; }
    let mut buf = vec![0u8; len as usize];
    unsafe { fs::fs_take_buffer(file_id, buf.as_mut_ptr(), len as u32) };
    cb(Ok(buf));
}
```

JS-side flow: `fs_load_file(url)` starts a `fetch()` and returns a unique
file id; on success/failure JS calls back into WASM `file_loaded(id)`;
`fs_get_buffer_size` returns the byte length (-1 on failure);
`fs_take_buffer(id, dst, len)` copies the bytes into WASM linear memory.

### 9.5 Asset path conventions

| Target | What you pass to `load_file` | Where the bytes come from |
|--------|------------------------------|---------------------------|
| Desktop | `"player.png"` after `set_pc_assets_folder("assets")` → reads `./assets/player.png` | `std::fs` relative to `cwd` |
| Android | `"player.png"` | APK `assets/player.png` via AAssetManager |
| iOS | `"player.png"` | App bundle root via NSBundle |
| Web | `"player.png"` | `fetch("player.png")` relative to the HTML |

For maximum portability put assets in `./assets/` in the repo, call
`set_pc_assets_folder("assets")` once, configure cargo-apk to bundle the
folder, add the same folder to your Xcode “Copy Bundle Resources”, and
serve it next to your `index.html` on web. Then use the *same bare*
paths in code.

### 9.6 Higher-level loaders

- **Texture / image** (`texture.rs` L341–352, L121–139): `load_texture` →
  `load_file` → `image::load_from_memory(...).to_rgba8()` →
  `Texture2D::from_rgba8` (`texture.rs` L746–756) which calls
  `RenderingBackend::new_texture_from_rgba8` and registers the texture in
  the `texture_batcher`. The `image` crate's enabled features (PNG, TGA,
  …) determine which formats decode. Decoding runs synchronously on the
  main thread.
- **Font** (`text.rs` L275–301): `load_ttf_font` reads bytes via
  `load_file`, parses with `fontdue::Font::from_bytes`, creates an
  `Atlas`, and pre-caches ASCII at size 15. Subsequent glyphs are
  rasterized lazily on first `draw_text` / `measure_text`.
- **Audio** (`audio.rs` L109–131): see §7 — async-poll on WASM.
- **3D meshes**: only parametric primitives (`models.rs`); **no OBJ/glTF
  loader** in the macroquad crate proper.

### 9.7 Error handling

`miniquad::fs::Error` distinguishes IO, download failure, Android asset
errors, and iOS no-file/no-data. The macroquad layer wraps these into
its own `Error::FileError { kind, path }` with the original path so logs
are actionable.

### 9.8 What's missing

- **No hot reload.** Add by combining the `notify` crate on desktop with
  a re-load API that calls `RenderingBackend::texture_update` to swap
  pixels in place.
- **No streaming.** All bytes are buffered into a `Vec<u8>`; audio decodes
  the full file. Long music/video needs custom plumbing.
- **No virtual filesystem / archive support.** No built-in zip/pak
  reader; trivial to add by wrapping `load_file` with an entry table.
- **No async-safe waker on desktop.** Fine for game-loop polling, but you
  can't await loads outside the frame loop.
- **Android malloc leak** (android.rs L719) — non-trivial for long-running
  games loading many assets. Fixable by using `Box::from_raw` /
  `libc::free` after the copy.

### 9.9 Building a similar asset system

1. **Callback-based platform layer** (`fn(path, callback)`); per-target
   implementation. Don't try to expose a real async runtime — your engine
   already polls every frame.
2. **Thin Future wrapper** that stores the result in an `Arc<Mutex<Option<…>>>`.
3. **A single user-facing path convention** (bare paths under a
   conventional asset root) plus per-target shims that handle the
   underlying storage (APK assets, .app bundle, fetch URL).
4. **Per-asset decoders** (image, audio, font, mesh) sit *above* the
   bytes API and are pluggable.
5. **Reference-counted GPU/audio handles** with a `Drop` impl that defers
   release to a per-frame `garbage_collect()` step.
6. **From day one**: provide a hot-reload hook (`notify` on desktop;
   WebSocket-pushed bytes on web) and a virtual-fs API for shipping
   packaged builds.

---

## 10. UI, scene system, math, telemetry

### 10.1 Immediate-mode UI (`src/ui.rs`, `src/ui/widgets/`)

Macroquad ships its own immediate-mode UI: `root_ui()` returns the
default UI rendered after the user's frame at screen coords; widgets are
declared each frame (`ui.button(label)`), and persistent state (focus,
storage, layout) lives in the `Ui` struct (L335–377). Available widgets:
Button, Checkbox, ComboBox, Drag, Editbox, Group, Input, Label, Popup,
ProgressBar, Separator, Slider, Tabbar, Texture, TreeNode, Window
(`ui/widgets.rs`).

Each widget appends commands into the active window's `Painter`; at
end-of-frame `render()` (L1098–1119) replays painters in z-order through
a dedicated UI material/shader (L1283–1350, with both GLSL and MSL
sources). Focus / Tab navigation lives in `TabSelector` (L291–332);
clipboard cuts/pastes are filtered out of normal key handling (L635–637).

### 10.2 Scene / ECS-lite (`src/experimental/scene.rs`)

A type-erased arena of nodes with generational handles; each node
implements `Node` with `ready/update/fixed_update/draw` (L10–14). Up to
four cameras render in order; `fixed_update` runs at a fixed 1/60 by
default (L513–523). `persist()` keeps a node across frame clears,
`delete()` defers removal to the end of iteration to avoid invalidating
iterators, and deleted slots are reused (L422–465). Strictly opt-in —
plenty of macroquad games don't use it.

### 10.3 Math (`src/math/`)

Re-exports glam, adds `Rect { x, y, w, h }` and `Circle { x, y, r }`
with intersection / containment helpers. No custom matrix code — glam
handles everything.

### 10.4 Telemetry (`src/telemetry.rs`)

`ZoneGuard::new("name")` opens a hierarchical zone, RAII-drops to close
(L50–65). Per-frame state is double-buffered at `Stage::draw` end via
`telemetry::reset()` so external profilers (e.g.
[`macroquad-profiler`](https://github.com/not-fl3/macroquad/tree/master/profiler))
can read the *previous* frame without contention. GPU timer queries
wrap miniquad's `ElapsedQuery` (L205–241).

---

## 11. Cross-cutting portability lessons

1. **One trait, many platforms.** A single `EventHandler` (events down)
   plus a single `Request` channel (commands up) keeps every backend
   honest. Each platform freely picks its own event-loop shape
   (blocking `XNextEvent`, message-pump `GetMessageW`, `NSRunLoop` with
   timers, JS `requestAnimationFrame`, fd-poll on Wayland) without
   leaking that into user code.
2. **Dynamic linking of system libs.** Don't link against X11, Wayland,
   GL, EGL, OpenSL ES, ALSA at build time — `dlopen` them at startup,
   try several names, fall back gracefully. The user's binary then runs
   on minimal containers, on either GLX or EGL, on either ALSA or PipeWire.
3. **Don't cross-compile shaders.** Take per-backend source (`Glsl { vs,
   fs }`, `Msl { program }`, eventually `Hlsl`, `Wgsl`) and switch on
   `ctx.info().backend`. Shader cross-compilation is a tarpit; users
   accept writing two short shaders.
4. **A unified abstraction with explicit capability flags.** Don't aim
   for least-common-denominator; report `Features { instancing,
   resolve_attachments }` and `GlslSupport { v100, v100_ext, v300es,
   v130, v150, v330 }` so users can opt in to advanced behavior.
5. **Single-threaded, frame-synchronous engine is OK.** Beginners
   massively benefit from no `Send`/`Sync` bounds; expert users can
   spawn their own threads and marshal results via channels.
6. **Async without an executor.** A two-poll `FrameFuture` + a
   panicking waker turns the per-frame event loop into a perfectly
   serviceable “await for next frame” mechanism. Coroutines fill the
   gap for fire-and-forget tasks.
7. **Pull-model audio with a lock-free command queue.** OS callback
   threads talk to the engine only via `mpsc`; no `Mutex` on the audio
   path; reference-counted `Sound` for ergonomic lifetime.
8. **Frame-edge input.** Edge-triggered state (pressed, released, wheel)
   gets cleared at end_frame; level-triggered (down) is event-driven.
   Standardize on this so users don't have to write `prev != curr`
   diffs themselves.
9. **Bare asset paths + a per-platform asset root** is the only way to
   stay portable across an APK, an .app bundle, an HTTP root, and a
   filesystem `cwd`.
10. **Lifecycle is non-negotiable on mobile.** Implement
    `window_minimized_event` / `window_restored_event` and forward them
    to all subsystems (audio pause/resume, clear stuck keys, drop GL
    surface on Android).

---

## 12. Building a similar engine — recipe

A pragmatic blueprint for an engine that wants to be macroquad-shaped
but written from scratch.

### 12.1 Crate layout

```
your-engine/
├── core/           # equivalent to miniquad
│   ├── event.rs    # EventHandler trait, KeyCode/MouseButton/TouchPhase
│   ├── conf.rs
│   ├── fs.rs       # load_file(path, on_loaded)
│   ├── native/     # platform backends per §3
│   ├── graphics/   # RenderingBackend trait + GL/GLES/WebGL impl
│   └── native_gl/  # raw GL bindings
├── engine/         # equivalent to macroquad
│   ├── context.rs  # global Context, get_context, thread assertion
│   ├── stage.rs    # EventHandler impl that drives async main
│   ├── exec.rs     # FrameFuture, FileLoadingFuture, dummy waker
│   ├── batcher.rs  # 2D batcher (one texture/material/clip per batch)
│   ├── texture.rs, material.rs, camera.rs, shapes.rs, text.rs
│   ├── audio.rs    # thin wrapper around your audio crate
│   ├── input.rs    # frame-edge state queries
│   ├── file.rs     # async load_file/load_string + set_assets_folder
│   ├── ui/         # immediate-mode UI (optional)
│   └── coroutines.rs
├── audio/          # equivalent to quad-snd: one mixer + per-OS backends
├── macros/         # #[engine::main] proc macro
└── examples/
```

### 12.2 Minimum viable path

1. **Day 1**: implement `EventHandler` + `Conf` + a Linux-X11 backend
   that opens a window, creates a GLX context, and dispatches a draw
   callback. Standardize on a single `RenderingBackend` trait that even
   the first day's GL backend implements.
2. **Day 2–3**: Win32 (WGL) backend; macOS (NSOpenGLContext) backend.
   Reuse 100% of `event.rs` and `graphics.rs`.
3. **Day 4**: WebAssembly backend with `requestAnimationFrame`, WebGL2,
   and a thin `js/gl.js`.
4. **Day 5**: Android backend (NativeActivity + JNI + EGL + render
   thread + message channel). Get the surface re-creation right from the
   start, otherwise rotation will silently break.
5. **Day 6**: iOS backend (UIApplicationMain + GLKView + EAGLContext or
   MTKView + Metal).
6. **Day 7**: macroquad-style `Stage`, frame loop, `FrameFuture`,
   coroutines, proc macro.
7. **Then layer**: 2D batcher, texture+atlas, fonts (fontdue), audio
   (one OS per day), assets, UI.

### 12.3 Recommended deltas from upstream

- **Use generational handles** for `TextureId`/`ShaderId`/`BufferId` so
  use-after-free panics instead of corrupting memory.
- **Bound the coroutine count** and surface a backpressure mechanism.
- **Fix the Android asset malloc leak** by `Box::from_raw` + `Box::drop`
  after the copy into `Vec<u8>`.
- **Attach/detach JNI per thread** properly (don't leak attached
  threads on Android).
- **Higher-quality resampler** in audio (sinc or polyphase) and **add
  pitch + pan**.
- **Streaming audio decode** for music tracks.
- **Hot reload** via `notify` desktop / WebSocket-pushed bytes for web.
- **First-class gamepad support** (e.g.
  [`gilrs`](https://crates.io/crates/gilrs) under the hood, exposed
  through your event handler).
- **A real WGPU backend** as an alternative `RenderingBackend` impl —
  unlocks Vulkan/DX12/Metal/WebGPU without rewriting your engine.

---

## 13. Known gaps & pitfalls in the upstream stack

- **No gamepad** anywhere (§8.9).
- **No 3D model loader** (no OBJ/glTF; only primitives).
- **No spatial audio, pitch control, streaming, or master bus** (§7.7).
- **Android asset memory leak** (android.rs L719).
- **JNI threads never detached** (android.rs L295–315).
- **WebGL1 polyfills can fail with `alert()`** on extension absence
  (`js/gl.js` L31–84).
- **`FrameFuture` waker panics** if invoked — bridging to “real” async
  (e.g. networking) needs a coroutine that polls the future manually.
- **Generational coroutine IDs are reused** — handle leaks may resolve
  to a different coroutine.
- **iOS keyboard is a `UITextField` hack** with no real composition UI.
- **macOS has no IME implementation** for in-window text.
- **Single-thread invariant**: every call must come from the original
  thread; libraries that call back from a worker (e.g., HTTP, audio)
  must marshal back themselves.

---

## 14. Reference index

### Upstream source roots

- macroquad: <https://github.com/not-fl3/macroquad>
- miniquad: <https://github.com/not-fl3/miniquad>
- quad-snd: <https://github.com/not-fl3/quad-snd>
- quad-rand: <https://github.com/not-fl3/quad-rand>

### High-traffic files (cite these when going deep)

| Concern | File |
|---------|------|
| Frame loop / Stage | [`macroquad/src/lib.rs`](https://github.com/not-fl3/macroquad/blob/master/src/lib.rs) |
| Async / next_frame | [`macroquad/src/exec.rs`](https://github.com/not-fl3/macroquad/blob/master/src/exec.rs) |
| 2D batcher | [`macroquad/src/quad_gl.rs`](https://github.com/not-fl3/macroquad/blob/master/src/quad_gl.rs) |
| Textures + atlas | [`macroquad/src/texture.rs`](https://github.com/not-fl3/macroquad/blob/master/src/texture.rs), [`text/atlas.rs`](https://github.com/not-fl3/macroquad/blob/master/src/text/atlas.rs) |
| Fonts / text | [`macroquad/src/text.rs`](https://github.com/not-fl3/macroquad/blob/master/src/text.rs) |
| Input | [`macroquad/src/input.rs`](https://github.com/not-fl3/macroquad/blob/master/src/input.rs), [`miniquad/src/event.rs`](https://github.com/not-fl3/miniquad/blob/master/src/event.rs) |
| Files / assets | [`macroquad/src/file.rs`](https://github.com/not-fl3/macroquad/blob/master/src/file.rs), [`miniquad/src/fs.rs`](https://github.com/not-fl3/miniquad/blob/master/src/fs.rs) |
| Audio | [`macroquad/src/audio.rs`](https://github.com/not-fl3/macroquad/blob/master/src/audio.rs), [`quad-snd/src/mixer.rs`](https://github.com/not-fl3/quad-snd/blob/master/src/mixer.rs) |
| UI | [`macroquad/src/ui.rs`](https://github.com/not-fl3/macroquad/blob/master/src/ui.rs), [`ui/widgets/`](https://github.com/not-fl3/macroquad/tree/master/src/ui/widgets) |
| Coroutines | [`macroquad/src/experimental/coroutines.rs`](https://github.com/not-fl3/macroquad/blob/master/src/experimental/coroutines.rs) |
| RenderingBackend | [`miniquad/src/graphics.rs`](https://github.com/not-fl3/miniquad/blob/master/src/graphics.rs) |
| GL backend | [`miniquad/src/graphics/gl.rs`](https://github.com/not-fl3/miniquad/blob/master/src/graphics/gl.rs) |
| Metal backend | [`miniquad/src/graphics/metal.rs`](https://github.com/not-fl3/miniquad/blob/master/src/graphics/metal.rs) |
| Linux X11 | [`miniquad/src/native/linux_x11.rs`](https://github.com/not-fl3/miniquad/blob/master/src/native/linux_x11.rs) |
| Linux Wayland | [`miniquad/src/native/linux_wayland.rs`](https://github.com/not-fl3/miniquad/blob/master/src/native/linux_wayland.rs) |
| Windows | [`miniquad/src/native/windows.rs`](https://github.com/not-fl3/miniquad/blob/master/src/native/windows.rs) |
| macOS | [`miniquad/src/native/macos.rs`](https://github.com/not-fl3/miniquad/blob/master/src/native/macos.rs) |
| Android | [`miniquad/src/native/android.rs`](https://github.com/not-fl3/miniquad/blob/master/src/native/android.rs), [`java/`](https://github.com/not-fl3/miniquad/tree/master/java) |
| iOS | [`miniquad/src/native/ios.rs`](https://github.com/not-fl3/miniquad/blob/master/src/native/ios.rs) |
| WASM | [`miniquad/src/native/wasm.rs`](https://github.com/not-fl3/miniquad/blob/master/src/native/wasm.rs), [`js/`](https://github.com/not-fl3/miniquad/tree/master/js) |
| EGL loader | [`miniquad/src/native/egl.rs`](https://github.com/not-fl3/miniquad/blob/master/src/native/egl.rs) |
| Dynamic linker | [`miniquad/src/native/module.rs`](https://github.com/not-fl3/miniquad/blob/master/src/native/module.rs) |
| ALSA audio | [`quad-snd/src/alsa_snd.rs`](https://github.com/not-fl3/quad-snd/blob/master/src/alsa_snd.rs) |
| CoreAudio | [`quad-snd/src/coreaudio_snd.rs`](https://github.com/not-fl3/quad-snd/blob/master/src/coreaudio_snd.rs) |
| WASAPI | [`quad-snd/src/wasapi_snd.rs`](https://github.com/not-fl3/quad-snd/blob/master/src/wasapi_snd.rs) |
| OpenSL ES | [`quad-snd/src/opensles_snd.rs`](https://github.com/not-fl3/quad-snd/blob/master/src/opensles_snd.rs) |
| Web audio | [`quad-snd/src/web_snd.rs`](https://github.com/not-fl3/quad-snd/blob/master/src/web_snd.rs) |
| `#[macroquad::main]` | [`macroquad/macroquad_macro/src/lib.rs`](https://github.com/not-fl3/macroquad/blob/master/macroquad_macro/src/lib.rs) |

### Companion / external libs worth reading

- [`fontdue`](https://github.com/mooman219/fontdue) — pure-Rust TTF rasterizer
- [`image`](https://github.com/image-rs/image) — PNG/TGA/JPG decode
- [`glam`](https://github.com/bitshifter/glam-rs) — math
- [`gilrs`](https://gitlab.com/gilrs-project/gilrs) — gamepads (not used upstream)
- [`audrey`](https://github.com/RustAudio/audrey) — WAV / Ogg decode (used by quad-snd)
- [`audir-sles`](https://github.com/norse-rs/audir) — Android OpenSL ES wrapper
- [`notify`](https://github.com/notify-rs/notify) — filesystem watch (for hot reload)
- [`wgpu`](https://github.com/gfx-rs/wgpu) — modern alternative `RenderingBackend` candidate
