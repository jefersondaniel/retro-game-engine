+++
title = "Find a slow frame"
weight = 49
+++

At 60 frames a second, the game has about 16.7 milliseconds (ms) between
frames. A pause every time a door opens can spoil a game that averages
nearly 60. Record the walk through the door, locate the long gap and
find which work grew just before it.

Start with the experiment below if you have no slow scene yet. It changes
the color of a single dot. How much work can that cause?

## What happened on a slower processor

These are earlier Android hardware measurements from the engine's
layer rebuild tests. The same 8,000 sprites were drawn on a Cortex-A7
with Mali-450. In the first pair, one sprite changed color every frame.
In the second pair the whole picture stayed still.

**Render thread CPU time per frame in milliseconds** (shorter is better)

```text
One color changes
 1 layer   ███████████████████████████████████  70.0
32 layers  ██▍                                   4.8

Nothing changes
 1 layer   ▊                                     1.6
32 layers  █                                     2.1
```

Splitting saved 65.2 ms of CPU work in the changing scene. It cost
0.5 ms more in the still scene. With 32 equal layers only 250 sprites
shared the changed sprite's layer. Keeping 31 other layers ready to draw
helped only when there was work to save.

The test used a 32-bit release build, a 320 × 180 game view, 2 × 2
sprites and a 60 Hz target. It allowed 30 frames to settle and measured
90, repeating scenes and reporting medians across runs. The clock
counted time spent running on the render thread. It excluded sleep and
work on the graphics chip. You cannot turn 4.8 ms into a display rate.

The original test program used an earlier engine build. The following
game recreates the workload so you can test the trade on your build.
Use your own readings to choose the layout.

## Record two runs

Use a copy of [Quick Start](@/quick-start/_index.md). Keep its manifest
and desktop launcher. Replace `src/lib.rs` with this file. The game makes
one white square in memory and uses it for every sprite. It needs no
picture files or input.

<!-- BEGIN COMPILED: layer-trial -->

```rust
use engine::prelude::*;
use engine::{FrameStageSampling, HostEffect};

const LAYERS: i32 = 1; // Try 32 next.
const CHANGE: bool = true;

pub struct Course {
    first: ItemId,
    frame: u64,
}

impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            internal_resolution: uvec2(320, 180),
            render_resolution: RenderResolution::Logical,
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> engine::Result<Self> {
        let white = ctx
            .renderer
            .create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
        let mut first = None;
        let count = 8000 / LAYERS;
        for priority in 0..LAYERS {
            let layer = ctx.renderer.create_layer(LayerConfig { priority })?;
            for n in 0..count {
                let i = priority * count + n;
                let point = vec2((i % 100 * 3 + 10) as f32, (i / 100 * 2 + 10) as f32);
                let item = ctx.renderer.create_sprite(
                    SpriteSource::Image(white),
                    SpriteInit::new(layer).position(point),
                )?;
                first.get_or_insert(item);
            }
        }
        Ok(Self {
            first: first.unwrap(),
            frame: 0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        self.frame += 1;
        if CHANGE {
            let blue = if self.frame % 2 == 0 { 0.0 } else { 0.5 };
            let tint = Color::rgb(1.0, 0.0, blue);
            ctx.renderer
                .update_sprite(self.first, SpriteMutation::new().color_mod(tint))?;
        }
        let request = match self.frame {
            30 => FrameStageSampling::Start,
            120 => FrameStageSampling::Stop,
            _ => return Ok(()),
        };
        ctx.host_effects
            .push(HostEffect::SampleFrameStages(request));
        Ok(())
    }
}

engine::run!(Course);
```
<!-- END COMPILED: layer-trial -->

From the game folder run a release build with the native recorder and
OpenGL.

```sh
cargo run --release --features native,engine/frame-stages -- --renderer opengl
```

1. Leave the window in focus at its starting size. Look for narrow white
   columns with a tiny colored square near the top left. After 30 frames
   the game asks to start recording. The next frame is the first sample.
   The frame asking to stop is included.
2. Look in the terminal for `frame stages:` and the path to a CSV file
   with 90 records. Close the game and **copy the file as `one.csv`**
   before restarting. The file name uses the first frame number, so
   another run can overwrite it.
3. Set `LAYERS` to `32`, leave `CHANGE` alone and repeat. Save `split.csv`.
   The picture should match. Compare `extraction_cpu_ns` and
   `uploaded_vertex_bytes`. On Windows, `extraction_cpu_ns` is always
   empty. Compare `extraction_ns` instead in both runs. It measures
   elapsed time, including time the thread spent waiting.
   Both runs can rebuild just one layer.
   The size of that layer is the difference. Check `scene_draw_calls`
   too. Drawing separate layers can take more calls.
4. For the still comparison set `CHANGE` to `false` and repeat both
   layer counts. Check whether the extra calls still buy you anything.
   Run the pairs again in reverse order to catch changes as the machine
   warms up.

