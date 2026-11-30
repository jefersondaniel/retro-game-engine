//! Android platform services for the shared native runtime (ADR 0024).
//!
//! `engine::run!` generates the `android_main` symbol that `NativeActivity`
//! (through `android-activity`) calls on its own thread; it forwards here. This
//! module keeps the `AndroidApp` for the life of the process and provides the
//! things that differ from desktop:
//!
//! - logging: stdout and stderr are piped into logcat (tag `engine`), so the
//!   runtime's `eprintln!` reports and panic messages are visible through
//!   `adb logcat -s engine`;
//! - assets: game asset paths read from the APK `assets/` directory through
//!   `AAssetManager`, with the same path rules as the desktop asset root;
//!   a mapped load maps an asset the APK stores uncompressed, through the
//!   descriptor of the APK itself (ADR 0098);
//! - storage: `FileStorage` lives in the app's private internal data directory;
//! - full screen: sticky immersive mode hides the status and navigation bars
//!   (`immersive.rs`).
//!
//! The event loop, GL context, and frame driver are the desktop ones. Audio
//! shares the desktop output ring but plays through OpenSL ES, so apps run
//! from API 22 (`audio/device_opensles.rs`, ADR 0031).

use std::ffi::CString;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::OnceLock;

use engine_core::host::{check_range_start, map_or_read};
use engine_core::{AssetNotFound, BinaryRange, FileBytes, Game};
use winit::platform::android::activity::AndroidApp;

mod immersive;

static ANDROID_APP: OnceLock<AndroidApp> = OnceLock::new();

const LOG_TAG: &str = "engine";

/// Run `G` inside the Android activity. Called by the `android_main` that
/// `engine::run!` generates.
///
/// The process exits when the game stops (quit request, activity destroyed,
/// or an error, which is logged first). winit allows one event loop per
/// process and the `AndroidApp` belongs to one activity, so a later launch
/// needs a fresh process rather than a second `android_main` in this one.
/// Saved data is already flushed by then: the runtime's drop waits for it.
pub fn run_android<G: Game>(app: AndroidApp) -> ! {
    redirect_stdio_to_logcat();
    let _ = ANDROID_APP.set(app);
    let code = match super::runtime::run::<G>() {
        Ok(()) => 0,
        Err(error) => {
            // Write directly: the stdio forwarding thread may not run again
            // before the process exits.
            log_line(&format!("android host stopped with an error: {error:#}"));
            1
        }
    };
    std::process::exit(code)
}

pub(super) fn android_app() -> &'static AndroidApp {
    ANDROID_APP
        .get()
        .expect("android_main stores the AndroidApp before the runtime starts")
}

/// Open one asset from the APK. `path` has already passed the shared asset
/// path rules (relative, forward slashes, no `..`).
fn open_apk_asset(path: &str) -> anyhow::Result<ndk::asset::Asset> {
    let name = CString::new(path)
        .map_err(|_| anyhow::anyhow!("asset path {path:?} contains a NUL byte"))?;
    // The NDK gives no reason for a failed open; APK assets are read-only
    // and have no permissions, so it means the file was not packaged.
    Ok(android_app().asset_manager().open(&name).ok_or_else(|| {
        AssetNotFound::new(path).hint(
            "not in the APK assets/ directory; list the game's asset directories \
             in [package.metadata.rge] assets for cargo rge apk",
        )
    })?)
}

/// Read one asset from the APK.
pub(super) fn read_apk_asset(path: &str) -> anyhow::Result<Vec<u8>> {
    read_open_asset(open_apk_asset(path)?, path)
}

/// Read the rest of `asset` into one buffer of its length: a compressed
/// asset inflates into it, so the peak is the file once.
fn read_open_asset(mut asset: ndk::asset::Asset, path: &str) -> anyhow::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(asset.length());
    asset
        .read_to_end(&mut bytes)
        .map_err(|error| anyhow::anyhow!("failed to read Android asset {path:?}: {error}"))?;
    Ok(bytes)
}

/// One asset from the APK, mapped when the APK stores it uncompressed.
///
/// The asset manager hands a stored asset over as a descriptor of the APK
/// with the asset's offset and length (`AAsset_openFileDescriptor64`),
/// which is mapped read-only and closed at once: no `AAsset` and no
/// descriptor is kept, and the offset need not be page-aligned. A
/// compressed asset has no such descriptor and is read as `read_apk_asset`
/// reads it. Packaging decides which: `cargo rge apk --no-compress EXT`
/// stores files with those extensions.
pub(super) fn read_apk_asset_mapped(path: &str) -> anyhow::Result<FileBytes> {
    let asset = open_apk_asset(path)?;
    let Ok(descriptor) = asset.open_file_descriptor() else {
        return read_open_asset(asset, path).map(FileBytes::from);
    };
    drop(asset);
    let apk = std::fs::File::from(descriptor.fd);
    map_or_read(
        path,
        descriptor.size as u64,
        |length| engine_files::map_file(&apk, descriptor.offset as u64, length),
        || read_apk_asset(path),
    )
}

