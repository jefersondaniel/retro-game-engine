+++
title = "Build a core for another device"
weight = 121
+++

A 64-bit CPU can run a 32-bit copy of RetroArch. In that case you need
a **32-bit core**. Choose the build for the program that loads the
library. Two files called `libmy_game.so` can be incompatible even
when they run on the same processor.

| Evidence | Scope |
|---|---|
| Artifact checked | Quick Start debug libraries linked with the Android NDK. The files identified as 64-bit AArch64 and 32-bit ARM respectively. |
| Source checked | Both ARM Linux targets below passed `cargo check`. Linking and loading those builds remain untested. |
| Run on hardware | Earlier RetroArch runs include a Cortex-A7 with Mali-400 MP2 and a Cortex-A53 with Mali-450. |
| Untested | The release builds below on your frontend, including its rules for installing cores. |

Start with [a working desktop core](@/tutorials/create-a-libretro-core.md)
and the same `my-game` folder. These commands use a Linux build machine.
Keep the marker and assets from the desktop test. Only the library changes.

## Identify the frontend

1. Find the operating system and architecture of the installed frontend.
   Check its package information or inspect a working core from that
   installation. On Linux, run `file` on the actual executable or library
   (a launch script only tells you about the script).
2. Check its **ABI**, the rules compiled code uses to call other code.
   For example, a 32-bit Linux system can pass floating-point arguments
   in different registers from another one. Ask for the system's build
   tools if the package description doesn't say.
3. Confirm the frontend accepts local cores, allows ordinary file access
   and has operating system threads. A frontend limited to its own virtual
   file system cannot read the pack through this host. The CPU renderer
   still needs threads and a frontend accepting 32-bit XRGB8888 video.

| Frontend build | Rust target | Linker |
|---|---|---|
| Android `arm64-v8a` | `aarch64-linux-android` | Android NDK |
| Android `armeabi-v7a` on a CPU with NEON | `thumbv7neon-linux-androideabi` | Android NDK |
| Linux ARM64 with glibc | `aarch64-unknown-linux-gnu` | `aarch64-linux-gnu-gcc` |
| Linux ARMv7 hard-float with NEON and glibc | `thumbv7neon-unknown-linux-gnueabihf` | `arm-linux-gnueabihf-gcc` |

NEON is a set of CPU instructions. Confirm it for 32-bit ARM before
choosing either NEON row. A GPU model tells you nothing about that choice.
If the system uses musl or a vendor-specific runtime, get a matching
toolchain and target before continuing. A GNU/Linux linker cannot make
an Android library by changing its name.

## Build for Android

Install the [engine CLI](@/quick-start/_index.md) and an Android NDK
with API 22 support. Set `ANDROID_NDK_HOME` to its root.
`cargo rge android-cargo` sets up the NDK compilers and linker for
Cargo. RetroArch is already the app. You won't need to sign an APK.

For a 64-bit frontend, run

```sh
rustup target add aarch64-linux-android
cargo rge android-cargo build --release --features libretro --lib \
  --target aarch64-linux-android
file target/aarch64-linux-android/release/libmy_game.so
```

For a 32-bit frontend with NEON, run

```sh
rustup target add thumbv7neon-linux-androideabi
cargo rge android-cargo build --release --features libretro --lib \
  --target thumbv7neon-linux-androideabi
file target/thumbv7neon-linux-androideabi/release/libmy_game.so
```

Look for a shared object with `ELF 64-bit` and `ARM aarch64` in the
first case, or `ELF 32-bit` and `ARM` in the second. If the NDK cannot
be found, check that the directory you selected contains
`toolchains/llvm`. For an API level error, check the
[Android tool requirements](@/advanced/android.md).

## Build for a Linux handheld

Install the matching cross compiler and target libraries first.
`rustup target add` supplies Rust's standard library. The linker still
needs system libraries compatible with the handheld's installation.
Use the manufacturer's toolchain if its system libraries are older than
those in your cross compiler.

For 64-bit ARM with glibc, run

```sh
rustup target add aarch64-unknown-linux-gnu
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
  cargo build --release --features libretro --lib \
  --target aarch64-unknown-linux-gnu
```

The core is then in `target/aarch64-unknown-linux-gnu/release/`. For
32-bit ARMv7 with hard-float, glibc and NEON, run

```sh
rustup target add thumbv7neon-unknown-linux-gnueabihf
CARGO_TARGET_THUMBV7NEON_UNKNOWN_LINUX_GNUEABIHF_LINKER=arm-linux-gnueabihf-gcc \
  cargo build --release --features libretro --lib \
  --target thumbv7neon-unknown-linux-gnueabihf
```

The second build goes in
`target/thumbv7neon-unknown-linux-gnueabihf/release/`. Run `file` on
`libmy_game.so` there and compare it with a known working core.
For a 32-bit build, `readelf -A` can also show the floating-point
calling convention. Look for `Tag_ABI_VFP_args` with VFP registers.

On older ARMv7 CPUs with only 16 double registers, dropping NEON from
the target name is no guarantee. The standard library for
`armv7-unknown-linux-gnueabihf` can use 32 registers. ARMv6 needs a
different target again. Neither case is verified here.

## Hand off the build

Keep a separate folder for each target. For example, distribute the
64-bit Android build like this, with the entire asset pack in place.

```text
aarch64-linux-android/
├── libmy_game.so
├── my-game.rge
└── assets/
    └── characters/
        └── beige_idle.png
```

Use your frontend's local core installer or its writable cores folder
for the library. Copy the marker and assets together to a folder the
frontend can browse and read. Select the installed core, then open
the marker. If the browser hides it, check the
[extension filters](@/advanced/libretro.md#loading-the-game-from-the-frontend-s-menu).

| Where it fails | What to check |
|---|---|
| Cargo cannot find the linker | Check the named compiler is on your build machine's `PATH`. Run it with `--version`. |
| The loader reports the wrong ELF class | Compare the frontend's bit width with the copy you installed. |
| A library or a symbol version is missing | Check the frontend log for its name. Rebuild against the target system's libraries. |
| The core opens but art is missing | Check the asset paths and read permissions beside the marker on the device. |

Before sharing, load from a fresh copy, check the image, test port 1
and listen for a sound in a game that plays one. Try Restart and
reopen a save. Record the frontend build, CPU, GPU, renderer and output
size alongside the result. Follow the [core settings guide](@/advanced/libretro.md)
to distinguish an OpenGL run from a CPU fallback.
