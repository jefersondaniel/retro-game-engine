# Geometry Upload Measurements

Measurements behind [ADR 0052](../adr/0052-a-gpu-buffer-per-layer-run.md) (a GPU
buffer per layer run), taken on 2026-11-03 on three low-end Android devices:

| Device | GPU | Notes |
|---|---|---|
| Fire TV Stick (AFTT) | Mali-450 MP (Utgard) | GLES 2.0, Android 5.1 (API 22), 1920x1080 |
| Samsung SM-J260M | Mali-T720 (Midgard) | Android 8.1 (API 27), 960x540 |
| Moto E5 Play | Adreno 308 | Android 8.1 (API 27) |

## Method

A scratch app (not committed; only the engine's public API, plus temporary timers
for the strategy comparisons) ran in a visible window at 60 Hz, armv7, release
build, 320x180 logical. Each scene ran 30 to 40 warm-up frames, then 150 to 170
sampled frames, and each result is a median over at least two passes.

- **CPU** is `CLOCK_THREAD_CPUTIME_ID` between consecutive frames on the render
  thread. It excludes time asleep, so unlike wall time it separates work from
  waiting for vsync. Wall time in `glDraw*` or `glBufferSubData` mostly absorbs
  that wait, so it says little alone.
- Strategies were compared by switching at run time inside one app run, so heat
  and clocks affect each alike. The final comparison alternated separate `main`
  and branch APKs: `main`, branch, `main`, branch.
- Scenes are small quads drawn from one 2x2 image, so a quad is 256 bytes of
  vertices. "1 MB" is 4,000 quads.

Limits: these are CPU costs on one sample of each device, in scenes made to stress
uploads. CPU time scales with the clock, so small differences between runs mean
little: the Mali-T720 row below moved between 1.6 and 3.3 ms across a run in every
mode alike. Moto results stand in for one driver version only.

## A partial update costs what the buffer holds, not what is sent

A 20 KB scene, one small run changing, in a buffer an earlier scene had left larger.
CPU per frame (ms), with wall time per frame for Mali-450:

| Buffer capacity | Mali-450 partial | Mali-450 wall | Mali-450 replaced | Mali-T720 partial | Adreno 308 partial | Adreno 308 replaced |
|---|---|---|---|---|---|---|
| 19 KB | 2.7 | 16.7 | 2.3 | 1.6 | 1.9 | 2.2 |
| 62 KB | 3.5 | 16.7 | 2.2 | 1.6 | 2.2 | 2.2 |
| 250 KB | 6.1 | 16.7 | 2.2 | 1.6 | 2.6 | 2.2 |
| 1 MB | 16.1 | 17.4 | 2.1 | 3.3 | 3.5 | 2.2 |
| 4 MB | **56.9** | **59.0** | 2.2 | 3.3 | 7.0 | 2.2 |

"Partial" is a 256-byte `glBufferSubData`; "replaced" is `glBufferData` of exactly
the frame's bytes.

- **Mali-450:** the time is inside `glBufferSubData` and grows linearly, about
  14 ms per MB (about 71 MB/s). CPU almost equals wall time, so the thread is on
  the CPU, not asleep. The rate fits published 42 to 91 MB/s NEON reads from
  write-combined memory on little cores ([arm-cpus](./arm-cpus.md)), which suggests a whole-buffer
  copy read from uncached memory. That is inferred: the driver is closed.
- **Adreno 308:** the upload call stays cheap and the first draw pays, about
  1.25 ms per MB. Cause unknown.
- **`glBufferData(NULL)` then a sub-upload ("orphaning") is not equivalent:** at
  capacity it was as good as exact replacement on Mali-450, but on Adreno 308 it
  cost 11.3 ms at 4 MB, against 2.2 ms for replacing at the exact size.
- **Mali-T720:** no capacity trend in the medians, but with a busy 1 MB scene in
  a 4 MB buffer, a 256-byte update stalled about 65 ms on 9 to 67 of 150 frames,
  depending on the segment. A full re-upload stalled in some segments too.
  Replacing the store never did.

## Strategies

CPU per frame (ms) on a 1 MB scene with one small run changing at the bottom, then
on 256 KB with 32 small runs changing among 32 static ones. A "patched in place"
run keeps one shared buffer and uploads each changed run separately.

| Strategy | 1 MB: Mali-450 | Mali-T720 | Adreno 308 | 32 changes: Mali-450 | Mali-T720 | Adreno 308 |
|---|---|---|---|---|---|---|
| `main`: upload from the run to the end | 8.3 | 10.4 | 7.6 | 6.2 | 4.3 | 5.4 |
| Patched in place, shared buffer | **17** | 3.7 | 3.6 | | | |
| Replace the whole shared buffer | 6.0 | 7.6 | 5.8 | 5.5 | 3.8 | 4.4 |
| **Replace each run's own buffer** | **2.3** | **3.9** | **2.3** | **4.3** | **3.5** | **3.6** |

