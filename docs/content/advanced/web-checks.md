+++
title = "Check a web release"
description = "Trace a missing asset, inspect a web worker, test sound and find a saved record in IndexedDB."
weight = 86
+++

A menu can load even when the first level is missing. Check a full
round and a return visit before giving someone the link.

| Evidence | Scope |
| --- | --- |
| Artifact checked | Course release under `play/`, including the coin image and its index entry |
| Feature observed | In a headless browser on one Linux computer, Enter unlocked Web Audio and the best time stayed in IndexedDB after a reload. |
| Feature observed | In a separate local test under `/workers/`, the physics worker was running and Space made the balls jump. |
| Feature observed | With `Worker` unavailable at page load, the [bouncing balls example ran on the page thread](@/concepts/background-work.md#where-workers-run) and responded to Space. |
| Untested | Audible sound and fallback after a worker fails to boot |

Start with [the preview server](@/advanced/web.md#putting-it-online)
and the course game. Open `http://127.0.0.1:8000/play/` in one tab.
If you're checking another game, pick a file it needs only after
the title screen and an action that writes a save.

## Follow a coin from the page to the server

Open the browser's developer tools. Select **Network**, choose **All**
and turn on **Disable cache** while the tools are open. Reload the
page. Press Enter when the menu appears. Keep the requests from
startup in the list.

Filter by `coin_gold`. Select `coin_gold.png` and open **Headers**.
Read the whole **Request URL**, including the folder before `assets`.
For this preview it should be
`http://127.0.0.1:8000/play/assets/tiles/coin_gold.png`.

![Network panel with caching disabled. The selected GET for /play/assets/tiles/coin_gold.png returned 200 OK.](../../course/web-network.png)

*The coin loaded from the right folder. The red 1 in the upper right
was a separate 404 for the site icon, `/favicon.ico`.*

Check for status `200`, then open **Preview** and look for the coin.
Some hosts return their home page for every unknown address. A
successful status with HTML where a picture belongs still means
the game has no picture.

Clear the filter. Find the first request that went wrong. Match it
to the copy the server is actually serving.

| Expected request | Check on disk |
| --- | --- |
| `/play/` | `preview/play/index.html` |
| `/play/pkg/game.js` | `preview/play/pkg/game.js` |
| `/play/pkg/game_bg.wasm` | `preview/play/pkg/game_bg.wasm` |
| A script ending in `/src/worker/bridge.js` | Keep the entire tree under `preview/play/pkg/snippets/`, including the generated folder name |
| `/play/assets/tiles/coin_gold.png` | `preview/play/assets/tiles/coin_gold.png` |

If the console says **“serve the workspace root”**, ignore that advice
for an export. Keep serving `preview` for this address. To serve the
same game at `/`, serve `preview/play` instead. You never need to
publish your source tree. Use the URL and status in the message.

- **Missing `/play/` on the script** — check the final slash on the
  page address and use `./pkg/game.js` in the page.
- **Missing `/play/` on the coin** — set `rge-asset-base` to `./`.
  Without it, the game asks for `/assets/tiles/coin_gold.png`.
- **Right URL, status 404** — compare spelling and capitals. If the
  file is missing from the export, check the asset folders in the
  manifest and build again. If only the upload lacks it, copy it over.
- **Only program files fail** — set `rge-app-base` to `./app/`.
  Despite the export warning about the site root, omitting this
  tag makes `app://fonts/menu.ttf` resolve to `/play/fonts/menu.ttf`
  on this page. The exported file belongs at `/play/app/fonts/menu.ttf`.

Edit the original `web/index.html`, rebuild and reload after a change.

## A picture loads but a folder looks empty

Open `/play/asset-index.txt` on the same server. Search for
`assets/tiles/coin_gold.png`. Compare the spelling and byte count
with the [exported list](@/advanced/web.md#keep-the-index-beside-the-content).
For program files check `/play/app/asset-index.txt` separately.

An exact read can go straight to a file. You may see no index request
at all. The browser host fetches each list when needed and remembers
the result for the page's lifetime. A stale list can hide a new file
from a folder search even when its direct URL works.

With a missing or unreadable list, folder listing fails. A check for
one file can fall back to a `HEAD` request, which asks for headers
without the file body. A lookup that ignores capitals can only try
the spelling supplied. Replace the index with the files it describes
and reload the page before retesting.

For games that [read part of a big file](@/concepts/assets-loading.md#reading-part-of-a-big-file),
inspect a request with a `Range` header on the intended host.
Look for `206 Partial Content` and a matching `Content-Range`.
A `200` with the whole file can cost a full download for a small
read. The built-in `cargo rge web --serve` supports ranges. A simple
preview server may ignore them.

## Check sound after input

Click the canvas, then press Enter at the menu if needed. Hold Right
until the first coin disappears. Check the score and listen for the
coin sound. If the score changes silently, look for `coin.wav` in
Network and audio errors in **Console**. Check the tab's mute setting
and the game's volume. Browsers can suspend audio until a player
interacts. A running audio context alone cannot tell you whether
the effect was audible.

## Check where the work runs

A successful request for `bridge.js` proves only that the browser
received a script. To test a game that uses
[background work](@/concepts/background-work.md#where-workers-run),
open the debugger's thread list while the job runs. Look for a
worker named `engine-worker-` followed by the job name. The engine
can also start its own workers to decode images. Seeing an image
worker tells you nothing about a game's physics job.

For a separate test, open [Background Worker](@/examples/background-worker.md)
and press Space. Check both the bouncing balls and the
`engine-worker-ball-world` thread.
That checks the example's host. Repeat with your own game on your site.

Search the console for `engine workers run on the main thread`.
If workers cannot start, the host can run jobs on the page thread
instead. Movement can continue while frames get slower. Read the
reason in the warning. Check for blocked module imports and site
security rules that prevent workers from starting at `blob:` URLs.

## Come back for the record

Use one tab in a fresh browser profile. Win a round by following
the arrows through all eight coins. Wait for **Saved** and write
down **Best**. A slower round won't replace the record.
**Session only** means you can't rely on a return visit.

In developer tools, find **Storage** or **Application**, then
**IndexedDB**. Refresh the database list. For the unchanged course
game look for `retro-game-engine/org.example.collect-coins`.
Close the tab and reopen the same address in the same profile.
Compare the best time before starting again.

If the record is gone, compare the scheme, host and port. Changing
any one gives the page a different storage origin. Changing just
`/play/` to another folder on the same origin can share the record
if the storage ID stays the same. Check for blocked or cleared
site data and [save errors](@/concepts/saving-data.md).
Turn caching back on and try the published link once more.
