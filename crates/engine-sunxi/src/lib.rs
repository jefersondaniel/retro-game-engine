//! A host for Allwinner sticks with no GPU: the game draws on the CPU and the
//! display engine scales the frame to the television.
//!
//! A device host beside the engine's five (ADR 0092). Originally written
//! for an H133 HDMI game stick (two Cortex-A7 cores, 256 MiB, Allwinner's
//! Tina Linux 5.4 kernel). It runs as an ordinary program and takes over
//! the display without a window system or GL.
//!
//! The SJGAM M21/M22 button layout is read directly from evdev. The M22
//! portrait LCD scanout is rotated before presenting so projection and
//! aspect ratio are calculated in the handheld's landscape orientation.
//! The device layout is documented in [MyMinUI's M21/M22 platform].
//!
//! [MyMinUI's M21/M22 platform]: https://github.com/Turro75/MyMinUI/blob/main/workspace/m21/platform/platform.c
//!
//! Entry point: [`run`], called from a `main` with the game's type; the
//! launchers under `examples/` do that for two of the example games, and
//! `examples/host_check.rs` walks through what this host does around drawing,
//! for checking on a device with a screenshot at each step. It is not
//! wired into `engine::run!`. The program takes the directory holding the
//! game's assets as its first argument (the current directory otherwise).
//!
//! The parts:
//! - `display.rs`: frame buffers from ION, shown as a display-engine layer
//!   scaled to the screen; vsync and device events from the kernel.
//! - `engine_soft`: the CPU renderer that draws into those buffers.
//! - `audio.rs`: the engine's mix to the HDMI PCM device.
//! - `input.rs`: gamepads from `/dev/input`.
//! - `session.rs`: the engine's state and the order of a frame.
//! - `logging.rs`: `engine::log` records to stderr.
//!
//! The game ends when it asks to quit, when the process gets SIGINT or
//! SIGTERM, or when a player holds Select and Start together for a second: a
//! stick has no keyboard and no window to close.
//!
//! What a game does not get here: the present colour; a present filter (the
//! display engine's scaler always smooths) and a render resolution other than
//! the logical size (both settings are kept for the game to read back, and
//! change nothing); linear filtering (see `engine_soft`); a
//! keyboard or pointer; rumble; and the `user://` and `app://` asset roots.
//! The screen around a frame that does not fill it is asked to take the clear
//! colour and has only been seen black (`display.rs`).
//! `ClearMode::Never` and `FrameImage::Kept` work, at the cost of drawing
//! into ordinary memory and copying the frame to the display (about a
//! millisecond at 640x360): the display's own buffers are too slow to read.
//!
//! Environment: `ENGINE_SUNXI_STATS=<frames>` prints timings every that many
//! frames; `ENGINE_SUNXI_FRAMES=<count>` stops after that many frames;
//! `ENGINE_SUNXI_LOG_INPUT=1` prints gamepad events; `ENGINE_SUNXI_THREADS=1`
//! draws with one core instead of both.
//!
//! Everything here needs Linux and compiles to nothing elsewhere.

#![cfg(target_os = "linux")]

mod audio;
mod display;
mod input;
mod logging;
mod session;
mod stats;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use engine_core::Game;

use session::Session;

/// Set by SIGINT and SIGTERM, so the game ends between frames and saved data
/// is written.
static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn stop(_signal: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}

/// Run `G` until it asks to quit, a player holds Select and Start, or the
/// process is told to stop.
pub fn run<G: Game>() -> anyhow::Result<()> {
    let root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .map_or_else(std::env::current_dir, Ok)?;
    let save_root = root.join("save");
    let frames: Option<u64> = std::env::var("ENGINE_SUNXI_FRAMES")
        .ok()
        .and_then(|value| value.parse().ok());

    // SAFETY: the handler only stores to an atomic.
    unsafe {
        libc::signal(libc::SIGINT, stop as *const () as libc::sighandler_t);
        libc::signal(libc::SIGTERM, stop as *const () as libc::sighandler_t);
    }

    // Before the game is built, so what it logs while starting is seen.
    logging::install();
    let mut session = Session::<G>::new(G::config(), root, save_root)?;
    let mut frame = 0u64;
    while !STOP.load(Ordering::Relaxed) && !session.wants_quit() {
        session.tick()?;
        frame += 1;
        if frames.is_some_and(|limit| frame >= limit) {
            break;
        }
    }
    Ok(())
}
