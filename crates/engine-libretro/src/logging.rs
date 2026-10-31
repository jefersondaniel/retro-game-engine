//! Libretro sink for game logging through `engine::log`.
//!
//! Records go to the frontend's log interface (`GET_LOG_INTERFACE`) at the
//! matching level, never to the on-screen message area, which
//! `HostEffect::ReportError` uses. Before the frontend hands over its
//! interface, and on frontends without one, records go to stderr.
//!
//! The `log` facade keeps one logger for the process, while a frontend may
//! load and unload the core several times, so the logger is static and only
//! the frontend interface behind it is replaced.

use std::sync::Mutex;

use engine_core::host::logging::{format_record, install_logger};
use engine_core::log;

static FRONTEND: Mutex<Option<libretro::Logger>> = Mutex::new(None);

struct RetroLogger;

impl log::Log for RetroLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format_record(record);
        let frontend = *FRONTEND.lock().unwrap_or_else(|poison| poison.into_inner());
        let Some(frontend) = frontend else {
            eprintln!("{line}");
            return;
        };
        match record.level() {
            log::Level::Error => frontend.error(line),
            log::Level::Warn => frontend.warn(line),
            log::Level::Info => frontend.info(line),
            log::Level::Debug | log::Level::Trace => frontend.debug(line),
        }
    }

    fn flush(&self) {}
}

static LOGGER: RetroLogger = RetroLogger;

/// Route game logs to this frontend's log interface.
pub(crate) fn install(frontend: libretro::Logger) {
    *FRONTEND.lock().unwrap_or_else(|poison| poison.into_inner()) = Some(frontend);
    install_logger(&LOGGER);
}
