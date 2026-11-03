//! Windows: `SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED)`.
//!
//! The state belongs to the calling thread and ends with it. The runtime and
//! this value stay on the event loop's thread for the whole run, so every call
//! here reaches the same thread's state. kernel32 is always linked, so this
//! needs no crate.
//!
//! This keeps the display on, but Microsoft documents that it does not stop a
//! classic screen saver. SDL also swallows the screen saver's `WM_SYSCOMMAND`
//! in its window procedure, which winit does not expose; see `spec/backlog.md`.

const ES_CONTINUOUS: u32 = 0x8000_0000;
const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;

#[link(name = "kernel32")]
extern "system" {
    fn SetThreadExecutionState(flags: u32) -> u32;
}

pub(super) struct ScreenIdle;

impl ScreenIdle {
    pub(super) fn new(_game_title: &str) -> Self {
        Self
    }

    pub(super) fn set(&mut self, on: bool) {
        let flags = if on {
            ES_CONTINUOUS | ES_DISPLAY_REQUIRED
        } else {
            ES_CONTINUOUS
        };
        // SAFETY: takes plain flags and touches only this thread's state.
        if unsafe { SetThreadExecutionState(flags) } == 0 {
            engine_core::log::warn!("could not change whether the screen stays on");
        }
    }
}

impl Drop for ScreenIdle {
    fn drop(&mut self) {
        // SAFETY: as in `set`. Dropped on the thread that called `set`.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}
