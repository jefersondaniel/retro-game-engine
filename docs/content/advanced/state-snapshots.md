+++
title = "Quick-save and rewind"
weight = 40
+++

Rewind one move. A coin the player collected must reappear, the
point must disappear, and the player can choose a different coin.
This example gives you a short history and a test you can run
without a window.

Start with rules you can advance one [fixed step](@/advanced/time-and-simulation.md)
at a time. The game decides what belongs in each snapshot.
The engine does not automatically record frames for rewind.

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

Put these types beside your rules in `src/lib.rs`. Keep a `Moment`
and a `History::default()` in your game. Coin numbers are stable
level data. Keep renderer and audio handles outside the moment.

<!-- BEGIN COMPILED: rewind-history -->

```rust
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub tick: u64,
    pub coins: Vec<u32>,
    pub points: u32,
}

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

Call `remember` immediately **before** a forward move. On a rewind
press call `rewind` instead. Skip ordinary input and forward simulation
for that step. A false result means the history is empty. Recording
while rewinding can leave you restoring the same moment repeatedly.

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

To survive a restart, [encode the moment](@/advanced/save-formats.md)
as one versioned value and [wait for confirmation](@/concepts/saving-data.md).
Check the level and coin numbers before replacing the running game.
If the level changes, [wait for its data](@/concepts/assets-loading.md#waiting-for-data-before-going-on)
before rebuilding. Keep the current scene available if loading fails.
Rewinding memory cannot undo an already saved high score. Decide
when a round becomes final before submitting that record.

## Getting It Right

Add this test beside `Moment` and run `cargo test --lib`. It checks
that a collected coin returns and that the next choice can differ.

<!-- BEGIN COMPILED: rewind-test -->

```rust
#[test]
fn rewind_and_take_a_different_coin() {
    let mut history = History::default();
    let mut now = Moment {
        tick: 0,
        coins: vec![7, 9],
        points: 0,
    };
    history.remember(&now);
    now.coins.remove(0);
    now.points += 1;
    now.tick += 1;
    assert!(history.rewind(&mut now));
    assert_eq!(now.coins, [7, 9]);
    assert_eq!((now.tick, now.points), (0, 0));
    assert!(!history.rewind(&mut now));
    history.remember(&now);
    now.coins.remove(1);
    now.points += 1;
    now.tick += 1;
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
