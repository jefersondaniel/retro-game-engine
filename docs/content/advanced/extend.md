+++
title = "What can I extend?"
description = "Choose between game code, a content tool, a loader, a source, a save backend and a new host."
weight = 132
+++

Suppose you want players to trade packs of levels. You need to read a
new file format, open pictures inside a pack and remember which levels
the player finished. You can do all three while keeping the launcher
that came with your game.

Start with a [working game](@/quick-start/_index.md) and one example
of the data you want to handle. Pick the first step where the existing
game can't do what you need.

| What needs to change? | Where to start |
| --- | --- |
| The rules for winning a level | [A game module](@/advanced/organizing-a-game.md) |
| The files you ship | [A content tool](@/advanced/content-tools.md) |
| What the bytes in a file mean | [An asset loader](@/advanced/custom-asset-pipelines.md) |
| Where those bytes come from | [An asset source](@/advanced/archive-source.md) |
| What a saved record contains | [A save format](@/advanced/save-formats.md) |
| Where saved records go | [A storage backend](@/reference/storage-backend.md) |
| Who calls the game and presents each frame | [A host](@/advanced/writing-a-host.md) |

## Try one level first

Write down a tiny level with one starting square and one exit. Make
the rules accept the level as a Rust value. Test what happens when the
player steps onto the exit. If you can run the test without opening a
file, you can reuse those rules when you add a level editor or a second
game. Move them into a shared library when both need them.

Now give the same level to a [parser](@/advanced/content-driven-games.md).
Check that the bytes produce that value. Remove the exit and check
that the error tells the author what's missing. Decide who should see
that error.

- If only you make levels, a tool can catch the mistake before you
  ship. Run it on the files you will actually package. Generate the
  [file index](@/advanced/content-tools.md) after the last change to
  the files, so the listed sizes still match.
- If players can add levels, the game needs to handle a bad file at
  play time. Put the parser in a loader, register it through
  `Game::loaders` and let the menu show the error and offer another
  level. A build tool and a loader can share the same parser.

## Decide whether you need a source too

Try the loader on an ordinary file first. If the level names a
picture, have the loader request the picture as a dependency. Test a
missing picture separately from a missing exit. A valid level can
still refer to a file that wasn't shipped.

Now imagine that both files live inside one archive. A source can
answer requests for paths such as `hill://map.bin` by reading part
of that archive. The loader still receives bytes. Test that reading
the same entry loose and through the source gives the same bytes.
If only the packed version fails, check the mount name, entry spelling
and byte range before changing the parser.

If even the loose file fails on just one platform, inspect
[the packaged folders](@/advanced/host-integration.md#asset-paths).
A new source won't recover a file left out of the build.

## Keep progress separate

Store completion under a stable level identifier. Renaming a level
in the menu should leave the record intact. First try
[the built-in save path](@/concepts/saving-data.md) with a storage
ID. Finish the level, wait for confirmation, close the game and open
it again. A value you can read back in the same frame only proves
that the game knows about the change.

Replace the backend through `Game::storage` if you need a different
destination. For example, a demonstration can use memory so each new
session starts clean. Changing the backend still leaves the game
responsible for understanding older records.

## When you need a host

A host owns the calls into your game. If another program already owns
the display and decides when a frame is due, first check whether an
[existing host](@/concepts/host-targets.md) fits. If you must supply
that connection yourself, start by [driving two frames in a test](@/advanced/writing-a-host.md).

Keep that code separate from the level library. The host uses
implementation interfaces under `engine::host` that can change
between releases. The same library of levels can still run under the
ordinary launcher.
