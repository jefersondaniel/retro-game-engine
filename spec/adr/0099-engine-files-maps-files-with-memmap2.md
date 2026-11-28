# 0099. `engine-files` maps files for the native hosts, with `memmap2`

- Status: Accepted; dependency set superseded by [0100](0100-libretro-frames-no-larger-than-the-screen.md)
- Date: 2026-11-25
- Supersedes: [0095](0095-the-cpu-renderer-draws-desktop-and-libretro-games.md) (its dependency set only)
- Amends: [0003](0003-workspace-crate-boundaries.md) (one crate more)

## Context

Mapped loads (ADR 0098) need a memory mapping on every host that reads
plain files, and three host crates make `DirectorySource`s:
`engine-native` (desktop, iOS, Android), `engine-libretro` and
`engine-sunxi`. `DirectorySource` itself lives in `engine-core`, which
has no native-only dependency (ADR 0090, 0095) and holds no OS handles
(ADR 0003). The mapping is a few lines of `unsafe`, whose contract (the
file must not change while mapped) is the same everywhere.

## Decision

- A crate, `engine-files`: memory-mapped files for the hosts that read
  plain files. `map_file(file, offset, length) -> io::Result<FileBytes>`
  maps part of an open file read-only, and `directory_source(root, case)`
  is a `DirectorySource` that maps with it. Its one dependency outside the
  workspace is `memmap2` 0.9, native targets only; on the web the crate is
  empty. The three host crates depend on it; `engine-core` doesn't.
- `memmap2` was already in the lock file at 0.9.11, through `winit` on
  Wayland. It maps on Unix and Windows, maps from an offset that is not a
  page multiple (from the page holding it), and reports `ENOMEM` and
  `ERROR_NOT_ENOUGH_MEMORY` as `ErrorKind::OutOfMemory`, which the
  mapping rule of ADR 0098 reads.
- Dependency set: as in 0095, with `engine-files` and its `memmap2` (not
  on wasm), and `engine-files` a dependency of `engine-native` (every
  native target), `engine-libretro` and `engine-sunxi`.

## Consequences

- The `unsafe` mapping and its safety comment exist once; a host gets
  mapped loads by building its sources with `directory_source`, and the
  Android host maps APK assets with `map_file`.
- No dependency is native-only in `engine-core`, as before.
- Rejected: `memmap2` in `engine-core` behind a target `cfg` (a native-only
  dependency in the core, which ADR 0090 had just removed); the mapping
  copied into each host crate (three copies of the same `unsafe`); `libc`
  `mmap` by hand (Unix only, and Windows would need its own).
- `engine-files` is also where other native file work can go, such as
  keeping files open between ranged reads (backlog: Ranged Read
  Refinements).
