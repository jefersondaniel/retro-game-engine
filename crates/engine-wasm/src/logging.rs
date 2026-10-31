//! Browser sink for game logging through `engine::log`.
//!
//! Each record becomes one `console.error`/`warn`/`info`/`debug` call, so
//! the developer tools filter by level. Web Workers have their own console
//! and install the same sink. Engine diagnostics keep their own
//! rate-limited path in `diagnostics`.

use engine_core::host::logging::{format_record, install_logger};
use engine_core::log;
use wasm_bindgen::JsValue;

struct ConsoleLogger;

impl log::Log for ConsoleLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = JsValue::from_str(&format_record(record));
        match record.level() {
            log::Level::Error => web_sys::console::error_1(&line),
            log::Level::Warn => web_sys::console::warn_1(&line),
            log::Level::Info => web_sys::console::info_1(&line),
            log::Level::Debug | log::Level::Trace => web_sys::console::debug_1(&line),
        }
    }

    fn flush(&self) {}
}

static LOGGER: ConsoleLogger = ConsoleLogger;

pub(crate) fn install() {
    install_logger(&LOGGER);
}