/// Read bytes `range` of the asset stored at `stored`, without holding the
/// rest in memory; errors name `path`, as the game wrote it. A stored asset
/// seeks directly. A compressed one inflates up to the offset, so its time
/// grows with the offset (ADR 0048).
pub(super) fn read_apk_asset_range(
    stored: &str,
    path: &str,
    range: Range<u64>,
) -> anyhow::Result<BinaryRange> {
    let mut asset = open_apk_asset(stored)?;
    let length = asset.length() as u64;
    check_range_start(path, &range, length)?;
    let failed = |error| anyhow::anyhow!("failed to read Android asset {path:?}: {error}");
    asset.seek(SeekFrom::Start(range.start)).map_err(failed)?;
    let wanted = range.end.min(length).saturating_sub(range.start);
    let mut bytes = Vec::with_capacity(wanted as usize);
    asset
        .by_ref()
        .take(wanted)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    Ok(BinaryRange::new(range.start, bytes).with_file_length(length))
}

/// The length of APK asset `path`, or `None` when it is not a file.
pub(super) fn apk_asset_len(path: &str) -> Option<u64> {
    let name = CString::new(path).ok()?;
    let asset = android_app().asset_manager().open(&name)?;
    Some(asset.length() as u64)
}

/// The file names directly inside APK directory `path` (`""` for the root).
/// Android lists files only, never subdirectories.
pub(super) fn apk_dir_files(path: &str) -> Option<Vec<String>> {
    let name = CString::new(path).ok()?;
    let dir = android_app().asset_manager().open_dir(&name)?;
    Some(dir.filter_map(|name| name.into_string().ok()).collect())
}

/// Hide the system bars. Call again on resume and on focus gain: Android
/// shows them again whenever the window loses focus.
pub(super) fn request_immersive_mode() {
    immersive::request(android_app());
}

/// The app's external files directory, where players can copy content.
pub(super) fn external_files_root() -> Option<PathBuf> {
    android_app().external_data_path()
}

/// The app-private directory that `FileStorage` writes into.
pub(super) fn user_data_root() -> Option<PathBuf> {
    android_app().internal_data_path()
}

#[link(name = "log")]
extern "C" {
    fn __android_log_write(
        prio: libc::c_int,
        tag: *const libc::c_char,
        text: *const libc::c_char,
    ) -> libc::c_int;
}

const ANDROID_LOG_VERBOSE: libc::c_int = 2;
const ANDROID_LOG_DEBUG: libc::c_int = 3;
const ANDROID_LOG_INFO: libc::c_int = 4;
const ANDROID_LOG_WARN: libc::c_int = 5;
const ANDROID_LOG_ERROR: libc::c_int = 6;

/// Write one `engine::log` record to logcat with its level's priority.
pub(super) fn write_log(level: engine_core::log::Level, line: &str) {
    use engine_core::log::Level;
    let priority = match level {
        Level::Error => ANDROID_LOG_ERROR,
        Level::Warn => ANDROID_LOG_WARN,
        Level::Info => ANDROID_LOG_INFO,
        Level::Debug => ANDROID_LOG_DEBUG,
        Level::Trace => ANDROID_LOG_VERBOSE,
    };
    let tag = CString::new(LOG_TAG).expect("static tag has no NUL");
    if let Ok(text) = CString::new(line.replace('\0', "")) {
        // SAFETY: both pointers are valid NUL-terminated strings for the call.
        unsafe {
            __android_log_write(priority, tag.as_ptr(), text.as_ptr());
        }
    }
}

/// Route fds 1 and 2 through a pipe whose lines a background thread writes to
/// logcat. Android discards process stdio otherwise. Failure is silent: there
/// is nowhere else to report it.
fn redirect_stdio_to_logcat() {
    static REDIRECTED: OnceLock<()> = OnceLock::new();
    REDIRECTED.get_or_init(|| {
        let mut fds = [0 as libc::c_int; 2];
        // SAFETY: plain POSIX calls on fds this process owns.
        unsafe {
            if libc::pipe(fds.as_mut_ptr()) != 0 {
                return;
            }
            libc::dup2(fds[1], libc::STDOUT_FILENO);
            libc::dup2(fds[1], libc::STDERR_FILENO);
            libc::close(fds[1]);
        }
        let read_fd = fds[0];
        let _ = std::thread::Builder::new()
            .name("engine-logcat".to_owned())
            .spawn(move || forward_lines_to_logcat(read_fd));
    });
}

fn forward_lines_to_logcat(read_fd: libc::c_int) {
    use std::io::BufRead as _;
    use std::os::fd::FromRawFd as _;

    // SAFETY: the pipe's read end is owned only by this thread.
    let reader = std::io::BufReader::new(unsafe { std::fs::File::from_raw_fd(read_fd) });
    let tag = CString::new(LOG_TAG).expect("static tag has no NUL");
    for line in reader.split(b'\n') {
        let Ok(mut line) = line else {
            return;
        };
        line.retain(|byte| *byte != 0);
        let Ok(text) = CString::new(line) else {
            continue;
        };
        write_logcat(&tag, &text);
    }
}

fn log_line(line: &str) {
    let tag = CString::new(LOG_TAG).expect("static tag has no NUL");
    if let Ok(text) = CString::new(line.replace('\0', "")) {
        write_logcat(&tag, &text);
    }
}

fn write_logcat(tag: &CString, text: &CString) {
    // SAFETY: both pointers are valid NUL-terminated strings for the call.
    unsafe {
        __android_log_write(ANDROID_LOG_INFO, tag.as_ptr(), text.as_ptr());
    }
}
