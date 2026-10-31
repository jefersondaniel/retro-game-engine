//! Native sink for game logging through `engine::log`.
//!
//! Desktop and iOS write each record as one line to stderr. Android writes
//! it to logcat (tag `engine`) with the matching priority, so `adb logcat`
//! filters by level. Formatting and installation rules live in
//! `engine_core::host::logging`.

use engine_core::host::logging::{format_record, install_logger};
use engine_core::log;

struct NativeLogger;

impl log::Log for NativeLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format_record(record);
        #[cfg(target_os = "android")]
        super::android::write_log(record.level(), &line);
        #[cfg(not(target_os = "android"))]
        eprintln!("{line}");
    }

    fn flush(&self) {}
}

static LOGGER: NativeLogger = NativeLogger;

/// Install the native sink unless the game already installed a logger.
pub(super) fn install() {
    install_logger(&LOGGER);
}
