//! Host effect requests emitted by game code for host runners to interpret.
//!
//! Effects are data-only messages from framework/game code to the active host.
//! Host-specific behavior belongs in host-runner crates, not in this module.

/// Where a game is fullscreen without asking each time with
/// `HostEffect::SetFullscreen`: `GameConfig::fullscreen` (ADRs 0080, 0081).
/// Each kind of device is chosen on its own, from `WHEN_ASKED`:
///
/// ```
/// # use engine_core::FullscreenPolicy;
/// let policy = FullscreenPolicy::WHEN_ASKED.on_touchscreens().on_televisions();
/// assert!(policy.covers_touchscreens() && policy.covers_televisions());
/// ```
///
/// Browsers allow entering fullscreen only during a gesture, so a covered
/// browser enters at every gesture of its kind while the page is windowed:
/// the first, and the first after the player leaves. A desktop browser keeps
/// the page windowed. Where the browser has no fullscreen for a page (Safari
/// on an iPhone) the gestures do nothing more. Other hosts treat every policy
/// as `WHEN_ASKED`: Android and iOS apps are fullscreen anyway.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct FullscreenPolicy {
    touchscreens: bool,
    televisions: bool,
}

impl FullscreenPolicy {
    /// Only when the game asks: the default.
    pub const WHEN_ASKED: Self = Self {
        touchscreens: false,
        televisions: false,
    };

    /// Also in the browser of a phone or tablet: at every tap on the game,
    /// as an Android or iOS app always is. Keys and mouse buttons don't.
    pub const fn on_touchscreens(self) -> Self {
        Self {
            touchscreens: true,
            ..self
        }
    }

    /// Also in the browser of a television (LG webOS, Samsung Tizen, Fire
    /// TV and others its user agent names): at every key press, click or
    /// tap, as a remote's buttons are keys and its pointer a mouse.
    pub const fn on_televisions(self) -> Self {
        Self {
            televisions: true,
            ..self
        }
    }

    /// Whether a phone's or tablet's browser enters fullscreen at every tap.
    pub const fn covers_touchscreens(self) -> bool {
        self.touchscreens
    }

    /// Whether a TV's browser enters fullscreen at every key press, click or tap.
    pub const fn covers_televisions(self) -> bool {
        self.televisions
    }
}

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
    /// gesture, so the page enters on the next key press, click or tap.
    /// Android and iOS are always fullscreen, and libretro leaves it to the
    /// frontend. Under a `FullscreenPolicy` that covers the device, a
    /// page that leaves enters again at the next gesture.
    SetFullscreen(bool),
    /// Show or hide the mouse cursor over the game. Desktop and browsers;
    /// ignored elsewhere.
    SetCursorVisible(bool),
    /// Keep the screen on with no player input, or return to the device's idle
    /// timeout. Off until a game asks; repeating the current state does nothing.
    /// Screens sleep when no key or touch has arrived for a while, and a
    /// controller often does not count, so turn this on for what a player
    /// watches or plays on a controller (a cutscene, a match) and off for
    /// menus, which saves battery. Android, iOS, macOS, Windows, and Linux
    /// desktops with a screen saver service hold it until told otherwise. A
    /// browser holds it while the page is visible, on HTTPS pages of browsers
    /// with a wake lock. Libretro leaves it to the frontend.
    SetKeepScreenOn(bool),
    /// Ask a browser player to choose files to add to `user://`, the
    /// player's own content. A web page cannot read the player's disk, so
    /// the player picks them: the picker opens on the player's next key
    /// press or click (browsers allow it only then; show a prompt), and the
    /// engine copies the choice into the browser's private storage for this
    /// game, where it stays between visits. `Assets::user_content_revision`
    /// goes up when the copy finishes. Other hosts ignore it: there
    /// `user://` is a folder players copy files into.
    ImportUserContent(UserContentImport),
    /// Start or stop recording how long each stage of the host's frames
    /// takes (preparing, the game's frame, audio, the renderer's stages,
    /// presenting, swapping), for a measurement. Only a native host built
    /// with its `frame-stages` feature records; every other host, and a
    /// native host built without it, ignores this. Recording starts with the
    /// next frame and stops after the frame that asks; the host then writes
    /// what it recorded to a file and logs where. Recording reads clocks
    /// around every stage, which costs time of its own: compare a build
    /// without the feature to see how much.
    SampleFrameStages(FrameStageSampling),
}

/// What `HostEffect::SampleFrameStages` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameStageSampling {
    /// Start recording, with the next frame. Starting again while recording
    /// changes nothing.
    Start,
    /// Stop after this frame and write the record.
    Stop,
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
