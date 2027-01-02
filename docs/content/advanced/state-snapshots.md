+++
title = "Quick-save and rewind"
weight = 40
+++

Rewind one move. A coin the player collected must reappear, the
point must disappear, and the player can choose a different coin.
This example gives you a short history and a test you can run
without a window.

Start with the two blocks from [Organize a growing game](@/advanced/organizing-a-game.md).
Append the history and test below to the same `src/simulation.rs`.
You can test one move at a time without the clock. In a running
game you choose when to take each snapshot.

## What A Snapshot Is

A snapshot holds enough information to continue from one moment.
For this small game a move takes one coin and earns one point.
Numbers 7 and 9 identify places in the level where coins start.

| Action | Step | Coins still present | Points | History, oldest first |
| --- | ---: | --- | ---: | --- |
| Begin | 0 | 7, 9 | 0 | empty |
| Remember, then take 7 | 1 | 9 | 1 | step 0 |
| Remember, then take 9 | 2 | none | 2 | steps 0, 1 |
| Rewind once | 1 | 9 | 1 | step 0 |
| Rewind again | 0 | 7, 9 | 0 | empty |
| Remember, then take 9 | 1 | 7 | 1 | step 0 |

The two versions of step 1 are different. Popping a snapshot
consumes it. The abandoned future cannot turn up on the next rewind.

## Keep The Rules' State In One Place

Use `Moment` for both the live round and each saved copy. The
`History` below holds the last 20 copies. Keep a `History::default()`
beside the round in your game. Putting the history inside each
snapshot would copy older saves along with every new one.

<!-- BEGIN COMPILED: rewind-history -->

```rust
#[derive(Default)]
pub struct History {
    past: std::collections::VecDeque<Moment>,
}

impl History {
    pub fn remember(&mut self, now: &Moment) {
        if self.past.len() == 20 {
            self.past.pop_front();
        }
        self.past.push_back(now.clone());
    }

    pub fn rewind(&mut self, now: &mut Moment) -> bool {
        let Some(earlier) = self.past.pop_back() else {
            return false;
        };
        *now = earlier;
        true
    }
}
```
<!-- END COMPILED: rewind-history -->

For a moving character, include position, velocity and timers.
For random events, keep the generator's current state. Its starting
seed alone loses track of how many numbers the game has used.
Keep the level identity too, or clear history when changing levels.

## Rewind

For the table above, call `history.remember(&now)` immediately
**before** each call to `now.step`. On a rewind
press call `rewind` instead. Skip ordinary input and forward simulation
for that step. A false result means the history is empty. Recording
while rewinding can leave you restoring the same moment repeatedly.

If you use the [fixed-step clock](@/advanced/time-and-simulation.md),
pass the history into the loop and record there. A step with no
pickup still advances the tick. At 60 steps per second, keeping
every step gives you just a third of a second of history. If you
want Undo to return to the last decision, record only before a
take request. Decide whether a missed attempt counts as a move.

For continuous movement, recording every 30 steps at 60 steps per
second gives half-second intervals. Twenty snapshots cover up to
ten seconds. Check the interval inside the simulation loop so a slow
frame that runs several steps cannot skip a recording boundary.
Between boundaries, the first jump can be shorter than half a second.
Each copy duplicates the coin list. Measure the cost with a crowded
level before increasing the history length.

### Make the screen match

Keep a table mapping each live coin number to its sprite handle.
After a successful rewind, compare that table with the restored list.

| Difference | What to do |
| --- | --- |
| 9 is back in the list but has no sprite | Create its sprite at position 9 from the level data |
| 7 has a sprite but is absent from the list | Remove its sprite and table entry |
| A coin appears in both | Keep the sprite and restore its position if it moves |

Update the points label even when no coins remain. Stop sounds from
the discarded future. Play the pickup sound only on a new pickup.
For a small scene you can instead rebuild the whole world layer
from the restored data. Keep menus on a separate layer so rebuilding
the world leaves the controls available.

## Quick-Save And Quick-Load

For one in-memory quick-save, keep an optional clone of the current
moment separately. Clone it back on load so the same save can be
used twice. Clear the rewind history on load to avoid jumping into a
different run. Apply the same screen updates as for rewind.

Handle a load before reading ordinary play controls. Reset the clock
to its default so a pending press from the abandoned run cannot
take a restored coin. Return to Playing if you loaded a round with
coins left from the Results screen. Skip forward play for this frame.
This gives the player the saved position before a new move.

To survive a restart, [encode the moment](@/advanced/save-formats.md)
as one versioned value and [wait for confirmation](@/concepts/saving-data.md).
Check the level and coin numbers before replacing the running game.
If the level changes, [wait for its data](@/concepts/assets-loading.md#waiting-for-data-before-going-on)
before rebuilding. Keep the current scene available if loading fails.
Rewinding memory cannot undo an already saved high score. Decide
when a round becomes final before submitting that record.

## Getting It Right

Run `cargo test --lib restore_and_choose_again` after adding this
test. It checks two ways back to the start. Rewind consumes the
last entry. Repeating the same move must then reproduce the entire
first moment. Loading the separate save lets you take coin 9 instead
and finish with coin 7 still present.

<!-- BEGIN COMPILED: rewind-test -->

```rust
#[test]
fn restore_and_choose_again() {
    let mut history = History::default();
    let mut now = Moment::start();
    let saved = now.clone();
    history.remember(&now);
    assert_eq!(now.step(false, true), Some(7));
    let first = now.clone();
    assert!(history.rewind(&mut now));
    assert_eq!(now, saved);
    assert!(!history.rewind(&mut now));

    history.remember(&now);
    now.step(false, true);
    assert_eq!(now, first);
    now = saved.clone();
    history = History::default();
    assert!(!history.rewind(&mut now));
    assert_eq!(now.step(true, true), Some(9));
    assert_eq!(now.coins, [7]);
    assert_eq!((now.tick, now.points), (1, 1));
}
```
<!-- END COMPILED: rewind-test -->

If the test passes but the coin stays invisible, inspect the sprite
table after restoring. If the next move differs even with the same
input, compare timers and random state first. For a longer check,
restore the same moment twice, feed both runs the same 100 inputs
and compare the moments after each step. The first difference tells
you where to look.
