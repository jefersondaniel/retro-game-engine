# ARM CPUs in the Devices This Engine Supports

The CPU side of performance on Android, iOS, and Apple silicon hosts: what each
core family does, how fast memory really is, and what the CPU pays to touch
memory a GPU can see. GPU internals are in the sibling documents `gpu-mali.md`
and `gpu-adreno-powervr.md`.

Researched 2026-11-03. Nothing here was measured for this document: no device
was touched, and every number is either published by someone else or comes from
this repository's bench.

**Evidence labels.** **documented**: a vendor manual or official doc says so.
**source-verified**: the code was read at the pinned commit. **measured**:
someone published numbers. **inferred**: reasoning from the above, which may be
wrong. "Unverified" means no source was found.

**Pinned sources.** `rust-lang/rust` at `6a98084e4a21`; `torvalds/linux` at
`6628e7d4c6b2`; AOSP bionic (`aosp-mirror/platform_bionic`) at tags
`android-5.1.1_r38` and `android-8.1.0_r81` and at main `731631f30009`;
`llvm/llvm-project` at `e7740e58407e` and `00f2b0ed670a`; Mesa at `edd24d050c77`;
`rockchip-linux/kernel` `develop-4.4` at `9ead5f3cbd6e` (Arm's GPL Mali drivers
and ION); `LineageOS/android_kernel_motorola_msm8953` at `629b9eacacdc` (KGSL);
`ssvb/tinymembench` at `a2cf6d7e382e`; `ThomasKaiser/sbc-bench` at `21eac6f5c2d1`.
Link labels resolve in [Sources](#sources).

> **Later measurements.** The capacity sweep this document asks for is in
> [`geometry-upload-measurements.md`](./geometry-upload-measurements.md): on Mali-450
> the cost is linear, 14.7 ms at 1 MB and 56 ms at 4 MB, about 71 MB/s, not flat.

## Use this when

You are deciding something that depends on CPU cost on real hardware: how to
upload geometry, how to fill vertex arrays, which Android ABI to build, or how to
read a device benchmark. The short version:

- **Memory bandwidth, not instruction speed, is the wall on low-end cores.** A
  Cortex-A7 copies about 0.44 to 1.25 GB/s (most results above 0.65) and an A53
  about 1.2 to 2.2 GB/s to cached memory. A 1 MB copy costs about 1 ms, or 6% of a
  60 Hz frame.
- **Reading GPU-visible memory is far slower than reading cached memory, and the
  instruction used changes the answer by up to 7 times.** Little cores read
  write-combined memory at 42 to 91 MB/s with NEON `vld1`, which is exactly what
  bionic's 32-bit `memcpy` uses. A 1 MB read that way takes 11 to 24 ms, 9 to 30
  times slower than a cached copy on A7 and A53. Big out-of-order cores (A72 and
  later) read it at 420 to 1800 MB/s, 3 to 10 times slower than their cached copy.
- **The Rust target `armv7-linux-androideabi` does not assume NEON, but `memcpy`
  uses it anyway**, because `memcpy` is the device's libc.
- **Every device that shipped with API 21 or later has NEON**, per Android's docs. A device that shipped
  earlier and was updated to API 22 meets our floor but is not covered by that statement; whether one
  without NEON exists is unverified. 32-bit builds now require NEON: they use
  `thumbv7neon-linux-androideabi` ([ADR 0089][adr-neon]).
- **A thread's CPU time depends on the clock.** A cheap frame can run at a lower
  frequency than an expensive one, so comparing two configurations by CPU time
  understates or hides real differences unless clocks are checked.

### Core families at a glance

Memcpy is single-thread copy to cached memory in decimal MB/s from tinymembench
or sbc-bench (**measured**). It depends on the DRAM as much as the core, so it is
a range across boards, not a property of the core. Clocks are what shipped SoCs
list. Cache options are from the manuals (**documented**).

| Core | Type | Clocks (GHz) | L1 I/D, line | L2, L3 | Memcpy MB/s | Typical SoCs |
|---|---|---|---|---|---|---|
| Cortex-A7 | in-order, partial dual-issue, 8 stages | 1.1 to 1.7 | 8 to 64 KB each; I 32 B, D 64 B | shared 0 to 1 MB, 8-way | 440 to 1250 | MT6580, MT6582, MT8127, MT8321, MSM8909, MSM8226, RK3229, Allwinner H3 |
| Cortex-A53 | in-order, dual-issue, 8 stages | 1.1 to 2.3 | 8 to 64 KB each; 64 B | shared 128 KB to 2 MB, 16-way | 1227 to 2159 | MT6735, MT6737, MT6750, MT6761, MT6765, MT8163, MSM8916, MSM8917, MSM8953, SDM439, Exynos 7570, 7580, S905, S912, RK3328 |
| Cortex-A55 | in-order, dual-issue, 8 stages (10 for FP) | 1.8 to 2.1 | 16 to 64 KB each; 64 B | private 0 to 256 KB, shared L3 up to 4 MB | 2629 to 6973 | Exynos 850, S905X3, RK3566, RK3568, little cores of MT6768 |
| Cortex-A9 | out-of-order, 2-way | 1.0 to 1.6 | 16 to 64 KB each; 32 B | external L2C-310 | 340 to 1163 | RK3066, RK3188, S812, Exynos 4412, i.MX6 |
| Cortex-A15 | out-of-order, 3-way | 1.7 to 2.3 | 32 KB each; 64 B | shared 512 KB to 4 MB | 2191 to 2536 | Exynos 5250, Tegra K1, OMAP5 |
| Cortex-A17 | out-of-order, 2-way | 1.6 to 1.8 | 32 or 64 KB / 32 KB; 64 B | shared 256 KB to 8 MB | 1699 | RK3288 |
| Cortex-A72 | out-of-order, 3-way | 1.5 to 2.0 | 48 / 32 KB; 64 B | shared 512 KB to 4 MB | 2245 to 4160 | RK3399, MT8176, BCM2711 |
| Cortex-A73 | out-of-order, 2-way | 1.6 to 2.4 | 64 / 32 or 64 KB; 64 B | shared 256 KB to 8 MB | 4027 to 4300 | S922X, Exynos 7884, SD 460 (Kryo 240 Gold) |
| Cortex-A75 | out-of-order, 3-way | 2.0 to 2.8 | 64 KB each; 64 B | private 256 or 512 KB, shared L3 | unverified | MT6768, SD 845 (Kryo 385 Gold) |
| Cortex-A76 | out-of-order, 4-way | 2.2 to 2.84 | 64 KB each; 64 B | private 128 to 512 KB, shared L3 | 10855 to 13630 | RK3588, SD 855 (Kryo 485) |
| Apple M1 Firestorm | out-of-order | 3.2 | 192 / 128 KB; 64 B | 12 MB shared per cluster | about 29000 | M1 |
| Apple A11 Monsoon | out-of-order | 2.39 | 64 KB each | 8 MB shared | unverified | A11 |

### Test devices

| Device (test hardware only) | SoC | CPU | Memory | Userspace |
|---|---|---|---|---|
| Fire TV Stick 2nd gen (AFTT), used only to validate Utgard and API 22 | MediaTek 8127D, Mali-450 MP4 ([Amazon spec][amazon]) | 4x Cortex-A7, 1.3 GHz on this device ([MediaTek list][wp-mtk]; other listings give 1.5 GHz for the MT8127) | 1 GB; MT8127 has single-channel 32-bit DDR3 up to 1333 MT/s, 5.3 GB/s, and a 512 KB L2 ([Notebookcheck][nbc-mt8127], [MediaTek][mtk8127]) | 32-bit, Android 5.1 API 22 (**documented**) |
| Samsung SM-J260M | Exynos 7570, Mali-T720 MP1 | 4x Cortex-A53, 1.4 GHz, 14 nm ([Exynos list][wp-exynos]) | 32-bit LPDDR3 at 533 MHz, 4.2 GB/s ([Exynos list][wp-exynos]); 900 MB RAM | `armeabi-v7a`, API 27 on A53 ([our bench][sprite]) (**measured**) |
| Moto E5 Play | Snapdragon 425 (MSM8917), Adreno 308 | 4x Cortex-A53 up to 1.4 GHz ([Snapdragon list][wp-sd]) | unverified | Android 8.1 Go ([Notebookcheck][e5]). ABI **unverified**, check `ro.product.cpu.abilist` |

The expected SoC and core details check out. All three are all-little quad-core
parts, so none has a big/little placement question. L2 sizes for the Exynos 7570 and
Snapdragon 425 were not found; read `/sys/devices/system/cpu/cpu0/cache/index*/size`
on the device.

### Cheap SoCs mapped to cores

From the [MediaTek][wp-mtk], [Snapdragon][wp-sd], [Exynos][wp-exynos],
[Amlogic][wp-amlogic], and [Rockchip][wp-rockchip] lists, plus the core names printed by
benchmark runs where available. These are secondary sources; a vendor page wins if it
disagrees.

| Vendor | Cortex-A7 or older | Cortex-A53 | A55 | Big core pairs |
|---|---|---|---|---|
| MediaTek | A7: MT6572, MT6580, MT6582, MT6589, MT6592, MT8127, MT8321 | MT6735, MT6737, MT6750, MT6753, MT6761, MT6762, MT6765, MT8163 | MT6768 (with A75) | MT8176 (A72 + A53). MT8167 is A35, not covered here |
| Qualcomm | A7: MSM8909, MSM8226, MSM8926 | MSM8916, MSM8917 (SD 425), MSM8920 (SD 427), MSM8937 (SD 430), MSM8940 (SD 435), SDM429, SDM439, SDM450, MSM8953 (SD 625) | | SM4250 and SD 460 (Kryo 240 = A73 + A53) |
| Samsung | | Exynos 7570, 7580, 7870 | Exynos 850 | Exynos 7884 (A73 + A53) |
| Amlogic | A5: S805. A9: S812 | S905, S905X, S905X2, S912 (two clusters) | S905X3 | S922X (A73 + A53) |
| Rockchip | A9: RK3066, RK3188. A7: RK3126, RK3128, RK3229. A17: RK3288 | RK3328, RK3368 | RK3566, RK3568 | RK3399 (A72 + A53), RK3588 (A76 + A55) |

## 1. Per-family detail

### 1.1 Cortex-A7: the slowest core we support

- **Pipeline.** In-order with direct and indirect branch prediction ([TRM][a7]),
  8 stages and partial dual-issue ([summary][wp-a7]). 256-entry pattern history
  table ([TRM][a7]). ARMv7 only: no AArch64 mode.
- **Caches.** Data cache 4-way PIPT with 64-byte lines and two 32-byte linefill
  buffers; instruction lines are 32 bytes; L2 optional, 8-way, 64-byte lines
  ([TRM §6.1, §2][a7]). Shipped parts are around 32 KB L1 and 512 KB L2: MSM8926
  ([Snapdragon list][wp-sd]) and MT8127 ([Notebookcheck][nbc-mt8127]).
- **TLB.** 10-entry micro TLBs and a 256-entry 2-way main TLB ([TRM §5.3][a7]).
  With 4 KB pages the main TLB maps exactly 1 MB, so a pass over more than 1 MB of
  scattered data misses constantly (**inferred**).
- **Prefetch.** Recognises three misses at a fixed stride within four lines
  ([TRM §6.5][a7]). Described as less aggressive than the A53's, and possibly
  limited to one outstanding miss ([arXiv 1903.01314][dos], an inference by those
  authors).
- **Store path.** A four-slot 64-bit merging store buffer handles Device,
  Strongly-ordered, Cacheable, and Non-cacheable writes ([TRM §6.1][a7]).
- **Read allocate mode.** After three consecutive full-line writes the core stops
  allocating on write and writes out to L2; after 127 consecutive line-sized writes to
  L2 it stops allocating in L2 too ([TRM §2][a7]). It ends on a partial-line burst or a
  load from the line being written. This is why sequential fill is much faster than copy:
  fill reaches 1762 to 2669 MB/s against copy at 646 to 1064 MB/s on the same
  boards ([A33][tmb-a33], [Cubietruck][tmb-cubie], [RK3229][tmb-rk3229]) (**measured**).
- **Direction matters for scalar copies.** `C copy backwards` runs at 295 to 333
  MB/s against 842 to 1000 forward, while NEON backwards runs at about the same
  speed as forwards ([Cubietruck][tmb-cubie], [RK3229][tmb-rk3229]) (**measured**).
  On an A53 the gap disappears: 1233 backward, 1206 forward ([A64][tmb-a64]).
- **DRAM latency.** 187 to 303 ns at a 64 MiB test size, on top of L1 latency
  ([H3][tmb-h3], [Cubietruck][tmb-cubie], [A33][tmb-a33]) (**measured**). At 1.3 GHz
  that is roughly 250 to 400 cycles per miss (**inferred**).
- **DRAM and its setup dominate.** The A33 result of 646 MB/s comes from a tablet with
  a single 8-bit DDR3 chip, per its [page][tmb-a33]. The Cubietruck's A20 posts 1064 MB/s
  at 1008 MHz on the [tinymembench wiki][tmb-cubie] and 440 MB/s at 960 MHz on kernel 5.10
  in [sbc-bench][sbc-a20], whose [table][sbc] also lists 615 and 1000 MB/s for one Raspberry Pi 2 model.
  Treat a range here as what software and board configuration can do to one core.

### 1.2 Cortex-A53: the most common low-end core

- **Pipeline.** In-order, symmetric dual-issue ([TRM][a53]), 8 stages. Mispredict
  costs 7 cycles ([7-cpu][7a53]). No BTB: taken branches cost 2 to 3 cycles, and
  prediction accuracy was 87.76% in 7-Zip against over 95% on Neoverse N1
  ([Chips and Cheese][cc-a53]) (**measured**).
- **Memory ops.** One memory operation per cycle. L1 loads 8 bytes per cycle or
  one 128-bit load every two cycles; stores 16 bytes per cycle. Three outstanding
  L1 misses ([Chips and Cheese][cc-a53]) (**measured**).
- **Caches.** L1 4-way PIPT data; L2 16-way, 64-byte lines, 128 KB to 2 MB
  ([TRM][a53]). Real parts are small: S922X 256 KB ([Chips and Cheese][cc-a53]),
  S905 512 KB ([7-cpu][7a53]).
- **TLB.** 10-entry micro TLBs, 512-entry 4-way main TLB ([TRM][a53]), 64-entry
  walk cache ([Chips and Cheese][cc-a53]). L2 TLB miss 11 to 22 cycles ([7-cpu][7a53]).
- **Prefetch and streaming.** Stride prefetcher over misses in four lines; read
  allocate mode after a threshold of full-line writes ([TRM §6.2.5, §6.6][a53]).
  "A53's bandwidth crashes into the ground once test sizes spill out of cache"
  ([Chips and Cheese A55 article][cc-a55]).
- **FP and NEON.** Scalar FP32 add 4 cycles at IPC 1.82. 128-bit NEON cannot
  dual-issue: FP32 add at IPC 0.91 ([Chips and Cheese][cc-a53]). So 128-bit NEON
  gives about 2 times scalar FP32 throughput, not 4 (**inferred** from **measured**).
- **Memory.** Writes reach 8.32 GB/s and reads a bit over half that on S922X with
  32-bit DDR4-2640; latency over 129 ns ([Chips and Cheese][cc-a53]). 7-cpu's S905
  shows about 2000 MB/s read and 128 ns ([7-cpu][7a53]) (**measured**).

### 1.3 Cortex-A55: A53's successor

- **Pipeline.** In-order, 8 stages for integer and 10 for FP and SIMD. Three
  outstanding misses ([SOG §3.1, §5.1][a55sog]). One load and one store per cycle,
  which the A53 could not do ([Chips and Cheese][cc-a55]). Each of two FP pipelines
  is only 64 bits wide ([Chips and Cheese][cc-a55]).
- **Caches.** Private L2 4-way, 64 to 256 KB ([TRM][a55]), 9-cycle latency against
  17 on an A53's shared L2 ([Chips and Cheese][cc-a55]). Shared L3 up to 4 MB in the
  DynamIQ Shared Unit, about 35 cycles on Genio 1200 ([Chips and Cheese][cc-a55]).
- **TLB.** 15-entry I and 16-entry D L1, 1024-entry L2 ([TRM][a55]).
- **Prefetch.** Tracks multiple streams, can cross pages for reads by virtual
  address, ramps the distance and allocates to L3, and stops on a `DSB`. Full-line
  writes use write streaming instead ([SOG §5.2][a55sog]).
- **Copy advice.** Arm recommends unrolled, interleaved `LDP`/`STP` (or
  `LDRD`/`STRD` in A32) and warns against `LDM`/`STM` bursts; only `VSTM` gets the
  full 128-bit store in A32 ([SOG §5.8][a55sog]) (**documented**).

### 1.4 Older 32-bit big cores: A9, A15, A17

- **Cortex-A9.** Out-of-order ([TRM §1.4][a9]), 2-wide ([Chips and Cheese][cc-a53]).
  **32-byte cache lines**, the one exception to 64 in this list ([TRM][a9]). Main TLB
  64 to 512 entries ([TRM][a9]). Prefetcher monitors up to eight streams, stride up
  to 8 lines, off unless enabled by software ([TRM §7.6][a9]). L2 is an external
  L2C-310 reached through memory-mapped registers ([kernel][l2x0]). Its TRM does not
  mention `SDIV`/`UDIV` while the A7's does ([TRM][a7]), consistent with no hardware
  divide (**inferred**).
- **Cortex-A15.** Out-of-order, up to three instructions per cycle, fixed 32 KB L1s
  with 64-byte lines, three 32-entry L1 TLBs, 512-entry L2 TLB, an L2 hardware
  prefetcher ([TRM][a15]).
- **Cortex-A17.** Out-of-order issue, two-way decode, stride prefetcher, 32-entry
  micro TLBs ([TRM][a17]). Memcpy on RK3288 is 1699 MB/s ([wiki][tmb-rk3288]).

### 1.5 Mid and big cores: A72, A73, A75, A76

- **A72.** Fetches up to three instructions per cycle, 48 KB L1 I, 32 KB 2-way L1 D,
  48 and 32 entry L1 TLBs, and a hardware prefetcher that targets both L1 D and L2
  ([TRM][a72]). Separate load and store pipes; Arm recommends
  `LDRD`/`STRD` or `LDP`/`STP` interleaved. Loads crossing a 64-byte line and stores
  crossing a 16-byte boundary are the slow cases ([SOG §4.5, §4.6][a72sog]).
- **A73.** Two instructions per cycle sustained ([TRM][a73]), which looks narrower
  than A72 yet posts about the same memcpy: 4027 MB/s on S922X ([sbc-bench][sbc-s922x]).
  Up to 8 concurrent linefills, L1 prefetcher with eight streams, 48-entry D TLB
  ([TRM][a73]).
- **A75.** Three-way superscalar, private L2 of 256 or 512 KB ([TRM][a75]), L3 in the
  DynamIQ Shared Unit. No published memcpy found for it.
- **A76.** Four-wide decode ([summary][wp-a76]), 64 KB L1s, 48-entry L1 TLBs, a
  translation table prefetcher ([TRM][a76]). It posts the first large step in uncached
  read rate after A72 (see 2.2). AArch32 at EL0 only ([TRM][a76]). 7-cpu measured on a Snapdragon 855:
  14-cycle mispredict, 1280-entry L2 TLB, 16 to 19 GB/s RAM read, 140 ns RAM latency
  ([7-cpu][7a76]) (**measured**).

### 1.6 Qualcomm Kryo and Krait

Treat any Kryo except the first as the Arm core it derives from.

- **Original Kryo** (Snapdragon 820, 821): a custom core ([summary][wp-kryo]) that
  can fetch and decode four instructions per cycle ([Chips and Cheese][cc-a53]).
- **Kryo 2xx** derives from A73 Gold plus A53 Silver, **3xx** from A75 plus A55,
  **4xx** from A76 plus A55 ([summary][wp-kryo]). Low-end examples: Kryo 240 in SD 460,
  Kryo 250 in SD 632, Kryo 260 in SD 636, 660, 662, 665 ([summary][wp-kryo]). The 4xx
  semi-custom changes are a larger reorder window and retuned data prefetchers
  ([summary][wp-kryo]).
- **Kryo Silver cores** are **inferred** to read uncached memory like A53 or A55. No
  published reads were found.
- **Bionic** has separate `krait` and `kryo` `memcpy` variants, and maps `kryo385`,
  `cortex-a73`, `a75`, and `a76` to the A55 routine ([dispatch][bionic-dyn])
  (**source-verified**).

### 1.7 Apple A-series and M1

On these hosts CPU memory cost is rarely the limit. tinymembench on an M1 MacBook
Pro: `memcpy` 29072 MB/s, memset 48749 MB/s, 93.5 ns at 64 MiB ([wiki][tmb-m1])
(**measured**). 7-cpu: Firestorm at 3.2 GHz with 128 KB L1 D, 12 MB L2 per four cores,
13-cycle mispredict, Icestorm at 2.06 GHz with 64 KB L1 D and 4 MB L2, **16 KB pages**,
and a 128-byte L2 line that the page itself marks uncertain ([7-cpu][7m1]) (**measured**).
A11, the iPhone 8 test device, has 2 Monsoon at 2.39 GHz plus 4 Mistral, 64 KB L1s,
8 MB L2 ([summary][wp-a11]). Apple's own optimization guide requires a developer login
([overview][apple]) and was not read, so **structure sizes are not vendor-verified**.
We build iOS for `aarch64-apple-ios` with a deployment target of 15.0, and the host
uses GLES through EAGL ([ADR 0027][ios-adr]); how Apple's GLES driver maps buffers is
unverified. Do not carry 4 KB page or 64-byte line assumptions into these hosts: query them at run time.

## 2. Bandwidth in practice

### 2.1 Cached memory

**Measured** at sizes beyond L2, in MB/s:

| Core, board | DRAM clue | `memcpy` | memset | 64 MiB latency |
|---|---|---|---|---|
| A7, [A20][sbc-a20] at 960 MHz on kernel 5.10 | | 440 | 2010 | |
| A7, [A33][tmb-a33] | one 8-bit DDR3 chip | 646 | 1762 | 303 ns |
| A7, [RK3229][tmb-rk3229] | | 700 | 2250 | 193 ns |
| A7, [H3][sbc-h3] (1370 MHz) | | 826 | | |
| A7, [H3 at Orange Pi PC][tmb-h3] | | 877 | | 187 ns |
| A7, [Pi 2][sbc-pi2] at 900 MHz | | 1003 | | |
| A7, [A20][tmb-cubie] at 1008 MHz | 32-bit DDR3 at 528 MHz | 1064 | 2497 | 226 ns |
| A7, [MT6580][sbc] at 1300 MHz | | 1250 | 3300 | |
| A53, [A64][tmb-a64] at 1152 MHz | DDR3 at 672 MHz | 1243 | 3097 | 197 ns |
| A53, [S905][tmb-s905] at 1.54 GHz | | 1771 | 3744 | 154 ns |
| A53, [RK3399][sbc-rk3399] little | | 1926 | | |
| A53, [S922X][sbc-s922x] | 32-bit DDR4 | 2159 | | |
| A55, [S905X3][sbc-x3] at 2.1 GHz | | 2629 | 5150 | |
| A55, [RK3588][sbc-rk3588] little | | 6246 | | |
| A9, [Exynos 4412][tmb-4412] | | 946 | | 163 ns |
| A9, [S812][sbc-s812] at 1.2 GHz | | 1163 | 3330 | |
| A15, [Exynos 5250][tmb-5250] | | 2536 | 6049 | 159 ns |
| A17, [RK3288][tmb-rk3288] | | 1699 | | 176 ns |
| A72, [Pi 4][tmb-pi4] | | 2245 | 2878 | 170 ns |
| A72, [RK3399][sbc-rk3399] | | 4076 | | |
| A73, [S922X][sbc-s922x] | | 4027 | | |
| A76, [RK3588][sbc-rk3588] | | 10855 | | |
| M1, [MacBook Pro][tmb-m1] | LPDDR4X | 29072 | 48749 | 94 ns |

Takeaways:

- The instruction choice barely matters for cached copies on a given board. On a
  Cubietruck, `NEON copy` is 1022, `VFP copy` 1086, ARM with prefetch 1035 to 1082,
  and `standard memcpy` 1064 MB/s ([wiki][tmb-cubie]) (**measured**). A hand-written
  `memcpy` for cached memory has little to win.
- 32-bit and 64-bit builds copy the same on the same A53: 1771 against 1759 on S905,
  1243 against 1227 on A64 ([S905][tmb-s905], [A64][tmb-a64]) (**measured**). The
  ODROID-C2's 1761 against 1636 is the largest gap found ([wiki][tmb-c2]).
- Display scanout shares the same DRAM: at 4 bytes per pixel and 60 Hz, 960x540 needs
  124 MB/s and 1920x1080 needs 498 MB/s (**inferred**, arithmetic). Against 4.2 to 5.3
  GB/s of theoretical bandwidth that is 3 to 12%, plus whatever the GPU is doing.

### 2.2 Uncached and write-combined memory

"Uncached" in driver talk nearly always means **Normal Non-cacheable**. On ARMv7,
`pgprot_writecombine` selects `L_PTE_MT_BUFFERABLE` ([pgtable.h:101-102][arm-pgtable]),
remapped to Normal Non-cacheable ([proc-v7-2level.S:120-121][arm-prrr]). On arm64 it
selects `MT_NORMAL_NC` ([pgtable.h:712-713][a64-pgtable]) (**source-verified**). True
Strongly-ordered or Device memory (`pgprot_noncached`) is different and worse: optimised
`memcpy` can fault on it because hardware unaligned access needs a bufferable attribute
([LKML][lkml-uncached]) (**documented** by a kernel developer).

Linux says the read side plainly: reading a WC region needs a special routine for
prefetching if the arch has one, and falls back to `memcpy` otherwise
([drm_cache.c:299-300][drm-cache]). There is no such arch path for ARM in that file;
x86 uses `MOVNTDQA` (**source-verified**).

**Uncached read throughput.** tinymembench maps `/dev/fb0` and reads through several
instruction patterns ([main.c][tmb-main]). The framebuffer mapping is a stand-in for a
GPU buffer mapping: both are typically write-combined, but a specific fb driver can
differ. The tool's own text says reads are "very sensitive to the alignment and the
selection of CPU instructions". All in **measured** MB/s; where a cell has a range, it
combines a 64-bit and a 32-bit build of the tool:

| Core, board | Cached `memcpy` | NEON `vld1`/`LD1` copy | ARM `LDM` or `LDP x` copy | NEON `LDP q` copy | VFP `VLDM` 128-byte copy |
|---|---|---|---|---|---|
| A7, [A33][tmb-a33] | 646 | **42** | 151 | | 248 |
| A7, [Pi 2][sbc-pi2] | 1003 | **60** | 200 | | 291 |
| A7, [RK3229][tmb-rk3229] | 700 | **77** | 268 | | 342 |
| A53, [A64][tmb-a64] | 1243 | **46** to 47 | 93 to 155 | 181 | 332 |
| A53, [S905][tmb-s905] | 1771 | **58** | 114 to 212 | 223 | 415 |
| A53, [ODROID-C2][tmb-c2] | 1761 | **56** to 58 | 112 | 213 | 403 |
| A53, [S905X][sbc-s905x] | 1813 | **63** | 125 | 247 | |
| A53, [S922X][sbc-s922x] | 2159 | **70** | 135 | 243 | |
| A55, [S905X3][sbc-x3] | 2629 | **56** | 108 | 202 | |
| A55, [Genio 1200][sbc-genio] | 6973 | **75** | 146 | 282 | |
| A55, [RK3588][sbc-rk3588] | 6246 | **91** | 177 | 339 | |
| A9, [S812][sbc-s812] | 1163 | 243 | 263 | | 385 |
| A15, [Exynos 5250][tmb-5250] | 2536 | 320 | 285 | | 522 |
| A15, [Tegra K1][tmb-tk1] | 2277 | 459 | 418 | | 451 |
| A72, [RK3399][tmb-pbp] | 3209 | 723 | 450 | 634 | |
| A72, [Pi 4][tmb-pi4] | 2245 | 775 | 522 | 701 | |
| A73, [S922X][sbc-s922x] | 4027 | 422 | 421 | 422 | |
| A76, [RK3588][sbc-rk3588] | 10855 | 1832 | 1796 | 1832 | |

Reading the table:

1. **Little in-order cores are the disaster case.** With `vld1` they sit 9 to 30 times
   below cached copy on A7 and A53, and up to 90 times on A55 with fast DRAM, because
   cached rates rose and uncached reads did not. A72 and later sit at 3 to 10 times and
   barely care which instruction is used. A9 and A15 sit between, at 4 to 8 times.
2. **On little cores the transaction size sets the rate.** A model that fits the A53
   rows well: throughput is bytes per transaction over one DRAM round trip. On A64 (197
   ns), 8 bytes gives 41 MB/s against 47 measured; 16 bytes 81 against 93; 32 bytes 162
   against 181; 64 bytes 325 against 332. On S905 (154 ns): 52 against 58, 104 against
   114, 208 against 223, 416 against 415. A7 boards fit loosely, because their 64 MiB
   latency includes page walks (**inferred**). This predicts `vld1` reads as one 8-byte
   round trip each, no prefetch, and it tells you uncached reads cannot get faster
   without wider single transactions or faster DRAM.
3. **Bionic's 32-bit `memcpy` is the slow row.** See 4.2. `NEON copy` in tinymembench is
   `vld1.8 {d0-d3}` ([arm-neon.S:222-228][tmb-neon]), the same instruction as bionic's
   loop.

**Uncached write throughput: no published number found.** tinymembench only tests
reads. What is known: the store buffer merges writes ([A7 TRM][a7]; A53's merges into a
128-bit aligned transaction and into bursts, [TRM][a53]); a read interleaved with writes
"forces a flush of the write combining buffer" per a Panfrost comment
([pan_resource.c:2068][pan]); arm64 WC is Normal NC because that "provides better
performance compared to Device GRE" ([commit][wc-commit]). On a ZedBoard (A9), mapping an
output DMA buffer write-combined gave 197 against 185 MiB/s and the patch was dropped as
unproven ([LKML][lkml-iio]), which shows it is not always a large win. Cached fill rates of
1762 to 3744 MB/s on A7 and A53 are the likely ceiling, since read allocate mode writes
past the cache anyway. Treat sustained WC writes on a little core as about 1 GB/s, give or
take 2 times, until measured (**inferred**, no direct evidence).

**The engine's own upload number** is the best local guide: about 2 to 4 ms per MiB on our
three devices, or 262 to 524 MB/s ([our bench][sprite]) (**measured**). It covers texture
uploads with driver work on top, not raw WC writes. It says what a cached-to-GPU-visible
transfer costs in practice here, and it is 2 to 4 times slower than cached `memcpy`.

## 3. The CPU/GPU memory boundary

### 3.1 How GPU-visible mappings get set up

- **Utgard kernel driver:** every CPU mapping of a GPU allocation gets
  `pgprot_writecombine` ([mali_memory.c:225][mali-mem]). There is no cached option in that
  path. Pages come from `alloc_page(__GFP_ZERO | GFP_HIGHUSER)` and each gets
  `dma_map_page` / `dma_unmap_page` / `dma_map_page` at allocation
  ([mali_memory_os_alloc.c:205-241][mali-os]) (**source-verified** on Rockchip's copy of
  Arm's driver; **MT8127's vendor copy is unverified**).
- **Midgard kernel driver:** write-combined unless the allocation has
  `KBASE_REG_CPU_CACHED` ([mali_kbase_mem_linux.c:1887-1895][kbase]) (**source-verified**).
- **Adreno KGSL:** allocations carry a cache mode, derived from the mapping's protection in
  one path ([kgsl.c:2131-2138][kgsl]) (**source-verified** on an msm8953 tree, not MSM8917).
- **Mainline DRM:** Lima always maps WC ([lima_gem.c:235][lima-gem]); Panfrost maps WC
  unless the GPU is IO-coherent ([panfrost_gem.c:451][panfrost-gem]) (**source-verified**).
- **ION (old Android kernels):** without `ION_FLAG_CACHED`, user mappings are WC
  ([ion.c:1367-1368][ion]). Uncached pages come from a pool and get zeroed through a WC
  mapping on free ([ion_system_heap.c:243-253][ion-sys], [ion_heap.c:149][ion-heap]); cached
  pages get a device sync at allocation ([ion_system_heap.c:74][ion-sys]) (**source-verified**).
- **dma-buf heaps (mainline, ION's replacement):** the system heap is cached and syncs in
  `begin_cpu_access` and `end_cpu_access` ([system_heap.c:200,221][sysheap]); the CMA heap
  does the same plus `flush_kernel_vmap_range` ([cma_heap.c:141-162][cmaheap]). So readers
  there get cached mappings and pay in maintenance instead (**source-verified**).
- **`dma_alloc_coherent` on non-coherent ARM:** maps with `pgprot_dmacoherent`, bufferable
  when `CONFIG_ARM_DMA_MEM_BUFFERABLE` is set and Strongly-ordered when not
  ([pgtable.h:111-119][arm-pgtable]) (**source-verified**).

### 3.2 Cache maintenance

**Three ways to do it, and only one works in general.**

- **By virtual address.** One coprocessor operation per cache line and a `DSB` to finish:
  `v7_dma_clean_range` ([cache-v7.S:397-412][cache-v7]), `dcache_by_line_op` with a final
  `dsb` ([assembler.h:409-411][a64-asm]). 1 MB is 16384 lines (**source-verified**).
- **By set/way.** Walks the cache itself (`v7_flush_dcache_all`, [cache-v7.S:127][cache-v7]).
  Time depends on cache size, not buffer size, so it looks attractive for big buffers. But
  it is not broadcast to other cores, races with speculation, and misses system caches.
  Mark Rutland's commit removed arm64's `flush_cache_all` for that reason, and his answer
  to a request from an ION user was that "The only portable mechanism to perform cache
  maintenance to all relevant caches is by VA" ([commit][set-way], [LKML thread][lkml-ion])
  (**documented**). Vendor kernels may still do it; **unverified** for our devices.
- **Outer cache on A9.** The L2C-310 is separate. The kernel walks physical ranges through
  its registers and then does a cache sync (`l2c210_flush_range`,
  [cache-l2x0.c:216-223,773][l2x0]), on top of the by-VA work for L1 and `outer_*` calls in
  [dma-mapping.c:682-700][arm-dma]. On A7 and later the L2 is integrated and handled by the
  same by-VA ops (**source-verified**).

**Extra per-page overhead on 32-bit kernels.** `dma_cache_maint_page` walks a buffer page by
page. Highmem pages need `kmap_atomic_pfn` or `kmap_high_get` first
([dma-mapping.c:627-657][arm-dma]). Utgard allocates `GFP_HIGHUSER`, so on a 1 GB device with
a 32-bit kernel some of its pages are highmem (**inferred**).

**Errata.** On affected A53 revisions the arm64 kernel turns clean into clean and invalidate
([assembler.h:327-330][a64-asm]), so a later CPU read refills (**source-verified**).

**No published per-line cost was found.** What exists:

- Barry Song's arm64 batching removes a `DSB` per 4 KB scatter entry and cuts
  `dma_map_sg` by 64.61% and `dma_unmap_sg` by 66.60% on 10 MB buffers on Dimensity 9500 at
  2.6 GHz ([LKML][lkml-batch]) (**measured**). So in the classic per-page path, barriers appear
  to cost more than the line loop on that CPU (**inferred**). He gives no absolute times.
- Lucas Stach, on an older A9 platform: TLB walks caused by by-VA maintenance caused "severe
  slowdowns", to the point that copying performed about the same as maintenance within
  noise, and left the data cache-hot ([LKML][lkml-uncached]) (**measured**, no numbers).
  Laurent Pinchart replies in the same thread that such numbers are platform-specific.
- Laura Abbott: "flushing 8MB of buffer for a 2MB cache is really a performance killer"
  ([LKML][lkml-ion2]) (**documented** opinion).
- On ARM32, a non-coherent cached DMA buffer with sync wrote at 124 MiB/s against 210 for a
  coherent or WC one ([LKML][lkml-iio]) (**measured**, on a capped streaming load).

Rule of thumb, as an assumption and not a fact: 30 to 100 cycles per line at 1.3 GHz is 0.4 to
1.3 ms per MB, before per-page barriers (**inferred**, unverified). It is the same order as a
cached copy of the same data, and that is consistent with Stach's report.

### 3.3 What a driver's copy of a buffer in uncached memory should cost

Open-source drivers show this is a real path, and that it scales with the **buffer's size,
not with the bytes changed**:

- **Panfrost:** a partial write to a resource a pending batch reads takes a new BO and
  `memcpy(newbo->ptr.cpu, rsrc->bo->ptr.cpu, panfrost_bo_size(bo))`, with the comment "it is
  often faster to copy the whole BO than to flush and split the frame in two"
  ([pan_resource.c:1650-1700][pan]). A covering write skips the copy through
  `panfrost_can_discard` ([pan_resource.c:1642][pan]) (**source-verified**).
- **Freedreno:** "do shadowing back-blits on the cpu for buffers"
  ([freedreno_resource.c:386][fd]) (**source-verified**).
- **Lima (Utgard):** does *not* copy. It flushes jobs using the BO, then waits
  ([lima_resource.c:609-616][lima]). That cost shows up as wall time, not CPU time
  (**source-verified**).
- **Arm's Utgard kernel driver:** has a copy-on-write path with a range argument
  (`_mali_ukk_mem_cow`, `_mali_ukk_mem_cow_modify_range`,
  [mali_ukk_mem.c:129,155][mali-ukk]). It copies each page through a *cached* kernel alias
  after invalidating, then remaps: new page, three DMA ops on allocation, `dma_unmap_page` on
  both sides, `memcpy`, `dma_map_page` on both ([mali_memory_cow.c:632-696][mali-cow])
  (**source-verified**). **Whether the closed user-space driver calls it from
  `glBufferSubData` is unverified.**

Cost model for a copy of `S` bytes (**inferred**, inputs **measured**):

```
T ≈ S / R_read   (by far the main term when the source is uncached)
  + S / R_write  (write-combined destination)
  + T_new_BO     (allocation, zeroing, maintenance, GPU MMU update; only if not pooled)
```

| Path for 1 MB | A7 | A53 | A72 / A73 | A76 |
|---|---|---|---|---|
| Read with `vld1` from uncached (32-bit bionic `memcpy`) | 13 to 24 ms | 14 to 22 ms | 1.3 to 2.4 ms | 0.55 ms |
| Read with `LDM` or `LDP x` from uncached | 3.7 to 6.6 ms | 4.7 to 11 ms | 1.9 to 2.4 ms | 0.56 ms |
| Read with `VLDM` (or `LDP q`) from uncached | 2.9 to 4 ms | 2.4 to 5.5 ms | 1.4 to 2.4 ms | 0.55 ms |
| Cached source (CPU shadow, or cached alias after invalidate) | 0.8 to 2.3 ms | 0.5 to 0.8 ms | 0.25 to 0.45 ms | 0.1 ms |

Rows differ by up to 30 times, so the driver's choice is what you are measuring.
On a little core a driver that keeps its data WC and copies with stock `memcpy` should cost
about **15 ms per MB**, and one that uses a cached alias should cost **about 1 ms per MB
plus maintenance**. Big cores make the whole problem 5 to 30 times smaller, which is why it
can go unnoticed on developer phones.

### 3.4 Placing our bench numbers

**Input (our bench).** Render-thread CPU time per frame on a Cortex-A7
Mali-450 device: about 16 ms when a small `glBufferSubData` hits a buffer with capacity 1 to 4
MB; about 2.5 to 3 ms at capacity 20 KB. The extra cost is **13 to 13.5 ms**.

**Arithmetic if that extra were one full-capacity copy per frame** (**inferred**):

| Capacity | Implied throughput | Time at published cached A7 rate (440 to 1250) | Time with `vld1` from uncached (42 to 79) | With `LDM` (151 to 268) | With `VLDM` (248 to 342) |
|---|---|---|---|---|---|
| 1 MB | **74 to 77 MB/s** | 0.8 to 2.3 ms | **13 to 24 ms** | 3.7 to 6.6 ms | 2.9 to 4 ms |
| 2 MB | **148 to 154 MB/s** | 1.6 to 4.5 ms | 25 to 48 ms | 7.5 to 13 ms | 5.8 to 8.1 ms |
| 4 MB | **296 to 308 MB/s** | 3.2 to 9.1 ms | 51 to 95 ms | 15 to 26 ms | **11.7 to 16 ms** |

**Is that throughput plausible?**

- **From a cached source, as one copy: no at 1 and 2 MB, unlikely at 4 MB.** 74 to 154 MB/s is 3
  to 17 times below the published A7 range. 296 to 308 MB/s is below even the slowest A7 result
  found (440), and the MT8127's DDR3 at 1333 MT/s should not be near that floor (**inferred**).
- **From a cached source to a fresh GPU-visible destination: only near 4 MB.** Our measured
  upload rate of 262 to 524 MB/s puts 4 MB at 8 to 16 ms and 1 MB at 2 to 4 ms.
- **From a cached source, more than one copy per frame: possible near 4 MB.** The vertex and
  index buffers are separate and this branch can issue several ranges. Two to four full copies
  at 4 MB imply 600 to 1200 MB/s per copy, which is inside the cached range. Any copy-count `N`
  multiplies the implied rate by `N`.
- **From an uncached source: yes, at any single capacity.** 74 to 308 MB/s sits inside the
  published uncached A7 band of 42 to 342 MB/s. The instruction class that fits depends on the
  size: `vld1` at about 1 MB, `VLDM` at about 4 MB.

**But the same arithmetic counts against a simple copy.** A copy at any fixed rate must scale
with what it copies. If the 16 ms really holds from 1 MB to 4 MB, a copy of the capacity would
go from 13 ms to 52 ms, and no single row of the table fits both ends. So a flat cost means one
of these:

- The work is not proportional to capacity. It may be a fixed cost, such as a sync with the
  GPU, a remap, or a pool block of constant size.
- It is proportional to something that stayed constant, such as *used* bytes rather than
  capacity.
- The number saturates. 16 ms is suspiciously close to the 16.67 ms frame at 60 Hz. A driver
  that spin-polls a GPU fence burns CPU until the next deadline, whatever the buffer size, and
  it would count as thread CPU time. A driver that sleeps would not count as CPU time at all.
- It is per-page kernel work over a range: at 13 ms, 4 MB is 12.7 µs per page and 1 MB is 51 µs
  per page. The Utgard COW path does a page allocation, a 4 KB copy (about 4 µs at 1 GB/s),
  zeroing, and several DMA ops per page, so roughly 13 µs is plausible at 4 MB, while 51 µs
  would need far more than those steps (**inferred**). This path needs no uncached read at all.

**Verdict:** a full-buffer copy at this cost is arithmetically possible from uncached memory,
and implausible as a single copy from cached memory. A flat cost across 1 to 4 MB argues against
a copy of the capacity as the whole story. The arithmetic does not show that any copy happens.
**The driver is closed; the mechanism remains unverified.** Label: **inferred**, from **measured**
published rates and our bench numbers.

**The 2.5 to 3 ms floor is not this mechanism.** A 20 KB copy takes 0.02 ms cached and 0.25 to
0.45 ms at worst uncached (**inferred**), so most of the floor is other work.

**Tests that would separate the hypotheses** (none were run for this document):

1. Sweep capacity finely, 64 KB to 16 MB, at fixed upload size and fixed used bytes. Linear means
   copy; a step means a threshold; flat means sync or fixed cost. Then sweep used bytes at fixed
   capacity.
2. Record wall time and thread CPU time together, plus user and system split from
   `/proc/self/task/<tid>/stat` or `getrusage(RUSAGE_THREAD)`. Kernel COW shows as system time; a
   user-space copy shows as user time; a sleeping wait shows only in wall time.
3. Run without vsync or offscreen. If 16 ms moves, it was saturating on the frame.
4. Change the draws: test with no GPU job pending on the buffer (first update after `glFinish`).
   If the cost disappears, it is a busy-buffer path.
5. Run `simpleperf` against `libGLES_mali.so` if the device allows it, and read whether time is
   in `memcpy`, in the driver, or in the kernel.
6. Measure this device's real rates rather than proxies: tinymembench (needs root for `fb0`), or
   time reads from a mapped GL buffer in-process.

**The second measurement.** `memcpy` of about 1 MB twice in a frame at 1 to 4.5 ms implies **444 to
2000 MB/s** (**inferred**). The published range predicts 1.6 to 4.5 ms on A7 and 0.9 to 1.6 ms on A53.
**So yes, it is in the expected range.** The 1 ms end is possible on a fast A53 or if the second copy
hits L2. The 4.5 ms end matches the slowest A7 result (A20 at 440 MB/s, [sbc-bench][sbc-a20]), and on these
devices would more likely mean low clocks, contention, or first-touch page faults in the side buffer. The tail move therefore costs
3 to 13 times less than the driver path, but at up to 27% of a 16.67 ms frame it is not free.

## 4. NEON, ABIs, and 32-bit vs 64-bit

### 4.1 What the Rust targets assume

| Target | Features | Assumes NEON? | Status |
|---|---|---|---|
| `armv7-linux-androideabi` | `+v7,+db,+dsp,+aclass,+perfmon,+thumb-mode,+thumb2,+vfp3d16` | **No**; 16 double registers in the spec, 32 in practice (below) | Tier 2; default here until [ADR 0089][adr-neon] ([spec][rust-armv7]) |
| `thumbv7neon-linux-androideabi` | `+v7,+thumb-mode,+thumb2,+vfp3,+neon` | Yes; 32 FPU registers | Tier 2 with std; default here since [ADR 0089][adr-neon] ([spec][rust-neon]) |
| `aarch64-linux-android` | `+v8a,+neon` | Yes | Tier 2 ([spec][rust-a64]) |

All **source-verified**. Both 32-bit targets use the `softfp` calling convention
(`llvm_floatabi: Soft`), so floats and doubles pass in integer registers across non-inlined
calls, though arithmetic still uses the FPU ([Android ABIs][ndk-abi]).

**The NEON-free triples use 32 double registers anyway.** Compiled here on 2026-11-23 with Rust 1.96.1:
`armv7-linux-androideabi` and `armv7-unknown-linux-gnueabihf` pass `+vfp3d16,-neon` to LLVM, yet the
assembly says `.fpu vfpv3` and the code uses D16 to D31: 156 VFP instructions in `engine-audio`, 581 in
the `clear-color` library. The `core` that rustup ships for them has 21 and 23. To repeat: extract the
objects of `libcore-*.rlib` under `$(rustc --print sysroot)/lib/rustlib/<triple>/lib` with `llvm-ar x`,
disassemble them with `llvm-objdump -d`, and count VFP instructions (`v…`) that name `d16` to `d31`.
Plain `rustc --print cfg` prints no ARM features on stable, so it cannot show this. `-C
target-feature=-d32`, an unstable flag, gives `.fpu vfpv3-d16` for our own code but not for the prebuilt
`core`. Why LLVM ends with 32 registers was not traced. Those instructions would fault if executed on a
chip with VFPv3-D16, which is what the known NEON-free ARMv7 chips have (**inferred**; not run on one):
Tegra 2 and Marvell Dove ([Debian][debian-armhf]), Armada 370 ([OpenWrt][openwrt-370]), and a Cortex-A9
built without its NEON unit ([TRM][a9]). So the stock NEON-free triples are not a build for those chips.
Whether one can be made another way (`arm-unknown-linux-gnueabihf`, which is ARMv6 with VFPv2, or a
standard library rebuilt with `-d32`) was not tried. NEON is optional on the Cortex-A5, A7, A9 and A15
([A5 TRM][a5], [A7 TRM][a7], [A9 TRM][a9], [A15 TRM][a15]) (**documented**).

**C code.** With the NDK's `armv7a-linux-androideabi22-clang` wrapper as the compiler, the `cc` crate
(1.2.65) adds no instruction-set flags for either 32-bit triple, and that clang alone builds ARM mode with
NEON and VFPv3 (its predefined macros, NDK r27c). So C built for the NEON-free triple would use NEON
anyway. `scripts/android/cargo.sh` sets `-mthumb -mfpu=neon` for `thumbv7neon-linux-androideabi`, and a
probe built through `cc` then carries Thumb-2, VFPv3 and NEONv1 attributes. No crate in the workspace
builds C for Android today: `android-activity` compiles C only with its `game-activity` feature.

**NEON coverage.** "Almost all ARMv7-based Android devices support Neon, including all devices
that shipped with API level 21 or later", and the NDK has enabled it by default for all API
levels since r21 ([NDK docs][ndk-neon]) (**documented**). The statement is about the version a device
shipped with: one that shipped before API 21 and was updated to API 22 meets our floor and is not
covered by it, and whether such a device without NEON exists is unverified. The NEON-free baseline exists
for old ARMv7 parts without NEON, which the [NDK docs][ndk-neon] describe as rare (**documented**).

**What NEON changes for Rust on 32-bit** (**source-verified**):

- Integer and byte loops can autovectorize with `+neon`.
- **Float loops will not.** LLVM treats ARMv7 NEON FP as non-IEEE: its legality check marks non-`fast`
  float math as unsafe ([LoopVectorizationLegality.cpp:1041-1044][llvm-lvl]), `isFPVectorizationPotentiallyUnsafe`
  returns true off Darwin without MVE ([ARMTargetTransformInfo.h:82-84][llvm-tti]), and the loop
  vectorizer then refuses ([LoopVectorize.cpp:7460-7464][llvm-lv]). Rust's normal float operators
  are not `fast`. This applies to the loop vectorizer; SLP was not checked. AArch64 does not have this restriction
  (**inferred**: the override is in the ARM target only).
- **Explicit NEON intrinsics are unstable on 32-bit ARM.** `core::arch::arm` NEON is gated by
  `stdarch_arm_neon_intrinsics` ([neon/mod.rs:7][rust-neon-mod]) and stable on AArch64 (**source-verified**).

### 4.2 What `memcpy` actually runs

Rust lowers `copy_from_slice`, `Vec::extend_from_slice`, and `ptr::copy_nonoverlapping` to `llvm.memcpy`.
LLVM inlines at most four stores ([ARMISelLowering.cpp:1433][llvm-isel]) and otherwise calls the symbol
`memcpy`. `compiler-builtins` only exports its `memcpy` unmangled with the `mem` feature
([Cargo.toml:51-53][cb-toml]), and bootstrap enables that only for `no_std` targets
([compile.rs:642-643][rust-compile]). So **on Android it is the device's bionic**
(**source-verified**), and the Rust target's lack of NEON does not matter here.

| Android | Variant | Main loop |
|---|---|---|
| 5.1 AOSP, `cortex-a7` or `cortex-a15` build | `cortex-a7.mk` includes `cortex-a15.mk` ([a7.mk][bionic-a7mk]) | `vld1.8 {d0-d3}` x2 + `vst1.8`, with `pld` ([memcpy_base.S:118-123][bionic-a15]). A comment disables the `LDRD` path because it is "extremely slow copying some large buffers" |
| 5.1 AOSP, `generic` build | ([generic memcpy.S][bionic-gen]) | `ldmia` of 8 registers; ARM copy class |
| 8.1 AOSP, `cortex-a7`, `cortex-a53` | build-time choice | `vld1.8` ([a7][bionic-a7], [a53][bionic-a53]) |
| 8.1 AOSP, arm64 | | `ldp` of X registers ([memcpy_base.S][bionic-a64]) |
| Current AOSP, arm32 | runtime dispatch reads `/dev/cpu_variant:arm` ([dispatch][bionic-dyn]) | a7, a9, a15, a53, a55, krait, kryo routines |
| Current AOSP, arm64 | ifunc among `__memcpy_aarch64`, `_simd`, `_nt`, MOPS ([dispatch][bionic-a64dyn]) | |

All **source-verified**. **Vendor builds can differ**, and Fire OS's bionic was not read.

Consequences (**inferred**):

- For uncached sources, a 64-bit bionic reads about 2 times faster than 32-bit on an A53 (`LDP x` at 93
  to 135 against `vld1` at 46 to 70 MB/s), despite equal cached rates.
- **On API 22, `memmove` is not `memcpy`.** Android 5.1's `bionic/memmove.c` includes OpenBSD's portable
  `bcopy.c`, a C word loop forward or backward ([memmove.c][bionic-mm], [bcopy.c][bionic-bcopy])
  (**source-verified**). `ptr::copy`, `copy_within`, `Vec::insert`, and `Vec::drain` get it. With backward
  copies on A7 at 295 to 333 MB/s, a 1 MB overlapping shift to a higher address could take about 3 ms
  (**inferred** from `C copy backwards`, which is not the same code).

### 4.3 AArch32 vs AArch64 for a game

| | AArch32 (`armeabi-v7a`) | AArch64 (`arm64-v8a`) |
|---|---|---|
| Integer registers | 16, with few free | 31 |
| FP/SIMD | 32 D regs with NEON on the default target (ADR 0089); the NEON-free triple says 16 but uses 32 (4.1) | 32 V regs |
| Float vectorization | loop vectorizer refuses, see 4.1 | allowed |
| Pointers and `usize` | 4 bytes, smaller structs | 8 bytes |
| `u64` | pairs of registers, multi-instruction | native |
| Integer divide | not in the baseline features, so a call to a runtime helper (**inferred**); A7 has `SDIV` ([TRM][a7]) | native |
| Atomics | `LDREX`/`STREX` plus `DMB` | `LDAR`/`STLR`, LSE on ARMv8.1 cores |
| `AtomicU64` | `LDREXD`/`STREXD` pair (**inferred**) | single register |
| Address space | 3 GB by default on a 32-bit kernel (**inferred**: `VMSPLIT_3G`); up to 4 GB under a 64-bit kernel ([processor.h:65-67][a64-proc]) | large |
| Page size | 4 KB | 4 KB; 16 KB on Apple and on Android 15+ devices configured for it ([docs][ndk-16k]) |

**Unaligned access.** ARMv8-A allows most loads and stores at any alignment on Normal memory. A72's
penalty is a load crossing a 64-byte line or a store crossing a 16-byte boundary ([SOG §4.6][a72sog])
(**documented**). A53 pays 1 cycle crossing 8 bytes and 1 cycle for NEON below 16-byte alignment
([Chips and Cheese][cc-a53]) (**measured**). On ARMv7 `LDM`, `LDRD`, and `VLDM` need word alignment
(from memory; **unverified** here), which LLVM handles for safe Rust. Unaligned access faults on
Strongly-ordered or Device memory, see 2.2.

**How much faster is 64-bit?** Google says "newer CPUs deliver up to 25% better performance when running
64-bit code" ([Android blog][blog-64]) (**documented**, vendor claim about unnamed newer CPUs). Memcpy on an
A53 is unchanged (2.1). An independent 32-vs-64 number for a game on an A53 was not found; measure it.

### 4.4 Who runs what

- **32-bit only cores:** A7, A9, A15, A17. These need `armeabi-v7a` (**documented**).
- **64-bit cores with 32-bit userspace:** common. Our SM-J260M is `armeabi-v7a` on A53 ([bench][sprite]). Google
  says "32-bit-only devices will continue to be important for Android Go" and that Play keeps serving them
  ([Android blog][blog-64]). A newer CDD reportedly requires 32-bit builds on low-RAM devices
  ([Esper][esper]; CDD text unconfirmed). Early S905-era devices used 32-bit userspace for app compatibility,
  per a forum report ([Khadas][khadas]). Vendor 32-bit GPU blobs also keep it around, per another
  forum report ([UBports][blobs]).
- **What 32-bit costs on a 64-bit core:** no AArch64 registers, no float autovectorization, half the uncached
  read rate under stock `memcpy`, a 4 GB address space. It does not cost cached `memcpy` speed (2.1). In the
  other direction, Google says removing 32-bit support saves up to 150 MB of RAM on a 64-bit build, since the OS
  otherwise carries both ([Android blog][blog-64]).
- **64-bit only cores and phones:** Cortex-A715 and X3 dropped AArch32; A710 kept it; the A510 refresh has it as an
  option. Recent phones can also ship with no 32-bit app support on any core ([Esper][esper], [Android blog][blog-64]).
  **An `armeabi-v7a`-only APK does not run on those**, so the default target cannot be the only target shipped. A76
  keeps AArch32 at EL0 only ([TRM][a76]).
- **Post-6.1 kernels:** Android V reportedly requires 64-bit userspace there ([omnirom note][bpf]).

## 5. Rust-specific costs

**Atomics and fences on ARMv7** (**source-verified** for the Mutex; instruction patterns
**documented**):

- An RMW is a `DMB ISH`, `LDREX`/`STREX` retry loop, and a trailing `DMB ISH` when ordering needs them
  ([Old New Thing][oldnew]).
- An LLVM commit moves barriers off the failure path of compare-and-swap because of their cost ([commit][llvm-dmb]).
- `Mutex` on futex is `compare_exchange(Acquire)` to lock and `swap(Release)` to unlock
  ([futex.rs:25,90][rust-mutex]), no syscall when uncontended.
- Published `DMB`/`LDREX` costs for A7 or A53 were **not found**. A55 lists `LDAXR` at 3 cycles, `CAS` at 3 to 4, and
  `SWP` at 2 to 3 ([SOG][a55sog]), and those are the best numbers we have (**documented**).
- Atomics in per-sprite or per-vertex loops are the thing to avoid; a handful per frame cannot matter (**inferred**).

**`thread_local!` on Android is not native TLS.** The Android base spec sets `has_thread_local = false` and
`TlsModel::Emulated` ([android.rs][rust-android]), which sends `thread_local!` to the OS-key implementation
([thread_local/mod.rs:48-56][rust-tl]) (**source-verified**, both Android ABIs). Do not use it in a hot path;
pass a reference.

**`Vec` and `memcpy` patterns** (**inferred**, built on 2.1):

- `extend_from_slice` of a known batch is one bounds and capacity check plus `memcpy`. `push` per float is one per element.
- Page-fault cost lands on first touch of each new 4 KB page: reserve and keep buffers. `realloc` of a big vector
  may copy the whole thing.
- Writing whole 64-byte lines in order stays in read allocate mode on A7 and A53. Loading from a line being written
  ends it ([A7 TRM][a7], [A53 TRM][a53]), and so does a partial-line burst, after which a write miss fetches the line
  first. Fill vertex arrays sequentially, front to back, without reading or skipping.

**Floating point.** VFP scalar and NEON share the same core. On an A53, scalar FP32 at 4 cycles with IPC about 1.8,
FMA at 8 cycles ([Chips and Cheese][cc-a53]); A55 halves FMA to 4 ([Chips and Cheese][cc-a55]) (**measured**). The
A7's LLVM tuning sets `FeatureHasVMLxHazards`, `FeatureHasSlowFPVMLx`, `FeatureHasSlowFPVFMx`, and uses the A8
scheduling model ([ARMProcessors.td:188-195][llvm-procs]) (**source-verified**). No published A7 FP throughput was
found. Local evidence: per-pixel float palette conversion ran at 18 Mpx/s, and a 256-entry table at 152 to 220 Mpx/s,
on our three devices ([bench][sprite]) (**measured**). Table lookups beat float math per pixel by about 10 times here.

**Bounds checks on in-order cores** (**inferred**; no direct measurement found). A never-taken check is a compare and
a predicted branch, and in a dual-issue core that is about a slot or two. It is rarely the loop's main cost by
itself. The damage is indirect: a check can block vectorization, and on A53 the branch predictor is small (3072
history entries, 256 target entries, [7-cpu][7a53]), so a loop body full of branches costs more than on a big core.
Use iterators, slice before the loop, and assert ranges ([Rust Performance Book][perf-book]); `chunks_exact_mut` for
fixed-size vertex writes follows the same idea.

## 6. Scheduling and how to measure fairly

### 6.1 Where threads land

- **All-little quad SoCs** (MT8127, Exynos 7570, MSM8917): all cores are equal. The questions are DVFS, thermal, and
  whether idle cores are hotplugged off. Hotplug on MT8127 is **unverified**.
- **Two-cluster little SoCs** (MSM8937, SDM439, MT6750, S912): both clusters are A53 at different clocks, so a migration
  can change speed by about 25 to 50% (**inferred** from clocks in the [Snapdragon][wp-sd] and [MediaTek][wp-mtk] lists).
- **big.LITTLE** (RK3399, S922X, Kryo 2xx): separate L2s. Cross-cluster transfers have high latency and may go through
  DRAM ([Chips and Cheese][cc-a53]), and a moved thread starts cold.
- **DynamIQ** (A55 with A75 or A76, Kryo 3xx and 4xx): cores in one cluster share the DSU's L3 ([A55 TRM][a55]), so a
  migration keeps data nearby (**inferred**).
- **Placement on recent kernels:** PELT tracks load with a 32 ms half-life, UTIL_EST lets a periodic task's estimate rise at
  once, and `schedutil` picks frequency from that, optionally bounded by uclamp ([kernel docs][schedutil]) (**documented**).
  A render thread that sleeps between frames decays between frames, and a task with a burst of work may start on a small
  core at a low clock until load tracking catches up (**inferred**). Android's cpuset and boost tuning on top is vendor
  specific and was not read.
- **Old kernels** used the `interactive` governor: 20 ms sampling, ramp to `hispeed_freq` when load hits `go_hispeed_load`
  (default 99%), `above_hispeed_delay` before going higher, and at least 80 ms before ramping down
  ([governors.txt][gov]) (**documented**, defaults, and vendors change them). Android 5.1 and 8.1 on these SoCs likely use
  this or a vendor governor (**unverified**).
- **Thermal.** Clocks drop when a device gets hot, and Android's benchmark library detects this by
  running a calibration loop and pausing to cool ([docs][microbench]) (**documented**). No public throttling
  curves were found for our SoCs. Expect clocks to sag on long runs on passively cooled parts (**inferred**).
- **Memory has its own DVFS** on many SoCs. Whether our devices scale DRAM with load is **unverified**, and it would move
  `memcpy` numbers without any change in CPU clock.

**APIs.** `Window.setSustainedPerformanceMode` from API 24 if the OEM supports it ([AOSP][aosp-perf]); Thermal API from API 30
and Performance Hint from API 31 ([ADPF][adpf]) (**documented**). **None of the thermal or hint APIs exist on our test
devices**, which are API 22 and 27.

### 6.2 Measuring fairly

CPU time is not a stable unit. `CLOCK_THREAD_CPUTIME_ID` "measures CPU time consumed by this thread" ([man page][clock]) and
reads the scheduler's runtime ([posix-cpu-timers.c:194-199][cpu-timers]) (**source-verified**). From that (**inferred**):

- **It counts:** memory stalls, syscalls run on this thread (including GPU driver ioctls), and spin-waits.
- **It does not count:** sleeping on a fence, or work the driver hands to its own threads and kernel workers.
- **It scales with clock.** A cheap frame at 25% duty may be sampled at a low frequency and an expensive frame at 95% duty
  at a high one. A "5 times cheaper" reading can be 3 or 10 times, and the two runs are not comparing the same CPU. This
  is the main trap in comparing a 3 ms config with a 16 ms config.
- **Wall time and thread CPU time disagree for a reason.** Record both, and record `glFinish`-bracketed times separately.

Recipe:

1. **Warm up.** Run the workload 10 to 30 s before recording and discard it. Governors, driver heuristics, and pools settle.
   `androidx.benchmark` also warns of clock swings and thermal throttling ([docs][microbench]) (**documented**).
2. **Calibrate clocks in-band.** Time a fixed tight CPU loop, and a fixed cached `memcpy`, at the start of each frame group.
   Report work normalised to it. Since the thermal APIs are missing on API 22 and 27, this is the only signal that works
   everywhere.
3. **Read clocks if allowed.** `/sys/devices/system/cpu/cpu*/cpufreq/scaling_cur_freq` and `/sys/class/thermal/*/temp`, when
   readable. Locking clocks needs root ([docs][microbench]).
4. **A/B/A/B, not A then B.** Interleave configurations within a run so drift hits both. Repeat at least 5 times. Report
   medians and a spread. Our bench already reports medians of 5 runs over 600 frames ([bench][sprite]).
5. **Control the room:** same brightness, power state, screen on, no charging change, same scene, and a cool-down between
   long runs. Wake devices first.
6. **Avoid measurement that changes the answer.** A timer call per draw on a 32-bit kernel may be a real syscall; `vDSO` coverage
   for ARM32 on old kernels is **unverified**. Bracket groups, not single calls, and subtract a measured timer overhead.
7. **Do not compare across devices by CPU time alone** when clocks, DRAM, and display resolution all differ.

## 7. Implications for the engine

### Do

- **Keep GPU buffers near what they hold.** Keep large retained geometry in several smaller buffers, or bound capacity, so
  that any driver cost that scales with buffer size stays small. Evidence: our 16 ms against 3 ms ([3.4](#34-placing-our-bench-numbers));
  Panfrost and freedreno copy whole buffers on partial busy writes ([3.3](#33-what-a-drivers-copy-of-a-buffer-in-uncached-memory-should-cost)).
- **Keep the CPU copy of geometry cached and authoritative.** Never rely on reading back. Every path that reads from GPU-visible
  memory runs at 42 to 91 MB/s on little cores with stock `memcpy` ([2.2](#22-uncached-and-write-combined-memory)).
- **Write to mapped or uploaded memory sequentially, front to back, in full lines,** with no reads in between. A read flushes the
  WC buffer ([pan_resource.c:2068][pan]), and sequential full lines stay in read allocate mode on cached targets ([A7 TRM][a7]).
- **Budget CPU work around 1 ms per MB of copied memory on a low-end core,** with 2 to 4 ms per MiB for uploads ([bench][sprite]).
  At 16.67 ms per frame, a 1 MB move twice is 6 to 27% of a frame ([3.4](#34-placing-our-bench-numbers)). Rearranging so that a
  local change does not shift the tail is worth doing if it is simple.
- **Prefer `copy_from_slice` and `copy_nonoverlapping` to `copy_within` on hot paths.** On API 22, `memmove` is a word loop in C
  ([4.2](#42-what-memcpy-actually-runs)).
- **Use lookup tables instead of per-pixel floats on low-end paths.** Our own bench found about 10 times ([bench][sprite]).
- **Fill vertex arrays with `chunks_exact_mut` or iterators,** front to back, and keep the `Vec` allocated across frames.
- **Ship both Android ABIs for real games,** since 64-bit-only devices exist ([4.4](#44-who-runs-what)). Build the
  `arm64-v8a` libraries with 16 KB ELF alignment: Play requires it for apps targeting API 35 and higher ([docs][ndk-16k]).
- **Build 32-bit code for `thumbv7neon-linux-androideabi`** ([ADR 0089][adr-neon]): every device that shipped with API 21
  or later has NEON, and integer loops can use it. It will not vectorize floats, so a hot loop that should vectorize works on integers.
- **Label device numbers with clocks and duty.** Follow the recipe in [6.2](#62-measuring-fairly) for anything that decides a design.

### Avoid

- **Avoid small partial updates to a big buffer the GPU may still be reading,** at least until the cause in
  [3.4](#34-placing-our-bench-numbers) is known. On Lima it stalls, on Panfrost it copies the whole BO, and on our Utgard device it
  is expensive for a reason we have not pinned down.
- **Avoid `glMapBuffer` with read access, or any read-back through a mapping,** on any path that runs per frame. Reading 1 MB takes 13
  to 24 ms on a little core.
- **Avoid per-frame atomics in per-sprite or per-vertex loops,** and `AtomicU64` on `armeabi-v7a`.
- **Avoid `thread_local!` in hot Android paths** ([5](#5-rust-specific-costs)).
- **Avoid hand-written `memcpy` for cached memory.** Variants differ by under 10% ([2.1](#21-cached-memory)). A wide-load routine only
  matters for reading uncached memory, and that should not happen.
- **Avoid chasing pointers on low-end cores.** A miss is 150 to 300 ns, or hundreds of cycles, in-order and with few outstanding
  misses. Structure-of-arrays or flat vectors in sequential order help both the prefetcher and the TLB.
- **Avoid concluding from a fast phone.** An A76 reads uncached memory with `vld1` 25 to 40 times faster than an A53 ([2.2](#22-uncached-and-write-combined-memory));
  a path that looks free there can take a whole frame on a test device.
- **Avoid assuming 64-byte lines or 4 KB pages.** A9 has 32-byte lines. Apple uses 16 KB pages, and some Android arm64 devices do too.

## 8. Open questions

- **What the Mali-450 blob does on `glBufferSubData`.** Closed; [3.4](#34-placing-our-bench-numbers) lists tests. Whether it calls the COW
  ioctl is unverified. Whether capacity truly leaves cost flat from 1 to 4 MB should be confirmed by a fine sweep.
- **Actual rates on our three devices.** All figures come from other boards. Cached `memcpy`, uncached reads, and L2 sizes need measuring on
  MT8127, Exynos 7570, and MSM8917.
- **Sustained WC write rate on A7 and A53.** No published number found.
- **Per-line cost of by-VA maintenance on A7 and A53.** No published number found. The 30 to 100 cycles figure is an assumption.
- **`DMB`, `LDREX`/`STREX` cost on A7 and A53.** No published number found.
- **Uncached reads on A75, A17, and Kryo.** None found.
- **Whether a framebuffer mapping behaves like a GPU buffer mapping.** Both are usually Normal NC, but a difference in interconnect path or
  shareability could change rates.
- **The transaction model in 2.2.** It fits A53 well, but the cause (one DRAM access per transaction, no prefetch) is not documented.
- **Fire OS and vendor bionic:** which `memcpy` the test devices run, and whether MediaTek changed it. Also governors, hotplug, and DRAM DVFS.
- **Moto E5 Play ABI:** check `ro.product.cpu.abilist`.
- **32-bit vs 64-bit CPU gain on A53 for this engine.** Vendor claim only. Build both and compare on a device that can run both.
- **Apple structure sizes and GL buffer mapping.** Apple's guide needs an account.
- **`vDSO` availability on 32-bit kernels on our devices.** Not checked.
- **Which `memcpy` a closed GPU driver uses** when it does read mapped memory. The `vld1` rows assume stock bionic.
- **Other ARM hosts.** libretro on glibc or musl, and browsers, have different `memcpy` routines. Not read.
- **Thumb-2 against ARM mode on ARM Linux.** `thumbv7neon-unknown-linux-gnueabihf` is Thumb-2 and
  `armv7-unknown-linux-gnueabihf` ARM mode (the prebuilt `core` has only `$t` or only `$a` mapping symbols); the effect for
  this engine was not measured. On Android both triples are Thumb-2, so the Android timings in ADR 0089 do not measure it.
- **Why `+vfp3d16,-neon` gives 32 double registers** (4.1). Not traced in LLVM; worth an upstream report.

## Sources

Links marked "summary" are Wikipedia, used only for shipped SoC configuration where no vendor page was found.

**Arm manuals** (documentation-service.arm.com)

- [Cortex-A7 TRM DDI 0464F][a7], [Cortex-A53 TRM DDI 0500E][a53], [Cortex-A55 TRM r2p0][a55], [Cortex-A55 SOG issue 4][a55sog]
- [Cortex-A5 TRM DDI 0433C][a5], [Cortex-A9 TRM r4p1][a9], [Cortex-A15 TRM DDI 0438H][a15], [Cortex-A17 TRM DDI 0535B][a17]
- [Cortex-A72 TRM r0p3][a72], [Cortex-A72 SOG][a72sog], [Cortex-A73 TRM r1p0][a73], [Cortex-A75 TRM r3p1][a75], [Cortex-A76 TRM r3p1][a76], [Cortex-A76 SOG][a76sog]

**Published measurements**

- tinymembench wiki: [A33][tmb-a33], [RK3229][tmb-rk3229], [Cubietruck][tmb-cubie], [H3][tmb-h3], [A64][tmb-a64], [S905][tmb-s905], [ODROID-C2][tmb-c2], [Exynos 4412][tmb-4412], [Exynos 5250][tmb-5250], [Tegra K1][tmb-tk1], [RK3288][tmb-rk3288], [RK3399][tmb-pbp], [Pi 4][tmb-pi4], [M1][tmb-m1]; source: [main.c][tmb-main], [arm-neon.S][tmb-neon]
- sbc-bench: [results table][sbc], runs: [A20][sbc-a20], [Pi 2][sbc-pi2], [H3][sbc-h3], [S812][sbc-s812], [S905X][sbc-s905x], [S905X3][sbc-x3], [S922X][sbc-s922x], [RK3399][sbc-rk3399], [RK3588][sbc-rk3588], [Genio 1200][sbc-genio]
- 7-cpu: [A53][7a53], [A76][7a76], [M1][7m1]; Chips and Cheese: [A53][cc-a53], [A55][cc-a55]
- This repo: [indexed sprite measurements][sprite]

**Kernel and drivers**

- Linux: [arch/arm pgtable.h][arm-pgtable], [proc-v7-2level.S][arm-prrr], [arm64 pgtable.h][a64-pgtable], [arm64 processor.h][a64-proc], [arm dma-mapping.c][arm-dma], [cache-v7.S][cache-v7], [cache-l2x0.c][l2x0], [arm64 assembler.h][a64-asm], [drm_cache.c][drm-cache], [system_heap.c][sysheap], [cma_heap.c][cmaheap], [lima_gem.c][lima-gem], [panfrost_gem.c][panfrost-gem], [posix-cpu-timers.c][cpu-timers], [schedutil docs][schedutil]
- Arm Mali GPL drivers on Rockchip's tree: [mali_memory.c][mali-mem], [mali_memory_os_alloc.c][mali-os], [mali_memory_cow.c][mali-cow], [mali_ukk_mem.c][mali-ukk], [mali_kbase_mem_linux.c][kbase]
- ION, same tree: [ion.c][ion], [ion_system_heap.c][ion-sys], [ion_heap.c][ion-heap], [governors.txt][gov]; KGSL: [kgsl.c][kgsl]
- Mesa: [pan_resource.c][pan], [freedreno_resource.c][fd], [lima_resource.c][lima]
- LKML: [Uncached buffers thread][lkml-uncached], [IIO write-combine benchmarks][lkml-iio], [batched cache sync][lkml-batch], [ION and flush_cache_all][lkml-ion], [same thread, Abbott][lkml-ion2]; commits: [arm64 write-combine as Normal NC][wc-commit], [kill flush_cache_all][set-way]

**Rust, LLVM, bionic**

- Rust: [armv7-linux-androideabi][rust-armv7], [thumbv7neon-linux-androideabi][rust-neon], [aarch64-linux-android][rust-a64], [Android base][rust-android], [compiler-builtins Cargo.toml][cb-toml], [bootstrap compile.rs][rust-compile], [thread_local][rust-tl], [futex mutex][rust-mutex], [NEON module][rust-neon-mod]; [Performance Book][perf-book]
- LLVM: [ARMProcessors.td][llvm-procs], [ARMTargetTransformInfo.h][llvm-tti], [ARMISelLowering.cpp][llvm-isel], [LoopVectorize.cpp][llvm-lv], [LoopVectorizationLegality.cpp][llvm-lvl], [DMB commit mirror][llvm-dmb]
- Bionic: [5.1 cortex-a7.mk][bionic-a7mk], [5.1 a15 memcpy_base.S][bionic-a15], [5.1 generic memcpy.S][bionic-gen], [5.1 memmove.c][bionic-mm], [5.1 bcopy.c][bionic-bcopy], [8.1 a7][bionic-a7], [8.1 a53][bionic-a53], [8.1 arm64][bionic-a64], [arm dispatch][bionic-dyn], [arm64 dispatch][bionic-a64dyn]

**Android and others**

- [NDK ABIs][ndk-abi], [NDK Neon][ndk-neon], [64-bit only devices blog][blog-64], [Microbenchmark docs][microbench], [AOSP performance management][aosp-perf], [ADPF][adpf]
- [clock_gettime(2)][clock], [Old New Thing, ARM atomics][oldnew], [arXiv 1903.01314][dos], [Esper on 64-bit][esper], [Khadas forum][khadas], [UBports forum][blobs], [Omnirom bpfloader commit][bpf], [Apple guide overview][apple], [Amazon device specs][amazon], [MediaTek MT8127][mtk8127], [Notebookcheck on MT8127][nbc-mt8127], [Notebookcheck on Moto E5 Play][e5], [NDK 16 KB page sizes][ndk-16k], [Debian armhf port][debian-armhf], [OpenWrt Armada 370 patch][openwrt-370]
- Summaries: [MediaTek list][wp-mtk], [Snapdragon list][wp-sd], [Exynos][wp-exynos], [Amlogic][wp-amlogic], [Rockchip][wp-rockchip], [Kryo][wp-kryo], [Cortex-A7][wp-a7], [Cortex-A76][wp-a76], [Apple A11][wp-a11]

<!-- Link definitions -->
[a7]: https://documentation-service.arm.com/static/602cf701083323480d479d18
[a53]: https://documentation-service.arm.com/static/5e9075f9c8052b1608761519
[a55]: https://documentation-service.arm.com/static/5e7e09f6a3736a0d2e862d2f
[a55sog]: https://documentation-service.arm.com/static/6385cb83ff39817c1136abd8
[a9]: https://documentation-service.arm.com/static/5e7e23ffb471823cb9de5920
[a15]: https://documentation-service.arm.com/static/5f042229dbdee951c1cd83d3
[a17]: https://documentation-service.arm.com/static/5e9090a2c8052b1608761f58
[a72]: https://documentation-service.arm.com/static/60368ce38f952d2e4134dc2e
[a72sog]: https://documentation-service.arm.com/static/5ed75eeeca06a95ce53f93c7
[a73]: https://documentation-service.arm.com/static/5e7b6c837158f500bd5c03fc
[a75]: https://documentation-service.arm.com/static/5e7e09f6a3736a0d2e862e90
[a76]: https://documentation-service.arm.com/static/602fa9141e2cbd4091013c48
[a76sog]: https://documentation-service.arm.com/static/5ed4bd67ca06a95ce53f917d
[tmb-a33]: https://github.com/ssvb/tinymembench/wiki/Allwinner-A33
[tmb-rk3229]: https://github.com/ssvb/tinymembench/wiki/rk3229-tv-box
[tmb-cubie]: https://github.com/ssvb/tinymembench/wiki/Cubietruck
[tmb-h3]: https://github.com/ssvb/tinymembench/wiki/Orange-Pi-PC-(Allwinner-H3)
[tmb-a64]: https://github.com/ssvb/tinymembench/wiki/PINE64-(Allwinner-A64)
[tmb-s905]: https://github.com/ssvb/tinymembench/wiki/Tronsmart-Vega-S95-(Amlogic-S905)
[tmb-c2]: https://github.com/ssvb/tinymembench/wiki/ODROID-C2
[tmb-4412]: https://github.com/ssvb/tinymembench/wiki/ODROID-X-board-(Exynos4412)
[tmb-5250]: https://github.com/ssvb/tinymembench/wiki/Samsung-Chromebook-XE303C12-(Exynos5250)
[tmb-tk1]: https://github.com/ssvb/tinymembench/wiki/Jetson-TK1-4GB-(Tegra-K1---T124)
[tmb-rk3288]: https://github.com/ssvb/tinymembench/wiki/Tronsmart-Orion-R28-(RK3288)
[tmb-pbp]: https://github.com/ssvb/tinymembench/wiki/PINE64-PINEBOOK-Pro-(Rockchip-RK3399)
[tmb-pi4]: https://github.com/ssvb/tinymembench/wiki/Raspberry-Pi-4-(BCM2711)
[tmb-m1]: https://github.com/ssvb/tinymembench/wiki/Apple-MacBook-Pro-(13%E2%80%90inch,-M1,-2020)
[tmb-main]: https://github.com/ssvb/tinymembench/blob/a2cf6d7e382e/main.c
[tmb-neon]: https://github.com/ssvb/tinymembench/blob/a2cf6d7e382e/arm-neon.S
[sbc]: https://github.com/ThomasKaiser/sbc-bench/blob/21eac6f5c2d1/Results.md
[sbc-a20]: https://github.com/ThomasKaiser/sbc-bench/blob/21eac6f5c2d1/results/3Naw.txt
[sbc-pi2]: https://github.com/ThomasKaiser/sbc-bench/blob/21eac6f5c2d1/results/3MGs.txt
[sbc-h3]: https://github.com/ThomasKaiser/sbc-bench/blob/21eac6f5c2d1/results/3N2z.txt
[sbc-s812]: https://github.com/ThomasKaiser/sbc-bench/blob/21eac6f5c2d1/results/3R3N.txt
[sbc-s905x]: https://github.com/ThomasKaiser/sbc-bench/blob/21eac6f5c2d1/results/1iSQ.txt
[sbc-x3]: https://github.com/ThomasKaiser/sbc-bench/blob/21eac6f5c2d1/results/3QOj.txt
[sbc-s922x]: https://github.com/ThomasKaiser/sbc-bench/blob/21eac6f5c2d1/results/3R1a.txt
[sbc-rk3399]: https://github.com/ThomasKaiser/sbc-bench/blob/21eac6f5c2d1/results/1lzP.txt
[sbc-rk3588]: https://github.com/ThomasKaiser/sbc-bench/blob/21eac6f5c2d1/results/4a5U.txt
[sbc-genio]: https://github.com/ThomasKaiser/sbc-bench/blob/21eac6f5c2d1/results/4Kvg.txt
[7a53]: https://www.7-cpu.com/cpu/Cortex-A53.html
[7a76]: https://www.7-cpu.com/cpu/Cortex-A76.html
[7m1]: https://www.7-cpu.com/cpu/Apple_M1.html
[cc-a53]: https://old.chipsandcheese.com/2023/05/28/arms-cortex-a53-tiny-but-important/
[cc-a55]: https://chipsandcheese.com/p/arms-cortex-a55
[sprite]: ./indexed-sprite-measurements.md
[ios-adr]: ../adr/0027-ios-app-host.md
[arm-pgtable]: https://github.com/torvalds/linux/blob/6628e7d4c6b2/arch/arm/include/asm/pgtable.h
[arm-prrr]: https://github.com/torvalds/linux/blob/6628e7d4c6b2/arch/arm/mm/proc-v7-2level.S
[a64-pgtable]: https://github.com/torvalds/linux/blob/6628e7d4c6b2/arch/arm64/include/asm/pgtable.h
[a64-proc]: https://github.com/torvalds/linux/blob/6628e7d4c6b2/arch/arm64/include/asm/processor.h
[arm-dma]: https://github.com/torvalds/linux/blob/6628e7d4c6b2/arch/arm/mm/dma-mapping.c
[cache-v7]: https://github.com/torvalds/linux/blob/6628e7d4c6b2/arch/arm/mm/cache-v7.S
[l2x0]: https://github.com/torvalds/linux/blob/6628e7d4c6b2/arch/arm/mm/cache-l2x0.c
[a64-asm]: https://github.com/torvalds/linux/blob/6628e7d4c6b2/arch/arm64/include/asm/assembler.h
[drm-cache]: https://github.com/torvalds/linux/blob/6628e7d4c6b2/drivers/gpu/drm/drm_cache.c
[sysheap]: https://github.com/torvalds/linux/blob/6628e7d4c6b2/drivers/dma-buf/heaps/system_heap.c
[cmaheap]: https://github.com/torvalds/linux/blob/6628e7d4c6b2/drivers/dma-buf/heaps/cma_heap.c
[lima-gem]: https://github.com/torvalds/linux/blob/6628e7d4c6b2/drivers/gpu/drm/lima/lima_gem.c
[panfrost-gem]: https://github.com/torvalds/linux/blob/6628e7d4c6b2/drivers/gpu/drm/panfrost/panfrost_gem.c
[cpu-timers]: https://github.com/torvalds/linux/blob/6628e7d4c6b2/kernel/time/posix-cpu-timers.c
[schedutil]: https://docs.kernel.org/scheduler/schedutil.html
[mali-mem]: https://github.com/rockchip-linux/kernel/blob/9ead5f3cbd6e/drivers/gpu/arm/mali400/mali/linux/mali_memory.c
[mali-os]: https://github.com/rockchip-linux/kernel/blob/9ead5f3cbd6e/drivers/gpu/arm/mali400/mali/linux/mali_memory_os_alloc.c
[mali-cow]: https://github.com/rockchip-linux/kernel/blob/9ead5f3cbd6e/drivers/gpu/arm/mali400/mali/linux/mali_memory_cow.c
[mali-ukk]: https://github.com/rockchip-linux/kernel/blob/9ead5f3cbd6e/drivers/gpu/arm/mali400/mali/linux/mali_ukk_mem.c
[kbase]: https://github.com/rockchip-linux/kernel/blob/9ead5f3cbd6e/drivers/gpu/arm/midgard/mali_kbase_mem_linux.c
[ion]: https://github.com/rockchip-linux/kernel/blob/9ead5f3cbd6e/drivers/staging/android/ion/ion.c
[ion-sys]: https://github.com/rockchip-linux/kernel/blob/9ead5f3cbd6e/drivers/staging/android/ion/ion_system_heap.c
[ion-heap]: https://github.com/rockchip-linux/kernel/blob/9ead5f3cbd6e/drivers/staging/android/ion/ion_heap.c
[gov]: https://github.com/rockchip-linux/kernel/blob/9ead5f3cbd6e/Documentation/cpu-freq/governors.txt
[kgsl]: https://github.com/LineageOS/android_kernel_motorola_msm8953/blob/629b9eacacdc/drivers/gpu/msm/kgsl.c
[pan]: https://gitlab.freedesktop.org/mesa/mesa/-/blob/edd24d050c77/src/gallium/drivers/panfrost/pan_resource.c
[fd]: https://gitlab.freedesktop.org/mesa/mesa/-/blob/edd24d050c77/src/gallium/drivers/freedreno/freedreno_resource.c
[lima]: https://gitlab.freedesktop.org/mesa/mesa/-/blob/edd24d050c77/src/gallium/drivers/lima/lima_resource.c
[lkml-uncached]: https://lkml.iu.edu/hypermail/linux/kernel/2401.3/06360.html
[lkml-iio]: https://lkml.iu.edu/hypermail/linux/kernel/2111.3/05234.html
[lkml-batch]: https://lkml.iu.edu/2602.3/10135.html
[lkml-ion]: https://lkml.iu.edu/hypermail/linux/kernel/1603.2/03259.html
[lkml-ion2]: https://lkml.iu.edu/hypermail/linux/kernel/1603.2/04907.html
[wc-commit]: https://linux.googlesource.com/linux/kernel/git/bpf/bpf-next/+/4f00130b70e5eee813cc7bc298e0f3fdf79673cc%5E%21
[set-way]: https://isrc.iscas.ac.cn/gitlab/yafen/linux/-/commit/68234df4ea7939f98431aa81113fbdce10c4a84b
[rust-armv7]: https://github.com/rust-lang/rust/blob/6a98084e4a21/compiler/rustc_target/src/spec/targets/armv7_linux_androideabi.rs
[rust-neon]: https://github.com/rust-lang/rust/blob/6a98084e4a21/compiler/rustc_target/src/spec/targets/thumbv7neon_linux_androideabi.rs
[rust-a64]: https://github.com/rust-lang/rust/blob/6a98084e4a21/compiler/rustc_target/src/spec/targets/aarch64_linux_android.rs
[rust-android]: https://github.com/rust-lang/rust/blob/6a98084e4a21/compiler/rustc_target/src/spec/base/android.rs
[cb-toml]: https://github.com/rust-lang/rust/blob/6a98084e4a21/library/compiler-builtins/compiler-builtins/Cargo.toml
[rust-compile]: https://github.com/rust-lang/rust/blob/6a98084e4a21/src/bootstrap/src/core/build_steps/compile.rs
[rust-tl]: https://github.com/rust-lang/rust/blob/6a98084e4a21/library/std/src/sys/thread_local/mod.rs
[rust-mutex]: https://github.com/rust-lang/rust/blob/6a98084e4a21/library/std/src/sys/sync/mutex/futex.rs
[rust-neon-mod]: https://github.com/rust-lang/rust/blob/6a98084e4a21/library/stdarch/crates/core_arch/src/arm_shared/neon/mod.rs
[perf-book]: https://nnethercote.github.io/perf-book/bounds-checks.html
[llvm-procs]: https://github.com/llvm/llvm-project/blob/e7740e58407e/llvm/lib/Target/ARM/ARMProcessors.td
[llvm-tti]: https://github.com/llvm/llvm-project/blob/e7740e58407e/llvm/lib/Target/ARM/ARMTargetTransformInfo.h
[llvm-isel]: https://github.com/llvm/llvm-project/blob/00f2b0ed670a/llvm/lib/Target/ARM/ARMISelLowering.cpp
[llvm-lv]: https://github.com/llvm/llvm-project/blob/00f2b0ed670a/llvm/lib/Transforms/Vectorize/LoopVectorize.cpp
[llvm-lvl]: https://github.com/llvm/llvm-project/blob/00f2b0ed670a/llvm/lib/Transforms/Vectorize/LoopVectorizationLegality.cpp
[llvm-dmb]: https://repo.hca.bsc.es/gitlab/rferrer/llvm-epi/-/commit/d32f8e60bf819e75f496f060b3f01bb8dc68fc42
[bionic-a7mk]: https://github.com/aosp-mirror/platform_bionic/blob/android-5.1.1_r38/libc/arch-arm/cortex-a7/cortex-a7.mk
[bionic-a15]: https://github.com/aosp-mirror/platform_bionic/blob/android-5.1.1_r38/libc/arch-arm/cortex-a15/bionic/memcpy_base.S
[bionic-gen]: https://github.com/aosp-mirror/platform_bionic/blob/android-5.1.1_r38/libc/arch-arm/generic/bionic/memcpy.S
[bionic-mm]: https://github.com/aosp-mirror/platform_bionic/blob/android-5.1.1_r38/libc/bionic/memmove.c
[bionic-bcopy]: https://github.com/aosp-mirror/platform_bionic/blob/android-5.1.1_r38/libc/upstream-openbsd/lib/libc/string/bcopy.c
[bionic-a7]: https://github.com/aosp-mirror/platform_bionic/blob/android-8.1.0_r81/libc/arch-arm/cortex-a7/bionic/memcpy_base.S
[bionic-a53]: https://github.com/aosp-mirror/platform_bionic/blob/android-8.1.0_r81/libc/arch-arm/cortex-a53/bionic/memcpy_base.S
[bionic-a64]: https://github.com/aosp-mirror/platform_bionic/blob/android-8.1.0_r81/libc/arch-arm64/generic/bionic/memcpy_base.S
[bionic-dyn]: https://github.com/aosp-mirror/platform_bionic/blob/731631f30009/libc/arch-arm/dynamic_function_dispatch.cpp
[bionic-a64dyn]: https://github.com/aosp-mirror/platform_bionic/blob/731631f30009/libc/arch-arm64/dynamic_function_dispatch.cpp
[ndk-abi]: https://developer.android.com/ndk/guides/abis
[adr-neon]: ../adr/0089-32-bit-arm-builds-assume-neon.md
[a5]: https://documentation-service.arm.com/static/5e8e2aacfd977155116a6e48
[debian-armhf]: https://wiki.debian.org/ArmHardFloatPort
[openwrt-370]: https://desiato.infradead.org/pipermail/openwrt-devel/2020-March/027994.html
[ndk-neon]: https://developer.android.com/ndk/guides/cpu-arm-neon
[blog-64]: https://android-developers.googleblog.com/2022/10/64-bit-only-devices.html
[microbench]: https://developer.android.com/topic/performance/benchmarking/microbenchmark-overview
[aosp-perf]: https://source.android.com/docs/core/power/performance
[adpf]: https://developer.android.com/games/optimize/adpf/thermal
[clock]: https://man7.org/linux/man-pages/man2/clock_gettime.2.html
[oldnew]: https://devblogs.microsoft.com/oldnewthing/20210614-00/?p=105307
[dos]: https://arxiv.org/pdf/1903.01314
[esper]: https://www.esper.io/blog/android-dessert-bites-3-road-to-64-bit-3123759
[khadas]: https://forum.khadas.com/t/why-is-a-64-bit-system-needed-for-khadas/9354?page=3
[blobs]: https://forums.ubports.com/post/28338
[bpf]: https://gerrit.omnirom.org/plugins/gitiles/android_system_bpf/+/ce66750cb68e8d61fa3d1ba94e496934c1eeae13%5E%21
[apple]: https://developer.apple.com/documentation/apple-silicon/cpu-optimization-guide
[amazon]: https://developer.amazon.com/docs/device-specs/device-specifications-fire-tv-streaming-media-player.html
[mtk8127]: https://corp.mediatek.com/products/tablets/mt8127
[e5]: https://www.notebookcheck.net/Motorola-Moto-E5-Play-Smartphone-Review.403756.0.html
[nbc-mt8127]: https://www.notebookcheck.net/Mediatek-MT8127-SoC.156974.0.html
[ndk-16k]: https://developer.android.com/guide/practices/page-sizes
[wp-amlogic]: https://en.wikipedia.org/wiki/Amlogic
[wp-rockchip]: https://en.wikipedia.org/wiki/Rockchip
[wp-mtk]: https://en.wikipedia.org/wiki/List_of_MediaTek_systems_on_chips
[wp-sd]: https://en.wikipedia.org/wiki/List_of_Qualcomm_Snapdragon_systems_on_chips
[wp-exynos]: https://en.wikipedia.org/wiki/Exynos
[wp-kryo]: https://en.wikipedia.org/wiki/Kryo
[wp-a7]: https://en.wikipedia.org/wiki/ARM_Cortex-A7
[wp-a76]: https://en.wikipedia.org/wiki/ARM_Cortex-A76
[wp-a11]: https://en.wikipedia.org/wiki/Apple_A11
