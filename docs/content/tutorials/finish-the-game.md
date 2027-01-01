+++
title = "Finish the game"
weight = 6
template = "page.html"
+++

Collect all eight coins in 25 seconds. Finish in time and you get
a result you can try to beat. Close the game and open it again.
Your best time should still be there.

![The character is walking toward the fourth coin. The score shows three out of eight, a direction and 18 seconds left. A separate line holds the best time.](../../course/06-clock.png)

Start with [the complete file from lesson 05](@/tutorials/scroll-a-level.md#the-complete-game).
Keep `src/main.rs` as it is.

There are two places to stop and play in this lesson. First make
the clock work. Then give the game a memory.

## The Plan

A round needs one more number, the time spent playing it.

Decide three things before writing the code.

- Loading the pictures takes none of the player's time.
- A round ends as soon as its time runs out, even if the next
  movement would have reached the last coin.
- A faster finish wins. Two equal times keep the old record.

The clock belongs to one round. The record lasts through many
rounds. Put them in different places.

## Give A Round A Clock

Find `#[derive(Clone, Copy)]` above `struct Run`. Replace that
line, the struct and the whole `impl Run` with the following block.
It includes a small function to print a finishing time.

<!-- BEGIN COMPILED: course-06-rules -->

```rust
const LIMIT: f32 = 25.0;

#[derive(Clone, Copy)]
struct Run {
    x: f32,
    taken: usize,
    elapsed: f32,
}

impl Run {
    fn new() -> Self {
        Self {
            x: 96.0,
            taken: 0,
            elapsed: 0.0,
        }
    }

    fn won(&self) -> bool {
        self.taken == COINS.len()
    }

    fn lost(&self) -> bool {
        !self.won() && self.elapsed >= LIMIT
    }

    fn advance(&mut self, direction: f32, seconds: f32) {
        if self.won() || self.lost() {
            return;
        }

        self.elapsed += seconds;
        if self.lost() {
            return;
        }

        self.x = move_x(self.x, direction, seconds, WIDTH);
        if touching(self.x, COINS[self.taken]) {
            self.taken += 1;
        }
    }

    fn seconds_left(&self) -> u32 {
        (LIMIT - self.elapsed).max(0.0).ceil() as u32
    }

    fn tenths(&self) -> u32 {
        (self.elapsed * 10.0).ceil() as u32
    }

    fn score(&self) -> String {
        if self.won() {
            return format!("All {} coins!", self.taken);
        }

        let hint = if COINS[self.taken] < self.x {
            "LEFT"
        } else {
            "RIGHT"
        };

        format!(
            "Coins {}/{}    {hint}    {} s",
            self.taken,
            COINS.len(),
            self.seconds_left(),
        )
    }
}

fn time_text(tenths: u32) -> String {
    format!("{}.{} s", tenths / 10, tenths % 10)
}
```
<!-- END COMPILED: course-06-rules -->

`elapsed` starts at zero. Each time `advance` runs, it gains the
same number of seconds you use to move the character.

Look at the order inside `advance`.

1. Leave a finished round alone.
2. Add this frame's time.
3. If time has run out, stop here.
4. Otherwise move and check for a coin.

That third step settles a close finish. If the clock reaches 25
on the frame when you would have collected the last coin, the
clock wins.

`lost` also checks `!self.won()`. Once you have won, the time
cannot turn that win into a loss.

### Two ways to show the time

During play, you want to know how many whole seconds you have
left. After a win, you want a more precise time to beat.

| Time spent | Countdown | Finishing time |
| --- | --- | --- |
| 0 seconds | 25 | |
| 6.2 seconds | 19 | 6.2 s |
| 19.36 seconds | 6 | 19.4 s |
| 24.95 seconds | 1 | 25.0 s |

`ceil()` rounds up. With a fraction of a second still available,
the countdown says 1. The player never has to wonder whether
there is time left when it says 0.

For the result, multiply by ten before rounding up. You get a
whole number of tenths of a second. For example, 194 means 19.4
seconds.

`194 / 10` gives 19 with integer division. `194 % 10` gives the
remaining 4. `time_text` prints the two parts.

A very close win can display 25.0 s. The game decides the win
before it rounds the time for display.

### Change the score when the clock changes

Find the `impl Level` containing `update`. Replace that method
with the `update` method below. If your block holds only `update`,
you can replace the whole block.

<!-- BEGIN COMPILED: course-06-update -->

```rust
impl Level {
    fn update(
        &mut self,
        ctx: &mut FrameContext<'_>,
        font: Font,
        ping: Sound,
    ) -> anyhow::Result<()> {
        if !self.started {
            if self.ready(ctx, font)? {
                self.started = true;
                self.show_score(ctx)?;
            }
            return Ok(());
        }

        if !ctx.focused || self.run.won() || self.run.lost() {
            return Ok(());
        }

        let old = self.run;
        let seconds = ctx.dt.as_secs_f32();
        self.run.advance(direction(ctx), seconds);
        self.walker.draw(ctx, old.x, self.run.x, seconds)?;

        if self.run.taken != old.taken {
            self.pickup(ctx, ping)?;
        }
        if self.run.taken != old.taken || self.run.seconds_left() != old.seconds_left() {
            self.show_score(ctx)?;
        }

        self.follow(ctx)
    }
}
```
<!-- END COMPILED: course-06-update -->

There used to be one reason to change the score, a pickup.
Now the countdown can change while the character stands still.

Keep `pickup` inside the first `if`. Otherwise you would hear
the coin sound once a second.

The second `if` updates the text when either number changes.
Most frames need no new text.

The loading check is still first. A slow download leaves the full
25 seconds to play. The game also waits while it has no focus.

This clock measures playing time. The engine limits a single
`dt` to a quarter of a second. A long pause in a slow program
therefore need not match a stopwatch on your desk.

### Tell the player the rule

In `menu`, replace:

```rust
label(ctx, font, layer, heading, vec2(320.0, 36.0), 48)?;

let goal = format!("Collect {} coins", COINS.len());
label(ctx, font, layer, &goal, vec2(320.0, 130.0), 32)?;
```

with:

```rust
label(ctx, font, layer, heading, vec2(320.0, 12.0), 42)?;

let goal = format!("Collect {} coins in {} seconds", COINS.len(), LIMIT);
label(ctx, font, layer, &goal, vec2(320.0, 130.0), 30)?;
```

The heading moves up to leave space for the record later.
The instructions use the same `LIMIT` as the clock.

### Show a win or a loss

Add this method inside `impl Course`, after `play`.

<!-- BEGIN COMPILED: course-06-clock-result -->

```rust
    fn result(&mut self, ctx: &mut FrameContext<'_>, run: Run) -> anyhow::Result<()> {
        let heading = if run.won() {
            format!("Finished in {}", time_text(run.tenths()))
        } else {
            format!("Time up!  {}/{} coins", run.taken, COINS.len())
        };

        self.show_menu(ctx, &heading)
    }
```
<!-- END COMPILED: course-06-clock-result -->

Both results use the menu you made in lesson 04. Only the heading
changes. The menu takes care of starting another round.

Now find this part of `frame`, just after `level.update`:

```rust
if level.run.won() {
    self.show_menu(ctx, "You got them all!")?;
}
```

Replace it with:

<!-- BEGIN COMPILED: course-06-clock-end -->

```rust
                let run = level.run;
                if run.won() || run.lost() {
                    self.result(ctx, run)?;
                }
```
<!-- END COMPILED: course-06-clock-end -->

`let run = level.run` takes a copy of the finished round. You can
read its time and score even after the game releases the level.

It also lets Rust finish using `level` before `self.result` changes
the screen that contains it.

### Stop here and play

```sh
cargo run --features native
```

Start a round. Leave the character still. The number at the top
goes down even though the score stays at zero.

Walk to a few coins and let time run out.

![The result says Time up! and shows three out of eight coins. The character stands beside the instructions for another round.](../../course/06-clock-loss.png)

Press Enter or Start. You should be back at the first coin with
25 seconds. Try to finish. Follow the word beside the score.
There are stretches where you keep walking the same way after
a pickup.

Win once. You should see your time. Start again and leave the
game window for a few seconds. Return to it. The round should
continue from the time you had left.

If the clock waits until you pick up a coin, check the two `if`
statements in `update`. If the character stops at zero but the
result never appears, check the condition in `frame`.

You now have a game you can win or lose. The rest of this lesson
keeps the best result.

## Keep The Best Time

Where should the record live?

If you put it in `Run`, starting a new round throws it away.
If you put it in the menu, starting a round throws it away too.

Keep it in `Course`, alongside the font and the coin sound.
Give it a text item that stays on screen through every change of
menu and level.

### Choose what to save

Add the following above `pub struct Course`.

<!-- BEGIN COMPILED: course-06-files -->

```rust
const BEST_KEY: &str = "best-time";

fn read_time(bytes: &[u8]) -> Option<u32> {
    let bytes: [u8; 4] = bytes.try_into().ok()?;
    let time = u32::from_le_bytes(bytes);
    if time > 0 && time <= (LIMIT * 10.0) as u32 {
        Some(time)
    } else {
        None
    }
}

fn save_time(storage: &mut Storage, time: u32) -> Result<(), StorageError> {
    if let Some(old) = storage
        .get(BEST_KEY)
        .filter(|bytes| read_time(bytes).is_none())
    {
        storage.set("backup-best-time", old.to_vec())?;
    }
    storage.set(BEST_KEY, time.to_le_bytes())
}

fn faster(best: Option<u32>, time: u32) -> bool {
    match best {
        Some(previous) => time < previous,
        None => true,
    }
}
```
<!-- END COMPILED: course-06-files -->

The engine stores bytes under a name. `best-time` is the name
of one value. Its four bytes hold a `u32`, the number of tenths
of a second.

`to_le_bytes` and `from_le_bytes` agree on the order of the bytes.
That gives the saved number the same meaning on different machines.

What if a file is empty, incomplete or from a different version
of the game?

`read_time` returns `Option<u32>`. It has two possible answers.

- `Some(194)` means there is a usable record of 19.4 seconds.
- `None` means there is no time we can use.

The line `bytes.try_into().ok()?` asks for exactly four bytes.
If the conversion fails, `ok()` turns the error into `None`.
Here `?` returns that `None` immediately.

A four-byte number can still be wrong. Zero and numbers above
250 tenths do not describe a finish in this game.

If the game finds an unreadable value, it leaves it alone until
there is a new record to save. Then `save_time` copies the old
bytes to `backup-best-time` before setting the new value.

If making the backup fails, the `?` stops the function before it
replaces the old value. The two writes are separate. A power loss
can still interrupt them.

`faster` accepts the first finish. After that, the comparison
uses `<`, so a tie leaves the previous record alone.

### Read the record when the game opens

Below `faster`, add this struct.

<!-- BEGIN COMPILED: course-06-record-state -->

```rust
struct Record {
    best: Option<u32>,
    writable: bool,
    request: Option<StorageFlush>,
    message: &'static str,
}
```
<!-- END COMPILED: course-06-record-state -->

There are four things to remember.

| Field | Question |
| --- | --- |
| `best` | What time does the player have to beat? |
| `writable` | Was it safe to start saving when the game opened? |
| `request` | Are we waiting for a particular save? |
| `message` | What should we tell the player about saving? |

`&'static str` works for the message because every possible
message is a fixed piece of text in the program.

Start a new `impl Record` block. Put this method inside it.

<!-- BEGIN COMPILED: course-06-load -->

```rust
    fn load(storage: &Storage) -> Self {
        let bytes = storage.get(BEST_KEY);
        let best = bytes.and_then(read_time);
        let writable =
            storage.is_enabled() && !matches!(storage.status(), StorageStatus::Failed(_));
        if bytes.is_some() && best.is_none() {
            engine::log::warn!("Unreadable best time. Starting without a record.");
        }

        Self {
            best,
            writable,
            request: None,
            message: if writable { "" } else { "Session only" },
        }
    }
```
<!-- END COMPILED: course-06-load -->

The host tries to load saved data before `Game::new`.

There is an important difference between an empty store and a
store the game could not read. A new player has nothing to lose.
A player whose files could not be read might already have a record.

If storage is disabled or the initial read failed, keep playing
and show `Session only`. This game will keep the best time in
memory for that visit.

`bytes.and_then(read_time)` calls `read_time` only if a value
exists. A missing value simply gives `None`.

### Save a faster finish

Inside the same `impl Record`, add `finish`.

<!-- BEGIN COMPILED: course-06-finish -->

```rust
    fn finish(&mut self, storage: &mut Storage, run: Run) {
        if !run.won() || !faster(self.best, run.tenths()) {
            return;
        }

        let time = run.tenths();
        self.best = Some(time);

        if !self.writable {
            return;
        }

        match save_time(storage, time) {
            Ok(()) => {
                self.request = Some(storage.flush());
                self.message = "Saving...";
            }
            Err(error) => {
                engine::log::warn!("Could not save the best time: {error}");
                self.request = None;
                self.message = "Session only";
            }
        }
    }
```
<!-- END COMPILED: course-06-finish -->

A loss or a slower time returns straight away.

For a new record, change `best` first. The player can try to beat
it again even when saving is unavailable.

`storage.set` changes the value in memory. The host writes it in
the background. `flush()` asks the host to finish saving the
changes and gives you a request to check.

Keep that request. This is too early to say `Saved`.

If setting the value fails, the game keeps running. The warning
goes to the terminal or browser console.

### Wait for an answer

Add the last two methods inside `impl Record`.

<!-- BEGIN COMPILED: course-06-poll -->

```rust
    fn poll(&mut self, storage: &Storage) -> bool {
        let Some(request) = self.request else {
            return false;
        };

        let previous = self.message;
        match storage.flush_status(request) {
            StorageFlushStatus::Saving => self.message = "Saving...",
            StorageFlushStatus::Saved => {
                self.request = None;
                self.message = "Saved";
            }
            StorageFlushStatus::Failed => self.message = "Save failed",
        }
        self.message != previous
    }

    fn text(&self) -> String {
        let best = match self.best {
            Some(time) => time_text(time),
            None => String::from("--"),
        };
        format!("Best {best}    {}", self.message)
    }
```
<!-- END COMPILED: course-06-poll -->

`let Some(request) = self.request else` handles the common case
first. With no save to check, there is nothing to change.

A request can give three answers.

| Answer | What the player sees | What the game does |
| --- | --- | --- |
| `Saving` | Saving... | Check again on a later frame |
| `Saved` | Saved | Stop checking this request |
| `Failed` | Save failed | Keep checking in case a retry succeeds |

A failed write can succeed later. That is why the failed branch
keeps the request.

`poll` returns whether the words changed. You only have to change
the text item when there is something new to show.

The last method, `text`, puts the time and the message on one
line. `Best --` means there is no record yet.

## Keep The Record On Screen

There are four changes left in `Course`.

### Give the game a place to save

In `config`, add this line just before `..GameConfig::default()`.

```rust
storage_id: StorageId::new("org.example.collect-coins"),
```

The ID chooses the game's storage. The key `best-time` chooses a
value inside it.

Use the example ID while following the lesson. Before sharing
your own game, [choose an ID of your own](@/tutorials/share-your-game.md#give-the-game-its-own-name).

### Keep the record and its label

Replace `pub struct Course` with this version.

<!-- BEGIN COMPILED: course-06-course -->

```rust
pub struct Course {
    font: Font,
    ping: Sound,
    screen: Screen,
    record: Record,
    record_text: ItemId,
}
```
<!-- END COMPILED: course-06-course -->

Inside `impl Game for Course`, replace `new` with the following.

<!-- BEGIN COMPILED: course-06-new -->

```rust
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        let font = ctx.assets.load_ttf(FONT);
        let ping = ctx.assets.load_audio(PING);
        let screen = menu(ctx, font, "Collect the coins")?;

        let record = Record::load(ctx.storage);
        let overlay = ctx.renderer.create_layer(LayerConfig { priority: 110 })?;
        let record_text = label(ctx, font, overlay, &record.text(), vec2(320.0, 68.0), 25)?;

        Ok(Self {
            font,
            ping,
            screen,
            record,
            record_text,
        })
    }
```
<!-- END COMPILED: course-06-new -->

The overlay has priority 110. It appears above both the menu and
the score, which have priority 100.

Its lifetime is the whole game. Neither `Screen::release` nor
`Level::release` should destroy it.

### Tell the player about a new record

Replace the whole `impl Course` that contains `show_menu`, `play`
and your first version of `result` with this one.

<!-- BEGIN COMPILED: course-06-screens -->

```rust
impl Course {
    fn show_menu(&mut self, ctx: &mut FrameContext<'_>, heading: &str) -> anyhow::Result<()> {
        self.screen.release(ctx)?;
        self.screen = menu(ctx, self.font, heading)?;
        Ok(())
    }

    fn play(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.clear_saved(ctx)?;
        self.screen.release(ctx)?;
        self.screen = start_level(ctx, self.font)?;
        Ok(())
    }

    fn clear_saved(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if self.record.message == "Saved" {
            self.record.message = "";
            self.show_record(ctx)?;
        }
        Ok(())
    }

    fn show_record(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer.update_text(
            self.record_text,
            TextMutation::new().text(self.record.text()),
        )
    }

    fn result(&mut self, ctx: &mut FrameContext<'_>, run: Run) -> anyhow::Result<()> {
        self.clear_saved(ctx)?;
        let heading = if run.won() {
            let new_best = faster(self.record.best, run.tenths());
            self.record.finish(ctx.storage, run);
            self.show_record(ctx)?;
            let words = if new_best { "New best!" } else { "Finished in" };
            format!("{words} {}", time_text(run.tenths()))
        } else {
            format!("Time up!  {}/{} coins", run.taken, COINS.len())
        };

        self.show_menu(ctx, &heading)
    }
}
```
<!-- END COMPILED: course-06-screens -->

Read `result` first.

It asks whether the time beats the previous best **before** it
calls `finish`. After `finish`, the best may already have changed.

That lets the heading say `New best!` for a faster time and
`Finished in` for another successful round.

`New best!` tells you how you played. `Saved` tells you what
happened to the file. You can earn a record even when the game
cannot save it.

`clear_saved` removes an old confirmation when another round
starts or another result appears. It leaves an unfinished save
and any warning visible.

### Check the save each frame

At the very beginning of `frame`, before the check for the font
and focus, add:

```rust
if self.record.poll(ctx.storage) {
    self.show_record(ctx)?;
}
```

Keep the result check you added in the first half.

Here is the whole method so you can check where the new lines go.

<!-- BEGIN COMPILED: course-06-frame -->

```rust
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if self.record.poll(ctx.storage) {
            self.show_record(ctx)?;
        }

        if !font_ready(ctx, self.font)? || !ctx.focused {
            return Ok(());
        }

        if back_pressed(ctx) {
            return self.show_menu(ctx, "Collect the coins");
        }

        match &mut self.screen {
            Screen::Menu(_) => {
                if start_pressed(ctx) {
                    self.play(ctx)?;
                }
            }
            Screen::Playing(level, _) => {
                level.update(ctx, self.font, self.ping)?;
                let run = level.run;
                if run.won() || run.lost() {
                    self.result(ctx, run)?;
                }
            }
        }
        Ok(())
    }
```
<!-- END COMPILED: course-06-frame -->

The save can finish after the player has started another round.
Checking it in `Course` lets the confirmation reach whichever
screen the player is looking at.

## Run It

```sh
cargo run --features native
```

On a first visit with working storage, the title says `Best --`.

Win a round. Wait for `Saved` before closing the game. On a
desktop the save can finish too quickly to see `Saving...`.

![The result announces a new best time. The separate Best line shows the same time and confirms that it was saved.](../../course/06-win.png)

Start another round. The best time stays. The old `Saved` message
clears.

Lose this round. Your record should survive.

![A lost round with three coins collected. The previous best time remains above the instructions. There is no old save confirmation.](../../course/06-loss.png)

Now close the window and run the same command again.

![The title after reopening the game. The best time from the previous visit is still shown above the instructions.](../../course/06-reopened.png)

Try a slower win and a faster one. Only the faster one should
replace the record.

| What you see | What to check |
| --- | --- |
| `Best --` after reopening | Did you see `Saved`? Check that you are using the same storage ID and the same host. |
| `Session only` | Storage may be disabled or the initial read may have failed. Check permissions or browser storage settings. A reason may not appear in the terminal. |
| `Save failed` | The host could not finish writing. Check the destination and available space. Leave the game open while it retries. |
| The time changes but the label does not | Check `show_record` after `finish` and the call to `poll` in `frame`. |
| A new record always says `Finished in` | Compare against the old best before calling `finish`. |
| The best time disappears on Enter | Keep `Record` in `Course` and its text on the separate overlay. |

[Saving data](@/concepts/saving-data.md#where-each-host-keeps-it)
shows where to look for the files on your system. Browser and
desktop saves are separate.

## What You Learned

The game can finish a round in one frame. Finishing a save can
take several frames. You can let the player carry on while you
wait for the answer.

Try these changes.

1. Change `LIMIT` to 35. Check the title and the clock.
2. Give every finish its own message when the time exactly equals
   the best. Keep the previous record.
3. **A little harder.** Show how much faster a new record was.
   Keep the previous best long enough to subtract the new time.
   Decide what to say on the first win.

Restore the original limit and rules before continuing. Changing
the rules can change which saved times are valid.

Next, [play the whole game with one finger](@/tutorials/touch-controls.md).

## The Complete Game

This is all of `src/lib.rs`, including the clock and the saved
record. Keep `src/main.rs` as it was.

<!-- BEGIN COMPILED: course-06-game -->

```rust
use engine::prelude::*;

const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P1, PlayerButton::Start),
    KeyboardBinding::system(KeyboardKey::Escape, SystemButton::Back),
];

const SPEED: f32 = 300.0;

fn direction(ctx: &FrameContext<'_>) -> f32 {
    let player = ctx.input.players().p1();
    let mut direction = 0.0;
    if player.left().is_down() {
        direction -= 1.0;
    }
    if player.right().is_down() {
        direction += 1.0;
    }
    direction
}

fn move_x(x: f32, direction: f32, seconds: f32, width: f32) -> f32 {
    (x + direction * SPEED * seconds).clamp(64.0, width - 64.0)
}

fn image_ready(ctx: &FrameContext<'_>, image: Image, path: &str) -> anyhow::Result<bool> {
    if let Some(error) = ctx.renderer.image_error(image)? {
        anyhow::bail!("Could not load {path}: {error}");
    }
    Ok(ctx.renderer.image_status(image)? == ResourceStatus::Ready)
}

const SHEET: &str = "assets/characters/spritesheet-characters-default.png";

struct Walker {
    image: Image,
    item: ItemId,
    idle: SpriteRegion,
    steps: [SpriteRegion; 2],
    phase: f32,
}

impl Walker {
    fn new(ctx: &mut FrameContext<'_>, layer: LayerId) -> anyhow::Result<Self> {
        let image = ctx.assets.load_image(SHEET);
        let sheet = ctx.renderer.create_sprite_sheet(image)?;

        let mut cut = |x, y| -> anyhow::Result<SpriteRegion> {
            ctx.renderer
                .sprite_region(&sheet, SpriteRegionRect::new(x, y, 128, 128)?)
        };

        let idle = cut(645, 0)?;
        let steps = [cut(0, 129)?, cut(129, 129)?];

        let item = ctx.renderer.create_sprite(
            SpriteSource::SpriteRegion(idle),
            SpriteInit::new(layer)
                .position(vec2(96.0, 168.0))
                .origin(vec2(64.0, 0.0))
                .z(1),
        )?;

        Ok(Self {
            image,
            item,
            idle,
            steps,
            phase: 0.0,
        })
    }

    fn ready(&self, ctx: &FrameContext<'_>) -> anyhow::Result<bool> {
        if !image_ready(ctx, self.image, SHEET)? {
            return Ok(false);
        }
        for picture in [self.idle, self.steps[0], self.steps[1]] {
            if let Some(error) = ctx.renderer.sprite_region_error(picture)? {
                anyhow::bail!("Could not cut a walking picture from {SHEET}: {error}");
            }
            if ctx.renderer.sprite_region_status(picture)? != ResourceStatus::Ready {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn draw(
        &mut self,
        ctx: &mut FrameContext<'_>,
        old_x: f32,
        x: f32,
        seconds: f32,
    ) -> anyhow::Result<()> {
        let picture = if x == old_x {
            self.phase = 0.0;
            self.idle
        } else {
            self.phase = (self.phase + seconds) % 0.30;
            if self.phase < 0.15 {
                self.steps[0]
            } else {
                self.steps[1]
            }
        };

        let mut change = SpriteMutation::new()
            .position(vec2(x, 168.0))
            .source(SpriteSource::SpriteRegion(picture));

        if x != old_x {
            change = change.flip_h(x < old_x);
        }
        ctx.renderer.update_sprite(self.item, change)
    }
}

const FONT: &str = "assets/fonts/kenney_pixel.ttf";

fn font_ready(ctx: &FrameContext<'_>, font: Font) -> anyhow::Result<bool> {
    if let Some(error) = ctx.renderer.font_error(font)? {
        anyhow::bail!("Could not load {FONT}: {error}");
    }
    Ok(ctx.renderer.font_status(font)? == ResourceStatus::Ready)
}

fn label(
    ctx: &mut FrameContext<'_>,
    font: Font,
    layer: LayerId,
    text: &str,
    position: Vec2,
    size: u32,
) -> anyhow::Result<ItemId> {
    ctx.renderer.create_text(
        TextInit::new(font, layer)
            .text(text)
            .position(position)
            .font_size_px(size)
            .color(Color::rgb(0.08, 0.12, 0.20))
            .options(TextOptions::default().align(TextAlign::Center)),
    )
}

const PING: &str = "assets/sounds/coin.wav";

fn play_coin(ctx: &mut FrameContext<'_>, sound: Sound) -> anyhow::Result<()> {
    if let Some(error) = ctx.audio.sound_error(sound)? {
        engine::log::warn!("Could not load {PING}: {error}");
        return Ok(());
    }

    if ctx.audio.is_unlocked() && ctx.audio.sound_status(sound)? == ResourceStatus::Ready {
        if let Err(error) = ctx.audio.play(sound, PlayParams::default()) {
            engine::log::warn!("Could not play {PING}: {error}");
        }
    }
    Ok(())
}

const WIDTH: f32 = 3840.0;
const COINS: &[f32] = &[480.0, 192.0, 1216.0, 1792.0, 1408.0, 2688.0, 3680.0, 3328.0];

fn touching(player_x: f32, coin_x: f32) -> bool {
    (player_x - coin_x).abs() < 48.0
}

fn coin_position(x: f32) -> Vec2 {
    vec2(x, 210.0)
}

const LIMIT: f32 = 25.0;

#[derive(Clone, Copy)]
struct Run {
    x: f32,
    taken: usize,
    elapsed: f32,
}

impl Run {
    fn new() -> Self {
        Self {
            x: 96.0,
            taken: 0,
            elapsed: 0.0,
        }
    }

    fn won(&self) -> bool {
        self.taken == COINS.len()
    }

    fn lost(&self) -> bool {
        !self.won() && self.elapsed >= LIMIT
    }

    fn advance(&mut self, direction: f32, seconds: f32) {
        if self.won() || self.lost() {
            return;
        }

        self.elapsed += seconds;
        if self.lost() {
            return;
        }

        self.x = move_x(self.x, direction, seconds, WIDTH);
        if touching(self.x, COINS[self.taken]) {
            self.taken += 1;
        }
    }

    fn seconds_left(&self) -> u32 {
        (LIMIT - self.elapsed).max(0.0).ceil() as u32
    }

    fn tenths(&self) -> u32 {
        (self.elapsed * 10.0).ceil() as u32
    }

    fn score(&self) -> String {
        if self.won() {
            return format!("All {} coins!", self.taken);
        }

        let hint = if COINS[self.taken] < self.x {
            "LEFT"
        } else {
            "RIGHT"
        };

        format!(
            "Coins {}/{}    {hint}    {} s",
            self.taken,
            COINS.len(),
            self.seconds_left(),
        )
    }
}

fn time_text(tenths: u32) -> String {
    format!("{}.{} s", tenths / 10, tenths % 10)
}

const COIN: &str = "assets/tiles/coin_gold.png";
const GRASS: &str = "assets/tiles/terrain_grass_block_top.png";
const BUSH: &str = "assets/tiles/bush.png";

struct Art {
    atlas: Atlas,
    world: LayerId,
    coin: Image,
    grass: Image,
    bush: Image,
}

impl Art {
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let atlas = ctx.renderer.create_atlas()?;
        let grass = ctx.assets.load_image_in(atlas, GRASS);
        let bush = ctx.assets.load_image_in(atlas, BUSH);
        let coin = ctx.assets.load_image_in(atlas, COIN);
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;

        for column in 0..60 {
            let x = column as f32 * 64.0;
            ctx.renderer.create_sprite(
                SpriteSource::Image(grass),
                SpriteInit::new(world).position(vec2(x, 296.0)),
            )?;

            if column % 4 == 1 {
                ctx.renderer.create_sprite(
                    SpriteSource::Image(bush),
                    SpriteInit::new(world).position(vec2(x, 232.0)),
                )?;
            }
        }

        Ok(Self {
            atlas,
            world,
            coin,
            grass,
            bush,
        })
    }

    fn ready(&self, ctx: &FrameContext<'_>) -> anyhow::Result<bool> {
        Ok(image_ready(ctx, self.coin, COIN)?
            && image_ready(ctx, self.grass, GRASS)?
            && image_ready(ctx, self.bush, BUSH)?)
    }
}

fn camera_left(x: f32) -> f32 {
    (x - 320.0).clamp(0.0, WIDTH - 640.0)
}

struct Level {
    art: Art,
    actors: LayerId,
    hud: LayerId,
    walker: Walker,
    coin: ItemId,
    score: ItemId,
    run: Run,
    started: bool,
}

impl Level {
    fn new(ctx: &mut FrameContext<'_>, font: Font) -> anyhow::Result<Self> {
        let art = Art::new(ctx)?;
        let actors = ctx.renderer.create_layer(LayerConfig { priority: 1 })?;
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;

        let walker = Walker::new(ctx, actors)?;
        let coin = ctx.renderer.create_sprite(
            SpriteSource::Image(art.coin),
            SpriteInit::new(actors)
                .position(coin_position(COINS[0]))
                .origin(vec2(32.0, 0.0)),
        )?;

        let score = label(ctx, font, hud, "Loading...", vec2(320.0, 12.0), 30)?;

        Ok(Self {
            art,
            actors,
            hud,
            walker,
            coin,
            score,
            run: Run::new(),
            started: false,
        })
    }

    fn ready(&self, ctx: &FrameContext<'_>, font: Font) -> anyhow::Result<bool> {
        Ok(font_ready(ctx, font)? && self.walker.ready(ctx)? && self.art.ready(ctx)?)
    }

    fn show_score(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer
            .update_text(self.score, TextMutation::new().text(self.run.score()))
    }

    fn pickup(&self, ctx: &mut FrameContext<'_>, ping: Sound) -> anyhow::Result<()> {
        play_coin(ctx, ping)?;

        let change = if self.run.won() {
            SpriteMutation::new().visible(false)
        } else {
            SpriteMutation::new().position(coin_position(COINS[self.run.taken]))
        };
        ctx.renderer.update_sprite(self.coin, change)
    }
}

impl Level {
    fn follow(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let left = camera_left(self.run.x);
        let camera = Transform2D::translation(vec2(-left, 0.0));
        ctx.renderer.set_layer_transform(self.art.world, camera)?;
        ctx.renderer.set_layer_transform(self.actors, camera)
    }
}

impl Level {
    fn update(
        &mut self,
        ctx: &mut FrameContext<'_>,
        font: Font,
        ping: Sound,
    ) -> anyhow::Result<()> {
        if !self.started {
            if self.ready(ctx, font)? {
                self.started = true;
                self.show_score(ctx)?;
            }
            return Ok(());
        }

        if !ctx.focused || self.run.won() || self.run.lost() {
            return Ok(());
        }

        let old = self.run;
        let seconds = ctx.dt.as_secs_f32();
        self.run.advance(direction(ctx), seconds);
        self.walker.draw(ctx, old.x, self.run.x, seconds)?;

        if self.run.taken != old.taken {
            self.pickup(ctx, ping)?;
        }
        if self.run.taken != old.taken || self.run.seconds_left() != old.seconds_left() {
            self.show_score(ctx)?;
        }

        self.follow(ctx)
    }
}

impl Level {
    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer.destroy_layer(self.art.world)?;
        ctx.renderer.destroy_layer(self.actors)?;
        ctx.renderer.destroy_layer(self.hud)?;
        ctx.renderer.unload_image(self.walker.image)?;
        ctx.renderer.destroy_atlas(self.art.atlas)
    }
}

struct Menu {
    layer: LayerId,
    picture: Image,
}

enum Screen {
    Menu(Menu),
    Playing(Level, Sound),
}

impl Screen {
    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        match self {
            Screen::Menu(menu) => {
                ctx.renderer.destroy_layer(menu.layer)?;
                ctx.renderer.unload_image(menu.picture)
            }
            Screen::Playing(level, music) => {
                level.release(ctx)?;
                ctx.audio.unload_sound(*music)
            }
        }
    }
}

fn start_level(ctx: &mut FrameContext<'_>, font: Font) -> anyhow::Result<Screen> {
    let level = Level::new(ctx, font)?;
    let music = ctx.assets.load_audio("assets/music/adventure.ogg");

    if let Err(error) = ctx
        .audio
        .play(music, PlayParams::default().looped().volume(0.3))
    {
        engine::log::warn!("Could not start the level music: {error}");
    }

    Ok(Screen::Playing(level, music))
}

fn menu(ctx: &mut FrameContext<'_>, font: Font, heading: &str) -> anyhow::Result<Screen> {
    let layer = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
    label(ctx, font, layer, heading, vec2(320.0, 12.0), 42)?;

    let goal = format!("Collect {} coins in {} seconds", COINS.len(), LIMIT);
    label(ctx, font, layer, &goal, vec2(320.0, 130.0), 30)?;
    label(
        ctx,
        font,
        layer,
        "Enter or Start to play",
        vec2(320.0, 188.0),
        32,
    )?;
    label(
        ctx,
        font,
        layer,
        "Left and Right to walk",
        vec2(320.0, 242.0),
        26,
    )?;
    label(
        ctx,
        font,
        layer,
        "Escape or right face button for title",
        vec2(320.0, 276.0),
        24,
    )?;

    let picture = ctx.assets.load_image("assets/characters/beige_front.png");
    ctx.renderer.create_sprite(
        SpriteSource::Image(picture),
        SpriteInit::new(layer).position(vec2(24.0, 120.0)),
    )?;
    Ok(Screen::Menu(Menu { layer, picture }))
}

fn start_pressed(ctx: &FrameContext<'_>) -> bool {
    ctx.input.players().p1().start().pressed()
}

fn back_pressed(ctx: &FrameContext<'_>) -> bool {
    ctx.input.system().back().pressed() || ctx.input.players().p1().b().pressed()
}

const BEST_KEY: &str = "best-time";

fn read_time(bytes: &[u8]) -> Option<u32> {
    let bytes: [u8; 4] = bytes.try_into().ok()?;
    let time = u32::from_le_bytes(bytes);
    if time > 0 && time <= (LIMIT * 10.0) as u32 {
        Some(time)
    } else {
        None
    }
}

fn save_time(storage: &mut Storage, time: u32) -> Result<(), StorageError> {
    if let Some(old) = storage
        .get(BEST_KEY)
        .filter(|bytes| read_time(bytes).is_none())
    {
        storage.set("backup-best-time", old.to_vec())?;
    }
    storage.set(BEST_KEY, time.to_le_bytes())
}

fn faster(best: Option<u32>, time: u32) -> bool {
    match best {
        Some(previous) => time < previous,
        None => true,
    }
}

struct Record {
    best: Option<u32>,
    writable: bool,
    request: Option<StorageFlush>,
    message: &'static str,
}

impl Record {
    fn load(storage: &Storage) -> Self {
        let bytes = storage.get(BEST_KEY);
        let best = bytes.and_then(read_time);
        let writable =
            storage.is_enabled() && !matches!(storage.status(), StorageStatus::Failed(_));
        if bytes.is_some() && best.is_none() {
            engine::log::warn!("Unreadable best time. Starting without a record.");
        }

        Self {
            best,
            writable,
            request: None,
            message: if writable { "" } else { "Session only" },
        }
    }

    fn finish(&mut self, storage: &mut Storage, run: Run) {
        if !run.won() || !faster(self.best, run.tenths()) {
            return;
        }

        let time = run.tenths();
        self.best = Some(time);

        if !self.writable {
            return;
        }

        match save_time(storage, time) {
            Ok(()) => {
                self.request = Some(storage.flush());
                self.message = "Saving...";
            }
            Err(error) => {
                engine::log::warn!("Could not save the best time: {error}");
                self.request = None;
                self.message = "Session only";
            }
        }
    }

    fn poll(&mut self, storage: &Storage) -> bool {
        let Some(request) = self.request else {
            return false;
        };

        let previous = self.message;
        match storage.flush_status(request) {
            StorageFlushStatus::Saving => self.message = "Saving...",
            StorageFlushStatus::Saved => {
                self.request = None;
                self.message = "Saved";
            }
            StorageFlushStatus::Failed => self.message = "Save failed",
        }
        self.message != previous
    }

    fn text(&self) -> String {
        let best = match self.best {
            Some(time) => time_text(time),
            None => String::from("--"),
        };
        format!("Best {best}    {}", self.message)
    }
}

pub struct Course {
    font: Font,
    ping: Sound,
    screen: Screen,
    record: Record,
    record_text: ItemId,
}

impl Course {
    fn show_menu(&mut self, ctx: &mut FrameContext<'_>, heading: &str) -> anyhow::Result<()> {
        self.screen.release(ctx)?;
        self.screen = menu(ctx, self.font, heading)?;
        Ok(())
    }

    fn play(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.clear_saved(ctx)?;
        self.screen.release(ctx)?;
        self.screen = start_level(ctx, self.font)?;
        Ok(())
    }

    fn clear_saved(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if self.record.message == "Saved" {
            self.record.message = "";
            self.show_record(ctx)?;
        }
        Ok(())
    }

    fn show_record(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer.update_text(
            self.record_text,
            TextMutation::new().text(self.record.text()),
        )
    }

    fn result(&mut self, ctx: &mut FrameContext<'_>, run: Run) -> anyhow::Result<()> {
        self.clear_saved(ctx)?;
        let heading = if run.won() {
            let new_best = faster(self.record.best, run.tenths());
            self.record.finish(ctx.storage, run);
            self.show_record(ctx)?;
            let words = if new_best { "New best!" } else { "Finished in" };
            format!("{words} {}", time_text(run.tenths()))
        } else {
            format!("Time up!  {}/{} coins", run.taken, COINS.len())
        };

        self.show_menu(ctx, &heading)
    }
}

impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            title: "Collect the coins",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            input: InputConfig::default().with_keyboard(KEYS),
            storage_id: StorageId::new("org.example.collect-coins"),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        let font = ctx.assets.load_ttf(FONT);
        let ping = ctx.assets.load_audio(PING);
        let screen = menu(ctx, font, "Collect the coins")?;

        let record = Record::load(ctx.storage);
        let overlay = ctx.renderer.create_layer(LayerConfig { priority: 110 })?;
        let record_text = label(ctx, font, overlay, &record.text(), vec2(320.0, 68.0), 25)?;

        Ok(Self {
            font,
            ping,
            screen,
            record,
            record_text,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if self.record.poll(ctx.storage) {
            self.show_record(ctx)?;
        }

        if !font_ready(ctx, self.font)? || !ctx.focused {
            return Ok(());
        }

        if back_pressed(ctx) {
            return self.show_menu(ctx, "Collect the coins");
        }

        match &mut self.screen {
            Screen::Menu(_) => {
                if start_pressed(ctx) {
                    self.play(ctx)?;
                }
            }
            Screen::Playing(level, _) => {
                level.update(ctx, self.font, self.ping)?;
                let run = level.run;
                if run.won() || run.lost() {
                    self.result(ctx, run)?;
                }
            }
        }
        Ok(())
    }
}

engine::run!(Course);
```
<!-- END COMPILED: course-06-game -->
