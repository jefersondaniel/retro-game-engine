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
    /// Ask a browser player to choose files to add to `user://`, the
    /// player's own content. A web page cannot read the player's disk, so
    /// the player picks them: the picker opens on the player's next key
    /// press or click (browsers allow it only then; show a prompt), and the
    /// engine copies the choice into the browser's private storage for this
    /// game, where it stays between visits. `Assets::user_content_revision`
    /// goes up when the copy finishes. Other hosts ignore it: there
    /// `user://` is a folder players copy files into.
    ImportUserContent(UserContentImport),
}

/// What `HostEffect::ImportUserContent` asks the player to choose. A file
/// with the same path as one already imported replaces it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserContentImport {
    /// One or more files, copied to the top of `user://` under their own
    /// names (`user://castle.pak`).
    Files,
    /// A folder, copied with its name and subfolders: a chosen `levels`
    /// folder arrives as `user://levels/...`.
    Folder,
}
