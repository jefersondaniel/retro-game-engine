//! The environment a Cargo run needs to build for Android with the NDK
//! (ADR 0031, ADR 0089, ADR 0103): one builder that `cargo rge apk` and
//! `cargo rge android-cargo` share.
//!
//! [`cargo_env`] returns the variables to set on the Cargo child only; the
//! command's own environment never changes. For each supported triple it
//! names the NDK's clang wrapper for the API level as the C compiler and the
//! linker, its `clang++` as the C++ compiler and `llvm-ar` as the archiver,
//! each unless the caller set its own:
//!
//! - `CC_<triple>`, `AR_<triple>` and `CARGO_TARGET_<TRIPLE>_LINKER` keep a
//!   value the caller gave them (underscored spelling, as Cargo and `cc`
//!   read it; an empty value counts as unset).
//! - The C++ compiler is set only when the caller chose none in any of the
//!   places `cc` looks, in its order: `CXX_<triple>` with hyphens (set at
//!   all, even empty), with underscores, `TARGET_CXX`, `CXX`. Setting
//!   `CXX_<triple>` while one of the later ones is set would put the NDK's
//!   compiler ahead of the caller's. Without any, `cc` looks for
//!   `<prefix>-clang++`, which the NDK does not ship.
//! - `thumbv7neon-linux-androideabi` gets `-mthumb -mfpu=neon` at the end of
//!   its C and C++ flags, so C builds as the Rust target does: Thumb-2 and
//!   NEON with VFPv3-D32, without VFPv4, which a Cortex-A9 lacks (the NDK's
//!   clang alone builds ARM-mode code and `cc` adds no instruction-set flag
//!   for it). `cc` joins every spelling it finds, the hyphenated
//!   `CFLAGS_<triple>` last, so the pair is appended to the underscored one
//!   always and to the hyphenated one when the caller set it.
//!
//! `ANDROID_NDK_HOME` names the NDK found, for build scripts that look for
//! it. Finding the NDK is `toolchain.rs`.

use std::ffi::OsString;

use super::target::AndroidTarget;
use super::toolchain::{non_empty, Lookup, Ndk};

/// The Android API level builds link against, and the APK's
/// `minSdkVersion` (ADR 0031): Android 5.1. Linking against it keeps newer
/// NDK symbols out.
pub(crate) const MIN_API: u32 = 22;

/// The flags that make C for `thumbv7neon` match the Rust target.
const THUMBV7NEON_C_FLAGS: &str = "-mthumb -mfpu=neon";

/// The variables to set on a Cargo child that builds for Android with `ndk`
/// at `api`, given the caller's environment `lookup`. Variables the caller
/// set and that are kept are left out: the child inherits them.
pub(crate) fn cargo_env(ndk: &Ndk, api: u32, lookup: Lookup<'_>) -> Vec<(String, OsString)> {
    let mut env: Vec<(String, OsString)> =
        vec![("ANDROID_NDK_HOME".into(), ndk.root.clone().into())];
    let mut default = |name: String, value: OsString| {
        if non_empty(lookup, &name).is_none() {
            env.push((name, value));
        }
    };
    for target in AndroidTarget::ALL {
        let hyphens = target.triple();
        let underscores = hyphens.replace('-', "_");
        let clang: OsString = ndk.clang(target, api).into();
        default(format!("CC_{underscores}"), clang.clone());
        default(format!("AR_{underscores}"), ndk.ar().into());
        default(
            format!("CARGO_TARGET_{}_LINKER", underscores.to_ascii_uppercase()),
            clang,
        );
        let caller_chose_cxx = lookup(&format!("CXX_{hyphens}")).is_some()
            || [
                format!("CXX_{underscores}"),
                "TARGET_CXX".into(),
                "CXX".into(),
            ]
            .iter()
            .any(|name| non_empty(lookup, name).is_some());
        if !caller_chose_cxx {
            default(
                format!("CXX_{underscores}"),
                ndk.clang_cxx(target, api).into(),
            );
        }
    }
    let neon = AndroidTarget::Thumbv7Neon.triple();
    let neon_underscores = neon.replace('-', "_");
    for flags in ["CFLAGS", "CXXFLAGS"] {
        let underscored = format!("{flags}_{neon_underscores}");
        env.push((
            underscored.clone(),
            append_flags(non_empty(lookup, &underscored)),
        ));
        let hyphenated = format!("{flags}_{neon}");
        if let Some(value) = lookup(&hyphenated) {
            env.push((hyphenated, append_flags(Some(value))));
        }
    }
    env
}

