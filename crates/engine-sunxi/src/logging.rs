//! Where `engine::log` records go on this host: one line each on stderr,
//! which is the serial console or wherever the launcher sent it. Formatting
//! and installation rules live in `engine_core::host::logging` (ADR 0038).

use engine_core::host::logging::{format_record, install_logger};
use engine_core::log;

struct StderrLogger;

impl log::Log for StderrLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            eprintln!("{}", format_record(record));
        }
    }

    fn flush(&self) {}
}

static LOGGER: StderrLogger = StderrLogger;

/// Install the sink unless the game already installed a logger.
pub(crate) fn install() {
    install_logger(&LOGGER);
}
