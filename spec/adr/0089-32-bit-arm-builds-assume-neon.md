# 0089. 32-bit ARM builds assume NEON

- Status: Accepted; amended by [0093](0093-the-cpu-renderers-vector-loops-are-neon-assembly-for-32-bit-arm.md) (the experimental CPU renderer holds NEON assembly, selected by the target's name)
- Date: 2026-11-23

## Context

32-bit Android libraries were built for `armv7-linux-androideabi`, and the
libretro docs named `armv7-unknown-linux-gnueabihf` for 32-bit ARM Linux.
Both specs say `+vfp3d16,-neon`, so the compiler never emits NEON. Integer
loops autovectorise with NEON on 32-bit ARM; float loops do not
([`arm-cpus.md` 4.1](../references/arm-cpus.md#41-what-the-rust-targets-assume)).
On stable Rust 1.96 the only supported way to assume NEON there is a
`thumbv7neon-*` target: `-C target-feature=+neon` warns "unstable feature
specified for `-Ctarget-feature`", `#[target_feature(enable = "neon")]` is
an error, and `cfg(target_feature = "neon")` is not set on any 32-bit ARM
target. Android says all devices that shipped with API 21 or later have
NEON, and that `armeabi-v7a` "includes Thumb-2 and Neon" ([NDK Neon][ndk-neon],
[NDK ABIs][ndk-abi]); apps here start at API 22
([ADR 0031](0031-android-api-22-and-opensl-es.md)). Measured with the
float mixer on three ARMv7 devices, the target alone moved the mixer by
−2.8 to +2.0% and the decoders by −7 to +0.6%. An integer mixer (a
separate change) takes 8.5 instructions per output frame with NEON against
24 without, for a mono voice into a stereo bus.

Measured with that integer mixer (pull request #99) on a Cortex-A7 TV
stick and two Cortex-A53 phones, both targets alternated in one sitting,
three rounds, 16 voices, µs per buffer of one sixtieth of a second,
`armv7` → `thumbv7neon`:

| | Cortex-A7 | Cortex-A53 |
|---|---|---|
| mono voices at the mix rate | 119 → 99 | 66 → 53 |
| mono voices at a quarter of the mix rate | 417 → 325 | 242 → 125 |
| mono voices at another ratio (22,050 Hz into 48 kHz) | 1,013 → 938 | 639 → 512 |
| stereo voices at another ratio | 1,257 → 1,222 | 804 → 708 |
| one streamed voice at the mix rate, per fill | 52 → 43 | 57 → 40 |

Every build gave the same samples. The second phone is within 3% of the
first. An example built for the new target loaded and drew on one of the
phones; on the other two devices it was installed and started without a
crash while their screens were off.

## Decision

- 32-bit Android code is built for `thumbv7neon-linux-androideabi`: the
  default of `scripts/android/build_apk.sh`, the triple CI builds, and the
  one the docs name. It still goes to the APK's `lib/armeabi-v7a/`.
- `armv7-linux-androideabi` stays configured in `scripts/android/cargo.sh`
  and accepted by `build_apk.sh` when named, to measure what NEON changes.
  Only its Rust code is NEON-free: C built with the NDK clang defaults to
  NEON there. An APK holds one of the two.
- C built through the `cc` crate for the NEON triple gets `-mthumb
  -mfpu=neon` (Thumb-2, VFPv3, NEON, 32 double registers), as the Rust
  code does; with the NDK clang, `cc` adds no such flags and C would be
  ARM mode. No crate builds C for Android today.
- libretro cores for 32-bit ARM Linux are documented with
  `thumbv7neon-unknown-linux-gnueabihf`. Nothing builds or releases them.
- Engine code gets NEON only through the compiler. No code selects on
  NEON and no NEON intrinsics are used on 32-bit ARM, since both are
  unstable there.

## Consequences

- **The default requires NEON.** It leaves out ARMv7 chips without it;
  NEON is optional on the Cortex-A5, A7, A9 and A15 ([A5][a5], [A7][a7],
  [A9][a9], [A15][a15]). Tegra 2 and Marvell Dove ([Debian][debian]) and
  Armada 370 ([OpenWrt][openwrt]) are known ones, all with 16 double
  registers. Per the NDK, no device that shipped with API 21 or later is
  among them. A device that shipped earlier and was updated to API 22
  meets the floor but is not covered by that statement; whether one
  without NEON exists is unverified.
- **The old triple is not known to serve such a device.** Rust 1.96
  compiles both old triples with `.fpu vfpv3` and uses D16 to D31: 156
  VFP instructions in `engine-audio`, 581 in the `clear-color` library,
  and 21 (Android) and 23 (Linux) in the `core` rustup ships for them
  (`llvm-objdump -d` of the objects in each `libcore-*.rlib`; plain
  `rustc --print cfg` shows no ARM features on stable). Those would fault
  if executed on a chip with 16 double registers. Read from the compiled
  code; nothing ran on such a chip, and no other way to build for one was
  tried.
- **Thumb-2:** no change on Android, where both triples already compile
  to Thumb (the prebuilt `core` of each has only Thumb mapping symbols),
  so the timings above do not include an ARM-to-Thumb effect. On ARM Linux
  the old triple is ARM mode and the new one Thumb-2; that effect was not
  measured.
- **32 double registers** are allowed (`+vfp3`), which the old triples'
  code already uses.
- **Refused:** `+neon` on the old triple (unstable flag, NEON-free `std`,
  no `cfg`). `-C target-cpu=cortex-a7`, which allows VFPv4, which a
  Cortex-A9 lacks, and `SDIV`/`UDIV`, which its manual does not list. Two
  code paths chosen at run time, which need unstable NEON intrinsics or
  attributes on 32-bit ARM, for the unverified case of a device updated to
  API 22 without NEON.
- Contributors run `rustup target add thumbv7neon-linux-androideabi`. Old
  32-bit numbers came from `armv7-linux-androideabi`, so compare them with
  builds for that triple.

[ndk-neon]: https://developer.android.com/ndk/guides/cpu-arm-neon
[ndk-abi]: https://developer.android.com/ndk/guides/abis
[a5]: https://documentation-service.arm.com/static/5e8e2aacfd977155116a6e48
[a7]: https://documentation-service.arm.com/static/602cf701083323480d479d18
[a9]: https://documentation-service.arm.com/static/5e7e23ffb471823cb9de5920
[a15]: https://documentation-service.arm.com/static/5f042229dbdee951c1cd83d3
[debian]: https://wiki.debian.org/ArmHardFloatPort
[openwrt]: https://desiato.infradead.org/pipermail/openwrt-devel/2020-March/027994.html