Patched in place missed 60 fps on Mali-450 (18.6 ms median frame), which is why the
obvious fix for issue #28 was dropped. Several `glBufferSubData` calls a frame were
not the problem: in one session, 32 separate ranges beat one merged range, 6.86 against
7.06 ms on Mali-T720 and 5.15 against 5.32 ms on Adreno 308. Those runs are not in the
table because the Mali-T720's clocks differed in that session.

## `main` against the implementation

Separate APKs, public API only. CPU per frame (ms), `main` → branch:

| Scene | Mali-450 | Mali-T720 | Adreno 308 |
|---|---|---|---|
| Title screen shape: 21 KB, one quad at the bottom | 2.3–15.8 → 2.0 | 3.6 → 2.5 | 2.5 → 1.8 |
| 256 KB, one change at the bottom | 4.4–14.3 → 2.0 | 5.5 → 2.6 | 3.7 → 1.9 |
| 256 KB, 8 changes | 4.9–14.5 → 2.4 | 6.1 → 3.0 | 4.3 → 2.3 |
| 256 KB, 32 changes (64 runs) | 5.8 → 4.2 | 9.2 → 5.4 | 5.5 → 3.6 |
| 1 MB, nothing changes | 1.97 → 2.02 | 3.57 → 3.66 | 2.18 → 2.27 |
| 1 MB, one change at the bottom | 8.0 → 2.2 | 10.2 → 3.9 | 7.5 → 2.3 |
| 1 MB, one change on the top layer | 16.4 → 2.2 | 3.8 → 3.9 | 3.6 → 2.3 |
| 1 MB, the bottom layer changes size | 14.2 → 11.5 | 12.5 → 11.0 | 12.4 → 10.7 |
| 1,000 interleaved runs, one layer changing | 146.7 → 146.4 | 103.1 → 103.7 | 95.9 → 97.4 |

- Ranges on Mali-450 are the two passes of `main`: the second pays the capacity
  left behind by larger scenes earlier in the run, which the branch does not.
- `main`'s Mali-450 top-layer frame took 17.5 ms against 16.7 ms, a missed
  refresh. Other scenes held about 16.7 ms on both builds, so these gains are free
  CPU time on these scenes, not extra frames.
- The interleaved scene is well below 60 fps on both builds: its 1,000 draw calls
  dominate. It is the worst case for two more binds per run.
- A layer changing size costs about 7 to 10 ms more than an idle frame with only
  about 256 bytes uploaded, so that cost is not uploading. It is not investigated here.
- Mali-T720 and Adreno 308 medians mix fast and slow clock states between passes, so
  small differences there are noise; the larger gains held in every pass.
- A layer color (ADR 0051) needs no rebuild at all, so the title screen's pulse
  costs the idle frame: about 1.9, 3.2 and 2.1 ms with it.

## Correctness and soak

- 22 scene changes (same size, growth, shrinkage, no geometry, batch splits,
  reordering, removed and added runs, transforms, colors, meshes, 3,000 sprites,
  clips, hidden layers), held still and compared with `main`:
  - pixel-identical on Mali-450, Adreno 308, WebGL1 in headless Chrome (SwiftShader)
    and the desktop host (game area);
  - 14 sampled steps byte-identical through the libretro test frontend on Mesa
    GLES2 and GLES3;
  - Mali-T720: identical except for one capture, below;
  - the final code was run again on Mali-450 and Mali-T720: all 22 identical.
- **One unexplained capture.** One Mali-T720 `screencap` of the branch at the
  3,000-sprite step was mostly black with speckled edges below a certain row, as if
  taken mid-render. It never recurred: 2 more full passes and 144 more captures of
  that scene per build were all identical between builds. The cause is unknown,
  and `screencap` racing the frame is only a guess.
- **Soak:** 20 minutes on Mali-450 with runs resizing up to 1 MB and layers created
  and destroyed: 24,276 frames, 25.7 GB of vertex data, no GL errors. Process memory
  went from about 47 to about 40 MB and GL memory stayed about 10 MB.
- **One unexplained error.** An earlier experiment on Mali-450 stopped once with
  `GL_OUT_OF_MEMORY` when re-growing a 256 KB buffer after a stretch of exact-size
  stores. It used a shared buffer with temporary switching code that no longer
  exists, and an identical rerun passed, so it was not explained or reproduced.
