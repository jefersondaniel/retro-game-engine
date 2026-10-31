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
    /// Ask the player for files to add to `user://`. Browsers open a file or
    /// folder picker on the player's next key press or click and copy the
    /// chosen files into the page's private storage;
    /// `Assets::user_content_revision` changes when they are in. Other hosts
    /// ignore it: players copy files into the `user://` directory.
    ImportUserContent(UserContentImport),
}

/// What `HostEffect::ImportUserContent` asks the player to choose. Files
/// keep their names; a folder keeps its own name and its subfolders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserContentImport {
    /// One or more files, copied to the root of `user://`.
    Files,
    /// A folder, copied with its name and subfolders (a chosen `levels` folder arrives as `user://levels/...`).
    Folder,
}
