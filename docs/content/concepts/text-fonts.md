+++
title = "Draw a score and load a font"
weight = 90
+++

Make a menu where the player can add a point or reset the score.
One font supplies all three labels. The gold score and instructions
use size 24, and the two choices share a size 48 label. If the file
is missing, the game signals the problem without drawing a letter.

![Gold Score 0 at the upper left, a centered menu with Add a point selected and keyboard instructions along the bottom.](../../course/text-menu.png)

*The brackets show which choice Space will confirm. The score and
instructions use the same font as the menu at half the size.*

Already have a label? Jump to [changing the score](#keep-the-score-on-screen),
[checking a failed load](#fonts-that-load-or-fail) or
[centering the menu](@/concepts/text-layout.md).

## Showing Text

Start with a copy of [Quick Start](@/quick-start/_index.md). Keep
`Cargo.toml`, `src/main.rs` and the `assets` folder. The only file the
menu needs from the pack is `assets/fonts/kenney_pixel.ttf`.
Replace all of `src/lib.rs` with this file.

<!-- BEGIN COMPILED: score-menu -->

```rust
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
        let font = ctx.assets.load_ttf(FONT);
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
        let label = ctx.renderer.create_text(
            TextInit::new(font, hud)
                .text("Score 0")
                .font_size_px(24)
                .position(vec2(20.0, 16.0))
                .color(Color::rgb(1.0, 0.82, 0.36)),
        )?;
        let centered = TextOptions::default().align(TextAlign::Center);
        let menu = ctx.renderer.create_text(
            TextInit::new(font, hud)
                .text(ADD)
                .font_size_px(48)
                .options(centered)
                .visible(false),
        )?;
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

        let player = ctx.input.players().p1();
        if player.up().pressed() || player.down().pressed() {
            self.reset = player.down().pressed();
            ctx.renderer
                .set_text(self.menu, if self.reset { RESET } else { ADD })?;
        }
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
        Ok(())
    }
}

engine::run!(Course);
```
<!-- END COMPILED: score-menu -->

From the folder with `Cargo.toml`, run the game.

```sh
cargo run --features native
```

1. Start with **Score 0** and brackets around **Add a point**.
   Tap Space twice. Look for **Score 2** at the upper left.
2. Press Down. The brackets should move to **Reset**. Check that
   both rows still share the same center, even though their lengths changed.
3. Press Space to clear the score. Press Up and Space to add one again.
   If nothing changes, give the window focus and release each key
   between presses.

## Keep The Score On Screen

The score belongs to the **heads-up display** (HUD), the information
that stays in place while the game world moves. In a scrolling game,
move the [world layer](@/concepts/layers-transforms.md) and leave
`hud` still. Its priority of 100 puts it above a world at priority 0.

Three values do different jobs here.

| Value | What you use it for |
| --- | --- |
| `font` | Ask about the file you requested and share its letter shapes across labels. |
| `label` | Find the score in the renderer. Each `create_text` gives you a different `ItemId`. |
| `score` | Keep the number you can add to or reset. Changing it alone leaves the old words on screen. |

`new` makes each label once. The renderer keeps drawing it. The
instructions never change, so you can discard their ID. In the
[layout exercise](@/concepts/text-layout.md#wrap-the-instructions)
you'll keep that ID to move the instructions.

In `frame`, `set_text` copies one of two existing strings into the menu.
For the score, `format!` builds a new string on a press and
[`TextMutation`](@/reference/text-mutation.md) changes just the words.
The label keeps its color, size and position. To use this in a game,
put the update where you [count a pickup](@/tutorials/add-text-and-sound.md).

## Fonts That Load Or Fail

`load_ttf` returns a [`Font`](@/reference/font.md) immediately. You can
already create the labels. While the file loads, let `frame` return
`Ok(())` so the host can make progress. A loop that waits inside
`frame` would keep the host from delivering the result.

| `font_status(font)?` | What the menu does |
| --- | --- |
| `Loading` | Wait while the engine reads and parses the file. |
| `Installing` | The font can be measured. Wait for the renderer to finish setting it up. |
| `Ready` | Measure and show the menu once, then accept input. The renderer may still need to prepare individual letters. |
| `Failed` | Read `font_error(font)?`, report it once and stop accepting input. |

**Try a missing file.** In `FONT` change just `.ttf` to `-missing.ttf`.
Run the same command. Look in the terminal for a warning about the
missing file followed by `Could not load` and the changed path.

![The game area is dark red with no score, menu or instructions.](../../course/text-missing.png)

*All three labels need the missing font. The game can still change
the background color to signal the problem.*

The window stays open because the failure branch returns `Ok(())`.
Switching to `Screen::Failed` keeps the game from reporting the
same error on every frame. Close the game, restore the path and
run again.

If you still get red, check the spelling, the folder you launched
from and whether you unpacked an extra `assets` folder inside
`assets`. Use forward slashes (`/`) even on Windows. An invalid path
creates a new failed handle on every call, so fix it before retrying.

For a valid asset path, asking for the same file again returns the
same live handle even if the file was missing. To retry, first call
`ctx.renderer.unload_font(font)?`. This removes the font **and every
label using it**. Request a new font and recreate those labels. See
[Errors and logging](@/concepts/errors-logging.md) for a game that
stops on a load error instead.

## Measuring Text

The menu starts hidden so you can measure both rows before showing
them. Use `text_size` for a label that already exists. To plan a new
label, `measure_text` needs only the font, size and words.
[Center and wrap text](@/concepts/text-layout.md) walks through
`center_menu` and fits the instructions onto two lines.

### Stretching Text

To make the menu larger, try changing `font_size_px(48)` to
`font_size_px(56)`. Keep the size positive. To stretch letters after
layout, see [size and scale](@/concepts/text-layout.md#size-and-scale).

### Wrapping, Alignment, And Sharpness

Use [`TextOptions`](@/reference/text-options.md) to set a wrap width
and choose where each line starts, centers or ends. For moving
labels, compare [pixel snapping](@/reference/text-snap.md) in the
[Text HUD example](@/examples/text-hud.md).

## Two Kinds Of Font

A TrueType file like the one in the pack describes outlines the
engine can draw at different sizes. The built-in loader accepts
`.ttf` and takes the first face in a `.ttc` collection. To pick another
face or supply your own bytes, see [`TtfFontData`](@/reference/ttf-font-data.md).

### Bitmap Fonts

A bitmap font supplies pictures of the letters and a table of
their positions and spacing. Once you have a `Font`, the same
label code works for both kinds. [Advanced text](@/advanced/advanced-text.md)
covers building one from artwork.

### What Text Can And Cannot Do

A **glyph** is the shape drawn for a character. If one character
is blank or replaced by a box, check the log for a missing glyph.
A ready font can still lack letters. The engine can adjust the spacing
of letter pairs, but it does not join letters by context or put
right-to-left text in reading order. Use separate items for words
that need different sizes or colors.

Continue with [text layout](@/concepts/text-layout.md) or
[play a sound](@/concepts/audio.md).
