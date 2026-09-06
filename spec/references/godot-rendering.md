# Godot Rendering Internals — Reference

A deep-dive reference for designing a portable, OpenGL-based rendering engine inspired by Godot 4.x. It targets desktop (Linux/Windows/macOS), mobile (Android/iOS), and WebAssembly (WebGL2) using one rendering backend.

All file paths and line numbers cite the [`godotengine/godot`](https://github.com/godotengine/godot) repository at commit `fa6cad2`. Browse the tree on GitHub: <https://github.com/godotengine/godot/tree/fa6cad2>.

> **How to use this doc.** Each section names the concept and links to the concrete files where it lives in Godot. To dive deeper, a future agent should `git clone --depth=1 https://github.com/godotengine/godot.git` and open the cited files at the cited lines. Most sections also link to the relevant GitHub blob URLs.

---

## Table of contents

1. [High-level architecture](#1-high-level-architecture)
2. [Initialization flow](#2-initialization-flow)
3. [The main loop and frame timing](#3-the-main-loop-and-frame-timing)
4. [Threaded server wrapper (game thread ↔ render thread)](#4-threaded-server-wrapper)
5. [The RID system](#5-the-rid-system)
6. [The 2D canvas pipeline (CanvasItem → Commands)](#6-the-2d-canvas-pipeline)
7. [The GLES3 driver (`drivers/gles3/`)](#7-the-gles3-driver)
8. [2D batching in GLES3](#8-2d-batching-in-gles3)
9. [TTF font rendering (TextServer + FreeType)](#9-ttf-font-rendering)
10. [BitmapFont rendering](#10-bitmapfont-rendering)
11. [Portability across desktop, mobile, and WebAssembly](#11-portability-across-platforms)
12. [Cross-cutting takeaways for a portable engine](#12-cross-cutting-takeaways)

---

## 1. High-level architecture

Godot's renderer is a **three-tier stack** with sharp, function-pointer-defined seams.

```
+----------------------------------------------------------+
| Game/Scene code (CanvasItem, Node2D, Label, Sprite2D…)   |
+----------------------------------------------------------+
                | RID handles, RS::get_singleton()->...
                v
+----------------------------------------------------------+
| RenderingServer  (abstract API, RID-typed)               |
|   RenderingServerDefault   <- thread wrapper + CmdQueueMT|
+----------------------------------------------------------+
                | function-pointer factory (RendererCompositor::_create_func)
                v
+----------------------------------------------------------+
| RendererCompositor  (abstract; one concrete per backend) |
|   - RasterizerGLES3                                      |
|   - RendererCompositorRD  (RenderingDevice: VK/D3D12/MTL)|
|   - RasterizerDummy                                      |
+----------------------------------------------------------+
                | composes…
                v
+----------------------------------------------------------+
| Per-domain abstract interfaces (each backend implements) |
|   RendererCanvasRender   (2D)                            |
|   RendererSceneRender    (3D)                            |
|   {Texture,Material,Mesh,Light,Particles}Storage         |
|   RendererUtilities                                      |
+----------------------------------------------------------+
                | concrete GL/Vulkan objects
                v
+----------------------------------------------------------+
| Platform GL/native context (DisplayServer-owned)         |
|   EGLManager / GLManager / WGL / GLX / EAGL / WebGL2     |
+----------------------------------------------------------+
```

### Key entry points

- [`servers/rendering/rendering_server.h`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/rendering_server.h) — pure abstract API; ~1175 lines of `virtual ... = 0`. Class declared at `rendering_server.h:64`. Lifecycle: `init()` (`:969`), `finish()` (`:970`), `tick()` (`:971`), `pre_draw()` (`:972`), `sync()` (`:967`), `draw(bool swap_buffers, double frame_step)` (`:966`). Thread assertions: `is_on_render_thread()` (`:1038`), `call_on_render_thread()` (`:1039`).
- [`servers/rendering/rendering_server_default.h`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/rendering_server_default.h) — concrete `RenderingServerDefault` (`:47`). Owns the `command_queue` (`:80`) and the `server_thread` ID. Dispatch macros (`ASYNC_COND_PUSH`, `FUNCRIDTEX0..N`) at `:117-209`.
- [`servers/rendering/renderer_compositor.h`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/renderer_compositor.h) — backend seam (`:52`). Subsystem getters at `:65-75`; lifecycle hooks `initialize()/begin_frame()/end_frame()/finalize()/blit_render_targets_to_screen()` at `:79-87`.
- [`servers/rendering/rendering_server_globals.h`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/rendering_server_globals.h) — `RenderingServerGlobals` (alias `RSG`) caching subsystem pointers for hot dispatch.
- [`core/templates/rid.h`](https://github.com/godotengine/godot/blob/fa6cad2/core/templates/rid.h), [`core/templates/rid_owner.h`](https://github.com/godotengine/godot/blob/fa6cad2/core/templates/rid_owner.h) — opaque handle (`uint64_t _id`) + chunked validator-tagged allocator (see [§5](#5-the-rid-system)).
- [`servers/rendering/rendering_device.h`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/rendering_device.h) — alternative low-level Vulkan-style API (`:67`). **Not used by the GLES3 path.** Only present when the rasterizer is `renderer_rd/`.

### What to copy for a portable OpenGL engine

The pattern worth copying wholesale:
1. **A monolithic abstract API class with RID-typed handles** (RenderingServer).
2. **A backend seam that is a single function-pointer-registered factory** (RendererCompositor) selected by the windowing layer (DisplayServer).
3. **An explicit command-queue with a two-stage RID create/initialize protocol** so resource creation can be issued from any thread while GL calls stay pinned to the render thread.

**Avoid** pulling in `RenderingDevice` and `renderer_rd/` unless you also want a Vulkan/D3D12/Metal path. For OpenGL-only targeting wasm and mobile, the `drivers/gles3/` arrangement — a `RendererCompositor` subclass owning GL-typed storage and renderer objects — is the correct template. [`servers/rendering/dummy/rasterizer_dummy.h`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/dummy/rasterizer_dummy.h) is the minimum scaffolding to compile against.

---

## 2. Initialization flow

The startup is split deliberately so DisplayServer creation (which establishes the GL context) precedes RenderingServer creation.

Trace, in [`main/main.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/main/main.cpp):

1. **Driver-name resolution** (`main.cpp:1128-2667`). The string `rendering_driver` is set from CLI (`--rendering-driver opengl3`), the project setting `rendering/gl_compatibility/driver`, or defaulted. Validity is cross-checked against `DisplayServer::get_create_function_rendering_drivers(i)` (`:2541`).
2. **DisplayServer creation** (`main.cpp:3361-3380`). `DisplayServer::create(display_driver_idx, rendering_driver, ...)` instantiates `DisplayServerX11`, `DisplayServerWindows`, `DisplayServerWeb`, `DisplayServerAndroid`, etc. Inside that constructor — for example [`platform/linuxbsd/x11/display_server_x11.cpp:7220`](https://github.com/godotengine/godot/blob/fa6cad2/platform/linuxbsd/x11/display_server_x11.cpp#L7220) — the platform calls `RasterizerGLES3::make_current(...)` after creating the GL context. By the time `DisplayServer::create()` returns, `RendererCompositor::_create_func` is wired and any GL context exists, bound to the main thread.
3. **RenderingServer construction** (`main.cpp:3561`). `rendering_server = memnew(RenderingServerDefault(OS::get_singleton()->is_separate_thread_rendering_enabled()))`. The constructor only stores `create_thread`; it does not touch GL yet.
4. **RenderingServer::init()** (`main.cpp:3563`, impl [`rendering_server_default.cpp:276`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/rendering_server_default.cpp#L276)). If threaded:
   - `DisplayServer::release_rendering_thread()` releases the GL context from the main thread.
   - Launches `_thread_loop` as a `WorkerThreadPool` task.
   - Registers the task as the queue's pump.
   - Pushes `_assign_mt_ids` and `_init` onto the queue.
   - `push_and_sync`'s `_init` so it blocks until the render thread has finished setup.
   - `_init()` (`rendering_server_default.cpp:240`) instantiates `RendererCanvasCull`, `RendererViewport`, `RendererSceneCull`, `RendererCameraAttributes`, calls `RendererCompositor::create()` (function pointer set in step 2), runs `initialize()` on the compositor, and caches every storage/render pointer into `RSG`.
5. **Boot logo, autoloads, scene tree, main loop start** (`main.cpp:3617-3997`).
6. **Per-frame** (see [§3](#3-the-main-loop-and-frame-timing)). The main loop at `main.cpp:5072-5093` does `RS::sync()` then `RS::draw(wants_present, scaled_step)`.
7. **Shutdown** (`main.cpp:913-917` for early failure, `:414` for normal exit). `rs->sync()` → `finish()` → `memdelete()`. `finish()` (`rendering_server_default.cpp:291`) pushes `_finish` and `_thread_exit`, waits for the pump task via `WorkerThreadPool::wait_for_task_completion`.

### Selecting a backend

Each backend exposes a static `make_current()` that just sets the factory pointer and any global flags. For GLES3 ([`drivers/gles3/rasterizer_gles3.cpp:223-228`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/rasterizer_gles3.cpp#L223)):

```cpp
void RasterizerGLES3::make_current(bool p_gles_over_gl) {
    RasterizerUtilGLES3::set_gles_over_gl(p_gles_over_gl);
    _create_func = _create_current;   // = []() { return memnew(RasterizerGLES3); }
    low_end = true;
}
```

This is invoked by DisplayServer subclasses *after* a GL context is alive:
- X11: `display_server_x11.cpp:7220`
- Wayland: `display_server_wayland.cpp` (analogous)
- Web/WASM: `platform/web/display_server_web.cpp:1151`
- Android: `platform/android/display_server_android.cpp` (analogous)

---

## 3. The main loop and frame timing

The single per-frame entry point is `Main::iteration()` in [`main/main.cpp:4917`](https://github.com/godotengine/godot/blob/fa6cad2/main/main.cpp#L4917). Every platform's outer loop calls this once per frame.

```
Main::iteration() {
  // physics — fixed timestep, possibly multiple iterations per frame
  MainTimerSync::advance() -> {process_step, physics_steps, interp_fraction}
  for (i in 0..physics_steps) {
      SceneTree::iteration_prepare()
      PhysicsServer::sync(); flush_queries()
      MainLoop::physics_process(physics_step * time_scale)
      PhysicsServer::step()
      SceneTree::iteration_end()
      MessageQueue::flush()  // twice
  }
  // process — variable timestep, once per render frame
  MainLoop::process(process_step * time_scale)
  // render submission
  RS::sync()
  RS::draw(wants_present, scaled_step)
  // post-frame
  AudioServer::update()
  EngineDebugger::iteration()
  OS::add_frame_delay(...)  // throttle to max_fps
}
```

### Components

- [`main/main.cpp:4917`](https://github.com/godotengine/godot/blob/fa6cad2/main/main.cpp#L4917) — `Main::iteration()`.
- [`main/main_timer_sync.h`](https://github.com/godotengine/godot/blob/fa6cad2/main/main_timer_sync.h) — `MainFrameTime` struct (`:35`), `MainTimerSync` class (`:43`), `DeltaSmoother` (`:44`).
  - `MainTimerSync::advance()` (`main_timer_sync.cpp:539`) returns `(process_step, physics_steps, interpolation_fraction)`.
  - A 12-frame sliding window `accumulated_physics_steps[CONTROL_STEPS=12]` stabilizes 60Hz physics on 144Hz displays.
  - `DeltaSmoother::smooth_delta()` (`main_timer_sync.cpp:252`) snaps deltas to integer multiples of `_vsync_delta`.
- [`core/os/os.cpp:708`](https://github.com/godotengine/godot/blob/fa6cad2/core/os/os.cpp#L708) — `OS::add_frame_delay(bool p_can_draw, bool p_wake_for_events)`. Generic throttle with bounded-drift `target_ticks`.

### Render submission inside iteration

Sandwiched after process (`main.cpp:5072-5089`):

```cpp
RS::get_singleton()->sync();                       // wait for previous frame
bool wants_present = (DS::can_any_window_draw() || has_additional_outputs())
                  && RS::is_render_loop_enabled();
RS::get_singleton()->draw(wants_present, scaled_step);  // submit next frame
```

If the window is occluded, `can_any_window_draw()` returns false and the frame is skipped — but `draw(false, ...)` still runs so accumulated resource ops drain.

### Vsync / present

Present routes through `DisplayServer::swap_buffers()`. For GLES3, the rasterizer's `end_frame(bool p_swap_buffers)` ([`drivers/gles3/rasterizer_gles3.cpp:119-127`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/rasterizer_gles3.cpp#L119)) calls `DisplayServer::swap_buffers()`. Each DisplayServer dispatches to its GL/native context manager:

- X11/GLX → `glXSwapBuffers` ([`platform/linuxbsd/x11/gl_manager_x11.cpp:326`](https://github.com/godotengine/godot/blob/fa6cad2/platform/linuxbsd/x11/gl_manager_x11.cpp#L326))
- EGL → `eglSwapBuffers` ([`drivers/egl/egl_manager.cpp:355`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/egl/egl_manager.cpp#L355))
- Web → `emscripten_webgl_commit_frame` ([`platform/web/display_server_web.cpp:1195`](https://github.com/godotengine/godot/blob/fa6cad2/platform/web/display_server_web.cpp#L1195))

Vsync mode enum (`VSYNC_DISABLED`/`VSYNC_ENABLED`/`VSYNC_ADAPTIVE`/`VSYNC_MAILBOX`): [`servers/display/display_server_enums.h:265`](https://github.com/godotengine/godot/blob/fa6cad2/servers/display/display_server_enums.h#L265). For OpenGL this is binary (eglSwapInterval 0/1); for Vulkan it maps to `VkPresentModeKHR`.

### Per-platform outer loops

Each platform owns *how often* iteration is called, not *what* iteration does:

| Platform | Loop file | Pattern |
|---|---|---|
| Linux  | [`platform/linuxbsd/os_linuxbsd.cpp:987`](https://github.com/godotengine/godot/blob/fa6cad2/platform/linuxbsd/os_linuxbsd.cpp#L987) | `while(true){ ds->process_events(); if (Main::iteration()) break; }` |
| Windows | [`platform/windows/os_windows.cpp:2342`](https://github.com/godotengine/godot/blob/fa6cad2/platform/windows/os_windows.cpp#L2342) | Same pattern + WM_TIMER re-entry during window-drag |
| macOS | [`platform/macos/os_macos.mm:1111`](https://github.com/godotengine/godot/blob/fa6cad2/platform/macos/os_macos.mm#L1111) | `CFRunLoopObserver` on `kCFRunLoopBeforeWaiting` |
| Android | [`platform/android/os_android.cpp:380`](https://github.com/godotengine/godot/blob/fa6cad2/platform/android/os_android.cpp#L380), [`platform/android/java_godot_lib_jni.cpp:284`](https://github.com/godotengine/godot/blob/fa6cad2/platform/android/java_godot_lib_jni.cpp#L284) | JNI `GodotLib.step()` from `GLSurfaceView` render thread |
| iOS | [`drivers/apple_embedded/godot_view_apple_embedded.mm:195-270`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/apple_embedded/godot_view_apple_embedded.mm#L195) | `CADisplayLink` + `[renderer renderOnView:]` |
| Web | [`platform/web/web_main.cpp:80,175`](https://github.com/godotengine/godot/blob/fa6cad2/platform/web/web_main.cpp#L80) | `emscripten_set_main_loop(main_loop_callback, -1, false)` |

### SceneTree hooks

`SceneTree` ([`scene/main/scene_tree.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/scene/main/scene_tree.cpp)) is the `MainLoop` Godot uses. Hooks:
- `physics_process(double)` (`scene_tree.cpp:639`)
- `iteration_prepare()`/`iteration_end()` (`:630`, `:673`)
- `process(double)` (`:688`) — runs fixed-timestep interpolation update (`get_scene_tree_fti().frame_update`, line 697) that blends visual transforms between physics ticks.

### Frame statistics

- `Engine::_fps` is computed in `Main::iteration` at `main.cpp:5117` (per-second average).
- `Performance::set_process_time()` / `set_physics_process_time()` (`main/performance.h:140-141`) hold worst-case process times across the second window.
- GPU timing via `TIMESTAMP_BEGIN()` / `RENDER_TIMESTAMP("name")` macros consumed at `rendering_server_default.cpp:136`.

---

## 4. Threaded server wrapper

Godot decouples the game thread from the render thread via a typed-erased command queue and a long-lived `WorkerThreadPool` task. This is the most directly portable subsystem in the codebase.

### Dispatch contract

`RenderingServerDefault` defines macros (`ASYNC_COND_PUSH`, etc.) at [`rendering_server_default.h:117-209`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/rendering_server_default.h#L117) that wrap every public method body with:

```cpp
if (Thread::get_caller_id() == server_thread
    || rasterizer->can_create_resources_async())
    // run synchronously on the render thread (already there, or backend allows MT)
    server_name->method(args...);
else
    // forward to render thread via queue
    command_queue.push(server_name, &ServerName::method, args);
```

For return values, `push_and_ret` records a `BinaryMutex`-protected `sync_tail` counter and blocks via `ConditionVariable` (`core/templates/command_queue_mt.h:245-251`).

For RID-returning create-functions, the **RID itself is allocated immediately and synchronously** so callers can use it right away, but the **underlying object initialization is deferred** to the render thread. This is the two-stage `allocate_rid()` / `initialize_rid()` pattern that RID owners support — see [§5](#5-the-rid-system) and `rendering_server_default.h:137-145`.

### The queue

[`core/templates/command_queue_mt.h`](https://github.com/godotengine/godot/blob/fa6cad2/core/templates/command_queue_mt.h):

- `CommandQueueMT` (`:41`) — type-erased lock-protected ring of byte storage.
- Each command is captured by `Command<T, M, NeedsSync, Args...>` (`:53-77`) bundling receiver pointer + member-function pointer + a `Tuple<Args>` with `GetSimpleTypeT`-stripped references.
- `_push_internal` (`:136-149`) locks a `BinaryMutex`, placement-news the command into `command_mem`, bumps `sync_tail`, then either returns or waits on a `ConditionVariable`.
- `_flush` (`:160`) **copies each command into a stack-local 1KB scratch buffer** (`MAX_COMMAND_SIZE = 1024`, `:42`) *before* invoking, so producers can keep growing `command_mem` without invalidating the in-flight command pointer.

### The render-thread loop

Not a raw `Thread` — a long-lived `WorkerThreadPool` task. From [`rendering_server_default.cpp:415-424`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/rendering_server_default.cpp#L415):

```cpp
DisplayServer::get_singleton()->gl_window_make_current(MAIN_WINDOW_ID);
while (!exit) {
    WorkerThreadPool::get_singleton()->yield();   // sleep until notify_yield_over
    command_queue.flush_all();                    // drain pending commands
}
DisplayServer::get_singleton()->release_rendering_thread();
```

### Two synchronization points per frame

- `RS::sync()` (`rendering_server_default.cpp:435`) — in threaded mode, blocks game thread until queue drains.
- `RS::draw()` (`:443`) — pushes `_draw` to the queue. The render thread runs `_draw` body at `:96-115`:

```
rasterizer->begin_frame
  scene->update
  canvas->update
  particles_storage->update_particles
  scene->render_probes
  viewport->draw_viewports   // ⟵ the meat of frame rendering
  canvas_render->update
rasterizer->end_frame(swap)  // triggers DisplayServer::swap_buffers()
```

The game thread never gets more than one frame ahead. This pipelined design is what makes high-end Godot games hit consistent frame-times despite single-threaded gameplay.

### Files

- [`servers/rendering/rendering_server_default.h/cpp`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/rendering_server_default.h) — dispatch macros, `_thread_loop`, `_draw`, sync orchestration.
- [`core/templates/command_queue_mt.h`](https://github.com/godotengine/godot/blob/fa6cad2/core/templates/command_queue_mt.h) — the entire queue (<300 LOC; small enough to lift verbatim).
- [`servers/server_wrap_mt_common.h`](https://github.com/godotengine/godot/blob/fa6cad2/servers/server_wrap_mt_common.h) — macro library `FUNC0R`/`FUNC0`/`FUNCN`/`FUNCRIDSPLIT`.
- [`core/object/worker_thread_pool.h`](https://github.com/godotengine/godot/blob/fa6cad2/core/object/worker_thread_pool.h) — the pump task host.

---

## 5. The RID system

The opaque-handle pattern that makes the threaded API safe and fast.

### Anatomy

- [`core/templates/rid.h:38`](https://github.com/godotengine/godot/blob/fa6cad2/core/templates/rid.h#L38) — `RID` is a tiny POD wrapping a single `uint64_t _id`. *No* per-resource pointer leaks to user code.
- [`core/templates/rid_owner.h`](https://github.com/godotengine/godot/blob/fa6cad2/core/templates/rid_owner.h):
  - `RID_Alloc<T, THREAD_SAFE>` (`:97`) — chunked allocator: each `Chunk { T data; uint32_t validator; }` is stored in fixed-size pages so pointers to live elements never move during reallocation; the chunk vector itself can grow (`:126-149`).
  - The 64-bit RID packs a 32-bit linear `free_index` in the low bits and a 32-bit `validator` token in the high bits (`:157-160`).
  - Validation on every dereference checks both index range and validator token, so dangling RIDs return `nullptr` rather than corrupting memory (`:191-261`).
  - The high bit of the validator (`0x80000000`) is reserved for an "uninitialized" state. `allocate_rid()` and `initialize_rid()` can be split across threads — the RID is published while data is still being constructed.
  - Thread-safe variant uses an internal `Mutex` and atomic `max_alloc` (`:107,144-149,203-207`).

### Why it matters for portability

- No raw GL pointers cross thread boundaries.
- Allocation can return immediately on the game thread (lock-free reads after construction).
- Backends own the *concrete* per-RID struct (e.g. `GLES3::Texture` holding a `GLuint`), but the engine code holds only the 64-bit ID.

---

## 6. The 2D canvas pipeline

The 2D side of Godot is built as a layered system. A scene-graph of `Node`s sits on top of the opaque RenderingServer, which owns GPU-side resources through `RID` handles. A scene `CanvasItem` is *not* a GPU object — it owns a server-side `Item` record, populates that record with a linked list of immediate-mode-style **Commands**, and then leaves all culling, sorting, batching, and drawing to dedicated server subsystems.

### Node hierarchy

- [`scene/main/canvas_item.h:47`](https://github.com/godotengine/godot/blob/fa6cad2/scene/main/canvas_item.h#L47) — `CanvasItem` base class. Holds `RID canvas_item;` (`:84`) obtained via `RenderingServer::canvas_item_create()` in the constructor (`canvas_item.cpp:1822`).
- [`scene/2d/node_2d.h:35`](https://github.com/godotengine/godot/blob/fa6cad2/scene/2d/node_2d.h#L35) — `Node2D` adds position/rotation/scale/skew.
- [`scene/main/canvas_layer.h:37`](https://github.com/godotengine/godot/blob/fa6cad2/scene/main/canvas_layer.h#L37) — a non-CanvasItem node owning its own server canvas RID and a layer index.
- [`scene/resources/world_2d.h:43`](https://github.com/godotengine/godot/blob/fa6cad2/scene/resources/world_2d.h#L43) — the default canvas RID for a viewport.
- Concrete leaves: `scene/2d/sprite_2d.cpp`, `polygon_2d.cpp`, `line_2d.cpp`, `mesh_instance_2d.cpp`, `light_2d.cpp`, `light_occluder_2d.cpp`, `tile_map_layer.cpp`.

When a CanvasItem enters the tree, `_enter_canvas()` (`canvas_item.cpp:243`) walks up looking for the nearest CanvasLayer; otherwise it falls back to `find_world_2d()->get_canvas()`.

### Items and Commands

The server-side counterpart is `RendererCanvasRender::Item` at [`servers/rendering/renderer_canvas_render.h:168`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/renderer_canvas_render.h#L168). Each Item owns a singly-linked list of `Command` records.

`Command::Type` enumerates **exactly 10** primitive operations (`renderer_canvas_render.h:182-193`):

```
TYPE_RECT, TYPE_NINEPATCH, TYPE_POLYGON, TYPE_PRIMITIVE,
TYPE_MESH, TYPE_MULTIMESH, TYPE_PARTICLES,
TYPE_TRANSFORM, TYPE_CLIP_IGNORE, TYPE_ANIMATION_SLICE
```

Notable structs (`renderer_canvas_render.h`):
- `CommandRect` (`:200-216`) — `rect`, `source`, `modulate`, `flags` (incl. `CANVAS_RECT_MSDF`, `CANVAS_RECT_LCD`, `CANVAS_RECT_TILE`), `RID texture`.
- `CommandNinePatch` (`:218-233`) — adds 4-side margins and axis modes.
- `CommandPolygon` (`:235-244`) — server-allocated `Polygon`/`PolygonID`.
- `CommandPrimitive` (`:246-257`) — up to 4 inline points/UVs/colors for triangles/lines.
- `CommandMesh`/`CommandMultiMesh` (`:259-277`) — mesh RIDs + local transform/modulate.
- `CommandTransform` (`:286-289`) — pushes a local Transform2D onto the command stream.
- `CommandClipIgnore` (`:291-297`) — toggles parent's clip rect.

### Command memory allocation

Custom block allocator on each Item (`renderer_canvas_render.h:173-179`, `:385-462`):
- First command `memnew`'d on heap.
- Subsequent commands placement-new'd into 4 KiB `CommandBlock`s.
- Blocks grow on demand, never freed until Item is destroyed.
- `Item::clear()` resets `usage = 0` per block — memory recycled across frames.

This is high-throughput: when `queue_redraw()` runs the user's `_draw()`, the server clears and re-emits in place, off the critical path.

### Translation pipeline

```
scene _draw() callback
  -> RenderingServer::canvas_item_add_*
  -> RendererCanvasCull::canvas_item_add_rect/polygon/...
  -> Item::alloc_command<T>()       // append Command to linked list
```

Full API surface enumerated in [`servers/rendering/renderer_canvas_cull.h:262-281`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/renderer_canvas_cull.h#L262). The backend (e.g. `RasterizerCanvasGLES3`) consumes via `canvas_render_items()`.

### Culling and Z-ordering

[`servers/rendering/renderer_canvas_cull.h/cpp`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/renderer_canvas_cull.h):

- `RendererCanvasCull::Item` (`renderer_canvas_cull.h:45-106`) — server-side item extending `RendererCanvasRender::Item` with parent-canvas RID, z_index/z_relative/sort_y, visibility_layer, ysort fields.
- `_render_canvas_item_tree()` (`renderer_canvas_cull.cpp:71`) — allocates `z_list[Z_MAX - Z_MIN + 1]` of head/tail pointers (Z range hard-coded `[-4096, 4096]`).
- `_cull_canvas_item()` (`renderer_canvas_cull.cpp:304`) — recursively descends, composing `final_xform = parent_xform * self_xform`, applying pixel-snap, culling against `clip_rect`, computing absolute Z, appending to Z-bucket.
- `_attach_canvas_item_for_draw()` (`renderer_canvas_cull.cpp:192`) — inserts into the right Z-bucket linked list.
- Final step concatenates all per-Z buckets into a single linked list in ascending Z order (`renderer_canvas_cull.cpp:89-100`) and hands it to `canvas_render->canvas_render_items()`.

### Y-sort

When an item has `sort_y == true`, `_cull_canvas_item` flattens the y-sorted subtree into a stack-allocated array of size `_count_ysort_children + 1` (`renderer_canvas_cull.cpp:438-456`), populates `ysort_xform`/`ysort_modulate`/`ysort_index`, then `SortArray<Item *, ItemYSort> sorter; sorter.sort(...)` orders by `ysort_xform.columns[2].y` with `ysort_index` as a stable tiebreaker.

### Coordinate spaces

Five transform layers, applied in order:
1. **Local (Node2D)** — recomposed from position/rotation/scale/skew.
2. **Parent chain** — `final_xform = parent_xform * self_xform` from `_cull_canvas_item`.
3. **Canvas transform** — `viewport_set_canvas_transform`, driven by `Camera2D::_update_scroll` (`scene/2d/camera_2d.cpp:63`).
4. **Viewport global transform** — composed by `_canvas_get_transform` (`renderer_viewport.cpp:53-96`).
5. **Screen ortho** — `screen_transform.translate(-w/2,-h/2,0); scale(2/w, ±2/h, 1)` ([`rasterizer_canvas_gles3.cpp:332-335`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/rasterizer_canvas_gles3.cpp#L332)).

Shader: `gl_Position = screen_transform * canvas_transform * item.final_transform * vec4(vertex, 0, 1)`.

**Pixel snapping** is two-tier:
- `snap_2d_transforms_to_pixel` — culler rounds translation column.
- `snap_2d_vertices_to_pixel` — shader floors post-transform vertex (`StateBuffer.use_pixel_snap`).

### Lights (2D)

`RendererCanvasRender::Light` ([`renderer_canvas_render.h:54-130`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/renderer_canvas_render.h#L54)) — color/energy/height/scale/texture, mode (`POINT`/`DIRECTIONAL`), blend mode (`ADD`/`SUB`/`MIX`/`MASK`), z_min/z_max, layer_min/layer_max, item_mask/item_shadow_mask, shadow params, intrusive list pointers.

`LightOccluderInstance` (`renderer_canvas_render.h:508-534`) — silhouettes for shadow casting; rendered into the shadow atlas by `light_update_shadow()`.

Per-frame light culling: `RendererViewport::_draw_viewport` ([`renderer_viewport.cpp:466-538`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/renderer_viewport.cpp#L466)). Per-item match: `RasterizerCanvasGLES3::_record_item_commands` ([`rasterizer_canvas_gles3.cpp:847-855`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/rasterizer_canvas_gles3.cpp#L847)). Up to `MAX_LIGHTS_PER_ITEM = 16`.

### Viewports

[`servers/rendering/renderer_viewport.h:45-187`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/renderer_viewport.h#L45):
- `RID render_target`, `render_target_texture` (sub-viewport handle)
- `Transform2D global_transform` (master 2D camera)
- `HashMap<RID, CanvasData> canvas_map` — every attached canvas with layer/sublayer stacking

Viewports topologically sorted (`renderer_viewport.cpp:98-134`) so sub-viewports render before parents. Each viewport's `render_target` is also addressable as a regular texture (`viewport_get_texture()`), which is the foundation for in-world UI, mirrors, RTT, editor previews.

### Storage abstractions

Abstract interfaces in [`servers/rendering/storage/`](https://github.com/godotengine/godot/tree/fa6cad2/servers/rendering/storage):
- `RendererTextureStorage` (`texture_storage.h:36`) — also owns CanvasTexture (`:49-59`, multi-channel diffuse+normal+specular) and render targets (`:151-189`).
- `RendererMaterialStorage`, `RendererMeshStorage`, `RendererLightStorage`, `RendererParticlesStorage`.

GL implementations: [`drivers/gles3/storage/`](https://github.com/godotengine/godot/tree/fa6cad2/drivers/gles3/storage). See [§7](#7-the-gles3-driver).

---

## 7. The GLES3 driver

The "compatibility" renderer is a single codebase under [`drivers/gles3/`](https://github.com/godotengine/godot/tree/fa6cad2/drivers/gles3) that targets:
- OpenGL 3.3 Core (desktop)
- OpenGL ES 3.0 (Android/iOS)
- WebGL2 (browser)
- ANGLE (Windows, macOS)

It does **not** use `RenderingDevice` — it talks straight to `glXxx` via GLAD/EGL.

### Entry point

[`drivers/gles3/rasterizer_gles3.h:53`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/rasterizer_gles3.h#L53) — `RasterizerGLES3 : public RendererCompositor`.

Sub-rasterizers owned (`:64-81`):
- `GLES3::Config` — capability detection (see below).
- `GLES3::Utilities` — GPU timestamps, viewport queries.
- `GLES3::TextureStorage`, `MaterialStorage`, `MeshStorage`, `LightStorage`, `ParticlesStorage`.
- Effects: `CopyEffects`, `CubemapFilter`, `Glow`, `PostEffects`, `FeedEffects`.
- `RasterizerCanvasGLES3 *canvas`, `RasterizerSceneGLES3 *scene`.

`is_opengl()` returns `true`; `can_create_resources_async()` returns `false` — tells the dispatch macros to **defer resource creation onto the render thread** (you cannot create GL objects from any thread).

Constructor (`rasterizer_gles3.cpp:238`):
1. Load function pointers via GLAD (`eglGetProcAddress` wrapper, or `gladLoaderLoadGL`/`gladLoaderLoadGLES2`).
2. Install `glDebugMessageCallbackARB`/KHR.
3. Bootstrap shader-cache directory.
4. Construct every subsystem in dependency order.

### Per-frame plumbing

Thin: `begin_frame` (`rasterizer_gles3.cpp:101`) advances time and opens GPU timestamps; `end_frame` (`:119`) closes timestamps and calls `DisplayServer::swap_buffers()` or `glFinish`.

The compositor's job is to draw render-target textures back to the system framebuffer: `_blit_render_target_to_screen` (`rasterizer_gles3.cpp:397`) binds `TextureStorage::system_fbo` (default FBO, 0 on most platforms, non-zero on iOS/UIKit) and calls `copy_effects->copy_to_rect`/`copy_to_rect_3d`. The flip-Y is needed because Godot renders bottom-up.

### Shader system

[`drivers/gles3/shader_gles3.h:45`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/shader_gles3.h#L45) — `ShaderGLES3` base class. Each shader family (`canvas.glsl`, `scene.glsl`, `sky.glsl`, `particles.glsl`, `skeleton.glsl`, `tex_blit.glsl`, etc.) gets a generated `*.glsl.gen.h` subclass.

Three-tier model (`shader_gles3.h:77-81`):
- **Version** — one per user shader/material; holds source, code sections, uniforms, custom defines.
- **Variant** — compile-time choice for structurally different behavior (e.g. `mode_default` vs `mode_lighted`). All variants are compiled when a Version is initialized.
- **Specialization** — uint64 bitmask of `#define`s. Variants compiled with default mask first; non-default masks lazily on first bind.

Compilation flow (`shader_gles3.cpp:151-707`):
1. `version_create()` allocates a Version RID.
2. `version_set_code` stores user GLSL.
3. First `_version_bind_shader` calls `_initialize_version`, which tries `_load_from_cache` (binary blob from `glGetProgramBinary`).
4. On cache miss, `_compile_specialization` builds source, calls `glCreateShader`/`glShaderSource`/`glCompileShader`/`glLinkProgram`.
5. `_build_variant_code` prepends `#version 330` for desktop or `#version 300 es` for GLES, plus `precision highp` defaults, `samplerExternalOES` polyfill, multiview `gl_ViewID_OVR` boilerplate.
6. `_get_uniform_locations` calls `glGetUniformLocation`, `glGetUniformBlockIndex` + `glUniformBlockBinding`, and sets samplers to fixed slot indices via `glUniform1i`.

UBO/sampler bindings are **fixed per-shader at compile time** because GLES 3.0 / WebGL2 lack `layout(binding=N)` for samplers. Slot enums like `RasterizerCanvasGLES3::MATERIAL_UNIFORM_LOCATION = 4` (`rasterizer_canvas_gles3.h:159`).

Shader cache files use `GLSC` magic + `cache_file_version=3`. Cache is **skipped entirely on WebGL** (`shader_gles3.cpp:548-549, 634-635`) because WebGL2 exposes no `glGetProgramBinary`.

### Texture storage

[`drivers/gles3/storage/texture_storage.h:421`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/storage/texture_storage.h#L421).

`Texture` struct (`:156-249`): `GLuint tex_id`, target, format caches, render-target back-pointer, filter state cache. `gl_set_filter` (`:252+`) maps `CanvasItemTextureFilter` modes to `GL_NEAREST`/`GL_LINEAR` + anisotropy.

Format translation: `_get_gl_image_and_format` (`texture_storage.cpp:722`). For compressed formats it checks `Config::s3tc_supported`/`bptc_supported`/`etc2_supported`/`astc_supported` and sets `need_decompress = true` to fall back to CPU decompression when unsupported. DXT/BPTC/RGTC gated on desktop; ETC2 mandatory on GLES3/WebGL2; ASTC needs `GL_KHR_texture_compression_astc_*` or `WEBGL_compressed_texture_astc`.

Upload: `_texture_set_data` (`texture_storage.cpp:1983`). Uses `glTexImage2D`/`glTexSubImage3D` (not `glTexStorage2D`) for maximum compatibility.

`RenderTarget` (`:419`): FBO, color/depth textures, MSAA, multiview, optional backbuffer+SDF+velocity. Creation via `glGenFramebuffers` + `glFramebufferTexture2D`/`glFramebufferTextureMultiviewOVR`.

`TextureStorage::system_fbo` (`:668`) — the platform-default framebuffer ID. **0 on most platforms, non-zero on iOS** where UIKit owns the visible drawable.

### Material storage

[`drivers/gles3/storage/material_storage.h`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/storage/material_storage.h).

Two abstract bases: `ShaderData` (`:52`) and `MaterialData` (`:87`). Concrete pairs per shader-mode: `CanvasShaderData`/`CanvasMaterialData` (`:139, :185`), `SceneShaderData`/`SceneMaterialData`, `SkyShaderData`/`SkyMaterialData`, `ParticleProcessShaderData`/`ParticleProcessMaterialData`, `TexBlitShaderData`/`TexBlitMaterialData`.

`update_parameters_internal` (`material_storage.cpp:1100`) packs `Variant` values into the UBO byte buffer at offsets from `ShaderCompiler`, uploads with `glBufferData(GL_UNIFORM_BUFFER, …, GL_DYNAMIC_DRAW)` (orphaning pattern). Sampler textures rebound on `bind_uniforms()` to sequential `GL_TEXTUREn` slots.

### Mesh storage

[`drivers/gles3/storage/mesh_storage.h:243`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/storage/mesh_storage.h#L243).

`Mesh::Surface` (`:52`) holds `vertex_buffer`, `attribute_buffer`, `skin_buffer`, `index_buffer`, blend shapes.

The clever bit: **`Surface::Version`** (`:74-86`) memoizes a `GLuint vertex_array` per `(input_mask, motion_vectors_flag)`. Rather than rebuilding VAOs every frame, the storage caches one per shader-variant input layout. First use: `glGenVertexArrays` + `glVertexAttribPointer`s. Subsequent uses: just `glBindVertexArray`.

`MultiMesh` (`:194`) — double-buffered VBOs for instance data.

Skeleton transforms uploaded as a **texture**, not a UBO (`mesh_storage.h:236`), because GLES3/WebGL2 max UBO sizes are too small for character rigs.

### Config / capability detection

[`drivers/gles3/storage/config.h:52`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/storage/config.h#L52) — created first, queried by every other subsystem.

Constructor (`config.cpp:54`):
1. **Extension enumeration.** Desktop/mobile: `glGetIntegerv(GL_NUM_EXTENSIONS)` + `glGetStringi(GL_EXTENSIONS, i)`. **Web: `emscripten_webgl_get_supported_extensions()`** (`:64`).
2. **Compressed formats** (`:87-91`): BPTC/ASTC/S3TC/RGTC/ETC2/EAC.
3. **API split** (`:93-116`): if `is_gles_over_gl() == false` (desktop), enable float texture / unorm16 / s3tc / rgtc unconditionally. Otherwise check extensions; force-disable S3TC on Android+iOS (unreliable reports).
4. **Limits**: `MAX_TEXTURE_IMAGE_UNITS`, `MAX_TEXTURE_SIZE`, `MAX_VIEWPORT_DIMS`, `MAX_VERTEX_ATTRIBS`, `MAX_UNIFORM_BLOCK_SIZE` (clamped to 16K..1MB), `MAX_VERTEX_OUTPUT_COMPONENTS`/`MAX_FRAGMENT_INPUT_COMPONENTS`, `MAX_SAMPLES`.
5. **Multiview** (`:147-153`): `OCULUS_multiview` / `GL_OVR_multiview2`.
6. **Vendor workarounds**: `disable_particles_workaround` (Adreno 3xx), `disable_transform_feedback_shader_cache` (PowerVR), `polyfill_half2float` (off for ANGLE & WebGL).

### Platform GL-context creation

Each platform's `DisplayServer` owns a manager. Two parallel families:

**EGL path** (shared base):
- [`drivers/egl/egl_manager.h:40`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/egl/egl_manager.h#L40) — pure-virtual `EGLManager` with 5 hooks the subclass implements: `_get_platform_extension_name`, `_get_platform_extension_enum`, `_get_platform_api_enum` (`EGL_OPENGL_API` vs `EGL_OPENGL_ES_API`), `_get_platform_display_attributes`, `_get_platform_context_attribs`.
- Subclasses: `platform/linuxbsd/x11/gl_manager_x11_egl.{h,cpp}`, `platform/linuxbsd/wayland/egl_manager_wayland{,_gles}.{h,cpp}`, `platform/windows/gl_manager_windows_angle.{h,cpp}`, `platform/macos/gl_manager_macos_angle.{h,mm}`.
- Optional `EGL_ANDROID_blob_cache` hooks (`egl_manager.cpp:159-185`) write compiled program binaries to disk.

**Native paths**:
- X11/GLX: `platform/linuxbsd/x11/gl_manager_x11.{h,cpp}` — `glXChooseFBConfig` + `glXCreateContextAttribsARB`.
- Windows/WGL: `platform/windows/gl_manager_windows_native.{h,cpp}` — `wglCreateContextAttribsARB`.
- macOS legacy: `platform/macos/gl_manager_macos_legacy.{h,mm}` — `NSOpenGLContext`.
- iOS: `platform/ios/display_layer_ios.mm:97` — `EAGLContext initWithAPI:kEAGLRenderingAPIOpenGLES3`, present via `[context presentRenderbuffer:GL_RENDERBUFFER_OES]`.
- Android: standard `EGLManager` via Java `GLSurfaceView`.

**Web/WASM** (no EGL, no GLAD):
- [`platform/web/platform_gl.h:39-40`](https://github.com/godotengine/godot/blob/fa6cad2/platform/web/platform_gl.h#L39) — `glGetProcAddress`/`eglGetProcAddress` defined as `static_assert(false)`.
- [`platform/web/display_server_web.cpp:1134-1162`](https://github.com/godotengine/godot/blob/fa6cad2/platform/web/display_server_web.cpp#L1134) — `emscripten_webgl_init_context_attributes`, `majorVersion=2`, `explicitSwapControl=true`, then `emscripten_webgl_create_context`. `emscripten_webgl_enable_extension(ctx, "OVR_multiview2")`.
- [`platform/web/godot_webgl2.h:45-50`](https://github.com/godotengine/godot/blob/fa6cad2/platform/web/godot_webgl2.h#L45) — hand-written C wrappers for `glFramebufferTextureMultiviewOVR`, `glFramebufferTextureMultisampleMultiviewOVR`, `glGetBufferSubData` (not in WebGL2 core).

---

## 8. 2D batching in GLES3

This is the technical core for any 2D engine. Godot batches by recording into a large packed array of fixed-size `InstanceData` structs (one per drawn primitive), then issuing one `glDrawElementsInstanced` / `glDrawArraysInstanced` per batch. Per-instance data is fed via interleaved vertex attributes with `glVertexAttribDivisor(_, 1)`.

All citations: [`drivers/gles3/rasterizer_canvas_gles3.h/cpp`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/rasterizer_canvas_gles3.h) and [`drivers/gles3/shaders/canvas.glsl`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/shaders/canvas.glsl).

### Three layers of per-frame state

`RasterizerCanvasGLES3` keeps:

- **`State`** (`rasterizer_canvas_gles3.h:292-321`) — per-frame scratchpad. Owns `LocalVector<DataBuffer> canvas_instance_data_buffers` (multi-buffered VBOs), `LocalVector<Batch> canvas_instance_batches`, CPU-side `InstanceData *instance_data_array`, `LightUniform *light_uniforms`. Cursors `current_data_buffer_index`, `current_instance_buffer_index`, `current_batch_index`, `last_item_index` advance *across* multiple `_render_items` calls.

- **`DataBuffer`** (`rasterizer_canvas_gles3.h:284-290`) — one ring-buffer slot. Holds `Vector<GLuint> instance_buffers` (chain of equally sized VBOs that grow on demand), `light_ubo`, `state_ubo`, `last_frame_used`, and a `GLsync fence`. `canvas_render_items` (`:118-142`) checks the fence at start of every render-target pass; if still in flight, either `glClientWaitSync` (100ms) or allocates a fresh `DataBuffer` to avoid stall.

- **`Batch`** (`rasterizer_canvas_gles3.h:251-279`) — one draw call. Records: byte-relative `start` in VBO, `instance_count`, `instance_buffer_index`, source `tex` RID, `filter`/`repeat`, blend mode + LCD blend color, `clip` Item* (scissor rect), `material`/`material_data`, `vertex_input_mask`, `specialization` bitfield (`USE_NINEPATCH`, `USE_PRIMITIVE`, `USE_ATTRIBUTES`, `USE_INSTANCING`, `DISABLE_LIGHTING`), `command` + `command_type`, `primitive_points`, `flags`, `specular_shininess`.

### Batch-break triggers

Reading `_record_item_commands` ([`rasterizer_canvas_gles3.cpp:814-1291`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/rasterizer_canvas_gles3.cpp#L814)):

| Trigger | Lines |
|---|---|
| Clip rect change | `:602-606` |
| Material change | `:623-642` |
| Texture filter change | `:818-822` |
| Lights-disabled toggle (specialization bit flip) | `:873-876` |
| Texture repeat change | `:924-927` |
| Blend mode or LCD blend color change | `:929-933` |
| Texture RID change inside RECT/NINEPATCH/PRIMITIVE | `:938, :1027, :1123` |
| POLYGON, MESH, MULTIMESH, PARTICLES (always) | `:1095, :1179` |
| CLIP_IGNORE toggle | `:1257-1271` |
| Instance buffer overflow (16384 entries default) | `_add_to_batch` `:1547-1569` |

`_new_batch` (`:1571-1592`) copies the current batch's properties forward, zeroes `instance_count`, sets `start = previous.start + previous.instance_count`.

### InstanceData layout (128 bytes / 8 vec4)

[`rasterizer_canvas_gles3.h:201-228`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/rasterizer_canvas_gles3.h#L201). `static_assert`-ed at 128 bytes:

| Slot | Field | Purpose |
|---|---|---|
| 0 | `world[0..3]` | First two columns of 2x3 transform |
| 1 | `world[4..5]` + `color_texture_pixel_size[2]` | Translation + 1/textureSize |
| 2 | RECT: `modulation` / PRIM: `points[0..3]` | Per-instance color, or primitive verts |
| 3 | RECT: `msdf`/`ninepatch_margins` / PRIM: `points[4..5]+uvs[0..1]` | MSDF params or 9-patch L/T/R/B |
| 4 | RECT: `dst_rect` / PRIM: `uvs[2..5]` | Destination rect or UVs |
| 5 | RECT: `src_rect` / PRIM: `colors[0..3]` | Source UV rect or packed half-float colors |
| 6 | RECT: pad / PRIM: `colors[4..5]` | Padding or last colors |
| 7 | `flags`, `instance_uniforms_ofs`, `lights[4]` | INSTANCE_FLAGS_*, lights packed 4×uint8 into uvec4 |

Uploaded as a single `GL_ARRAY_BUFFER` (not UBO despite some comments) and re-interpreted as 8 interleaved vec4 attributes (locations 8–15) by `_enable_attributes` (`rasterizer_canvas_gles3.cpp:1594-1605`):

```c
for (i = 8; i < 14; i++) {
    glVertexAttribPointer(i, 4, GL_FLOAT, ..., sizeof(InstanceData), offset+(i-8)*16);
    glVertexAttribDivisor(i, 1);
}
glVertexAttribIPointer(14, 4, GL_UNSIGNED_INT, ...);  // flags+offset+lights as uvec4
glVertexAttribIPointer(15, 4, GL_UNSIGNED_INT, ...);
```

In the shader the same slots appear as `attrib_A` … `attrib_H` ([`canvas.glsl:42-87`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/shaders/canvas.glsl#L42)).

Upload uses `glMapBufferRange(..., GL_MAP_WRITE_BIT | GL_MAP_UNSYNCHRONIZED_BIT)` (`rasterizer_canvas_gles3.cpp:674-678, :1558-1560`); WebGL falls back to `glBufferSubData`. The fence + multi-buffer scheme is what makes unsynchronized maps safe.

### The draw loop

Three nested layers:

**`canvas_render_items`** (`rasterizer_canvas_gles3.cpp:108-574`) — per-viewport entry. Waits/rotates DataBuffer; packs canvas lights into `state.light_uniforms`; builds `StateBuffer` UBO (canvas/screen transforms, modulate, time, SDF rects); walks the linked list calling `_render_items` at natural break points (`backbuffer_copy`, canvas-group start/owner, `MAX_RENDER_ITEMS - 1`).

**`_render_items`** (`rasterizer_canvas_gles3.cpp:576-812`) — recording + flushing. `canvas_begin`, walks items dispatching to `_record_item_commands`, uploads instance data, iterates `state.canvas_instance_batches`: clip rect → material bind → `canvas_shader.version_bind_shader(version, variant, specialization)` → batch uniforms → blend-mode state → `_render_batch`.

**`_record_item_commands`** (`rasterizer_canvas_gles3.cpp:814-1291`) — per-command:
1. Update `world[6]` (2x3 transform) into next `instance_data_array[r_index]` slot.
2. Zero rect/modulation/light fields.
3. Write per-light packed indices.
4. Check batch-breaking conditions.
5. Fill union members per command type.
6. Call `_add_to_batch(r_index, r_batch_broken)`.

`TYPE_TRANSFORM`, `TYPE_CLIP_IGNORE`, `TYPE_ANIMATION_SLICE` don't emit instances — they mutate state for subsequent commands.

**`_render_batch`** (`rasterizer_canvas_gles3.cpp:1299-1545`) — dispatcher:

| Command type | Draw |
|---|---|
| RECT / NINEPATCH | `data.indexed_quad_array` (6 indices `{0,2,1,3,2,0}`) + `glDrawElementsInstanced(GL_TRIANGLES, 6, ..., instance_count)` |
| POLYGON | polygon's own VAO + `glDrawElementsInstanced(prim, count, ..., 1)` — always 1 instance |
| PRIMITIVE | `data.canvas_quad_array` + `glDrawArraysInstanced(GL_TRIANGLES, 0, primitive_points, instance_count)` |
| MESH/MULTIMESH/PARTICLES | mesh surface's VAO + bind multimesh's instance VBO with its own divisor + `glDrawElementsInstanced` |

### Texture binding strategy

**Single texture per batch.** No texture arrays, no canvas atlases, no bindless. Any `tex` RID change forces a new batch. Binding in `_bind_canvas_texture` ([`rasterizer_canvas_gles3.cpp:2243-2332`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/rasterizer_canvas_gles3.cpp#L2243)).

A `CanvasTexture` is three textures: diffuse → unit 0, normal → `max_units-6`, specular → `max_units-7`. Reserved high units carry engine-owned textures: light atlas (`max_units-2`), shadow atlas (`max_units-3`), backbuffer color (`max_units-4`), SDF (`max_units-5`).

This works on every OpenGL ES 3.0-class target (incl. ANGLE, WebGL2, mobile GPUs without `ARB_bindless_texture`). Cost: `n` distinct sprite sheets ⇒ at least `n` draw calls. Atlases are pre-packed in editor.

### Light interaction with batching

Each instance carries up to **16 light indices** packed into 4 uint32s + a 16-bit shadow_mask in flags (`rasterizer_canvas_gles3.h:51-63, :90`). Per-instance light *content* does **not** break batches — both 0-light and 5-light items can sit in the same batch. The **lighting on/off** state *does* break batches (the `DISABLE_LIGHTING` specialization bit).

All lights uploaded once per frame into a single `LightData` UBO (`canvas_uniforms_inc.glsl:67-86`), capped at `max_lights_per_render = 256`. Shadow render is a separate pass via `CanvasOcclusionShaderGLES3` and `canvas_occlusion.glsl`.

### Custom shader/material

100 sprites with 100 distinct `ShaderMaterial`s = 100 draw calls. No de-duplication. Each material's UBO is bound to `MATERIAL_UNIFORM_LOCATION = 4`.

A material whose shader sets `uses_screen_texture` triggers a backbuffer copy (`canvas_render_items:429-437`); `uses_sdf` triggers SDF render; `uses_time` requests redraw. These force `_render_items` flushes mid-list. **A single sprite with a screen-reading shader can cost two batch flushes plus a framebuffer blit.**

### MultiMesh and particles

Explicitly **not batched with other items** — `_record_item_commands` calls `_new_batch` unconditionally (`:1179`). Each multimesh = exactly one draw call regardless of instance count.

The trick: the canvas's `InstanceData` is bound on attribs 8–15 with divisor = `instance_count` (one record shared across all instances), while the multimesh's own GL buffer is bound on attribs 1, 2, 5 with divisor 1 (`rasterizer_canvas_gles3.cpp:1486-1511`). The shared record carries modulate/world/lights/flags; per-instance color and custom data come from the multimesh's packed buffer (8 floats 2D xform + 4 packed halfs color+custom).

10,000 instanced sprites = one mesh VAO + one multimesh VBO + one `glDrawElementsInstanced` call.

### The canvas shader

[`drivers/gles3/shaders/canvas.glsl`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/shaders/canvas.glsl) uses Godot's `#[modes]`/`#[specializations]` preprocessor (`:2-13`). Key variants:

- `USE_ATTRIBUTES = false` (default for RECT/NINEPATCH): vertex shader generates a unit quad procedurally from `gl_VertexID % 6` (`canvas.glsl:209-223`). **The procedural quad uses an explicit `if/else if` chain rather than `vec2 arr[6]` because that pattern crashes Adreno 320/330** — a real-world portability concession baked into the shader.
- `USE_ATTRIBUTES = true`: real vertex stream at locations 0/3/4 (polygons, meshes). Combined with `USE_INSTANCING`, locations 1/2/5 carry the multimesh stream.
- `USE_PRIMITIVE`: vertex data read from `attrib_C`..`attrib_G` selected by `gl_VertexID % 3` (`canvas.glsl:157-177`).

Per-instance draw data exported as `flat out` varyings (`canvas.glsl:90-103`) so the fragment shader can re-read with zero per-pixel cost. Matching `flat in` at `:303-330`.

Vertex transform (`canvas.glsl:239-280`):

```glsl
mat4 model_matrix = mat4(
  vec4(read_draw_data_world_x, 0.0, 0.0),
  vec4(read_draw_data_world_y, 0.0, 0.0),
  vec4(0.0, 0.0, 1.0, 0.0),
  vec4(read_draw_data_world_ofs, 0.0, 1.0));
// optional: model_matrix = model_matrix * transpose(mat4(instance_xform0, ...));
vertex = (canvas_transform * (model_matrix * vec4(vertex, 0, 1)).xy);
gl_Position = screen_transform * vec4(vertex, 0, 1);
```

`#CODE : VERTEX` and `#GLOBALS` markers (`:255`, `:129`) are user-code injection points.

Fragment loop reads `light_array[]` from LightData UBO, decodes 4 light indices per uint32, samples normal/specular if `BATCH_FLAGS_DEFAULT_*_USED` bits set.

---

## 9. TTF font rendering

Godot decouples *all* text logic from the scene tree and renderer through a pure-virtual `TextServer` interface.

### TextServer abstraction

[`servers/text/text_server.h:47`](https://github.com/godotengine/godot/blob/fa6cad2/servers/text/text_server.h#L47) — `TextServer : public RefCounted` defines ~200 virtual methods in three groups:
- Feature/locale queries (`has_feature`, `is_locale_right_to_left`).
- **Font interface** (`create_font`, `font_set_data`, `font_render_glyph`, `font_draw_glyph`, ...).
- **Shaped-text-buffer interface** (`create_shaped_text`, `shaped_text_add_string`, `shaped_text_shape`, `shaped_text_get_glyphs`, `shaped_text_draw`).

Every long-lived object — a font, a shaped buffer — is an opaque `RID`. The `TS` macro (`text_server.h:703`) accesses the active server via `TextServerManager` (`:668`).

A **shaped text buffer** contains UTF-32 source + UTF-16 mirror, a list of spans (substring + font list + size + OpenType features + language), runs (BiDi-level + script), the resulting glyph array, metrics, and intermediate caches (BiDi/script iterators, HarfBuzz buffer).

`Glyph` struct ([`text_server.h:634-657`](https://github.com/godotengine/godot/blob/fa6cad2/servers/text/text_server.h#L634)) — universal currency between server and renderer: `start`/`end` source offsets, `count` of glyphs in grapheme, grapheme `flags` (`GRAPHEME_IS_*`), `x_off`/`y_off`, `advance`, `font_rid`, `font_size`, font-specific `index` (or Unicode codepoint), `span_index`.

**Subpixel positioning bits and LCD-layout bits are packed into the high bits of `index`** when used as a cache key (bits 24-26 LCD layout, bits 27-28 X subpixel shift; `text_server_adv.cpp:4288-4304`).

`shaped_text_substr` (`:525`) returns a *child* RID for one wrapped line without re-shaping — important for line-break performance.

### Advanced TextServer (FreeType + HarfBuzz + ICU)

[`modules/text_server_adv/text_server_adv.h:100`](https://github.com/godotengine/godot/blob/fa6cad2/modules/text_server_adv/text_server_adv.h#L100) — production backend. Pulls in:
- `<ft2build.h>` + `FT_FREETYPE_H`, `FT_STROKER_H`, `FT_MULTIPLE_MASTERS_H`
- `<hb.h>`, `<hb-ft.h>`, `<hb-icu.h>`
- ICU: `ubidi.h`, `ubrk.h`, `uchar.h`, `uscript.h`, `uspoof.h`, `unorm2.h`

Three core types:
- `FontAdvanced` (`text_server_adv.h:289-371`) — one *font face*. Owns source bytes, `FT_Face`, per-face config (AA, hinting, MSDF flag, subpixel, embolden, transform, variation coords, OT features), and `HashMap<Vector2i, FontForSizeAdvanced *> cache` keyed by `(size_in_26.6, outline_thickness)`.
- `FontForSizeAdvanced` (`:238-274`) — sized variant. `ascent`/`descent`, `FT_Size fsize`, `hb_font_t *hb_handle`, `Vector<ShelfPackTexture> textures`, `HashMap<int32_t, FontGlyph> glyph_map`.
- `FontGlyph` (`:228`) — single rasterized cell: `texture_idx`, `rect` (dst relative to pen), `uv_rect` (atlas region), `advance`.

**Shaping pipeline** in `_shaped_text_shape` (`text_server_adv.cpp:7459`):
1. `ScriptIterator` partitions text into same-script runs (ICU `uscript_getScript` + emoji detection).
2. `UBiDi *` iterator with `ubidi_setPara` (`:7538-7558`); enumerate via `ubidi_countRuns` + `ubidi_getVisualRun`.
3. Intersect each BiDi run with each script range and span, then `_shape_run` (`:7072`).

`_shape_run` (`:7202-7225`): `hb_buffer_clear_contents`, `hb_buffer_set_direction/script/language`, `hb_buffer_add_utf32` over `sd->text` with `(item_offset, item_length)`, `hb_shape(hb_font, ...)`. Read back via `hb_buffer_get_glyph_infos`/`positions`. `HB_GLYPH_FLAG_UNSAFE_TO_BREAK` → `GRAPHEME_IS_CONNECTED` (`:7303`).

Fallback chain: on codepoint-0 cluster, retry with next font in priority list; finally `OS::get_system_font_path_for_text` via `_find_sys_font_for_text` (`:6011`).

**ICU usage**: line breaking via `ubrk_open(UBRK_LINE, ...)` (`:6560-6591`), word breaking `UBRK_WORD` (`:6836`), `UBRK_LINE_HARD`/`SOFT` → `GRAPHEME_IS_BREAK_HARD`/`SOFT`. Cache `UBreakIterator` per locale, clone cheaply with `ubrk_clone` (`:7045-7069`).

### Fallback TextServer (no ICU, no HarfBuzz)

[`modules/text_server_fb/text_server_fb.h:67`](https://github.com/godotengine/godot/blob/fa6cad2/modules/text_server_fb/text_server_fb.h#L67) — lighter implementation. Same font structures (FreeType, MSDF, subpixel positioning, embedded bitmaps, SVG-in-OT) but **no HarfBuzz or ICU**.

Shaping (`text_server_fb.cpp:4880`): one codepoint per glyph. Iterates `char32_t`s; probes each font for `_font_has_char`; applies `_font_get_kerning` (`:5022`). **No GSUB/GPOS, no ligatures, no contextual alternates, no mark positioning, no bidi reordering, no Unicode-aware line breaking.**

What you lose vs Advanced (per `FEATURE_*` enum at `text_server.h:176`): `FEATURE_BIDI_LAYOUT`, `FEATURE_SHAPING`, `FEATURE_KASHIDA_JUSTIFICATION`, `FEATURE_BREAK_ITERATORS`, `FEATURE_CONTEXT_SENSITIVE_CASE_CONVERSION`, `FEATURE_UNICODE_IDENTIFIERS`, `FEATURE_UNICODE_SECURITY`, `FEATURE_USE_SUPPORT_DATA`.

What you keep: FreeType rasterization, MSDF, subpixel, vertical layout, kerning, bitmap & color fonts, variable-font axes, default OT features, system-font fallback.

Reasonable target for a portable game engine that needs Latin/Cyrillic/Greek/CJK-without-shaping with small binary size.

### Glyph rasterization

`_ensure_glyph` (`text_server_adv.cpp:1311+`) — driven on demand:
1. FT load flags from Hinting (`HINTING_NONE`→`FT_LOAD_NO_HINTING`, `LIGHT`→`FT_LOAD_TARGET_LIGHT`, `NORMAL`→`FT_LOAD_TARGET_NORMAL`; force-autohinter → `FT_LOAD_FORCE_AUTOHINT`; color → `FT_LOAD_COLOR`).
2. `FT_Get_Advance` + `FT_Load_Glyph`.
3. Subpixel shift: `FT_Outline_Translate(outline, xshift, 0)` (1/2 or 1/4 pixel via high bits of glyph key).
4. `FT_Outline_Embolden` + `FT_Outline_Transform`.
5. `FT_Render_Mode`: `MONO`/`NORMAL`/`LCD`/`LCD_V` from AA setting.
6. `FT_Render_Glyph` → `FT_Bitmap` → `rasterize_bitmap`.

`rasterize_bitmap` (`text_server_adv.cpp:1154`): `FT_PIXEL_MODE_MONO`/`GRAY` → `FORMAT_LA8` (L=255, A=coverage), `BGRA` → `FORMAT_RGBA8`, `LCD`/`LCD_V` → RGBA8 with subpixel per channel.

**Atlas allocator** is `find_texture_pos_for_glyph` (`text_server_adv.cpp:824`) — walks `ShelfPackTexture`s using shelf-packing (`Shelf::alloc_shelf`, `ShelfPackTexture::pack_rect` at `text_server_adv.h:162-221`). New page sized `MAX(size * 0.125, 256)` rounded to PoT, clamped to 1024 (bitmap) or 2048 (MSDF). Atlases initialized to white-alpha-zero so bilinear filtering doesn't bleed.

**MSDF support** uses `msdfgen` via `rasterize_msdf` (`text_server_adv.cpp:983`): walks FT outline with `FT_Outline_Decompose` callbacks, builds `msdfgen::Shape`, normalizes, runs `_generateMTSDF_threaded` on `WorkerThreadPool`, post-processes with `msdfErrorCorrection`. Result is RGBA8. MSDF rasterized **once** at `msdf_source_size` (default 48px); GPU shader handles distance-field interpolation at draw size.

### Font resource

[`scene/resources/font.h:45`](https://github.com/godotengine/godot/blob/fa6cad2/scene/resources/font.h#L45) — `Font : public Resource` is user-facing. Caches `TextLine`/`TextParagraph` shaped objects in LRU keyed on `(text, size, width, jst_flags, brk_flags, direction, orientation)`. Recursive `fallbacks` chain (max 64 depth).

Subclasses:
- `FontFile` (`:188`) — disk-backed. Holds raw bytes, AA/MSDF/fixed_size/hinting/subpixel/oversampling, language/script/feature overrides. Load: `FontFile::load_dynamic_font` (`font.cpp:2094`) reads via `FileAccess::get_file_as_bytes`, pushes through `TS->font_set_data_ptr`. FreeType opens with `FT_OPEN_MEMORY` via `FT_StreamRec` (`text_server_adv.cpp:1588-1601`). Also loads legacy BMFont via `load_bitmap_font` (`:1478`).
- `FontVariation` (`:417`) — base font + variation axes, embolden, face index, transform, features.
- `SystemFont` (`:490`) — names + italic/weight/stretch resolved at runtime via `OS::get_system_font_path`.

### Dynamic sizing, oversampling, DPI

**One atlas page set per `(face, pixel_size, outline_thickness)`.** Size key = `Vector2i(size * 64, outline_thickness)` (26.6 fixed). Sizes 14 and 28 of same TTF = two independent `FontForSizeAdvanced` instances. No shared mipmaps.

`_ensure_cache_for_size` (`text_server_adv.cpp:1544`): `FT_New_Size` + `FT_Activate_Size` + `FT_Request_Size`. For color emoji with fixed strikes: pick closest via `FT_Select_Size`, record ratio in `fd->scale`.

**Two oversampling mechanisms**:
1. Per-font: `font_set_oversampling` multiplier; drawing divides atlas rect by factor (`text_server_adv.cpp:4347, :4371-4373`).
2. Per-viewport: static `TextServer::vp_oversampling` (`text_server.h:233`), reference-counted in `oversampling_levels` (`text_server_adv.h:276-281`), quantized to 1/64.

**Subpixel positioning**: same glyph at multiple horizontal phases (1/2 or 1/4 px). Phase encoded in bits 27-28 of glyph key; `FT_Outline_Translate(outline, xshift, 0)` shifts by 1/16 or 1/32 of px × phase. Auto thresholds: 1/4 phase ≤16px, 1/2 phase ≤20px, off above.

**MSDF and fixed-size bitmap fonts bypass oversampling** (`text_server_adv.cpp:4265`).

### Drawing path — Label/RichTextLabel

[`scene/gui/label.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/scene/gui/label.cpp): each paragraph has `text_rid` (master shaped buffer) and `Vector<RID> lines_rid` (substring buffers).

`_shape()` (`:170+`):
```
TS->create_shaped_text
TS->shaped_text_set_direction
TS->shaped_text_add_string(rid, text, font->get_rids(), font_size, features, lang)
TS->shaped_text_set_bidi_override (from structured-text parser)
TS->shaped_text_tab_align
TS->shaped_text_get_line_breaks(width, 0, autowrap_flags)  -> break offsets
TS->shaped_text_substr  -> per-line RIDs
TS->shaped_text_overrun_trim_to_width  (ellipsis)
TS->shaped_text_fit_to_width  (justification)
```

Draw (`NOTIFICATION_DRAW`, `label.cpp:412`):
```
TS->font_draw_glyph(font_rid, canvas, font_size, pos + (x_off,y_off), glyph_index, color)
```

`_font_draw_glyph` (`text_server_adv.cpp:4243`) issues one of three RenderingServer canvas commands:
- `canvas_item_add_texture_rect_region` — normal glyphs
- `canvas_item_add_lcd_texture_rect_region` — LCD AA active
- `canvas_item_add_msdf_texture_rect_region` — MSDF

Outlines/shadows are separate passes via `draw_glyph_outline`/`draw_glyph_shadow` reading the **separate** outline cache (`(size, outline)` size key with non-zero `y`) so outlines and fills don't stomp each other in the atlas.

### Knobs

`TextServer::Hinting` (`text_server.h:160`): NONE/LIGHT/NORMAL → FT load targets.
`TextServer::FontAntialiasing` (`:51`): NONE/GRAY/LCD.
`FontLCDSubpixelLayout` (`:57`): HRGB/HBGR/VRGB/VBGR, packed in bits 24-26 of glyph key.
`SubpixelPositioning` (`:166`): DISABLED/AUTO/ONE_HALF/ONE_QUARTER.

`font_set_embolden` — synthetic boldness via `FT_Outline_Embolden`.
`font_set_transform` — synthetic italic via `FT_Outline_Transform`.
`font_set_variation_coordinates` — `FT_Set_Var_Design_Coordinates`.
`font_set_disable_embedded_bitmaps` — `FT_LOAD_NO_BITMAP`.
`font_set_modulate_color_glyphs` — color tint for color emoji.
`font_set_keep_rounding_remainders` — accumulate sub-pixel advance to prevent drift.

MSDF: `font_set_multichannel_signed_distance_field`, `font_set_msdf_pixel_range` (default 16), `font_set_msdf_size` (default 48).

---

## 10. BitmapFont rendering

**Godot does not have a dedicated `BitmapFont` class.** The legacy Godot 3.x `BitmapFont` is a backwards-compatibility alias to `FontFile`:

```cpp
// scene/register_scene_types.cpp:1097
ClassDB::add_compatibility_class("BitmapFont", "FontFile");
```

Everything funnels through `FontFile` ([`scene/resources/font.h:178`](https://github.com/godotengine/godot/blob/fa6cad2/scene/resources/font.h#L178)). For bitmap fonts loaded from `.fnt`, `_load_bitmap_font` forces:

```cpp
// scene/resources/font.cpp:1485-1492
antialiasing = FONT_ANTIALIASING_NONE;
mipmaps = false;
msdf = false;
force_autohinter = false;
hinting = HINTING_NONE;
disable_embedded_bitmaps = true;
set_fixed_size(base_size);
```

Server-side, a bitmap-loaded font is a `FontFallback`/`FontAdvanced` whose FreeType `face` pointer is `nullptr` and whose `FontForSizeFallback::glyph_map` is pre-populated by the loader.

### Importer

[`editor/import/resource_importer_bmfont.{h,cpp}`](https://github.com/godotengine/godot/blob/fa6cad2/editor/import/resource_importer_bmfont.cpp) — `ResourceImporterBMFont`. Recognizes `.font` and `.fnt`, outputs `FontFile` saved as `.fontdata`. Options: `fallbacks`, `compress`, `scaling_mode` (Disabled/Integer/Fractional → `TextServer::FIXED_SIZE_SCALE_*`).

Thin wrapper — delegates to `FontFile::_load_bitmap_font`.

### Loader

[`scene/resources/font.cpp:1482-2092`](https://github.com/godotengine/godot/blob/fa6cad2/scene/resources/font.cpp#L1482) — handles both BMFont variants:
- Binary parser (magic `B,M,F,\x03`, block types 1–5): `font.cpp:1512+`
- Text-format parser: `font.cpp:1772+`

Public `FontFile::load_bitmap_font(p_path)` at `font.cpp:1478`, bound at `font.cpp:918` — usable at runtime from GDScript.

### Glyph storage — same as TTF

After parsing each BMFont `char` block (`font.cpp:1726-1735`):

```cpp
set_glyph_advance(0, base_size, idx, advance);
set_glyph_offset(0, Vector2i(base_size, 0), idx, offset);
set_glyph_size(0, Vector2i(base_size, 0), idx, size);
set_glyph_uv_rect(0, Vector2i(base_size, 0), idx, uv_rect);
set_glyph_texture_idx(0, Vector2i(base_size, 0), idx, texture_idx * (packed ? 4 : 1) + ch_off);
```

These funnel into `TextServerFallback::_font_set_glyph_uv_rect` (`text_server_fb.cpp:2401`) → `FontForSizeFallback::glyph_map[p_glyph]` (`HashMap<int32_t, FontGlyph>`, `text_server_fb.h:192`). `FontGlyph` (`:169-176`) is identical to what FreeType rasterization produces.

Atlas pages: `Vector<ShelfPackTexture>`. For bitmap fonts the shelf packer is **bypassed** — `_font_set_texture_image` (`text_server_fb.cpp:2080-2107`) stores the full BMFont page image directly.

`_ensure_glyph` short-circuits when `face == nullptr`, returning pre-populated `glyph_map` entry instead of rasterizing.

### Multi-page atlases

BMFont multi-page handling: iterate `pages` block, increment `page` counter per filename, `ImageLoader::load_image` per PNG, `set_texture_image(0, Vector2i(base_size, 0), page, img)`. Glyphs carry `texture_idx = page * (packed ? 4 : 1) + ch_off`. At draw, `_font_draw_glyph` indexes `ffsd->textures[fgl.texture_idx]` and emits a `draw_rect_region` for that specific page.

Packed (4 glyphs per RGBA) is unpacked at load time via `_convert_packed_8bit`/`_convert_packed_4bit`/`_convert_rgba_4bit`/`_convert_mono_8bit`/`_convert_mono_4bit` (`scene/resources/font.h:228-232`).

### Kerning, metrics

`set_kerning(0, base_size, Vector2i(first, second), Vector2(amount, 0))` → `TextServerFallback::_font_set_kerning` → `FontForSizeFallback::kerning_map` (`HashMap<Vector2i, Vector2>`). Read during shaping; applied to previous glyph's advance.

Ascent/descent: `set_cache_ascent(0, base_size, ascent)`, `set_cache_descent(0, base_size, height - ascent)` (`font.cpp:2088-2089`).

**Underline position/thickness default to 0 for bitmap fonts** — be aware if your engine relies on them.

### Pixel-perfect rendering — **NOT automatic**

**Godot does not force nearest-neighbor sampling for bitmap fonts.** Filtering is a property of the `CanvasItem` issuing the draw, not the font.

The `CanvasItem::TextureFilter` enum (`scene/main/canvas_item.cpp:1543-1550`) — `TEXTURE_FILTER_NEAREST`, `LINEAR`, mipmap variants — is inherited from parent/viewport. Pixel-perfect requires either:
1. Setting the `Label`/`RichTextLabel`/owning `CanvasItem`'s `texture_filter` to `TEXTURE_FILTER_NEAREST`, or
2. Project-wide via viewport's `default_canvas_item_texture_filter`.

`_font_draw_glyph` does `cpos.x = Math::floor(cpos.x); cpos.y = Math::floor(cpos.y)` when `scale == 1.0` (`text_server_fb.cpp:2995-2998`) — guards against subpixel jitter when no oversampling/scaling is active.

The bitmap-font load forces `mipmaps = false` and `antialiasing = NONE`, which prevents mipmap generation and disables the LCD subpixel path. **There is no engine path that says "this font is bitmap, force nearest sampling on the canvas command"** — that responsibility is pushed up to the scene/CanvasItem layer.

### Draw path — identical to TTF

`TextServerFallback::_font_draw_glyph` (`text_server_fb.cpp:2885-3026`) ends in:

```cpp
ffsd->textures[fgl.texture_idx].texture->draw_rect_region(
    p_canvas, Rect2(cpos, csize), fgl.uv_rect, modulate, false, false);
```

— the **same** `CANVAS_ITEM_COMMAND_RECT` that any other textured quad uses. Bitmap fonts fall through to plain `draw_rect_region` because `msdf == false && lcd_aa == false`.

For a portable engine: Godot treats a bitmap font as "a FontFile whose `glyph_map` was filled in by a parser rather than by a rasterizer". The renderer is oblivious to the source — it sees only `(atlas_texture, uv_rect, dst_rect, modulate)` tuples. **There is no `BitmapFontCommand` or specialized batch type.**

---

## 11. Portability across platforms

### One subdirectory per platform

[`platform/`](https://github.com/godotengine/godot/tree/fa6cad2/platform) — each subdir is a self-contained port. Required pieces:
- `detect.py` — SCons probe (`can_build()`, `get_opts()`, `get_flags()`, `configure()`).
- `SCsub` — source-file enumeration.
- `platform_config.h` — platform-only headers (e.g. Linux includes `<alloca.h>`).
- `os_<name>.{h,cpp,mm}` — `OS` subclass.
- `display_server_<name>.{h,cpp,mm}` — `DisplayServer` subclass.
- `godot_<name>.cpp` (or `main_ios.mm`, `web_main.cpp`, `java_godot_lib_jni.cpp`) — entry point.

Top-level [`SConstruct:77-109`](https://github.com/godotengine/godot/blob/fa6cad2/SConstruct#L77) auto-discovers: iterates every subdirectory, imports its `detect.py`, calls `can_build()`, registers options/flags/exporters/APIs. No central list.

[`platform/SCsub`](https://github.com/godotengine/godot/blob/fa6cad2/platform/SCsub) generates `register_platform_apis.gen.cpp` from per-platform `api/api.cpp` files via [`platform/platform_builders.py`](https://github.com/godotengine/godot/blob/fa6cad2/platform/platform_builders.py).

### DisplayServer registration table

[`servers/display/display_server.h:79-96`](https://github.com/godotengine/godot/blob/fa6cad2/servers/display/display_server.h#L79) — static `server_create_functions[MAX_SERVERS]` and `register_create_function(name, factory, get_drivers_func)`. Each platform calls this at startup (e.g. `DisplayServerWeb::register_web_driver()` at `platform/web/display_server_web.cpp:1238-1240`).

Method `has_feature(Feature)` lets cross-platform code probe at runtime instead of `#ifdef`s.

Platform subclasses:
| Platform | File |
|---|---|
| Linux/X11 | `platform/linuxbsd/x11/display_server_x11.{h,cpp}` |
| Linux/Wayland | `platform/linuxbsd/wayland/display_server_wayland.{h,cpp}` |
| Windows | `platform/windows/display_server_windows.{h,cpp}` |
| macOS | `platform/macos/display_server_macos*.{h,mm}` |
| Android | `platform/android/display_server_android.{h,cpp}` |
| iOS | `platform/ios/display_server_ios.{h,mm}` |
| Web/WASM | `platform/web/display_server_web.{h,cpp}` |
| Headless | `servers/display/display_server_headless.{h,cpp}` |

### OS vs DisplayServer split

`OS` ([`core/os/os.h`](https://github.com/godotengine/godot/blob/fa6cad2/core/os/os.h)) owns everything *not* tied to a window: process lifecycle, command-line, locale, time, env, dynamic libs, threads, filesystem paths, TLS entropy, system fonts, MIDI, video adapter info, main loop pointer. **`OS` is headless and can exist without `DisplayServer`** — that's how `--headless` works.

Pure-virtual methods include `initialize`, `initialize_joypads`, `set_main_loop`, `finalize`, `execute`, `create_process`, `kill`, `get_datetime`, `delay_usec`, `get_ticks_usec`, `_check_internal_feature_support`.

Per-platform subclasses:
| Platform | File |
|---|---|
| Linux | `platform/linuxbsd/os_linuxbsd.{h,cpp}` (extends `OS_Unix` from `drivers/unix/os_unix.cpp`) |
| Windows | `platform/windows/os_windows.{h,cpp}` (no Unix base) |
| macOS | `platform/macos/os_macos.{h,mm}` |
| iOS | `platform/ios/os_ios.{h,mm}` (shares `drivers/apple_embedded` with visionOS) |
| Android | `platform/android/os_android.{h,cpp}` (extends `OS_Unix`) |
| Web | `platform/web/os_web.{h,cpp}` (extends `OS_Unix`) |

### WebAssembly / Web

The most instructive port — every assumption about I/O, threading, and main loop is different.

**Build pipeline** ([`platform/web/detect.py`](https://github.com/godotengine/godot/blob/fa6cad2/platform/web/detect.py)):
- Swaps compiler to `emcc`/`em++` (`:106-109`).
- Enforces Emscripten ≥4.0.0; forces `arch=wasm32`, `vulkan=False`, `optimize=size` (`:78-94`).
- Link flags: `-sINITIAL_MEMORY=<N>MB`, `-sALLOW_MEMORY_GROWTH=1`, `-sWASM_BIGINT`, `-sMODULARIZE=1 -sEXPORT_NAME='Godot'`, `-sENVIRONMENT=web,worker` (no Node), `-sINVOKE_RUN=0`, `-sEXIT_RUNTIME=1`.
- OpenGL: `-sMAX_WEBGL_VERSION=2 -sOFFSCREEN_FRAMEBUFFER=1 -sGL_ENABLE_GET_PROC_ADDRESS=0` (`:258-266`).
- [`platform/web/SCsub`](https://github.com/godotengine/godot/blob/fa6cad2/platform/web/SCsub) links JS libraries (`--js-library`): `library_godot_audio.js`, `library_godot_display.js`, `library_godot_input.js`, `library_godot_webgl2.js`, `library_godot_os.js`.
- Output: one `.wasm`, one Emscripten-generated `.js`, wrapping `godot.engine.js` exposing the `Engine` class.

**JS↔C++ bridge** ([`platform/web/godot_js.h`](https://github.com/godotengine/godot/blob/fa6cad2/platform/web/godot_js.h)): ~70 `extern "C"` functions implemented in `--js-library` files. Callbacks come back through `WASM_EXPORT` static methods on `DisplayServerWeb` (header `:125-156`). `WASM_EXPORT` = `__attribute__((visibility("default")))`. Replaces the OS event loop entirely.

**Main loop** — browsers don't allow blocking. [`platform/web/web_main.cpp:175`](https://github.com/godotengine/godot/blob/fa6cad2/platform/web/web_main.cpp#L175):
```cpp
emscripten_set_main_loop(main_loop_callback, -1, false);
```
Callback (`:80-111`) runs one iteration; tracks `target_ticks` for FPS limit; bails early if not time yet. On exit, replaces loop with `exit_callback` for async IDBFS sync.

`OS_Web::add_frame_delay` is **a no-op when `PROXY_TO_PTHREAD_ENABLED`** (`os_web.cpp:200-204`) — sleeping is illegal on the main thread.

**Virtual filesystem** — Emscripten's `FS`:
- IDBFS mounted at `/userfs` (and `/home/web_user/` when `TOOLS_ENABLED`).
- `platform/web/js/libs/library_godot_os.js` defines `GodotFS.init` via `FS.mount(IDBFS, {}, path)` and `FS.syncfs(true, ...)`.
- Writes are **not** automatically persistent. `FileAccessUnix::close_notification_func = file_access_close_callback` marks FS dirty; main loop calls `godot_js_os_fs_sync` periodically.
- Asset loading: `platform/web/js/engine/preloader.js` `fetch()`es PCKs/WASM with `ReadableStream` progress, inserts into FS before `Engine.start()` calls `callMain`.

**Threading** — opt-in (`detect.py:273-285`). When enabled:
- `-sUSE_PTHREADS=1 -sPTHREAD_POOL_SIZE=... -sWASM_MEM_MAX=2048MB`.
- Requires `SharedArrayBuffer` → requires Cross-Origin isolation.
- Bundled dev server [`platform/web/serve.py:22-27`](https://github.com/godotengine/godot/blob/fa6cad2/platform/web/serve.py#L22) emits `Cross-Origin-Opener-Policy: same-origin` + `Cross-Origin-Embedder-Policy: require-corp`.
- Runtime check: `Features.isSharedArrayBufferAvailable()` and `Features.isCrossOriginIsolated()` in `platform/web/js/engine/features.js:44-99`.
- Alternative `proxy_to_pthread=yes` mode (`-sPROXY_TO_PTHREAD=1`) moves the entire main loop onto a Web Worker, leaving DOM thread responsive — incompatible with WASM dynamic linking.

**WebGL2 context** ([`platform/web/display_server_web.cpp:1134-1162`](https://github.com/godotengine/godot/blob/fa6cad2/platform/web/display_server_web.cpp#L1134)):
```cpp
EmscriptenWebGLContextAttributes attributes;
emscripten_webgl_init_context_attributes(&attributes);
attributes.majorVersion = 2;
attributes.explicitSwapControl = true;
attributes.antialias = false;
webgl_ctx = emscripten_webgl_create_context(canvas_id, &attributes);
emscripten_webgl_make_context_current(webgl_ctx);
emscripten_webgl_enable_extension(webgl_ctx, "OVR_multiview2");
RasterizerGLES3::make_current(false);  // false = GLES, not desktop GL
```
Present: `emscripten_webgl_commit_frame()` (because `explicitSwapControl = true`).

**WebGL2 quirks**:
- No `glGetProgramBinary` → no shader binary cache (`shader_gles3.cpp:548-549, 634-635`).
- No `glGetStringi(GL_EXTENSIONS)` → uses `emscripten_webgl_get_supported_extensions()` (`config.cpp:64`).
- Hand-written wrappers for `glFramebufferTextureMultiviewOVR`/`glGetBufferSubData` ([`godot_webgl2.h:45-50`](https://github.com/godotengine/godot/blob/fa6cad2/platform/web/godot_webgl2.h#L45)).
- `glGetProcAddress`/`eglGetProcAddress` are compile-time errors ([`platform_gl.h:39-40`](https://github.com/godotengine/godot/blob/fa6cad2/platform/web/platform_gl.h#L39)).

**Audio**: `AudioDriverWorklet` preferred (AudioWorklet + SharedArrayBuffer); `AudioDriverScriptProcessor` fallback (`platform/web/audio_driver_web.h:114-190`).

**GDExtension dynamic linking** — optional. Switches to `MAIN_MODULE=1`/`SIDE_MODULE=2`, producing `godot.wasm` + `godot.side.wasm` so extension `.wasm`s can be `dlopen`'d at runtime.

### Mobile — Android

Three layers:
1. Java/Kotlin: `platform/android/java/lib/src/main/java/org/godotengine/godot/` — `GodotActivity`, `GodotFragment`, render views.
2. JNI: `platform/android/java_godot_*` and `java_godot_lib_jni.cpp`.
3. Native: `os_android.cpp`/`display_server_android.cpp`.

`GodotFragment` creates a `GodotRenderView` — either `GodotGLRenderView` (`extends GLSurfaceView`) or `GodotVulkanRenderView`. The render view drives the engine: it owns the EGL/Vulkan context and calls `GodotLib.step()` ([`java_godot_lib_jni.cpp:284`](https://github.com/godotengine/godot/blob/fa6cad2/platform/android/java_godot_lib_jni.cpp#L284)) on the GL thread.

`OS_Android::main_loop_iterate(&should_swap_buffers)` (`platform/android/os_android.cpp:380-399`) returns whether to swap; actual `eglSwapBuffers` is on the Java side.

`DisplayServerAndroid::get_rendering_drivers_func` advertises `opengl3` and (if compiled) `vulkan`. Selection via `check_vulkan_global_context` with optional `fallback_to_opengl3`.

Filesystem: `file_access_android.cpp` (APK assets via `AAssetManager`), `file_access_filesystem_jandroid.cpp` (scoped storage via Java bridge).

### Mobile — iOS

Default renderer is Metal; GLES3 optional. Entry: `main_ios.mm:44` (`apple_embedded_main`). UIKit calls into `drivers/apple_embedded/godot_app_delegate.h`.

`display_layer_ios.h` defines `GDTMetalLayer` (`CAMetalLayer`) and, when `GLES3_ENABLED`, `GDTOpenGLLayer` (`CAEAGLLayer`). The `godot_view_ios` `UIView` hosts whichever layer was chosen.

Main loop via `CADisplayLink` ([`drivers/apple_embedded/godot_view_apple_embedded.mm:195-270`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/apple_embedded/godot_view_apple_embedded.mm#L195)). `drawView` callback pauses link to avoid re-entrancy, drains run-loop sources via `CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.0, TRUE)`, calls `[self.renderer renderOnView:self]` → `OS_AppleEmbedded::iterate()` → `Main::iteration()`.

### Build feature flags

Preprocessor: `GLES3_ENABLED`, `VULKAN_ENABLED`, `D3D12_ENABLED`, `METAL_ENABLED`, `WEB_ENABLED`, `ANDROID_ENABLED`, `UNIX_ENABLED`, `TOOLS_ENABLED`. Used sparingly — most variation is via DisplayServer/OS virtual dispatch. They mainly gate inclusion of platform-specific source files and rendering-driver enumeration (e.g. `DisplayServerWindows::get_rendering_drivers_func` at `:8228-8246`).

The Web port disables Vulkan via `"vulkan": False` in `get_flags()` — no Vulkan code compiled into WASM.

### Input abstraction

[`core/input/input.h:78`](https://github.com/godotengine/godot/blob/fa6cad2/core/input/input.h#L78) — `Input` thread-safe singleton.

Platforms create `InputEvent` subclasses and push via `Input::get_singleton()->parse_input_event(event)` (`:396`).

[`core/input/input_event.h`](https://github.com/godotengine/godot/blob/fa6cad2/core/input/input_event.h) — single file, ~582 lines, full hierarchy:
- `InputEvent` (`:52`) — base.
- `InputEventFromWindow` (`:97`).
- `InputEventWithModifiers` (`:110`) — includes `command_or_control_autoremap` (one binding works as Cmd on macOS, Ctrl elsewhere).
- `InputEventKey` (`:150`) — physical scancode + locale keycode + label + Unicode codepoint.
- `InputEventMouseButton` (`:232`), `InputEventMouseMotion` (`:267`).
- `InputEventJoypadButton` (`:340`), `InputEventJoypadMotion` (`:312`).
- `InputEventScreenTouch` (`:371`), `InputEventScreenDrag` (`:400`).
- Gestures: `InputEventGesture`/`Magnify`/`Pan` (`:487-535`).
- `InputEventAction` (`:452`), `InputEventMIDI` (`:536`), `InputEventShortcut` (`:582`).

Gamepad mappings: SDL-derived `core/input/gamecontrollerdb.txt` + `default_controller_mappings.h`. Same GUID maps to same logical layout across all OSes.

---

## 12. Cross-cutting takeaways

A consolidated checklist for designing a portable, OpenGL-based engine inspired by Godot.

### Architecture
1. **Three-tier seam**: `RenderingServer` (abstract, RID-typed) → `RendererCompositor` (backend factory) → per-domain abstract interfaces (Canvas, Storage, etc.). Backend selection via function pointer registered by the windowing layer.
2. **Skip `RenderingDevice`-style abstraction** unless you also want Vulkan/D3D12/Metal. For OpenGL-only, mimic the `drivers/gles3/` layout.
3. **Two singletons**: a *headless* `OS` (process/filesystem/time/threads) and a *display-bound* `DisplayServer` (windows/input/clipboard/swap_buffers/vsync). The renderer depends on neither directly — it receives a GL/native surface from DisplayServer at init.

### Threading
4. **Game thread vs render thread, with a `CommandQueueMT`**. The queue is small (<300 LOC); lift it. Two-stage `allocate_rid()` / `initialize_rid()` lets the game thread publish RIDs immediately while GL object creation defers to the render thread.
5. **One frame of pipelining**: `RS::sync()` blocks game thread on previous frame's render completion; `RS::draw()` pushes next frame.

### RIDs
6. **64-bit opaque handle = 32-bit index + 32-bit validator**, with the validator's high bit reserved for "uninitialized". Chunked storage so live pointers don't move; thread-safe with internal `Mutex` and atomic `max_alloc`.

### 2D pipeline
7. **CanvasItem owns a server-side `Item` with a linked list of `Command`s**, allocated from 4 KiB blocks that are recycled across frames (clear = `usage = 0`, not free).
8. **A closed, small set of command types** (Godot uses 10) keeps the rasterizer simple.
9. **Z-bucket sort + Y-sort** for ordering: bucket-sort items into a per-Z linked-list array, concatenate in Z order. Y-sort is a sub-pass that flattens a subtree and stable-sorts by world-Y.
10. **Five explicit transform layers**: local → final (parent chain) → canvas → viewport global → screen ortho. Two-tier pixel snap (transform-level + vertex-level).

### Batching
11. **One unit quad VAO + one instance-data VBO interpreted as 8 interleaved vec4 attribs with `glVertexAttribDivisor`**. Single `glDrawElementsInstanced` per batch.
12. **Procedural quad from `gl_VertexID % 6` works on WebGL2 and GLES3** — but use `if/else if` chains, not array literals (Adreno 320/330 crashes on the array form).
13. **`Batch` struct + `_new_batch` splitter** that copies state forward. Every batch-breaking property goes through one path.
14. **Ring-buffered VBOs gated by `glFenceSync`** make `GL_MAP_UNSYNCHRONIZED_BIT` safe. Fall back to `glBufferSubData` on WebGL.
15. **One texture per batch + reserved high texture units for engine-owned textures** (atlas, shadow, backbuffer, SDF, normal, specular). Atlas-pack sprite sheets in your editor pipeline.
16. **Specialization bits on shader variants** collapse `mode_default/mode_lighted/USE_NINEPATCH/USE_PRIMITIVE/USE_ATTRIBUTES/USE_INSTANCING/DISABLE_LIGHTING/DISABLE_LIGHTING` into one source file.
17. **MultiMesh/particles are *not* batched with items** — separate instanced draw with the canvas-instance-data divisor set to total instance count (one record shared across instances).
18. **Light-on/off breaks batches; per-light content does not.** Pack up to 16 light indices per instance into 4 uint32s; encode shadow_mask in 16 bits of flags.

### Shaders
19. **Variant + specialization model with `#define`-driven specialization**. Compile all variants on first init; lazily compile non-default specializations on first bind.
20. **Cache compiled programs on disk** via `glGetProgramBinary` on desktop/mobile; skip caching on WebGL2.
21. **Fixed UBO binding-point enums in C++**. GLES3/WebGL2 lack `layout(binding=N)` for samplers — declare slots in enums and bind via `glBindBufferBase` + `glUniform1i`.
22. **Per-input-mask VAO memoization keyed on the shader's enabled attributes** to avoid per-frame `glVertexAttribPointer` storms.

### Capability detection
23. **One `Config` struct populated at startup** with extensions, limits, vendor workarounds. Branch on `Config::*_supported` everywhere, not on raw `glGetString`.
24. **Embed vendor workarounds**: disable transform-feedback shader cache on PowerVR, disable particles on Adreno 3xx, force-disable S3TC on Android+iOS, disable half2float polyfill on ANGLE/WebGL.

### Text rendering
25. **TextServer abstraction**: a singleton interface that owns fonts and shaped buffers as RIDs. Two implementations: an *advanced* one (FreeType + HarfBuzz + ICU) and a *fallback* one (FreeType only, codepoint-per-glyph). Cross-platform code only sees the abstract API.
26. **Shaped buffer = source UTF-32 + spans + runs + glyph array + cached BiDi/script iterators.** Substr produces a child RID without re-shaping (essential for line-break performance).
27. **One atlas page set per `(face, pixel_size, outline_thickness)`** with shelf-packing. Subpixel positioning encodes phase in high bits of glyph cache key. Outline glyphs go to a separate atlas (different size key) to avoid stomping fills.
28. **Two oversampling mechanisms**: per-font multiplier and per-viewport global. Quantize to 1/64 to bound atlas count. MSDF and fixed-size bitmap fonts bypass.
29. **No dedicated BitmapFont path**: load `.fnt` into the same `FontGlyph`/atlas structures as TTF; the draw path is identical (`canvas_item_add_texture_rect_region`). Pixel-perfect bitmap rendering is the *consumer's* responsibility — set `CanvasItem::TextureFilter = NEAREST` at the scene level.
30. **MSDF for scalable glyphs**: rasterize once at a fixed source size with `msdfgen`; the GPU shader handles distance-field interpolation. Receive `pixel_range * draw_size / source_size` so the antialiasing band stays visually constant across scales.

### Main loop & platforms
31. **One `Main::iteration()` function called by every platform's outer loop**. Returns `bool exit`.
32. **Fixed-step physics accumulator + sliding window stabilization** (12-frame `accumulated_physics_steps` window) + delta smoothing snapped to refresh-rate integer multiples.
33. **OS-level throttle with `target_ticks` drift bounding** (not `sleep` in the renderer).
34. **Platform diversity in *when* iteration is called**:
   - Linux/Windows: while-loop with sleep
   - macOS: `CFRunLoopObserver` on `kCFRunLoopBeforeWaiting`
   - Android: JNI `GodotLib.step()` from `GLSurfaceView` render thread
   - iOS: `CADisplayLink` callback
   - Web: `emscripten_set_main_loop`
35. **Auto-discovery build system**: scan `platform/` directories, no central enum of supported platforms.

### Web/WASM specifics
36. **Target WebGL2 only.** No WebGL1. No Vulkan.
37. **No proc-loaders on Web** — make `glGetProcAddress`/`eglGetProcAddress` compile-time errors.
38. **Use `emscripten_webgl_*` not EGL.** Set `majorVersion=2, explicitSwapControl=true`; call `emscripten_webgl_commit_frame` to present.
39. **Define a C-ABI FFI header** (Godot's `godot_js.h`) backed by `--js-library` files for JS-side input/audio/IDBFS/display callbacks.
40. **Mount IDBFS for persistence; sync explicitly on writes.** Wire `FileAccessUnix::close_notification_func` to mark FS dirty.
41. **Threading requires `SharedArrayBuffer` + cross-origin isolation.** Ship `COOP: same-origin` + `COEP: require-corp` headers. Runtime-detect `crossOriginIsolated` and fail fast.
42. **Skip the shader binary cache on WebGL2** — `glGetProgramBinary` doesn't exist there.
43. **Use `emscripten_webgl_get_supported_extensions()` not `glGetStringi(GL_EXTENSIONS)`** on Web.

### Input
44. **One polymorphic `InputEvent` hierarchy.** Every platform translates native events into the same tree (touch is a sibling of mouse, not a mode of it).
45. **SDL-derived gamepad GUID database** for cross-platform controller mapping.

---

## Appendix — quick file index

### Server / abstract
- [`servers/rendering/rendering_server.h`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/rendering_server.h)
- [`servers/rendering/rendering_server_default.h`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/rendering_server_default.h) / [`.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/rendering_server_default.cpp)
- [`servers/rendering/renderer_compositor.h`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/renderer_compositor.h)
- [`servers/rendering/renderer_canvas_render.h`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/renderer_canvas_render.h)
- [`servers/rendering/renderer_canvas_cull.h`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/renderer_canvas_cull.h) / [`.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/renderer_canvas_cull.cpp)
- [`servers/rendering/renderer_viewport.h`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/renderer_viewport.h) / [`.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/servers/rendering/renderer_viewport.cpp)
- [`servers/rendering/storage/`](https://github.com/godotengine/godot/tree/fa6cad2/servers/rendering/storage)

### GLES3 driver
- [`drivers/gles3/rasterizer_gles3.h`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/rasterizer_gles3.h) / [`.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/rasterizer_gles3.cpp)
- [`drivers/gles3/rasterizer_canvas_gles3.h`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/rasterizer_canvas_gles3.h) / [`.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/rasterizer_canvas_gles3.cpp)
- [`drivers/gles3/shader_gles3.h`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/shader_gles3.h) / [`.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/shader_gles3.cpp)
- [`drivers/gles3/storage/`](https://github.com/godotengine/godot/tree/fa6cad2/drivers/gles3/storage)
- [`drivers/gles3/shaders/canvas.glsl`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/gles3/shaders/canvas.glsl) + `canvas_uniforms_inc.glsl`, `stdlib_inc.glsl`, `canvas_occlusion.glsl`, `canvas_sdf.glsl`

### GL context managers
- [`drivers/egl/egl_manager.h`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/egl/egl_manager.h) / [`.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/drivers/egl/egl_manager.cpp)
- `platform/{linuxbsd,windows,macos,android,ios,web}/...gl_manager*.{h,cpp,mm}`

### Text
- [`servers/text/text_server.h`](https://github.com/godotengine/godot/blob/fa6cad2/servers/text/text_server.h) / [`.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/servers/text/text_server.cpp)
- [`modules/text_server_adv/text_server_adv.h`](https://github.com/godotengine/godot/blob/fa6cad2/modules/text_server_adv/text_server_adv.h) / [`.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/modules/text_server_adv/text_server_adv.cpp)
- [`modules/text_server_fb/text_server_fb.h`](https://github.com/godotengine/godot/blob/fa6cad2/modules/text_server_fb/text_server_fb.h) / [`.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/modules/text_server_fb/text_server_fb.cpp)
- [`scene/resources/font.h`](https://github.com/godotengine/godot/blob/fa6cad2/scene/resources/font.h) / [`.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/scene/resources/font.cpp)
- [`scene/gui/label.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/scene/gui/label.cpp), [`scene/gui/rich_text_label.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/scene/gui/rich_text_label.cpp)
- [`editor/import/resource_importer_bmfont.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/editor/import/resource_importer_bmfont.cpp)

### Main loop / OS / Display
- [`main/main.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/main/main.cpp)
- [`main/main_timer_sync.h`](https://github.com/godotengine/godot/blob/fa6cad2/main/main_timer_sync.h) / [`.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/main/main_timer_sync.cpp)
- [`core/os/os.h`](https://github.com/godotengine/godot/blob/fa6cad2/core/os/os.h) / [`.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/core/os/os.cpp)
- [`servers/display/display_server.h`](https://github.com/godotengine/godot/blob/fa6cad2/servers/display/display_server.h)
- [`scene/main/scene_tree.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/scene/main/scene_tree.cpp)

### Platforms
- [`platform/`](https://github.com/godotengine/godot/tree/fa6cad2/platform) — one subdir per platform
- [`platform/web/`](https://github.com/godotengine/godot/tree/fa6cad2/platform/web) — Web/WASM port (see `web_main.cpp`, `display_server_web.cpp`, `godot_js.h`, `godot_webgl2.h`, `os_web.cpp`, `detect.py`, `SCsub`, `js/`)
- [`platform/android/`](https://github.com/godotengine/godot/tree/fa6cad2/platform/android) — Android port (Java + JNI)
- [`platform/ios/`](https://github.com/godotengine/godot/tree/fa6cad2/platform/ios) — iOS port

### Core templates
- [`core/templates/rid.h`](https://github.com/godotengine/godot/blob/fa6cad2/core/templates/rid.h)
- [`core/templates/rid_owner.h`](https://github.com/godotengine/godot/blob/fa6cad2/core/templates/rid_owner.h)
- [`core/templates/command_queue_mt.h`](https://github.com/godotengine/godot/blob/fa6cad2/core/templates/command_queue_mt.h)

### Scene side
- [`scene/main/canvas_item.h`](https://github.com/godotengine/godot/blob/fa6cad2/scene/main/canvas_item.h) / [`.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/scene/main/canvas_item.cpp)
- [`scene/main/canvas_layer.h`](https://github.com/godotengine/godot/blob/fa6cad2/scene/main/canvas_layer.h)
- [`scene/2d/node_2d.h`](https://github.com/godotengine/godot/blob/fa6cad2/scene/2d/node_2d.h)
- [`scene/2d/camera_2d.cpp`](https://github.com/godotengine/godot/blob/fa6cad2/scene/2d/camera_2d.cpp)
- [`core/input/input.h`](https://github.com/godotengine/godot/blob/fa6cad2/core/input/input.h)
- [`core/input/input_event.h`](https://github.com/godotengine/godot/blob/fa6cad2/core/input/input_event.h)
