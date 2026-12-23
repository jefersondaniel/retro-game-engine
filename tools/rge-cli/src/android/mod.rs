//! Android: `cargo rge apk` and `cargo rge android-cargo` (ADR 0103).
//!
//! - `target.rs`: the Rust targets and their ABI folders;
//! - `toolchain.rs`: finding the SDK, the NDK and `keytool`, per host;
//! - `ndk_env.rs`: the one NDK environment both commands set on Cargo;
//! - `settings.rs`: `[package.metadata.rge.android]` and the flags over it;
//! - `icon.rs`: the launcher icon and its Android resources;
//! - `manifest.rs`: `AndroidManifest.xml`;
//! - `elf.rs` and `libraries.rs`: the shared libraries a game library needs,
//!   bundled from the NDK or provided by Android;
//! - `package.rs`: aapt2, the libraries, zipalign, apksigner, the check;
//! - `output.rs`: the work folder and the APK file at `--out`;
//! - `apk.rs`: the `apk` command, in order;
//! - `cargo_wrapper.rs`: the `android-cargo` command.
//!
//! Choosing the game, its assets and reading Cargo's output are shared with
//! the web export (`project.rs`, `assets.rs`, `artifact.rs`).

pub(crate) mod apk;
pub(crate) mod cargo_wrapper;
mod elf;
pub(crate) mod icon;
mod libraries;
mod manifest;
mod ndk_env;
mod output;
mod package;
pub(crate) mod settings;
mod target;
mod toolchain;
