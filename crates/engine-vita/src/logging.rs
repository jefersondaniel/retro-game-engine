//! Where `engine::log` records and panics go: the system's debug output,
//! which a console over USB shows and Vita3K writes to its log.

use std::ffi::CString;

use engine_core::host::logging::{format_record, install_logger};
use engine_core::log;

use crate::sys;

pub(crate) fn print(line: &str) {
    // A NUL inside would end the line early; nothing sensible has one.
    let line = CString::new(line.replace('\0', " ")).unwrap_or_default();
    // SAFETY: both are C strings and the format takes one.
    unsafe { sys::sceClibPrintf(c"%s\n".as_ptr(), line.as_ptr()) };
}

struct DebugOutput;

impl log::Log for DebugOutput {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            print(&format_record(record).to_string());
        }
    }

    fn flush(&self) {}
}

static LOGGER: DebugOutput = DebugOutput;

/// Install the sink unless the game already installed a logger, and send
/// panics there too: the standard error stream goes nowhere here.
pub(crate) fn install() {
    install_logger(&LOGGER);
    std::panic::set_hook(Box::new(|panic| print(&format!("panic: {panic}"))));
}
