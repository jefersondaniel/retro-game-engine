+++
title = "Organize a growing game"
weight = 5
+++

A player takes a coin. The coin disappears, the score goes up and
a sound plays. Now add a pause menu, a restart button and rewind.
Which of those three things should happen when you load a saved round
with one coin missing?

The score and remaining coins should match the save. The pickup sound
should stay silent. That distinction gives us a place to split a long
[`Game::frame`](@/concepts/game-lifecycle.md) into smaller pieces.

## Start with one rule

Use a copy of the [Quick Start](@/quick-start/_index.md) project.
Add `mod simulation;` at the top level of `src/lib.rs` and create
`src/simulation.rs` with the two blocks below. Keep your launcher
and game as they are. You'll exercise a round in a test first.
It needs no pictures, sounds or extra dependencies.

There are two places to look. The left holds coin 7 and the right
holds coin 9. Each turn counts as one step, even if the player does
nothing. Trying to take an absent coin earns nothing.

<!-- BEGIN COMPILED: round-rules -->

```rust
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub tick: u64,
    pub coins: Vec<u32>,
    pub points: u32,
}

impl Moment {
    pub fn start() -> Self {
        Self {
            tick: 0,
            coins: vec![7, 9],
            points: 0,
        }
    }

    pub fn step(&mut self, right: bool, take: bool) -> Option<u32> {
        self.tick += 1;
        if !take {
            return None;
        }
        let target = if right { 9 } else { 7 };
        let index = self.coins.iter().position(|&coin| coin == target)?;
        self.points += 1;
        Some(self.coins.remove(index))
    }
}
```
<!-- END COMPILED: round-rules -->

`Moment` answers “what is true now?” The return value of `step`
answers “what just happened?” When it returns `Some(7)`, the game
can play a sound once. On every later frame it can still tell that
coin 7 is missing by reading `coins`. There's no need to remember
whether the sound already played.

<!-- BEGIN COMPILED: round-test -->

```rust
#[test]
fn one_point_per_coin() {
    let mut now = Moment::start();
    assert_eq!(now.step(false, true), Some(7));
    assert_eq!(now.step(false, true), None);
    assert_eq!(now.coins, [9]);
    assert_eq!((now.tick, now.points), (2, 1));
    assert_eq!(now.step(true, true), Some(9));
    assert!(now.coins.is_empty());
}
```
<!-- END COMPILED: round-test -->

Run `cargo test --lib one_point_per_coin` from the game package.
Look for one passing test. If you see zero tests, check the module
declaration in `src/lib.rs`. Try changing the second choice to the
right. The second assertion should fail with `Some(9)` because that
coin is still available. Undo the change before continuing.

## Decide who owns each value

Keep one game object. Give it fields with different lifetimes.
A useful question for each field is “what should happen to this
when I press Restart?”

| Field on the game | What it holds | On restart |
| --- | --- | --- |
| Screen | A choice such as Title, Playing, Paused or Results | Switch to Playing |
| Round | A `simulation::Moment` | Replace with `Moment::start()` |
| Clock | Leftover time and pending button presses | Start empty |
| View | Coin numbers paired with sprite handles and a score label | Show both coins and zero points |
| Shared resources | Loaded art, fonts and sound clips | Keep what the new round still uses |

Keep a single screen choice if only one screen can own the controls.
Separate flags for “paused” and “finished” leave you to decide what
happens if both are true. If the pause menu covers the playfield,
keep the round and its view alive underneath it.

A sprite handle only helps while that sprite exists. Once you remove
a sprite, discard its handle too. Keep the coin number in the rules
so you can find the right picture after rebuilding a layer. See
[resource lifetime](@/concepts/resource-lifetime.md) for what survives
a scene change.

## Give each frame an order

When you connect the rules to your game, keep these decisions in
`frame`. Move each part into a helper as it grows.

1. Read input for the current screen. If Start opens the pause menu,
   finish handling that press here. Reading the same press again in
   the new menu could close it immediately.
2. While playing, let the [clock](@/advanced/time-and-simulation.md)
   run the steps due. While paused, skip the clock. Clear pending
   actions on pause if they should expire while the menu is open.
3. Play the pickup sound for a returned coin. When the list becomes
   empty, switch to Results. Keep the final score until the player
   asks for another round.
4. Make the view match the round. Update changed labels and sprites
   once after all steps. Update the menu even on frames with no step.

If restarting gives the right score but an empty playfield, check
the round first. When `coins` holds both numbers, the next place
to look is the code that creates missing sprites. Use that same
code when you [restore a snapshot](@/advanced/state-snapshots.md).
