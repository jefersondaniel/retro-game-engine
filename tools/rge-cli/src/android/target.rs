//! The Rust targets an APK can hold, and the ABI folder each one fills.
//!
//! 32-bit ARM builds assume NEON (`thumbv7neon-linux-androideabi`, ADR
//! 0089); `aarch64-linux-android` is the 64-bit build. The NEON-free
//! `armv7-linux-androideabi` stays available to whoever names it, for
//! example to measure what NEON changes. Both 32-bit triples build
//! `armeabi-v7a` code and link with the same NDK clang, so an APK holds one
//! of them.

use anyhow::{bail, Result};

/// One supported Android Rust target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AndroidTarget {
    Thumbv7Neon,
    Armv7,
    Aarch64,
}

impl AndroidTarget {
    /// Every target, in the order the NDK environment configures them.
    pub(crate) const ALL: [AndroidTarget; 3] = [Self::Thumbv7Neon, Self::Armv7, Self::Aarch64];
    /// The targets an APK holds when the game names none: 32-bit (NEON) for
    /// older phones and 64-bit, which 64-bit-only phones (a Pixel 7) need
    /// to install the APK at all and Google Play requires.
    pub(crate) const DEFAULTS: [AndroidTarget; 2] = [Self::Thumbv7Neon, Self::Aarch64];

    pub(crate) fn triple(self) -> &'static str {
        match self {
            Self::Thumbv7Neon => "thumbv7neon-linux-androideabi",
            Self::Armv7 => "armv7-linux-androideabi",
            Self::Aarch64 => "aarch64-linux-android",
        }
    }

    /// The `lib/<abi>/` folder Android installs the library from: the
    /// instruction set, not the Rust triple.
    pub(crate) fn abi(self) -> &'static str {
        match self {
            Self::Thumbv7Neon | Self::Armv7 => "armeabi-v7a",
            Self::Aarch64 => "arm64-v8a",
        }
    }

    /// The NDK's clang wrapper name before the API level:
    /// `<prefix><api>-clang`.
    pub(crate) fn clang_prefix(self) -> &'static str {
        match self {
            Self::Thumbv7Neon | Self::Armv7 => "armv7a-linux-androideabi",
            Self::Aarch64 => "aarch64-linux-android",
        }
    }

    /// The NDK sysroot's folder of this target's libraries:
    /// `sysroot/usr/lib/<name>/`, with one folder per API level in it.
    pub(crate) fn sysroot_name(self) -> &'static str {
        match self {
            Self::Thumbv7Neon | Self::Armv7 => "arm-linux-androideabi",
            Self::Aarch64 => "aarch64-linux-android",
        }
    }

    /// Whether this ABI's libraries must load on 16 KiB-page devices: the
    /// 64-bit one only.
    pub(crate) fn needs_large_pages(self) -> bool {
        self == Self::Aarch64
    }

    /// Flags for the game library's own link. 64-bit ARM devices with
    /// 16 KiB pages (Android 15 and later) load only libraries whose
    /// segments are 16 KiB-aligned; NDKs before r28 link at 4 KiB, and Rust
    /// adds nothing. The flag is harmless where pages are 4 KiB and a no-op
    /// on r28+. 32-bit processes never run with 16 KiB pages.
    pub(crate) fn link_flags(self) -> &'static [&'static str] {
        match self {
            Self::Aarch64 => &["-C", "link-arg=-Wl,-z,max-page-size=16384"],
            Self::Thumbv7Neon | Self::Armv7 => &[],
        }
    }

    pub(crate) fn from_triple(triple: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|target| target.triple() == triple)
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "unsupported Android target {triple:?}; use one of: {}",
                    Self::ALL.map(Self::triple).join(", ")
                )
            })
    }

    /// Parses `triples`, refusing two targets for the same ABI folder.
    pub(crate) fn parse_list(triples: &[String]) -> Result<Vec<Self>> {
        let mut targets: Vec<Self> = Vec::new();
        for triple in triples {
            let target = Self::from_triple(triple)?;
            if let Some(other) = targets.iter().find(|other| other.abi() == target.abi()) {
                if *other == target {
                    continue;
                }
                bail!(
                    "{} and {} both fill lib/{}; pass one 32-bit target",
                    other.triple(),
                    target.triple(),
                    target.abi()
                );
            }
            targets.push(target);
        }
        if targets.is_empty() {
            bail!("no Android target to build");
        }
        Ok(targets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(triples: &[&str]) -> Result<Vec<AndroidTarget>> {
        AndroidTarget::parse_list(&triples.iter().map(|t| t.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn both_32_bit_triples_fill_armeabi_v7a_and_only_one_may() {
        assert_eq!(AndroidTarget::Thumbv7Neon.abi(), "armeabi-v7a");
        assert_eq!(AndroidTarget::Armv7.abi(), "armeabi-v7a");
        assert_eq!(AndroidTarget::Aarch64.abi(), "arm64-v8a");
        assert_eq!(
            list(&["thumbv7neon-linux-androideabi", "aarch64-linux-android"]).unwrap(),
            [AndroidTarget::Thumbv7Neon, AndroidTarget::Aarch64]
        );
        // Naming the same triple twice is harmless.
        assert_eq!(
            list(&["aarch64-linux-android", "aarch64-linux-android"]).unwrap(),
            [AndroidTarget::Aarch64]
        );
        let error = list(&["thumbv7neon-linux-androideabi", "armv7-linux-androideabi"])
            .unwrap_err()
            .to_string();
        assert!(error.contains("lib/armeabi-v7a"), "{error}");
        assert!(list(&["x86_64-linux-android"]).is_err());
        assert!(list(&[]).is_err());
    }
}
