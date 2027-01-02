+++
title = "Data-Driven Games"
description = "Turn a text level into player, enemy and wall positions. Report a bad cell by file, row and column."
weight = 20
+++

Move an enemy by editing one line in a file. In a data-driven game,
your code defines movement and collisions. The file
supplies the starting positions. A test checks those positions before
you draw anything.

Start with a copy of the [Quick Start](@/quick-start/_index.md)
project. Keep its `Cargo.toml` and `src/main.rs`. Replace `src/lib.rs`
with the two Rust blocks below. We'll use `cargo test --lib` so
we can work without a launcher, pictures or sound.

## Describe a room {#describe-the-game-in-files}

Create `content/assets/levels/01.level` in the project folder. Save
these two lines as plain UTF-8 text.

```text
P.#.
.E..
```

Read left to right, starting at the top. A dot leaves a cell empty,
`#` blocks movement, `E` places an enemy and `P` marks the player's
start. Each room has two rows of four cells and exactly one player.
You can have several enemies or none. Spaces count as cells and
are invalid. A final line break is fine. An extra blank row is an error.

These are rules we chose for this game. If your editor exports a
different format, change the reader and keep the same `Room`.

## Build the starting state

Put this first in `src/lib.rs`. The reader works on bytes so the
same function can check a file on disk today and a file delivered
by the [asset system](@/concepts/assets-loading.md) later.

<!-- BEGIN COMPILED: data-0 -->

```rust
use engine::prelude::*;

#[derive(Debug, PartialEq)]
struct Room {
    player: (usize, usize),
    enemies: Vec<(usize, usize)>,
    walls: Vec<(usize, usize)>,
}

fn build_room(path: &str, bytes: &[u8]) -> engine::Result<Room> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| anyhow::anyhow!("{path}: invalid UTF-8 at byte {}", e.valid_up_to() + 1))?;
    let mut rows = text.lines();
    let mut player = None;
    let mut enemies = Vec::new();
    let mut walls = Vec::new();
    for y in 0..2 {
        let row = y + 1;
        let line = rows
            .next()
            .ok_or_else(|| anyhow::anyhow!("{path}: missing row {row}"))?;
        let width = line.chars().count();
        anyhow::ensure!(
            width == 4,
            "{path}: row {row}: expected 4 cells, got {width}"
        );
        for (x, cell) in line.chars().enumerate() {
            let col = x + 1;
            match cell {
                '.' => {}
                '#' => walls.push((x, y)),
                'E' => enemies.push((x, y)),
                'P' if player.is_none() => player = Some((x, y)),
                'P' => anyhow::bail!("{path}: row {row}, column {col}: second player"),
                _ => anyhow::bail!("{path}: row {row}, column {col}: unknown cell {cell:?}"),
            }
        }
    }
    anyhow::ensure!(rows.next().is_none(), "{path}: unexpected row 3");
    Ok(Room {
        player: player.ok_or_else(|| anyhow::anyhow!("{path}: missing player"))?,
        enemies,
        walls,
    })
}
```
<!-- END COMPILED: data-0 -->

The first cell is row 1, column 1 in an error message and `(0, 0)`
in game coordinates. The wall at column 3 becomes `(2, 0)`. If you
draw each cell 32 pixels wide, that wall starts 64 pixels from the
left edge. Keep the positions in cells so changing the drawing
size leaves the level intact.

The reader collects positions in temporary variables. Only a
complete room can reach the game. For example, a second `P` fails
at that cell, but the reader has to finish both rows before it
can tell you there was no player.

## Check the file and the errors

Append this test. The first half checks the actual file. The second
half supplies broken rooms in memory so you can keep testing every
error without editing seven files.

<!-- BEGIN COMPILED: data-1 -->

```rust
#[test]
fn check_room() -> engine::Result<()> {
    let path = "content/assets/levels/01.level";
    let room = build_room(path, &std::fs::read(path)?)?;
    assert_eq!(room.player, (0, 0));
    assert_eq!(room.enemies, [(1, 1)]);
    assert_eq!(room.walls, [(2, 0)]);

    for (bytes, problem) in [
        (&b"P...\n..?"[..], "row 2: expected 4 cells, got 3"),
        (b"P...\n..?.", "row 2, column 3: unknown cell '?'"),
        (b"P...\nP...", "row 2, column 1: second player"),
        (b"....\n....", "missing player"),
        (b"P...", "missing row 2"),
        (b"P...\n....\n.", "unexpected row 3"),
        (b"P.\xff.", "invalid UTF-8 at byte 3"),
    ] {
        let error = build_room("bad.level", bytes).unwrap_err();
        assert_eq!(error.to_string(), format!("bad.level: {problem}"));
    }
    Ok(())
}
```
<!-- END COMPILED: data-1 -->

From the project folder run

```sh
cargo test --lib check_room
```

Look for one passing test. If opening the file fails, check the
folder names and make sure your editor didn't add `.txt`. Now
replace the second line with `.E?.` and run again. Look for
`content/assets/levels/01.level: row 2, column 3: unknown cell '?'`.
If a row is short, fix its length first. The reader checks the width
before interpreting any cells in that row.

Try `..E.` instead. The file now passes validation, but the test
expects the enemy at `(1, 1)` and gets `(2, 1)`. That difference
tells you the edit changed the game state. Restore `.E..` and
[build an index and load the room](@/advanced/content-tools.md).

## Levels Players Add

For [player files](@/concepts/player-content.md), list `user://levels`
separately and keep the prefix on the selected path. Check the file
size before reading a whole file and bound the read for untrusted
input. This example checks the grid **after** receiving all the bytes.
See [Read a large file](@/advanced/large-files.md) for limited reads.

If a player submits a broken room, keep the current room and show
the error in the menu. If a level also names another file, see
[Your own file formats](@/advanced/custom-asset-pipelines.md) for
how to request it beside the level.

## One Owner Per Screen

Keep the room's positions separate from engine handles. A screen
can own the sprites and sounds it creates for a room and release
them together on exit. See [Change screens](@/tutorials/release-a-scene.md)
for cleanup and [Quick-save and rewind](@/advanced/state-snapshots.md)
for saving the positions.

### Enemies and animations as data

If you add a second enemy type, give it a different cell symbol.
Look up the [animation frames](@/concepts/sprite-animation.md) by
type once and keep a separate frame timer for each enemy.

### Sounds by name

Let an enemy type name a sound such as `hit`. Check the name against
a table of [loaded sounds](@/concepts/audio.md) when building the room
so a spelling mistake surfaces before the first hit.

### Recolors from data

For enemies that differ only in color, pair the enemy type with a
palette name. Share a [palette variant](@/concepts/images-palettes.md)
between enemies with the same pair.
