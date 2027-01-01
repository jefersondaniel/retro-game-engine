+++
title = "How the engine works"
weight = 10
+++

In the [finished course game](@/tutorials/touch-controls.md#the-complete-game),
a coin disappears, the score changes and a sound can start, all in one
call to `frame`. Who notices that the player reached the coin? How does
the new score stay on screen when the next call does nothing?

Follow one pickup through the game. You can read along without running
it. To try the experiment at the end, open the course's `src/lib.rs`.

## A Game Is State That Changes Over Time

Each frame starts with the values the last one left behind. The
course keeps a list of coin positions and a count called `taken`.
Before the first pickup, `taken` is zero, so the game tests the
first position in the list. After the pickup, `taken` is one. That
single change tells the game which coin to test next.

## Who Does What

The **host** is the part of the engine that deals with a particular
platform. It opens a window or uses a page, reads the devices and
decides when your game gets a turn. Your code runs when the host calls
one of your functions. Such a function is called a **callback**.

Your game owns the rules. In the course, `Run` knows how far the
character has walked, how many coins are gone and how much time has
passed. It can decide that the player won without knowing how to draw
a single coin.

The engine keeps the things you made to show those rules to the
player. For example, when you make a score label, the renderer gives
you an `ItemId`. Keep that ID so you can change the same label later.
This is what **retained** drawing means.

## What Happens In One Frame

A frame is one turn through the game loop. Read this timeline from top
to bottom. Suppose the player is holding Right and is one step away
from a coin.

```text
Frame N
  │
  ├─ Host samples time and input
  ├─ Engine prepares loads and replies
  │
  ▼  frame(ctx)
  │    Read Right and dt
  │    Move and test for a pickup
  │    Count the coin
  │    Update the scene and play a sound
  ▼  Return Ok(())
  │
  ├─ Host processes rumble and saves
  ├─ Render and handle host requests
  │
  ▼
Frame N + 1
  New input and dt
  Render statistics from frame N
```

The timeline shows an ordinary frame with the sound ready and audio
unlocked. A sound can keep playing across many frames. A request to
save can also take several frames to finish. Neither has to finish
before the game gets another turn.

In `Course::frame`, find the `Screen::Playing` branch. It calls
`level.update`. Once the level is ready, that function takes a copy of
the old run, advances the rules, then compares the new values with the
old ones. A change in `taken` means **one pickup happened**. That is
the moment to play a sound. Testing only whether the player has any
coins would ask for a sound every frame after the first pickup.

## Your State, The Engine's State

| When | In your game | In the renderer |
| --- | --- | --- |
| Before the pickup | `taken` is zero | The first coin is visible and the label shows zero coins. |
| During `level.update` | `advance` increments `taken` | `pickup` moves the sprite to the second coin and `show_score` changes the text. |
| Next frame, if the count and whole seconds stay the same | `taken` is still one | The sprite stays at the second position and the label keeps its text without another update. |

The course uses just one coin sprite for the whole route. Only the last
pickup hides it. Every earlier pickup moves it, even if its next position
is outside the camera view.

Changing a number in Rust alone cannot change a label. The connection
between the two is the call to `update_text`. If you see the right
number in a log but the wrong one on screen, check which item you
updated and whether you took an early return before the update.

## The Main Pieces

The host lends you a [frame context](@/concepts/frame-context.md)
called `ctx`. Its fields answer different questions at different times.

- **What did the player do?** `ctx.input` holds one sample for this
  frame. Reading a press twice gives the same answer. If two screens
  both handle it, one press can close a menu and start a level.
- **How far should I move?** Multiply speed by `ctx.dt.as_secs_f32()`.
  At 300 pixels per second, a 20 ms step moves 6 pixels. The
  next step can be shorter or longer.
- **What did the renderer do?** `ctx.render_stats` describes the
  previous render attempt. A change you make now can only show up in
  those numbers on a later call.

## Words You Will See

An **asset** is something the game loads, such as a picture or a
sound. A **handle** like `Image` names that resource while it loads
and once it is ready. An **item** is something you place in the
scene. Many coin items can use one picture.

A request for a picture can return a handle long before the pixels
arrive. Check readiness and return control to the host while you wait.
A loop that keeps asking until the answer changes can freeze the game.
See [Assets and loading](@/concepts/assets-loading.md) and the
[glossary](@/concepts/glossary.md).

## What You Write Yourself

Try separating a rule from its picture. In `Level::update`, temporarily
comment out just the call to `self.pickup(ctx, ping)?;`. Leave the call
to `self.show_score(ctx)?;` in place. Run the game again.

```sh
cargo run --features native
```

Start a round and walk through the first coin. Check whether the count
goes up even though the coin stays visible. Walk back over it. The
rules now look for the **next** coin, so the first cannot score twice.
Restore the call before continuing.

## Next

[Game lifecycle](@/concepts/game-lifecycle.md) shows where to choose
settings, create a label and update it in a complete, smaller example.
