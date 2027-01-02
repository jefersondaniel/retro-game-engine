+++
title = "Share your game"
weight = 9
template = "page.html"
+++

You can now give someone a link. They open a page, collect the
coins and try to beat their own time. They need a browser.
They do not need Rust.

![The game running from a copy of the release folder in a web server's subfolder. The character has collected one coin and the hint points left. The complete picture is visible.](../../course/08-shared.png)

Start with [the complete game from lesson 07](@/tutorials/touch-controls.md#the-complete-game).
Keep its `src/lib.rs`, `src/main.rs` and `assets/` folder together
with `Cargo.toml`.

You have already run a browser build. This time you will make the
folder you can give away, take it somewhere else and check that
it works there.

## The Plan

Make a release build. Copy it away from the files you used to
write the game. Open the copy through a web server.

Try it twice. First make the game the front page of a site.
Then put it in a folder on that site.

The second test catches a common mistake. A game can find all
its files at the root of a site and lose them when you put it
one folder deeper.

## Give The Game Its Own Name

You can try the whole lesson with the names from Quick Start.
Before you publish your own version, choose its name and a place
for its records.

There are three names to know.

| Name | Where you set it | What it changes |
| --- | --- | --- |
| The title the player sees | `GameConfig::title` and the words passed to `menu` | The window title and the title drawn in the game |
| The package name | `name` in `Cargo.toml` | The build folder, the desktop program and the default web page's initial title |
| The storage ID | `GameConfig::storage_id` | Which saved data the game opens |

In `src/lib.rs`, find the title in `config`. The same words are
passed to `menu` when the game opens and to `show_menu` when the
player goes back. Change all three places to use your title.

The browser host also sets the page title when the game starts.

### Choose the storage ID once

Find:

```rust
storage_id: StorageId::new("org.example.collect-coins"),
```

Replace the text between the quotes with an ID of your own.

A web address you control, written in reverse order and followed
by a short name for the game, makes a useful ID. You can also
choose a distinctive name of your own. The
[storage ID rules](@/reference/storage-id.md) list the characters
you can use.

Keep the same ID when you release an update. If you change it,
the game looks in another place and appears to have forgotten
the old record.

In a browser, the address matters too. The browser keeps data
for each site origin, the combination of the scheme, host and
port. Two paths on the same origin can share a record if they use
the same storage ID.

A record you set on your computer's local server will not travel
with the files you upload. A friend gets their own record in
their own browser.

### If you rename the package

The commands below use the name `my-game` from Quick Start.

If you change the package name in `Cargo.toml`, use the new name
in the folder paths and desktop build command below.

In `src/main.rs`, change `my_game` to the new Rust crate name.
Cargo changes hyphens to underscores there. Keep `Course` as
the game type.

If you also followed the networking lesson, change `default-run`
in `Cargo.toml` to the new package name and `my_game` in
`src/bin/friends.rs` to the new Rust crate name.

You can also keep the original package name and change only the
title and storage ID.

## Make A Web Release

Open a terminal in the folder containing `Cargo.toml`.

```sh
cargo rge web --release
```

`--release` asks Cargo to optimize the program. The first release
build can take longer than the builds you used while writing it.

If the command asks for a different `wasm-bindgen`, run the exact
install command it prints and repeat the build.
[Quick Start](@/quick-start/_index.md#3-run-your-game-in-a-browser)
covers the tools.

Wait for the build to finish successfully. A failed export can
leave the previous successful build in place.

Here is the folder made for the course game.

```text
target/rge-web/my-game/
  index.html
  asset-index.txt
  assets/
    CREDITS.txt
    characters/
    fonts/
    licenses/
    music/
    sounds/
    tiles/
  pkg/
    game.js
    game.d.ts
    game_bg.wasm
    game_bg.wasm.d.ts
    snippets/
      rge-wasm-<hash>/
        src/
          worker/
            bridge.js
  .rge-export
  .rge-lock
```

The letters and numbers in place of `<hash>` can differ.

| File or folder | Why it is there |
| --- | --- |
| `index.html` | The page a player opens |
| `pkg/game.js` | Starts the game in the browser |
| `pkg/game_bg.wasm` | Your compiled Rust game |
| `pkg/snippets/` | Extra JavaScript the engine uses |
| `pkg/` files ending in `.d.ts` | Descriptions of the JavaScript interface |
| `assets/` | The pictures, font, sounds and their credits |
| `asset-index.txt` | The list of asset paths |
| `.rge-export`, `.rge-lock` | Files the export tool uses to manage its output |

Keep `pkg/` together. It is easy to miss the small files several
folders down.

The release used for the course was about 2.9 MB in all.
Your build can have a different size.

Treat this as a folder the tool can replace. Make changes to
your original files, then export again. If you want to write
your own page, put it in `web/index.html` beside `Cargo.toml`.
[Browser games](@/advanced/web.md#your-own-page) explains what
the page needs.

## Try A Copy

Make a new, empty folder somewhere outside the folder where you
write the game. Call it `preview`.

Inside it make a folder called `play`. Copy these four entries
from the release into `play`.

```text
preview/
  play/
    index.html
    asset-index.txt
    assets/
    pkg/
```

Copy everything inside both folders. You can leave the two
`.rge-` files in the build folder.

There should be no `Cargo.toml`, `src/` or `target/` in `preview`.
This is a copy a player could receive.

### Open it at the root

Open a terminal in `preview`.

If you have Python 3, you can use its small web server for this
test.

```sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory play
```

On Windows, if you use the Python launcher, use this command.

```powershell
py -3 -m http.server 8000 --bind 127.0.0.1 --directory play
```

You can use another static web server too. Choose `play` as its
folder and open the address it gives you.

With the commands above, open <http://127.0.0.1:8000/>.

Start a round. Walk to a coin. Listen for the sound and check
the score. Win a round. If you set a new record and storage is
available, wait for `Saved`. A loss or a win that does not beat
the record needs no save.

Close the game tab, then press Ctrl+C in the terminal to stop the
server. Keep only one copy of the game open at a time. Each copy
reads the record when it starts and can replace a better time
saved by another copy.

Opening `index.html` directly from the file manager is a poor
test. The browser needs to fetch the game's other files from a
web server.

### Open it one folder deeper

Stay in `preview`. Start the server again, this time with
`preview` itself as the folder.

```sh
python3 -m http.server 8000 --bind 127.0.0.1
```

Or on Windows:

```powershell
py -3 -m http.server 8000 --bind 127.0.0.1
```

Open <http://127.0.0.1:8000/play/>. Keep the slash at the end.

The page now has to find `play/pkg/game.js` and the pictures
under `play/assets/`. The default page uses paths relative to
itself, so the same copy can work in both places.

If you saved a record at the first address, check that it is
already there. Play another round. If you beat the record and
storage is available, wait for `Saved`. Reload the page and check
the best time again. If you see `Session only`, skip the save
checks.

If you are curious, open the Network tab of the browser's
developer tools, reload and start a round. Look at the requests for
`game_bg.wasm`, the font and a tile. Each should go to a path
under `/play/`.

Stop the server when you finish.

## Put It On A Web Host

Choose a host that serves ordinary HTML, JavaScript and WebAssembly
files. You do not need a game server for this game.

1. Choose the address where the page will live.
2. Upload the contents of `play` to that location. Keep the file
   names, capitals and folders unchanged.
3. If the host asks for a zip file, zip the contents of `play`.
   Open the zip and check that `index.html` is at the top.
4. Ask the host to serve `.wasm` files as `application/wasm`.
5. Open the published address in a fresh browser session. Try
   starting, collecting, finishing and playing again.

Keep the page and the game's files together for this first
release. If you later want the pictures on another server,
[Browser games](@/advanced/web.md#putting-it-online) covers the
extra settings.

Hold the phone sideways. The exported page can cut off the right
side of the game when the phone is upright.

The course release was tried on a local web server, including
inside a subfolder. A browser with simulated touch was used for
the phone-sized view. A public web host and a real phone still
need testing.

### If the page does not work

Open the browser's developer console and its Network tab.
Reload the page and look for the first failed request.

| What you see | What to check |
| --- | --- |
| A list of files | Check which folder the server opens and where `index.html` is. |
| A blank page | Check `pkg/game.js`, `game_bg.wasm` and the files under `pkg/snippets/`. |
| Sky or `Loading...` forever | Check the requests for the font, character sheet and tiles. A missing file can leave the last picture on screen. |
| It works at the root but fails under `/play/` | Check for paths starting with `/` in a custom page. Use `./pkg/game.js` and the asset base `./`. |
| A warning about the WebAssembly type | Ask the host for `application/wasm`. A different type can make startup slower. |
| Music starts only after a click | The browser was waiting for the player to interact with the page. |
| A missing `favicon.ico` | The browser asked for a site icon. That alone does not stop the game. |
| An old version appears | Check that the export succeeded, then check the uploaded files and the browser cache. |
| A record is missing | Check the origin, storage ID and browser storage settings. Browser data can be cleared. |

## Keep The Credits With The Game

Open `assets/CREDITS.txt`. It tells you where each file came from
and what was changed.

| Part of the game | Source |
| --- | --- |
| Character, walking sheet, grass, bush and coin | Kenney's New Platformer Pack |
| Coin sound | The same pack, converted to WAV |
| Lettering | Kenney Pixel from Kenney Fonts |
| Music | A three-second excerpt by Komiku (Monplaisir) |

The pack's files carry the CC0 1.0 Universal dedication. The
authors' notes are in `assets/licenses/`. The pack allows you to
use, change and distribute the files, including in a commercial
game, without requiring credit.

Keep the credits and the notes with the copy you give away.
They make it easy for the next person to find the originals.

When you add pictures, fonts or sounds of your own, check their
terms separately. The pack's notes cover the files in the pack.

## Give Someone A Desktop Copy

For a friend with a compatible desktop computer, you can also
make a program they can run outside Cargo.

Go back to your original game folder.

```sh
cargo build --release --features native --bin my-game
```

Look in `target/release/` for `my-game`, or `my-game.exe` on
Windows.

Make another empty folder. Copy the program into it. Beside the
program, copy the **original `assets/` folder** from your game.

```text
desktop/
  my-game
  assets/
    CREDITS.txt
    characters/
    fonts/
    licenses/
    music/
    sounds/
    tiles/
```

On Windows the first file is `my-game.exe`.

Open a terminal inside `desktop`. On Linux or macOS, run:

```sh
./my-game
```

On Windows, use:

```powershell
.\my-game.exe
```

The folder you start in matters. The game looks for
`assets/characters/` and the other files from its content folder.
If a launcher starts somewhere else, you can give the program
`--content` followed by the path to the folder containing `assets`.

On systems with executable permissions, keep the program
executable when you copy or archive it.

Try the folder on the kind of computer that will receive it.
Check the pictures, sound and a second visit after saving.

A desktop build is for a particular operating system and processor.
The receiving computer also needs the system libraries the program
uses, a display and working audio output. The desktop host can fail
to start if there is no audio device.

These steps give you a program and its content. They do not make
an installer or check every library on another computer.
Next, [test a movable folder on Linux or macOS](@/advanced/desktop.md)
or [make a Windows zip](@/advanced/windows.md).

## What You Learned

A successful build is one step toward sharing a game. Opening
a separate copy tells you whether you included everything it
needs.

Try these before handing it to someone.

1. Ask a player to start without explaining the controls. Which
   words do they read first?
2. Change the title, make a new release and replace your preview
   copy. Keep the storage ID. Does the old record survive?
3. **A little harder.** Make your own `web/index.html`. Give
   the page a short introduction and a credits link. Check it
   at both addresses from this lesson.

## Where To Go Next

You can already give someone a game with a beginning, a goal,
a result and a reason to play again.

Pick something you would like to change.

- [Draw a different kind of score or use another font](@/concepts/text-fonts.md).
- [Add music, volume controls or another sound](@/concepts/audio.md).
- [Make the next level come from a file](@/advanced/content-driven-games.md).
- [Find out what makes a scene slow](@/advanced/diagnose-performance.md).
- [Try two players in separate desktop windows](@/tutorials/play-with-a-friend.md).
  Networking is in beta.
- [Install on Android](@/tutorials/run-on-android.md).
- [Open a game as a core in RetroArch](@/tutorials/create-a-libretro-core.md).
- [Compare the other hosts and their limits](@/concepts/host-targets.md).

## The Complete Game

The release uses [the complete `src/lib.rs` from lesson 07](@/tutorials/touch-controls.md#the-complete-game)
and the launcher from [Quick Start](@/quick-start/_index.md#the-complete-game).
There is no extra Rust file for the web release.
