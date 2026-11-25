# 0095. The CPU renderer draws desktop and libretro games, by choice and as a fallback

- Status: Superseded by [0099](0099-engine-files-maps-files-with-memmap2.md) (its dependency set only)
- Date: 2026-11-25
- Supersedes: [0090](0090-symphonia-decodes-mp3-and-ogg-vorbis.md) (its dependency set only)

## Context

A desktop with no working OpenGL and a libretro frontend that offers no GL
context could not run a game at all: both hosts ended at start-up.
`engine-soft` draws the same scene without a GPU
([ADR 0092](0092-a-cpu-renderer-and-a-host-for-gpu-less-sticks.md)),
and a game bound for a GPU-less device wants to be seen on a desktop with
that renderer first. Of the engines read for precedent only SDL has a CPU
renderer (commit d6fbbbe): it is last in the order tried, a driver named by
`SDL_RENDER_DRIVER` that cannot start is an error, and the application may
name one too. Godot (b251066), Bevy (ae61521) and LÖVE (ef388d4) fall back
between GPU drivers and let the person override on the command line or by
an environment variable.

## Decision

- Desktop and libretro can draw with `engine-soft`. Android, iOS and the web
  cannot. The person running the game chooses, once, at start:
  `--renderer <auto|opengl|software>` or `RGE_RENDERER` on desktop, the core
  option "Renderer" on libretro. `opengl` and `software` are strict: one that
  cannot start is an error. On desktop a value that is none of the three is
  an error; a core reads one as `auto`, since a frontend offers only the
  three and may hold a value saved by another version of the core.
- `auto`, the default, is OpenGL, and the CPU renderer when OpenGL is not
  there to use: on desktop no display configuration, context or surface, or
  a context the GL renderer marks unsupported
  (`engine_glow::ContextUnsupported`); on libretro a frontend that refuses
  every context request. A GL renderer that fails on a context that passed
  those checks is an error. Nothing falls back after start.
- A fallback is said where the person sees it: the window's first title and
  standard error on desktop, a frontend message and the log on libretro.
- A game has no say (`GameConfig` is unchanged), and nothing tells it which
  renderer runs.
- The desktop shows the picture with `softbuffer` 0.4 (rust-windowing, with
  winit and glutin; its X11 and Wayland backends only), in a plain window.
  libretro hands the frontend the frame as XRGB8888, which a core of this
  engine already required of its frontend.
- The picture's size and what is kept between frames follow the rules the
  GL hosts follow ([ADR 0060](0060-clear-mode-keeps-the-frame-in-an-offscreen-image.md)); a side
  past the 4096 pixels the renderer draws is drawn smaller and scaled.
- Dependency set: as in 0090, with `softbuffer` added to `engine-native` on
  desktop targets, and `engine-soft` a dependency of `engine-native`
  (desktop) and `engine-libretro`.

## Consequences

A game runs where it could not start, and can be tried on the CPU on any
desktop. What differs from OpenGL is written for game authors in the docs
("The CPU renderer"): textures and the scaled picture are not filtered, and
a few mesh cases are slower or less exact (`spec/backlog.md`). A fallback
can be many times slower than OpenGL and still looks like the game working,
which is why it is announced, and why the desktop smoke and the RetroArch
legs of the libretro smoke name their renderer, a strict choice that cannot
fall back; the RetroArch legs also check in the log which one drew. (The
GLES harness of the libretro smoke leaves the option alone and asserts on
the frames OpenGL drew.) Left for later, in `spec/backlog.md` ("CPU Renderer
Follow-ups"): a game-facing preference, which SDL's precedent supports and
no game has needed; the other three hosts; linear filtering.
