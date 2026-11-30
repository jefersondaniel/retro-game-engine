//! Which shared libraries an APK must carry beside the game's own.
//!
//! The game library's `DT_NEEDED` entries (`elf.rs`), and theirs in turn,
//! are each one of:
//!
//! - a library Android provides at the API level the game links against:
//!   one whose link stub the NDK keeps in `sysroot/usr/lib/<target>/<api>/`
//!   (`libc.so`, `liblog.so`, `libandroid.so`, `libEGL.so`,
//!   `libGLESv2.so`, `libOpenSLES.so`, …). The list comes from the NDK in
//!   use rather than from this file, so it is right for every NDK;
//! - a library the NDK ships for apps to bundle, from
//!   `sysroot/usr/lib/<target>/`: `libc++_shared.so`, which a crate that
//!   builds C++ through `cc` links by default, is the one that matters;
//! - another library the build put beside the game's (a `cdylib`
//!   dependency in the same Cargo output folder);
//! - anything else, which is an error naming the library and the ABI: the
//!   app would fail to start with "library not found".
//!
//! Without this, a game that links `libc++_shared.so` installs but its
//! NativeActivity cannot load it.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::elf;

/// Where the libraries of one ABI come from.
#[derive(Debug, Clone)]
pub(crate) struct LibrarySources {
    /// The NDK's `sysroot/usr/lib/<target>/`.
    pub(crate) sysroot: PathBuf,
    /// The API level linked against: its stubs are the system libraries.
    pub(crate) api: u32,
    /// The ABI, for messages.
    pub(crate) abi: &'static str,
}

impl LibrarySources {
    /// The system libraries: the `.so` stubs of the API level's folder.
    fn system(&self) -> Result<BTreeSet<String>> {
        let folder = self.sysroot.join(self.api.to_string());
        let listing =
            fs::read_dir(&folder).with_context(|| format!("listing {}", folder.display()))?;
        Ok(listing
            .filter_map(|item| item.ok())
            .filter_map(|item| item.file_name().into_string().ok())
            .filter(|name| name.ends_with(".so"))
            .collect())
    }
}

/// The libraries besides `game` that the APK must hold for one ABI, in the
/// order they were found.
pub(crate) fn bundled(game: &Path, sources: &LibrarySources) -> Result<Vec<PathBuf>> {
    let system = sources.system()?;
    let beside = game.parent().map(Path::to_path_buf).unwrap_or_default();
    let game_name = game
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut seen: BTreeSet<String> = BTreeSet::from([game_name]);
    let mut found = Vec::new();
    let mut queue = vec![game.to_path_buf()];
    while let Some(library) = queue.pop() {
        for needed in elf::needed(&library)? {
            if system.contains(&needed) || !seen.insert(needed.clone()) {
                continue;
            }
            if let Err(rule) = check_installable_name(&needed) {
                bail!(
                    "{} for {} needs {needed:?}, which cannot be bundled: {rule}; fix that library's SONAME (for example -Wl,-soname,libname.so) and relink",
                    library.display(),
                    sources.abi
                );
            }
            let candidates = [sources.sysroot.join(&needed), beside.join(&needed)];
            let Some(file) = candidates.into_iter().find(|file| file.is_file()) else {
                bail!(
                    "{} for {} needs {needed}, which is neither an Android system library at API {} nor a library the NDK ships ({}) or the build wrote beside it",
                    library.display(),
                    sources.abi,
                    sources.api,
                    sources.sysroot.display()
                );
            };
            queue.push(file.clone());
            found.push(file);
        }
    }
    Ok(found)
}

/// Whether Android 5.1's installer extracts a library of this file name
/// from `lib/<abi>/`, the rule `NativeLibraryHelper` applies
/// (android-5.1.1_r38): `lib<something>.so`, every character an ASCII
/// letter or digit or one of `+ , - . = _` (its `isFilenameSafe`, without
/// the `/` it allows in paths). It skips any other name silently, and the
/// app then fails to load the library. A name with folders is also what a
/// newer linker would look up at that build-machine path. Returns the rule
/// broken, for the message.
pub(crate) fn check_installable_name(name: &str) -> std::result::Result<(), &'static str> {
    if name.len() <= "lib.so".len() || !name.starts_with("lib") || !name.ends_with(".so") {
        return Err("Android 5.1 installs only libraries named lib<name>.so");
    }
    let safe =
        |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | ',' | '-' | '.' | '=' | '_');
    if !name.chars().all(safe) {
        return Err("Android 5.1 installs only library names made of ASCII letters, digits and + , - . = _ (no spaces, folders or other characters)");
    }
    Ok(())
}

/// The page size of 64-bit devices that need it: their linker refuses a
/// library with a loadable segment aligned to less.
pub(crate) const LARGE_PAGE: u64 = 0x4000;