Only native hosts with `frame-stages` enabled record
[these requests](@/reference/host-effect.md#measuring-frame-stages).
Web and libretro ignore them. The log gives the full path. On Linux,
check `TMPDIR` if set, otherwise the system temporary directory.
On Android check the app's external files directory
and the path in the log. Check for a write warning if no file appears.
Closing the game before Stop loses the sample.

For [CPU rendering](@/advanced/cpu-renderer.md), use `--renderer software`
instead. Compare overall render time. The OpenGL stages and batching
experiment don't apply there.

## What the desktop run showed

We ran this release build with `CHANGE` set to `true` on a fast x86-64
desktop with a virtual display and no window manager. The engine used
its OpenGL renderer. The graphics driver did the drawing in software
on the CPU. This setup exercised OpenGL batching without a physical GPU.

These are medians from the two CSV files. Each recording had 90 valid
frames and 89 intervals because the first frame has no earlier start
in the file.

| Reading | 1 layer | 32 layers |
| --- | ---: | ---: |
| CPU time preparing changed layers and batches | 1.16 ms | 0.04 ms |
| Vertex bytes uploaded | 2,176,000 | 68,000 |
| Layers rebuilt | 1 | 1 |
| Scene draw calls | 2 | 32 |
| Time between frame starts | 4.01 ms | 2.75 ms |

Look at the middle three rows together. Both runs rebuilt one layer,
but the smaller layer needed only **one thirty-second** of the vertex
data. The frame interval fell by 1.26 ms despite the extra draw calls.
Optimizing for the fewest calls alone would have picked the slower run.

The interval measures how often the host started a frame. It tells us
neither when the display showed it nor how fast a phone would run.
The earlier Cortex-A7 chart measures CPU time for the whole render
thread per frame. The first row here covers only extraction, so the
two sets of timings answer different questions.

## Read one slow interval

Open the CSV in a spreadsheet. Read the lines starting with `#` before
skipping them to reach the column names.

- Check `records`, `overflowed` and `valid`. Beyond 4,096 frames the
  recorder keeps the first ones and marks the sample invalid. Shorten
  the recording and repeat. A valid file can still contain a bad timing.
  In `flags`, bit value 32 marks a duration that hit the limit of about
  4.29 seconds. Repeat without the interruption.
- Divide nanoseconds (`_ns`) by 1,000,000 for milliseconds. Empty cells
  mean a stage didn't run or a reading was unavailable. Leave them empty.
  A column ending in `_cpu_ns` counts work on this thread. Its partner
  without `cpu` includes time spent waiting.
- Keep rows in frame order. Find a large `interval_ns`. This measures
  **from the previous start to this start**. Inspect the **previous row**
  for the work and the current row's `outside_previous_ns` for the gap
  between callbacks. The first row has no previous interval.
- For example, a 33 ms interval with 28 ms outside leaves about 5 ms
  inside the previous callback. Look at scheduling and display pacing
  before rewriting a 1 ms game update. To check the callback directly,
  subtract its `started_ns` from its `returned_ns`.

## Choose one experiment

Compare a slow row with an ordinary one. Start with elapsed time. Within
`render_ns`, inspect the smaller stages below. Adding a parent to its
children counts time twice.

| Where time grew | What to try on the same route |
| --- | --- |
| `preparation_ns` when entering a room | Check for a graphics reset or finishing loads. Enter again with the pictures already ready. |
| `application_ns` | This includes your game callback. Freeze one expensive calculation while keeping the same picture. |
| `audio_fill_ns` | Check the audio log and `audio_underrun_samples`. With output active, this stage checks output diagnostics. Mixing runs on a separate thread outside this timer. Only when output is inactive does the timer also cover the fallback mixer. |
| `extraction_ns` or `geometry_upload_ns` | Compare rebuilt layers and vertex bytes. Separate the moving items as in the trial. |
| `planning_ns` or `submission_ns` | Check texture bytes and draw calls. Try [prewarming](@/concepts/loading-screens.md) for a first appearance or [batching](@/advanced/batching-performance.md) for repeated switches. |
| `present_ns` or slow drawing with steady counters | Try a smaller output window at the same game resolution, then remove a full-screen translucent overlay. Each pass over the same pixels can cost time. |
| `swap_ns` high with little swap CPU time | The host may be waiting for display refresh or earlier graphics work. Check the start intervals before treating that wait as a problem. |

These clocks cannot time the graphics chip directly. The CSV counters
belong to the render on that row. Inside the game, `ctx.render_stats`
looks back at the previous render.

For your own scene, move Start to just before the door opens and Stop
to a few seconds after. Compare the median interval and the count over
your target, then check the worst pause separately. Keep the change
only if the result repeats and the picture and sound still agree.
Finally run without `engine/frame-stages` to check the feel without the
extra clock reads. If pauses return as you visit more rooms, check
[what stays in memory](@/advanced/memory.md).
