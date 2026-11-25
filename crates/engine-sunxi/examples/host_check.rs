//! A walk through what the stick's host does around drawing, for checking on
//! the device with a screenshot at each step: where the frame goes on the
//! screen under each projection, the colour around it, a change of logical
//! size, a picture that is kept (`ClearMode::Never`), and a repeated frame.
//!
//!     cargo build --release -p engine-sunxi --example host_check \
//!         --target thumbv7neon-unknown-linux-gnueabihf
//!
//! It moves to the next step when the file `next` appears in its directory
//! (the first argument), removes the file, and logs the step. So a script on
//! the PC can take a screenshot, `touch next`, and repeat.

#[cfg(target_os = "linux")]
mod check {
    use std::path::PathBuf;

    use engine_core::{
        log, uvec2, vec2, ClearMode, Color, FrameContext, Game, GameConfig, ImageData, ItemId,
        LayerConfig, Projection, SpriteInit, SpriteMutation, SpriteSource, ViewportConfig,
    };

    pub struct HostCheck {
        step: u32,
        /// Frames since the step began.
        frames: u32,
        marker: ItemId,
        next: PathBuf,
    }

    impl HostCheck {
        fn begin(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
            let renderer = &mut *ctx.renderer;
            let small = |projection| ViewportConfig {
                size: uvec2(320, 240),
                projection,
            };
            let what = match self.step {
                0 => "320x240 letterbox, dark red around it",
                1 => {
                    renderer.set_logical_viewport(small(Projection::IntegerScale))?;
                    "320x240 at a whole scale: 1280x960, centred"
                }
                2 => {
                    renderer.set_logical_viewport(small(Projection::Stretch))?;
                    "320x240 stretched over the screen"
                }
                3 => {
                    renderer.set_logical_viewport(ViewportConfig {
                        size: uvec2(640, 360),
                        projection: Projection::Letterbox,
                    })?;
                    renderer.set_clear_color(Color::rgb(0.0, 0.25, 0.0));
                    "640x360, dark green, filling the screen"
                }
                4 => {
                    renderer.set_clear_mode(ClearMode::Never);
                    "not cleared: the square leaves a trail"
                }
                5 => "repeating the last frame: nothing moves",
                6 => {
                    renderer.set_clear_mode(ClearMode::Always);
                    "cleared again: one square, no trail"
                }
                _ => {
                    ctx.host_effects.push(engine_core::HostEffect::RequestQuit);
                    "done"
                }
            };
            log::info!("step {}: {what}", self.step);
            Ok(())
        }
    }

    impl Game for HostCheck {
        fn config() -> GameConfig {
            GameConfig {
                title: "Host check",
                internal_resolution: uvec2(320, 240),
                ..GameConfig::default()
            }
        }

        fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
            let renderer = &mut *ctx.renderer;
            renderer.set_clear_color(Color::rgb(0.25, 0.0, 0.0));
            let white = ImageData::rgba8(16, 16, vec![255; 16 * 16 * 4])?;
            let image = renderer.create_image(white)?;
            let layer = renderer.create_layer(LayerConfig::default())?;
            // A frame of the logical size: four squares in the corners show
            // where its edges land on the screen.
            for corner in [
                vec2(0.0, 0.0),
                vec2(304.0, 0.0),
                vec2(0.0, 224.0),
                vec2(304.0, 224.0),
            ] {
                renderer.create_sprite(
                    SpriteSource::Image(image),
                    SpriteInit::new(layer).position(corner),
                )?;
            }
            let marker = renderer.create_sprite(
                SpriteSource::Image(image),
                SpriteInit::new(layer).position(vec2(40.0, 100.0)),
            )?;
            let next = std::env::args_os()
                .nth(1)
                .map(PathBuf::from)
                .unwrap_or_default()
                .join("next");
            let mut check = Self {
                step: 0,
                frames: 0,
                marker,
                next,
            };
            check.begin(ctx)?;
            Ok(check)
        }

        fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
            if self.next.exists() {
                let _ = std::fs::remove_file(&self.next);
                self.step += 1;
                self.frames = 0;
                self.begin(ctx)?;
            }
            self.frames += 1;
            // Four pixels a frame for the first half second of a step, then
            // still, so a screenshot a second in shows where it stopped.
            let x = 40.0 + self.frames.min(30) as f32 * 4.0;
            ctx.renderer
                .update_sprite(self.marker, SpriteMutation::new().position(vec2(x, 100.0)))?;
            if self.step == 5 {
                ctx.renderer.repeat_frame();
            }
            Ok(())
        }
    }
}

#[cfg(target_os = "linux")]
fn main() -> anyhow::Result<()> {
    engine_sunxi::run::<check::HostCheck>()
}

/// The host is for Linux; elsewhere this builds to a program that says so.
#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("engine-sunxi runs on Linux only");
}
