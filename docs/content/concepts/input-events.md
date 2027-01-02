+++
title = "Read ordered input"
weight = 45
+++

Make a counter go up when the engine reports Left, A, Left for player
one within half a second. Even if all three events arrive in one frame,
you can count both Left presses and tell which event came first.

Start with the [keyboard bindings](@/concepts/input.md#declare-controls-before-startup)
in your game. Left Arrow means Left and Space means A.

## Choose the list

For a single jump, keep using `p1.a().pressed()`. If a key goes down
and up between samples and the host records both changes, `pressed()`
and `released()` can both be true while `is_down()` is false. To count
two jumps or tell which press the engine reported first, read the events.

Choose the list that matches your question.

- `ctx.input.control_events()` lists `ControlEvent`s: player and system
  button changes, after bindings. Gameplay reads this one.
- `ctx.input.device_events()` lists `DeviceEvent`s: keys, pad buttons, and
  pads connecting or leaving, before bindings. Controls screens read this
  one.

Each event has a `time` on the clock of `ctx.input.sample_time()` and a
`sequence` number from one counter shared by both lists. A device event
comes before any control events it causes. A controller poll reports
all changed buttons before updating controls. For example, suppose one
poll finds South and East newly down on P1’s pad with the default mapping.

```text
#41  device    South down
#42  device    East down
#43  control   P1 A down, caused by #41
#44  control   P1 B down, caused by #42
```

Merge the lists by sequence number to recover the reported order even
when times are equal. Don’t pair adjacent numbers. Here #42 comes right
before #43, but South caused A. Counting both #41 and #43 as moves
would count the same press twice.

Event order can differ from physical press order. When a controller
poll finds several player buttons newly down, the engine reports them
in `PlayerButton::ALL` order. If one poll first detects both a down-right
diagonal and A, it reports Down, Right, then A. A game looking for that
sequence could trigger a move even if the player pressed all three together.

## Match three presses

In `src/lib.rs`, put this helper outside your `impl Game`. Keep
`recent: Vec<(PlayerButton, std::time::Duration)>` and `count: u32`
in your game, starting with `Vec::new()` and zero. Call
`command(ctx, &mut self.recent)` once per frame. When it returns true,
increment `self.count` and print it or show it on screen.

<!-- BEGIN COMPILED: sequence-check -->

```rust
pub fn command(
    ctx: &FrameContext<'_>,
    recent: &mut Vec<(PlayerButton, std::time::Duration)>,
) -> bool {
    match_presses(
        ctx.input.control_events(),
        ctx.input.control_events_overflowed(),
        recent,
    )
}

fn match_presses(
    events: &[ControlEvent],
    overflowed: bool,
    recent: &mut Vec<(PlayerButton, std::time::Duration)>,
) -> bool {
    use std::time::Duration;
    const MOVE: [PlayerButton; 3] = [PlayerButton::Left, PlayerButton::A, PlayerButton::Left];
    if overflowed {
        recent.clear();
        return false;
    }
    let mut matched = false;
    for event in events {
        if let ControlEventKind::Player {
            player: PlayerId::P1,
            button,
            down: true,
        } = event.kind
        {
            recent.push((button, event.time));
            if recent.len() == 3 {
                let elapsed = event.time.saturating_sub(recent[0].1);
                if elapsed <= Duration::from_millis(500)
                    && recent.iter().map(|(button, _)| *button).eq(MOVE)
                {
                    matched = true;
                    recent.clear();
                } else {
                    recent.remove(0);
                }
            }
        }
    }
    matched
}
```
<!-- END COMPILED: sequence-check -->

Release each key before repeating it. Only P1 presses enter the list.
The helper compares the first and last event times, so a slow frame
doesn't stretch the half-second window. A match uses up all three
presses. Several matches in one frame give one counter increase.

| Time | P1 press | What remains in memory |
| --- | --- | --- |
| 0 ms | A | A |
| 100 ms | Left | A, Left |
| 250 ms | A | Left, A after discarding the oldest miss |
| 600 ms | Left | Empty after one match |

Try waiting a full second before the final Left. The count should stay
the same. If even a quick sequence fails, check that P1 gets a release
between the two Left presses. A second control holding Left can keep it down.

## Recover from overflow

Suppose you have Left, A in memory and the next frame reports Left
along with `control_events_overflowed()`. You cannot tell whether another
press broke the pattern. The helper clears its memory and skips that
whole frame. Start again with three fresh presses. For continuous
movement, read `ctx.input.players().p1().left().is_down()` to resume
from the final state.

Each list holds up to 512 events (`MAX_INPUT_EVENTS`). Check the flag
even for a shorter list. The host can run out of room earlier while
collecting changes, in which case both flags are set. A key picker
should check `device_events_overflowed()` and ask for another press.

An empty list with no overflow only tells you what the host recorded.
A polled pad can miss a quick tap. Neither list reports
[mouse or touch presses](@/concepts/pointer-touch.md#when-a-tap-disappears).
For a game with several updates per frame, see
[fixed steps](@/advanced/time-and-simulation.md#keep-presses-until-a-step-uses-them).
