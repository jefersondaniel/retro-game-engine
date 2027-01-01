//! An experimental host for the PlayStation Vita: the game draws with GXM,
//! the console's own graphics interface.
//!
//! A device host beside the engine's five, as `engine-sunxi` is (ADR 0092,
//! ADR 0106). It has run in the Vita3K emulator only, never on a console.
//!
//! Entry points: `run`, or `run_from` for a game whose files are not in its
//! package, called from a `main` with the game's type; the
//! launchers under `examples/` do that for every example game. It is not
//! wired into `engine::run!`. `scripts/vita/build.sh` builds and packages
//! them, and is the only thing here that needs VitaSDK: for every other
//! target this crate is empty, so the workspace builds without it.
//!
//! The parts:
//! - `gxm.rs` and `gxm/`: the renderer. It shares nothing with `engine-gl`;
//!   both draw what `engine_core::host` extracts.
//! - `gxp.rs`: the shader pair, written out as GPU instructions.
//! - `geometry.rs`, `texels.rs`: what the renderer computes on the CPU.
//! - `audio.rs`: the engine's mix to `sceAudioOut`.
//! - `input.rs`, `touch.rs`: the buttons, sticks and front touch panel.
//! - `session.rs`: the engine's state and the order of a frame.
//! - `logging.rs`: `engine::log` records to the debug output.
//! - `failure.rs`: an error or panic that ends the game, shown until a button is pressed.
//! - `sys.rs`: the system calls all of that makes.
//!
//! Assets are read from the content folder, under the paths the game uses: the
//! package (`app0:`), or the folder on the memory card given to `run_from`.
//! Saved data goes to `ux0:data/rge/`, in a folder named by the game's
//! `storage_id`.
//!
//! The screen is 960x544, and pixel art looks even only at a whole scale. What
//! `Projection::Letterbox`, the default, makes of common sizes:
//!
//! | `internal_resolution` | Scale | Bars |
//! |---|---|---|
//! | 480x272 | 2x | none; the best fit for pixel art |
//! | 320x180 | 3x | 2 pixels above and below |
//! | 960x544 | 1x | none |
//! | 640x360 | 1.5x, uneven | 2 pixels above and below |
//! | 384x216 | 2.5x, uneven | 2 pixels above and below |
//! | 320x240 | 2.27x, uneven | about 117 pixels at each side |
//! | 640x480 | 1.13x, uneven | about 117 pixels at each side |
//!
//! `Projection::IntegerScale` keeps the scale whole with wider bars instead:
//! 320x240 is then drawn at 2x, as 640x480.
//!
//! What a game does not get here: a keyboard, rumble, the `user://` and
//! `app://` asset roots, the rear touch panel, and more than one finger or
//! controller. Files are read, not mapped (ADR 0098). `ctx.focused` is always
//! true: the system stops the whole program while its menu is open.
//!
//! The modules that only compute are also built for tests on any machine.

// There, what only the renderer calls has no caller.
#![cfg_attr(not(target_os = "vita"), allow(dead_code))]

#[cfg(target_os = "vita")]
mod audio;
#[cfg(any(target_os = "vita", test))]
mod failure;
#[cfg(any(target_os = "vita", test))]
mod geometry;
#[cfg(target_os = "vita")]
mod gxm;
#[cfg(any(target_os = "vita", test))]
mod gxp;
#[cfg(target_os = "vita")]
mod input;
#[cfg(target_os = "vita")]
mod logging;
#[cfg(target_os = "vita")]
mod session;
#[cfg(target_os = "vita")]
mod sys;
#[cfg(any(target_os = "vita", test))]
mod texels;
#[cfg(any(target_os = "vita", test))]
mod touch;

#[cfg(target_os = "vita")]
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};

#[cfg(target_os = "vita")]
use anyhow::Context;

/// Where the package's files are.
#[cfg(target_os = "vita")]
const CONTENT_ROOT: &str = "app0:";
/// Where saved data goes, on the memory card.
#[cfg(target_os = "vita")]
const SAVE_ROOT: &str = "ux0:data/rge";

/// Bytes of the C heap, which Rust allocates from too. The C library reads
/// this symbol at start, takes it all then and never asks for more. A program
/// has 365 MiB of main memory, which its package asks for (ADR 0114), for this,
/// thread stacks, the GPU's small textures and those video memory has no room for.
#[cfg(target_os = "vita")]
#[used]
#[no_mangle]
pub static _newlib_heap_size_user: u32 = 160 * 1024 * 1024;

/// Bytes of the main thread's stack, read by the system at start; its own
/// default of 256 KiB is less than Rust programs expect.
#[cfg(target_os = "vita")]
#[used]
#[no_mangle]
pub static sceUserMainThreadStackSize: u32 = 2 * 1024 * 1024;

/// Run `G`, whose files are in its package, until it asks to quit. An error or panic
/// that ends it is shown on the screen until the player presses a button, and then
/// goes to the caller.
#[cfg(target_os = "vita")]
pub fn run<G: engine_core::Game>() -> anyhow::Result<()> {
    run_from::<G>(CONTENT_ROOT)
}

/// Run `G`, whose files are in the folder `content_root`, such as
/// `ux0:data/my-game`, until it asks to quit. The player puts them there, so a
/// missing folder is an error that names it.
#[cfg(target_os = "vita")]
pub fn run_from<G: engine_core::Game>(content_root: &str) -> anyhow::Result<()> {
    // Before the game is built, so what it logs while starting is seen.
    logging::install();
    failure::watch_panics();
    ask_for_full_speed();
    sys::set_priority(sys::PRIORITY_GAME);
    let played = catch_unwind(AssertUnwindSafe(|| play::<G>(content_root)));
    // The session is gone by now, and has given back its memory and the screen.
    match played {
        Ok(result) => result.inspect_err(failure::report),
        Err(panic) => {
            failure::report_panic();
            resume_unwind(panic)
        }
    }
}

/// A program that asks for nothing gets a slower processor. The system may refuse, and
/// the game then runs at the speed there is.
#[cfg(target_os = "vita")]
fn ask_for_full_speed() {
    let refused = |code| code < 0;
    // SAFETY: these calls take and return only numbers.
    let (any_refused, processor, graphics) = unsafe {
        let answers = [
            sys::scePowerSetArmClockFrequency(444),
            sys::scePowerSetBusClockFrequency(222),
            sys::scePowerSetGpuClockFrequency(222),
            sys::scePowerSetGpuXbarClockFrequency(166),
        ];
        (
            answers.into_iter().any(refused),
            sys::scePowerGetArmClockFrequency(),
            sys::scePowerGetGpuClockFrequency(),
        )
    };
    if any_refused {
        engine_core::log::warn!("the system refused to run at full speed");
    }
    engine_core::log::info!("the processor runs at {processor} MHz, the GPU at {graphics}");
}

#[cfg(target_os = "vita")]
fn play<G: engine_core::Game>(content_root: &str) -> anyhow::Result<()> {
    let config = G::config();
    // The package's own folder is always there.
    let folder = (content_root != CONTENT_ROOT).then_some(content_root);
    failure::set_game(config.title, folder);
    let mut session = match folder {
        Some(folder) if !std::path::Path::new(folder).is_dir() => Err(anyhow::anyhow!(
            "The folder with its files is missing: {folder}"
        )),
        _ => session::Session::<G>::new(config, content_root.into(), SAVE_ROOT.into()),
    }
    .context("The game could not start.")?;
    while !session.wants_quit() {
        session.tick().context("The game stopped.")?;
    }
    Ok(())
}
