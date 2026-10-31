//! Host effect requests emitted by game code for host runners to interpret.
//!
//! Effects are data-only messages from framework/game code to the active host.
//! Host-specific behavior belongs in host-runner crates, not in this module.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostEffect {
    RequestQuit,
    RequestOutputSize {
        width: u32,
        height: u32,
    },
    SetWindowTitle(String),
    /// Report an error where the host shows them (the libretro on-screen
    /// message; the console or stderr elsewhere). For routine diagnostics,
    /// log with `engine::log` at a level instead.
    ReportError(String),
    RequestGraphicsReset,
    /// Enter or leave fullscreen. Desktop switches to borderless fullscreen
    /// on the current monitor. Browsers only allow entering from a user
    /// gesture, so the page enters on the next key press or click. Android
    /// and iOS are always fullscreen, and libretro leaves it to the frontend.
    SetFullscreen(bool),
    /// Show or hide the mouse cursor over the game. Desktop and browsers;
    /// ignored elsewhere.
    SetCursorVisible(bool),
}
