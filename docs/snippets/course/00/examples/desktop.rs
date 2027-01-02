//! Desktop distribution check. Reuse the first window's game and supply
//! the icon from the pack at compile time. The sprite still loads from disk.

// ANCHOR: console
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// ANCHOR_END: console

use engine::prelude::*;

include!("../../../../tutorial-assets/src/icon.rs");

struct Desktop(course_00::Course);

impl Game for Desktop {
    // ANCHOR: desktop-icon
    fn config() -> GameConfig {
        GameConfig {
            title: "Collect the coins",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            icon: Some(WindowIcon::png(ICON)),
            ..GameConfig::default()
        }
    }
    // ANCHOR_END: desktop-icon

    fn new(ctx: &mut FrameContext<'_>) -> engine::Result<Self> {
        course_00::Course::new(ctx).map(Self)
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        self.0.frame(ctx)
    }
}

engine::run!(Desktop);