/// The caller's flags, if any, then the thumbv7neon pair.
fn append_flags(caller: Option<OsString>) -> OsString {
    match caller.filter(|value| !value.is_empty()) {
        Some(mut value) => {
            value.push(" ");
            value.push(THUMBV7NEON_C_FLAGS);
            value
        }
        None => THUMBV7NEON_C_FLAGS.into(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::android::toolchain::tests::env;
    use crate::android::toolchain::HostOs;

    fn ndk(host: HostOs) -> Ndk {
        Ndk {
            root: PathBuf::from("/sdk/ndk/27"),
            bin: PathBuf::from("/sdk/ndk/27/bin"),
            version: Some((27, 2)),
            host,
        }
    }

    fn built(pairs: &[(&str, &str)]) -> Vec<(String, OsString)> {
        cargo_env(&ndk(HostOs::Linux), MIN_API, &env(pairs))
    }

    /// A tool in the fake NDK's `bin`, as the builder spells it here.
    fn tool(name: &str) -> String {
        PathBuf::from("/sdk/ndk/27/bin")
            .join(name)
            .to_str()
            .unwrap()
            .to_string()
    }

    fn value<'a>(env: &'a [(String, OsString)], name: &str) -> Option<&'a str> {
        env.iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.to_str().unwrap())
    }

    #[test]
    fn every_triple_gets_the_ndk_tools_at_the_api_level() {
        let env = built(&[]);
        assert_eq!(value(&env, "ANDROID_NDK_HOME"), Some("/sdk/ndk/27"));
        for (triple, clang) in [
            (
                "thumbv7neon_linux_androideabi",
                "armv7a-linux-androideabi22-clang",
            ),
            (
                "armv7_linux_androideabi",
                "armv7a-linux-androideabi22-clang",
            ),
            ("aarch64_linux_android", "aarch64-linux-android22-clang"),
        ] {
            let clang = tool(clang);
            assert_eq!(value(&env, &format!("CC_{triple}")), Some(clang.as_str()));
            assert_eq!(
                value(&env, &format!("CXX_{triple}")),
                Some(format!("{clang}++").as_str())
            );
            assert_eq!(
                value(&env, &format!("AR_{triple}")),
                Some(tool("llvm-ar").as_str())
            );
            let linker = format!("CARGO_TARGET_{}_LINKER", triple.to_ascii_uppercase());
            assert_eq!(value(&env, &linker), Some(clang.as_str()));
        }
        // Only thumbv7neon gets flags, and only the underscored spelling
        // when the caller set neither.
        assert_eq!(
            value(&env, "CFLAGS_thumbv7neon_linux_androideabi"),
            Some("-mthumb -mfpu=neon")
        );
        assert_eq!(
            value(&env, "CXXFLAGS_thumbv7neon_linux_androideabi"),
            Some("-mthumb -mfpu=neon")
        );
        assert!(value(&env, "CFLAGS_thumbv7neon-linux-androideabi").is_none());
        assert!(value(&env, "CFLAGS_aarch64_linux_android").is_none());
        let at_26 = cargo_env(
            &ndk(HostOs::Linux),
            26,
            &crate::android::toolchain::tests::env(&[]),
        );
        assert_eq!(
            value(&at_26, "CC_aarch64_linux_android"),
            Some(tool("aarch64-linux-android26-clang").as_str())
        );
    }

    #[test]
    fn the_callers_compiler_archiver_and_linker_are_kept() {
        let env = built(&[
            ("CC_aarch64_linux_android", "/my/cc"),
            ("AR_aarch64_linux_android", "/my/ar"),
            ("CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER", "/my/ld"),
            // Empty counts as unset, as ${VAR:-default} reads it.
            ("CC_armv7_linux_androideabi", ""),
        ]);
        assert!(value(&env, "CC_aarch64_linux_android").is_none());
        assert!(value(&env, "AR_aarch64_linux_android").is_none());
        assert!(value(&env, "CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER").is_none());
        assert_eq!(
            value(&env, "CC_armv7_linux_androideabi"),
            Some(tool("armv7a-linux-androideabi22-clang").as_str())
        );
    }

    #[test]
    fn the_cxx_default_yields_to_any_place_cc_reads_first() {
        let cxx = "CXX_aarch64_linux_android";
        assert!(value(&built(&[]), cxx).is_some());
        for chosen in [
            ("CXX_aarch64-linux-android", "/my/c++"),
            // The hyphenated name counts when set at all, as printenv sees it.
            ("CXX_aarch64-linux-android", ""),
            ("CXX_aarch64_linux_android", "/my/c++"),
            ("TARGET_CXX", "/my/c++"),
            ("CXX", "/my/c++"),
        ] {
            let env = built(&[chosen]);
            assert!(value(&env, cxx).is_none(), "{chosen:?}");
        }
        // Empty underscored, TARGET_ and plain names are unset.
        let env = built(&[
            ("CXX", ""),
            ("TARGET_CXX", ""),
            ("CXX_aarch64_linux_android", ""),
        ]);
        assert_eq!(
            value(&env, cxx),
            Some(tool("aarch64-linux-android22-clang++").as_str())
        );
        // A hyphenated choice for one triple leaves the others' defaults.
        let env = built(&[("CXX_aarch64-linux-android", "/my/c++")]);
        assert!(value(&env, "CXX_thumbv7neon_linux_androideabi").is_some());
    }

    #[test]
    fn the_neon_pair_goes_last_in_both_spellings() {
        let env = built(&[
            ("CFLAGS_thumbv7neon_linux_androideabi", "-O2"),
            ("CXXFLAGS_thumbv7neon_linux_androideabi", "-fno-rtti"),
            ("CFLAGS_thumbv7neon-linux-androideabi", "-DHYPHEN"),
            ("CXXFLAGS_thumbv7neon-linux-androideabi", ""),
            // Plain flags come first in cc's order, so they stay as they are.
            ("CFLAGS", "-g"),
        ]);
        assert_eq!(
            value(&env, "CFLAGS_thumbv7neon_linux_androideabi"),
            Some("-O2 -mthumb -mfpu=neon")
        );
        assert_eq!(
            value(&env, "CXXFLAGS_thumbv7neon_linux_androideabi"),
            Some("-fno-rtti -mthumb -mfpu=neon")
        );
        assert_eq!(
            value(&env, "CFLAGS_thumbv7neon-linux-androideabi"),
            Some("-DHYPHEN -mthumb -mfpu=neon")
        );
        assert_eq!(
            value(&env, "CXXFLAGS_thumbv7neon-linux-androideabi"),
            Some("-mthumb -mfpu=neon")
        );
        assert!(value(&env, "CFLAGS").is_none());
    }

    #[test]
    fn windows_builds_name_the_cmd_wrappers() {
        let env = cargo_env(&ndk(HostOs::Windows), MIN_API, &env(&[]));
        let cc = value(&env, "CC_thumbv7neon_linux_androideabi").unwrap();
        assert!(cc.ends_with("armv7a-linux-androideabi22-clang.cmd"), "{cc}");
        let cxx = value(&env, "CXX_aarch64_linux_android").unwrap();
        assert!(
            cxx.ends_with("aarch64-linux-android22-clang++.cmd"),
            "{cxx}"
        );
        assert!(value(&env, "AR_armv7_linux_androideabi")
            .unwrap()
            .ends_with("llvm-ar.exe"));
        let linker = value(&env, "CARGO_TARGET_THUMBV7NEON_LINUX_ANDROIDEABI_LINKER").unwrap();
        assert!(linker.ends_with(".cmd"), "{linker}");
    }
}
