//! Host side of game logging through the `log` facade.
//!
//! Games and their libraries log with `engine::log::{error, warn, info,
//! debug, trace}!`. Each host installs one sink at startup that routes
//! records to where that platform shows them: stderr on desktop, logcat on
//! Android, the browser console, the libretro frontend's log. Never the
//! libretro on-screen display; `HostEffect::ReportError` is for that.
//!
//! The `log` facade allows one logger per process, so whichever installs
//! first wins: the host normally, or a game that installs its own before
//! the host starts (for example in `main`).

/// The level hosts enable by default. Games can raise or lower it with
/// `engine::log::set_max_level`.
pub const DEFAULT_LOG_LEVEL: log::LevelFilter = log::LevelFilter::Info;

/// Install `logger` as the process logger at `DEFAULT_LOG_LEVEL`, unless
/// one is already installed; then the existing logger and level stay.
pub fn install_logger(logger: &'static dyn log::Log) {
    if log::set_logger(logger).is_ok() {
        log::set_max_level(DEFAULT_LOG_LEVEL);
    }
}

/// The line every engine sink writes: `[WARN my_game::parser] message`.
pub fn format_record(record: &log::Record<'_>) -> String {
    format!("[{} {}] {}", record.level(), record.target(), record.args())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_name_level_and_target() {
        let line = format_record(
            &log::Record::builder()
                .level(log::Level::Warn)
                .target("game::parser")
                .args(format_args!("missing sprite {}", 7))
                .build(),
        );
        assert_eq!(line, "[WARN game::parser] missing sprite 7");
    }
}
