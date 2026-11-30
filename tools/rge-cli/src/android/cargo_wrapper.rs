//! `cargo rge android-cargo <cargo arguments>`: Cargo with the NDK
//! environment, for builds and checks the APK command does not cover (a
//! workspace check, a benchmark's own manifest).
//!
//! It finds the NDK as `apk` does, sets the same variables on the Cargo
//! child (`ndk_env.rs`), passes every argument through unchanged and exits
//! with Cargo's status. `ANDROID_API` picks another API level to link
//! against (default 22, ADR 0031); `apk` always links at 22, the APK's
//! minimum. `scripts/android/cargo.sh` in the engine's repository is a thin
//! wrapper over this command.

use std::ffi::OsString;
use std::process::{Command, ExitCode};

use anyhow::{Context, Result};

use super::ndk_env::{self, MIN_API};
use super::target::AndroidTarget;
use super::toolchain::{non_empty, process_env, HostOs, Ndk};
use crate::artifact::cargo;

pub(crate) fn run(arguments: &[OsString]) -> Result<ExitCode> {
    let api = match non_empty(&process_env, "ANDROID_API") {
        Some(value) => value
            .to_str()
            .and_then(|value| value.parse::<u32>().ok())
            .with_context(|| {
                format!("ANDROID_API must be an API level such as 22, not {value:?}")
            })?,
        None => MIN_API,
    };
    let ndk = Ndk::find(&process_env, HostOs::current())?;
    ndk.check_api(&AndroidTarget::ALL, api)?;
    let env = ndk_env::cargo_env(&ndk, api, &process_env);
    let status = Command::new(cargo())
        .args(arguments)
        .envs(env.iter().map(|(name, value)| (name, value)))
        .status()
        .context("starting cargo")?;
    // A Cargo killed by a signal has no code; that is a failure too.
    Ok(status
        .code()
        .and_then(|code| u8::try_from(code).ok())
        .map(ExitCode::from)
        .unwrap_or(ExitCode::FAILURE))
}
