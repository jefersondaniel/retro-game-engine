+++
title = "Read the mouse and touch screen"
weight = 44
+++

Grab the [Quick Start character](@/quick-start/_index.md#the-complete-game)
by one ear and drag it. The same spot should stay under your finger or
mouse. Release to leave the character in place. Use the existing picture
and launcher. You need no key bindings for the pointer.

## Find the point in the picture

`ctx.input.pointer().position()` gives you pixels in the game picture.
The engine has already taken out the borders and scaled the point.
Here a 640 × 360 picture fits inside a 1280 × 960 window.

```text
Window pixels                         Game pixels
(0, 0)     +-------------------------+
           |     top bar, 120 px     |  None
(0, 120)   +-------------------------+  (0, 0) → x
           |                         |    ↓ y
           |            ●            |  (320, 180)
           |       (640, 480)        |
(0, 840)   +-------------------------+
           |    bottom bar, 120 px   |  None
           +-------------------------+
```

The lines mark the picture edges for this diagram. In the Quick Start
game the desktop CPU renderer fills the bars with the same sky blue as
the background. You won't see a line or a change of color.

At the dot the window y is 480. Take away 120 and divide by two to get
180. Use that returned value directly for screen controls. If your
camera moves, compare against the object's rectangle **on screen**.

In a letterbox bar, `position()` is `None`, `is_inside()` is false and
`delta()` is zero. Treating a missing point as zero would let a press
outside the picture hit a button in the top left.

## Grab only on a hit

In `src/lib.rs`, put both helpers above `pub struct Course`. The
128 × 128 image has its origin at the middle of its top edge.
At the starting position (96, 168), a hit means x from 32 up to
but excluding 160, and y from 168 up to but excluding 296.
This includes transparent parts of the image.

<!-- BEGIN COMPILED: drag-character -->

```rust
pub struct Drag {
    pub position: Vec2,
    grab: Option<Vec2>,
}

impl Drag {
    pub fn new() -> Self {
        Self {
            position: vec2(96.0, 168.0),
            grab: None,
        }
    }

    pub fn update(&mut self, point: Option<Vec2>, button: engine::ButtonState) {
        let Some(point) = point.filter(|_| button.is_down()) else {
            self.grab = None;
            return;
        };
        if button.pressed() {
            let offset = point - self.position;
            let hit = (-64.0..64.0).contains(&offset.x) && (0.0..128.0).contains(&offset.y);
            self.grab = hit.then_some(offset);
        }
        if let Some(offset) = self.grab {
            self.position = point - offset;
        }
    }
}
```
<!-- END COMPILED: drag-character -->

The first sampled press decides whether to grab. Sliding onto the
character while already holding won't pick it up. If you press 20 pixels
left of the origin, subtracting that offset keeps the origin 20 pixels
to the right of your finger throughout the drag.

<!-- BEGIN COMPILED: drag-frame -->

```rust
pub fn move_character(
    ctx: &mut FrameContext<'_>,
    character: ItemId,
    drag: &mut Drag,
) -> anyhow::Result<()> {
    let pointer = ctx.input.pointer();
    drag.update(pointer.position(), pointer.primary());
    ctx.renderer
        .update_sprite(character, SpriteMutation::new().position(drag.position))
}
```
<!-- END COMPILED: drag-frame -->

Make three changes to the Quick Start game.

1. Add fields `character: ItemId` and `drag: Drag` to `Course`. Keep `image`.
2. In `new`, put `let character =` before `ctx.renderer.create_sprite`.
   Keep its arguments and the trailing `?;`. Return
   `Ok(Self { image, character, drag: Drag::new() })`.
3. In `frame`, keep the image check and replace the final `Ok(())`
   with `move_character(ctx, self.character, &mut self.drag)`.

## Try the edges

Run `cargo run --features native` or `cargo rge web --serve`.
Hold inside the character and move slowly. Release and move again.
The character should stay where you left it.

For the bar test, resize the desktop window so its drawing area is
1280 × 960 pixels. The picture is 1280 × 720, leaving 120 pixels
above and below it. Count from the top of the drawing area, excluding
the title bar. The picture starts at y = 120 and ends just before y = 840.

Drag slowly upward. When the pointer crosses into the top bar, the
character should stop following it. Pause near the top of the window,
then move back down while still holding. You need a fresh press to
grab again. You can also check the boundary by watching when
`pointer.position()` changes to `None` in a debugger.

In a browser, a 16:9 canvas fits this picture exactly. There
are no bars to test at that shape.

Try switching away during a drag. Native focus loss and browser blur
clear the held pointer. The helper forgets the grab when it sees
the button up or the position missing. It makes no final move on release.

On desktop the left mouse button drives the pointer. In a browser
the engine tracks movement during an active press, so don't rely on
hover. On Android and iOS the first finger controls the pointer.
Another finger already down won't take over when the first lifts.
For walking by holding an area, see [Add touch controls](@/tutorials/touch-controls.md).

## When a tap disappears

The [pointer button](@/reference/button-state.md) compares two samples.
If both say up, a whole press and release between them gives neither
`pressed()` nor `released()`. A named action bound to the pointer
cannot recover it. Neither ordered list includes pointer events.

For touch, show feedback as soon as a press registers and let players
hold until they see it. Use `is_down()` for dragging. For commands
that need quick taps, offer a bound key and read
[ordered input](@/concepts/input-events.md) for the changes the host records.
