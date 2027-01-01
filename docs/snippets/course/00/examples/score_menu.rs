//! Score menu for the text guides. Use as the Quick Start library or run
//! as a desktop example. The host supplies the asset folder and keyboard.

// ANCHOR: score-menu
use engine::prelude::*;

const FONT: &str = "assets/fonts/kenney_pixel.ttf";
const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowUp, PlayerId::P1, PlayerButton::Up),
    KeyboardBinding::player(KeyboardKey::ArrowDown, PlayerId::P1, PlayerButton::Down),
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::Start),
];
const ADD: &str = "[ Add a point ]\nReset";
const RESET: &str = "Add a point\n[ Reset ]";

enum Screen {
    Loading(Font),
    Playing,
    Failed,
}

pub struct Course {
    screen: Screen,
    label: ItemId,
    menu: ItemId,
    score: u32,
    reset: bool,
}

// ANCHOR: center-menu
fn center_menu(ctx: &mut FrameContext<'_>, menu: ItemId) -> engine::Result<()> {
    let screen = ctx.renderer.viewport().size.as_vec2();
    let Some(size) = ctx.renderer.text_size(menu)? else {
        anyhow::bail!("No menu size after the font was ready");
    };
    let top = (screen.y - size.y) / 2.0;
    ctx.renderer.update_text(
        menu,
        TextMutation::new()
            .position(vec2(screen.x / 2.0, top))
            .visible(true),
    )
}
// ANCHOR_END: center-menu

impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            title: "Score menu",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            input: InputConfig::default().with_keyboard(KEYS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> engine::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.06, 0.09, 0.16));
        // ANCHOR: score-label
        let font = ctx.assets.load_ttf(FONT);
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
        let label = ctx.renderer.create_text(
            TextInit::new(font, hud)
                .text("Score 0")
                .font_size_px(24)
                .position(vec2(20.0, 16.0))
                .color(Color::rgb(1.0, 0.82, 0.36)),
        )?;
        // ANCHOR_END: score-label
        // ANCHOR: menu-label
        let centered = TextOptions::default().align(TextAlign::Center);
        let menu = ctx.renderer.create_text(
            TextInit::new(font, hud)
                .text(ADD)
                .font_size_px(48)
                .options(centered)
                .visible(false),
        )?;
        // ANCHOR_END: menu-label
        ctx.renderer.create_text(
            TextInit::new(font, hud)
                .text("Up / Down to choose     Space to confirm")
                .font_size_px(24)
                .options(centered)
                .position(vec2(320.0, 312.0)),
        )?;
        Ok(Self {
            screen: Screen::Loading(font),
            label,
            menu,
            score: 0,
            reset: false,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        // ANCHOR: menu-load
        match self.screen {
            Screen::Loading(font) => {
                if let Some(error) = ctx.renderer.font_error(font)? {
                    engine::log::error!("Could not load {FONT}: {error}");
                    ctx.renderer.set_clear_color(Color::rgb(0.55, 0.08, 0.12));
                    self.screen = Screen::Failed;
                } else if ctx.renderer.font_status(font)? == ResourceStatus::Ready {
                    center_menu(ctx, self.menu)?;
                    self.screen = Screen::Playing;
                }
                return Ok(());
            }
            Screen::Failed => return Ok(()),
            Screen::Playing => {}
        }
        // ANCHOR_END: menu-load

        let player = ctx.input.players().p1();
        if player.up().pressed() || player.down().pressed() {
            self.reset = player.down().pressed();
            ctx.renderer
                .set_text(self.menu, if self.reset { RESET } else { ADD })?;
        }
        // ANCHOR: change-score
        if player.start().pressed() {
            self.score = if self.reset {
                0
            } else {
                self.score.saturating_add(1)
            };
            ctx.renderer.update_text(
                self.label,
                TextMutation::new().text(format!("Score {}", self.score)),
            )?;
        }
        // ANCHOR_END: change-score
        Ok(())
    }
}

engine::run!(Course);
// ANCHOR_END: score-menu
