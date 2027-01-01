+++
title = "Connect and assign controllers"
weight = 41
+++

Give each player a jump counter. Let the first person who presses Start
take P1, even if they picked up the second controller. Keep P2 playing
when P1 leaves. A keyboard can drive both counters while you work.

## Try two players

In a copy of [Quick Start](@/quick-start/_index.md), keep `Cargo.toml`,
`src/main.rs` and `assets/fonts/kenney_pixel.ttf` from the pack.
Replace `src/lib.rs` with the [complete program](#complete-program).
Run `cargo run --features native` or `cargo rge web --serve`.
Focus the game. With empty storage, look for Space and Enter, two
`None` slots and zero jumps. The program logs each change too.

1. Hold Space. Look for one P1 jump. Release it, then tap Enter twice
   for two P2 jumps. [Change P1's key](@/concepts/rebind-controls.md)
   if you want to try saving without a pad.
2. With two pads connected, press Start on the second one first. Release
   it and center both sticks. Look for its slot beside P1. For example,
   `Some(1)` means slot 1. Press and release Start on the other pad for P2.
3. Tap the bottom face button on each. Check that only the corresponding
   row advances. [Requests](@/concepts/rumble.md) counts vibration commands.
4. Disconnect P1's pad. Wait for `None` beside P1. Try P2 again.
   Its slot and score should stay put. Press Select on P2's pad,
   release it and press Start. The first free seat is now P1.
   The scores stay with the players.
5. Reconnect the other pad and press Start for P2. With just one pad,
   try Select and Start to leave and rejoin P1.

In a browser trial on Linux, two simulated pads used the standard mapping.
Slot 1 joined first as P1. When it disconnected, P2 kept slot 0.
Select followed by Start moved slot 0 to P1. No physical pads were used.

## Controller map

Read the face buttons by **position**. The letter after each arrow
is the game's [player button](@/reference/player-button.md), regardless of the
printed label.

```text
 Left shoulder → C                         Right shoulder → Z

    D-pad                                        North → Y
      ↑             Select     Start
    ←   →                                  West → X     East → B
      ↓                                          South → A

             Left stick              Right stick
             directions              raw axes only
```

The D-pad and left stick both drive Up, Down, Left and Right.
A horizontal value above 0.35 counts as Right and below −0.35 as Left.
Positive Y points down. Each axis counts separately, so diagonals work.
Triggers and stick clicks have no default player button.
For analog movement or custom button layouts, read the
[physical pad](@/reference/controller-snapshot.md) and apply your own rules.
The built-in map is fixed.

If the wrong face button jumps in a browser, check the layout in the
console when the pad connects. Without a standard mapping the host
may use a known layout or a generic guess. On Android it also recognizes
the standard order by the number of buttons and axes.

## Keep scores when a pad leaves

A slot is a numbered place in the host's list. A player owns a score.
By default slot 0 drives P1 and slot 1 drives P2 in a two-player game.
Several slots can drive the same player. Setting one assignment leaves
the rest alone.

The program clears **all** slots in `new`, including empty ones.
Each frame, `update_seats` frees missing pads before looking for Start
on unassigned pads. If both press together, the lower slot gets first
choice. A third pad must press again after a seat opens.

Assignments change immediately in `input_bindings`. The current player
buttons still describe the previous mapping, so the example skips jumps
for both players on a change. A moved pad held during the change must
return to rest before it drives its new player. If Start works but South
does nothing, release every button and center both sticks.

This example needs a sample with the slot disconnected to notice an
unplug. A replacement in the same slot between samples can inherit the
seat. On hosts that expose enabled ports, a port can stay present even
when a physical pad leaves. Use Select for a deliberate handoff.
Avoid saving slot numbers across runs.

## Complete program

If the label is missing, check the font path and the log.
The keyboard stays active after a pad joins. Both sources feed
[the same player button](@/concepts/input.md#who-jumped).

<!-- BEGIN COMPILED: controls-lab -->

```rust
use engine::prelude::*;

const PLAYERS: [PlayerId; 2] = [PlayerId::P1, PlayerId::P2];
const SAVE: &str = "p1.jump";

const fn keys(jump: KeyboardKey) -> [KeyboardBinding; 2] {
    [
        KeyboardBinding::player(jump, PlayerId::P1, PlayerButton::A),
        KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P2, PlayerButton::A),
    ]
}

fn jump_key(bytes: &[u8]) -> Option<KeyboardKey> {
    let key = KeyboardKey::from_code(std::str::from_utf8(bytes).ok()?)?;
    match key {
        KeyboardKey::Space | KeyboardKey::KeyZ | KeyboardKey::KeyX => Some(key),
        _ => None,
    }
}

type Seats = [Option<ControllerSlot>; 2];

fn update_seats(ctx: &mut FrameContext<'_>, seats: &mut Seats) -> engine::Result<bool> {
    let before = *seats;
    for seat in seats.iter_mut() {
        if let Some(slot) = *seat {
            let pad = ctx.input.controllers().slot(slot);
            if !pad.is_connected() || pad.button(ControllerButton::Select).pressed() {
                ctx.rumble.stop(slot);
                ctx.input_bindings.set_controller_player(slot, None)?;
                *seat = None;
            }
        }
    }
    for (slot, pad) in ctx.input.controllers().connected() {
        if pad.button(ControllerButton::Start).pressed() && !seats.contains(&Some(slot)) {
            if let Some(i) = seats.iter().position(Option::is_none) {
                ctx.input_bindings
                    .set_controller_player(slot, Some(PLAYERS[i]))?;
                seats[i] = Some(slot);
            }
        }
    }
    Ok(before != *seats)
}

fn pulse(ctx: &mut FrameContext<'_>, player: PlayerId) -> bool {
    for (slot, pad) in ctx.input.controllers().connected() {
        if ctx.input_bindings.controller_player(slot) == Some(player) && pad.has_rumble() {
            let duration = std::time::Duration::from_millis(250);
            ctx.rumble
                .play(slot, RumbleEffect::dual(0.8, 0.3, duration));
            return true;
        }
    }
    false
}

type Panel = (Seats, [u32; 2], [u32; 2], KeyboardKey, bool, &'static str);

pub struct Course {
    seats: Seats,
    jumps: [u32; 2],
    requests: [u32; 2],
    key: KeyboardKey,
    choosing: bool,
    writable: bool,
    save: &'static str,
    ticket: Option<StorageFlush>,
    label: ItemId,
    previous: Option<Panel>,
}

impl Game for Course {
    fn config() -> GameConfig {
        const DEFAULTS: &[KeyboardBinding] = &keys(KeyboardKey::Space);
        GameConfig {
            title: "Two players",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            input: InputConfig::default()
                .with_player_count(2)
                .with_keyboard(DEFAULTS),
            storage_id: StorageId::new("org.example.two-players"),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> engine::Result<Self> {
        for i in 0..MAX_CONTROLLERS {
            ctx.input_bindings
                .set_controller_player(ControllerSlot::from_index(i), None)?;
        }
        let writable =
            ctx.storage.is_enabled() && !matches!(ctx.storage.status(), StorageStatus::Failed(_));
        let (key, save) = if !writable {
            (KeyboardKey::Space, "Session only")
        } else {
            match ctx.storage.get(SAVE) {
                None => (KeyboardKey::Space, "Default"),
                Some(bytes) => match jump_key(bytes) {
                    Some(key) => (key, "Loaded"),
                    None => (KeyboardKey::Space, "Invalid key"),
                },
            }
        };
        ctx.input_bindings.set_keyboard(&keys(key))?;
        let font = ctx.assets.load_ttf("assets/fonts/kenney_pixel.ttf");
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let label = ctx.renderer.create_text(
            TextInit::new(font, layer)
                .position(vec2(24.0, 24.0))
                .font_size_px(24),
        )?;
        Ok(Self {
            seats: [None; 2],
            jumps: [0; 2],
            requests: [0; 2],
            key,
            choosing: false,
            writable,
            save,
            ticket: None,
            label,
            previous: None,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        let changed = update_seats(ctx, &mut self.seats)?;
        let keyboard = ctx.input.keyboard();
        if self.choosing {
            if let Some(key) = keyboard.pressed_keys().next() {
                if key == KeyboardKey::Escape {
                    self.choosing = false;
                } else if let Some(key) = jump_key(key.code().as_bytes()) {
                    ctx.input_bindings.set_keyboard(&keys(key))?;
                    self.key = key;
                    self.choosing = false;
                    if self.writable {
                        self.ticket = match ctx.storage.set(SAVE, key.code().as_bytes()) {
                            Ok(()) => Some(ctx.storage.flush()),
                            Err(_) => {
                                self.save = "Rejected";
                                None
                            }
                        };
                    }
                }
            }
        } else if keyboard.key(KeyboardKey::KeyR).pressed() {
            self.choosing = true;
        } else if !changed {
            for (i, player) in PLAYERS.into_iter().enumerate() {
                if ctx
                    .input
                    .players()
                    .player(player)
                    .is_some_and(|p| p.a().pressed())
                {
                    self.jumps[i] += 1;
                    if pulse(ctx, player) {
                        self.requests[i] += 1;
                    }
                }
            }
        }
        if let Some(ticket) = self.ticket {
            self.save = match ctx.storage.flush_status(ticket) {
                StorageFlushStatus::Saving => "Saving",
                StorageFlushStatus::Saved => "Saved",
                StorageFlushStatus::Failed => "Write failed",
            };
        }
        let panel = (
            self.seats,
            self.jumps,
            self.requests,
            self.key,
            self.choosing,
            self.save,
        );
        if self.previous == Some(panel) {
            return Ok(());
        }
        let prompt = if self.choosing {
            "Choose Space, Z or X. Escape cancels."
        } else {
            "R changes P1. Choose Space to reset."
        };
        let mut text = format!(
            "{prompt}\nP1 {}   P2 Enter   {}\nStart joins. Select leaves. South jumps.\n",
            self.key.code(),
            self.save
        );
        for i in 0..2 {
            let slot = self.seats[i].map(|slot| slot.index());
            text.push_str(&format!(
                "\nP{} pad {:?}   jumps {}   requests {}",
                i + 1,
                slot,
                self.jumps[i],
                self.requests[i]
            ));
        }

        engine::log::info!("{text}");
        ctx.renderer
            .update_text(self.label, TextMutation::new().text(text.as_str()))?;
        self.previous = Some(panel);
        Ok(())
    }
}

engine::run!(Course);
```
<!-- END COMPILED: controls-lab -->
