//! What the host's input offers, so games can adapt their screens.
//!
//! A libretro frontend has no keyboard for the core and lets the player
//! remap the RetroPad itself, so a game there usually hides its own
//! controls screen and keyboard prompts. Hosts set this once at startup.

/// What the host's input offers. Read it with `ctx.input.capabilities()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputCapabilities {
    keyboard: bool,
    host_remaps_controls: bool,
}

impl InputCapabilities {
    /// A host that delivers keyboard keys and leaves remapping to the game:
    /// desktop, browsers, Android, and iOS.
    pub const fn new_for_host() -> Self {
        Self {
            keyboard: true,
            host_remaps_controls: false,
        }
    }

    /// The host never delivers keyboard keys.
    pub const fn without_keyboard(mut self) -> Self {
        self.keyboard = false;
        self
    }

    /// The host lets the player remap controls itself.
    pub const fn with_host_remapping(mut self) -> Self {
        self.host_remaps_controls = true;
        self
    }

    /// Whether the host reports keyboard input support. This does not
    /// detect an attached keyboard. Mobile hosts report true. Hardware
    /// keyboard delivery on iOS has not been verified.
    pub const fn has_keyboard(self) -> bool {
        self.keyboard
    }

    /// True when the host lets the player remap controls (a libretro
    /// frontend), so the game's own controls screen is optional.
    pub const fn host_remaps_controls(self) -> bool {
        self.host_remaps_controls
    }
}

impl Default for InputCapabilities {
    fn default() -> Self {
        Self::new_for_host()
    }
}