/// Refuses a library with a loadable segment aligned below 16 KiB. Called
/// for each library of the 64-bit ABI; 32-bit processes never run with
/// 16 KiB pages.
pub(crate) fn check_large_pages(library: &Path, abi: &str) -> Result<()> {
    let alignments = elf::load_alignments(library)?;
    if let Some(small) = alignments.iter().find(|&&align| align < LARGE_PAGE) {
        bail!(
            "{} for {abi} has a segment aligned to {small:#x} bytes, below the 16 KiB ({LARGE_PAGE:#x}) that Android 15+ devices with 16 KiB pages require; relink it with -Wl,-z,max-page-size=16384 or with NDK r28 or later",
            library.display()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::elf::fixture::{shared_library, shared_library_aligned};
    use crate::test_dir::TestDir;

    fn sources(dir: &TestDir) -> LibrarySources {
        for stub in [
            "libc.so",
            "libm.so",
            "libdl.so",
            "liblog.so",
            "libandroid.so",
        ] {
            dir.write(&format!("sysroot/22/{stub}"), b"stub");
        }
        LibrarySources {
            sysroot: dir.path().join("sysroot"),
            api: 22,
            abi: "armeabi-v7a",
        }
    }

    #[test]
    fn the_cxx_runtime_is_bundled_and_its_own_needs_followed() {
        let dir = TestDir::new("libraries-cxx");
        let sources = sources(&dir);
        dir.write(
            "sysroot/libc++_shared.so",
            &shared_library(false, &["libc.so", "libm.so", "libdl.so"]),
        );
        let game = dir.write(
            "out/libgame.so",
            &shared_library(false, &["liblog.so", "libc++_shared.so", "libandroid.so"]),
        );
        assert_eq!(
            bundled(&game, &sources).unwrap(),
            [dir.path().join("sysroot/libc++_shared.so")]
        );
    }

    #[test]
    fn a_library_the_build_wrote_beside_the_game_is_bundled() {
        let dir = TestDir::new("libraries-beside");
        let sources = sources(&dir);
        dir.write("out/libhelper.so", &shared_library(true, &["libc.so"]));
        let game = dir.write(
            "out/libgame.so",
            &shared_library(true, &["libhelper.so", "libgame.so"]),
        );
        assert_eq!(
            bundled(&game, &sources).unwrap(),
            [dir.path().join("out/libhelper.so")]
        );
    }

    #[test]
    fn system_libraries_only_need_nothing_and_unknown_ones_are_errors() {
        let dir = TestDir::new("libraries-unknown");
        let sources = sources(&dir);
        let plain = dir.write("out/libplain.so", &shared_library(false, &["libc.so"]));
        assert!(bundled(&plain, &sources).unwrap().is_empty());
        // libaaudio arrived in API 26: not a system library at 22.
        let game = dir.write(
            "out/libgame.so",
            &shared_library(false, &["libc.so", "libaaudio.so"]),
        );
        let error = bundled(&game, &sources).unwrap_err().to_string();
        assert!(
            error.contains("libaaudio.so")
                && error.contains("armeabi-v7a")
                && error.contains("API 22"),
            "{error}"
        );
    }

    #[test]
    fn only_bare_lib_so_names_are_bundled() {
        let dir = TestDir::new("libraries-names");
        let sources = sources(&dir);
        for bad in [
            "/home/builder/out/libextra.so",
            "libextra.so.1",
            "extra.so",
            "sub/libx.so",
        ] {
            dir.write("sysroot/libextra.so.1", &shared_library(false, &[]));
            let game = dir.write("out/libgame.so", &shared_library(false, &["libc.so", bad]));
            let error = bundled(&game, &sources).unwrap_err().to_string();
            assert!(
                error.contains(bad) && error.contains("SONAME"),
                "{bad}: {error}"
            );
        }
        assert!(check_installable_name("libc++_shared.so").is_ok());
        assert!(check_installable_name("libgame-1.0_a=b,c.so").is_ok());
        for bad in [
            "lib.so",
            "libcafé.so",
            "libaudio mix.so",
            "libx.so.1",
            "libx$.so",
        ] {
            assert!(check_installable_name(bad).is_err(), "{bad}");
        }
        let game = dir.write(
            "out/libgame.so",
            &shared_library(false, &["libaudio mix.so"]),
        );
        let error = bundled(&game, &sources).unwrap_err().to_string();
        assert!(
            error.contains("libaudio mix.so") && error.contains("ASCII"),
            "{error}"
        );
    }

    #[test]
    fn arm64_libraries_need_16_kib_segments() {
        let dir = TestDir::new("libraries-pages");
        let aligned = dir.write(
            "libgood.so",
            &shared_library_aligned(true, &[], &[0x4000, 0x10000]),
        );
        check_large_pages(&aligned, "arm64-v8a").unwrap();
        let small = dir.write(
            "libsmall.so",
            &shared_library_aligned(true, &[], &[0x4000, 0x1000]),
        );
        let error = check_large_pages(&small, "arm64-v8a")
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("libsmall.so") && error.contains("0x1000"),
            "{error}"
        );
    }
}
